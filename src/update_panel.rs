//! Updates as the person sees them: the page in Preferences, the notice of a new version and the way
//! from a verified file to the installer. What is trusted is decided in `updates.rs`.
use crate::chrome::icon;
use crate::i18n::{t, tf};
use crate::modals::{PrefsTab, setting_row};
use crate::updates::{self, Channel, Failure, Found, Kind, Offer, VERSION};
use crate::workspace::Workspace;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, StatefulInteractiveElement, Styled, Task, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::progress::Progress;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme, Disableable, Sizable, h_flex, v_flex};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

const DAY: u64 = 24 * 60 * 60;
const HOUR: Duration = Duration::from_secs(60 * 60);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Idle,
    Checking,
    Current,
    NoRelease,
    Available,
    Downloading,
    Ready,
    Installing,
    Canceled,
    Failed(Failure),
}

#[derive(Default)]
pub struct Updates {
    /// None while no release can be trusted: nothing here uses the network then.
    channel: Option<Channel>,
    /// Set by a test: folders of Windows stay closed.
    test: bool,
    phase: Phase,
    offer: Option<Offer>,
    /// The downloaded file, checked once already.
    file: Option<PathBuf>,
    percent: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    /// GitHub asked to wait until then.
    rest: Option<Instant>,
    notice: bool,
    /// The question before the installer is on the page.
    pub confirm: bool,
    timer: Option<Task<()>>,
}

impl Updates {
    fn is_busy(&self) -> bool {
        matches!(self.phase, Phase::Checking | Phase::Downloading | Phase::Installing)
    }
}

fn kind() -> Kind {
    match updates::install_id() {
        Some(_) => Kind::Installed,
        None => Kind::Portable,
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// A clock that went back also makes the check due.
fn is_due(last: u64, now: u64) -> bool {
    now < last || now - last >= DAY
}

/// `2026-12-27 14:05`, in the time of this computer.
fn local_time(seconds: u64) -> Option<String> {
    let ticks = seconds.checked_add(11_644_473_600)?.checked_mul(10_000_000)?;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        FileTimeToSystemTime(&file, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).ok()?;
    }
    let SYSTEMTIME { wYear, wMonth, wDay, wHour, wMinute, .. } = local;
    Some(format!("{wYear}-{wMonth:02}-{wDay:02} {wHour:02}:{wMinute:02}"))
}

impl Workspace {
    pub fn start_updates(&mut self, channel: Option<Channel>, cx: &mut Context<Self>) {
        self.updates.test = channel.is_some() && Channel::production().is_none();
        self.updates.channel = channel;
        self.schedule_updates(cx);
    }

    /// Looks about once a day while the person wants it, in the first window only.
    pub fn schedule_updates(&mut self, cx: &mut Context<Self>) {
        self.updates.timer = None;
        let Some(channel) = &self.updates.channel else {
            return;
        };
        if !self.settings.automatic_updates || !self.profile.is_first() {
            return;
        }
        let mut wait = Duration::from_secs(channel.wait);
        self.updates.timer = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(wait).await;
                let alive = this.update(cx, |this, cx| {
                    if is_due(this.settings.updates_checked, now()) {
                        this.check_updates(true, cx);
                    }
                });
                if alive.is_err() {
                    return;
                }
                // An hour, not a day: the computer may sleep in between.
                wait = HOUR;
            }
        }));
    }

    /// `quiet` is the automatic check: it interrupts nothing and keeps its failures to itself.
    pub fn check_updates(&mut self, quiet: bool, cx: &mut Context<Self>) {
        let state = &mut self.updates;
        let Some(channel) = state.channel.clone() else {
            return;
        };
        if state.is_busy() || (quiet && state.offer.is_some()) {
            return;
        }
        if state.rest.is_some_and(|until| Instant::now() < until) {
            if !quiet {
                state.phase = Phase::Failed(Failure::RateLimit);
                cx.notify();
            }
            return;
        }
        let before = state.phase;
        state.phase = Phase::Checking;
        state.offer = None;
        state.confirm = false;
        if let Some(file) = state.file.take() {
            updates::discard(&file);
        }
        state.cancel = Arc::default();
        let cancel = state.cancel.clone();
        let work = cx.background_executor().spawn(async move { channel.check(VERSION, kind(), &cancel) });
        cx.spawn(async move |this, cx| {
            let found = work.await;
            let _ = this.update(cx, |this, cx| {
                this.checked(found, quiet, before);
                this.save_settings(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn checked(&mut self, found: Result<Found, Failure>, quiet: bool, before: Phase) {
        let state = &mut self.updates;
        if found.is_ok() || quiet {
            // After a failure the automatic check also waits for the next day.
            self.settings.updates_checked = now();
        }
        state.phase = match found {
            Ok(Found::Current) => Phase::Current,
            Ok(Found::NoRelease) => Phase::NoRelease,
            Ok(Found::Offer(offer)) => {
                state.notice = quiet && self.settings.update_dismissed.as_ref() != Some(&offer.version);
                state.offer = Some(offer);
                Phase::Available
            }
            Err(failure) => {
                if failure == Failure::RateLimit {
                    state.rest = Some(Instant::now() + HOUR);
                }
                if quiet { before } else { Phase::Failed(failure) }
            }
        };
    }

    fn download_update(&mut self, cx: &mut Context<Self>) {
        let root = self.profile.updates();
        let state = &mut self.updates;
        let (Some(channel), Some(offer)) = (state.channel.clone(), state.offer.clone()) else {
            return;
        };
        if state.is_busy() || state.file.is_some() {
            return;
        }
        state.phase = Phase::Downloading;
        (state.percent, state.cancel) = Default::default();
        let (percent, cancel) = (state.percent.clone(), state.cancel.clone());
        let stopped = cancel.clone();
        let work = cx
            .background_executor()
            .spawn(async move { channel.download(&offer, &root, &percent, &cancel) });
        cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |this, cx| {
                let state = &mut this.updates;
                state.phase = match done {
                    Ok(file) if stopped.load(Ordering::Relaxed) => {
                        updates::discard(&file);
                        Phase::Canceled
                    }
                    Ok(file) => {
                        state.file = Some(file);
                        Phase::Ready
                    }
                    Err(_) if stopped.load(Ordering::Relaxed) => Phase::Canceled,
                    Err(failure) => Phase::Failed(failure),
                };
                cx.notify();
            });
        })
        .detach();
        // The page follows the transfer.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(200)).await;
                let going = this.update(cx, |this, cx| {
                    cx.notify();
                    this.updates.phase == Phase::Downloading
                });
                if !going.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
        cx.notify();
    }

    /// The file is not what was signed: it goes away, and the person can download it again.
    fn refuse_update(&mut self, failure: Failure, cx: &mut Context<Self>) {
        if failure == Failure::Integrity
            && let Some(file) = self.updates.file.take()
        {
            updates::discard(&file);
        }
        self.updates.phase = Phase::Failed(failure);
        cx.notify();
    }

    /// Shows the portable program in its folder, after checking it again.
    fn show_update(&mut self, cx: &mut Context<Self>) {
        let (Some(file), Some(offer)) = (self.updates.file.clone(), self.updates.offer.clone()) else {
            return;
        };
        let path = file.clone();
        let work = cx.background_executor().spawn(async move { updates::verify(&path, &offer.artifact) });
        cx.spawn(async move |this, cx| {
            let checked = work.await;
            let _ = this.update(cx, |this, cx| match checked {
                // The folder would open on the desktop of the person.
                Ok(_) if this.updates.test => this.message = file.display().to_string().into(),
                Ok(_) => cx.reveal_path(&file),
                Err(failure) => this.refuse_update(failure, cx),
            });
        })
        .detach();
    }

    /// Asks about each unsaved document, checks the file again and only then starts the installer and
    /// leaves. Whatever stops it leaves the program and the documents as they were.
    fn install_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.updates.confirm = false;
        let (Some(file), Some(offer)) = (self.updates.file.clone(), self.updates.offer.clone()) else {
            return;
        };
        if self.updates.is_busy() {
            return;
        }
        if self.profile.is_shared() {
            self.message = t("app.updates.otherWindows");
            return cx.notify();
        }
        self.updates.phase = Phase::Installing;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let state = |this: &Self| -> Vec<(u64, u64)> {
                this.tabs.iter().map(|tab| (tab.id, tab.revision)).collect()
            };
            let ids = this.read_with(cx, |this, _| state(this)).unwrap_or_default();
            let mut kept = false;
            for (id, _) in ids {
                if !Self::may_close(&this, id, cx).await {
                    kept = true;
                    break;
                }
            }
            let answered = this.read_with(cx, |this, _| state(this)).unwrap_or_default();
            let path = file.clone();
            let work = cx.background_executor().spawn(async move { updates::verify(&path, &offer.artifact) });
            let checked = if kept { None } else { Some(work.await) };
            let _ = this.update_in(cx, |this, window, cx| {
                // Held until the installer runs, so nothing can take its place.
                let _held = match checked {
                    Some(Ok(held)) if state(this) == answered && !this.profile.is_shared() => held,
                    Some(Err(failure)) => return this.refuse_update(failure, cx),
                    _ => {
                        this.updates.phase = Phase::Ready;
                        this.message = t("app.updates.kept");
                        return cx.notify();
                    }
                };
                match updates::launch(&file) {
                    Ok(()) => this.leave(window, cx),
                    Err(failure) => this.refuse_update(failure, cx),
                }
            });
        })
        .detach();
    }

    fn dismiss_update(&mut self, cx: &mut Context<Self>) {
        self.updates.notice = false;
        self.settings.update_dismissed = self.updates.offer.as_ref().map(|offer| offer.version.clone());
        self.save_settings(cx);
        cx.notify();
    }

    /// The small notice of a version that the automatic check found. It takes no focus and waits
    /// while a window of the program is open.
    pub fn render_update_notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let offer = self.updates.offer.as_ref()?;
        if !self.updates.notice || self.modal.is_some() {
            return None;
        }
        let colors = cx.theme().colors;
        let message = tf("preferences.updates.noticeMessage", &[("version", &offer.version)]);
        let notice = v_flex()
            .id("update-notice")
            .role(Role::Status)
            .aria_label(message.clone())
            .absolute()
            .bottom(px(64.))
            .right(px(16.))
            .w(px(300.))
            .p_3()
            .gap_2()
            .rounded_lg()
            .border_1()
            .border_color(colors.border)
            .bg(colors.popover)
            .text_color(colors.popover_foreground)
            .shadow_lg()
            .occlude()
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(icon("download").small().text_color(colors.primary))
                    .child(t("preferences.updates.noticeTitle")),
            )
            .child(div().text_sm().child(message))
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("notice-dismiss")
                            .ghost()
                            .small()
                            .label(t("preferences.updates.noticeDismiss"))
                            .on_click(cx.listener(|this, _, _, cx| this.dismiss_update(cx))),
                    )
                    .child(
                        Button::new("notice-details")
                            .primary()
                            .small()
                            .label(t("preferences.updates.noticeDetails"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.dismiss_update(cx);
                                this.open_preferences(PrefsTab::Updates, window, cx);
                            })),
                    ),
            );
        Some(notice.into_any_element())
    }

    fn update_state_text(&self) -> SharedString {
        let state = &self.updates;
        let percent = state.percent.load(Ordering::Relaxed);
        let name = match state.phase {
            _ if state.channel.is_none() => return t("app.updates.unavailable"),
            Phase::Idle => return t("app.updates.idle"),
            Phase::Failed(failure) => return t(&format!("preferences.updates.errors.{}", failure.code())),
            Phase::Downloading if percent < 100 => {
                return tf("preferences.updates.states.downloading", &[("percent", &percent.to_string())]);
            }
            Phase::Downloading => "verifying",
            Phase::Checking => "checking",
            Phase::Current => "current",
            Phase::NoRelease => "no-release",
            Phase::Available => "available",
            Phase::Ready => "ready",
            Phase::Installing => "installing",
            Phase::Canceled => "canceled",
        };
        t(&format!("preferences.updates.states.{name}"))
    }

    pub fn render_updates(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let (state, kind) = (&self.updates, kind());
        let ready = state.channel.is_some();
        let (failed, downloading) = (matches!(state.phase, Phase::Failed(_)), state.phase == Phase::Downloading);
        let quiet = |text: SharedString| div().text_xs().text_color(colors.muted_foreground).child(text);
        let button = |id: &'static str, key: &str| Button::new(id).small().label(t(key));

        let mut actions = h_flex().flex_wrap().gap_2().child(
            button("update-check", "preferences.updates.check")
                .outline()
                .disabled(!ready || state.is_busy())
                .on_click(cx.listener(|this, _, _, cx| this.check_updates(false, cx))),
        );
        if downloading {
            actions = actions.child(
                button("update-cancel", "preferences.updates.cancel")
                    .outline()
                    .on_click(cx.listener(|this, _, _, _| this.updates.cancel.store(true, Ordering::Relaxed))),
            );
        } else if state.file.is_some() && kind == Kind::Portable {
            actions = actions.child(
                button("update-show", "preferences.updates.showDownload")
                    .primary()
                    .on_click(cx.listener(|this, _, _, cx| this.show_update(cx))),
            );
        } else if state.file.is_some() {
            actions = actions.child(
                button("update-install", "preferences.updates.install")
                    .primary()
                    .disabled(state.is_busy() || state.confirm)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.updates.confirm = true;
                        cx.notify();
                    })),
            );
        } else if state.offer.is_some() {
            let again = failed || state.phase == Phase::Canceled;
            let key = if again { "preferences.updates.retry" } else { "preferences.updates.download" };
            actions = actions.child(
                button("update-download", key)
                    .primary()
                    .on_click(cx.listener(|this, _, _, cx| this.download_update(cx))),
            );
        }
        let text = self.update_state_text();
        let status = v_flex()
            .id("update-status")
            .role(Role::Status)
            .aria_label(text.clone())
            .gap_3()
            .p_3()
            .rounded_lg()
            .bg(colors.muted.opacity(0.5))
            .child(div().text_sm().when(failed, |line| line.text_color(colors.danger)).child(text))
            .when(downloading, |card| {
                let percent = state.percent.load(Ordering::Relaxed) as f32;
                let label = t("preferences.updates.progress");
                card.child(Progress::new("update-progress").value(percent).accessibility_label(label))
            })
            .child(actions);

        let question = state.confirm.then(|| {
            v_flex()
                .gap_2()
                .p_3()
                .rounded_lg()
                .border_1()
                .border_color(colors.primary)
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t("preferences.updates.confirmInstall")),
                )
                .child(quiet(t("preferences.updates.confirmDetail")))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            button("install-yes", "preferences.updates.install")
                                .primary()
                                .on_click(cx.listener(|this, _, window, cx| this.install_update(window, cx))),
                        )
                        .child(button("install-no", "preferences.updates.cancel").outline().on_click(
                            cx.listener(|this, _, _, cx| {
                                this.updates.confirm = false;
                                cx.notify();
                            }),
                        )),
                )
        });

        let automatic = Switch::new("update-automatic")
            .small()
            .checked(self.settings.automatic_updates)
            .disabled(!ready)
            .on_click(cx.listener(|this, on: &bool, window, cx| {
                let on = *on;
                this.set(window, cx, |settings| settings.automatic_updates = on);
            }));
        let fact = |key: &str, value: SharedString| {
            setting_row(t(key), None, div().text_sm().child(value).into_any_element(), colors)
        };
        let checked = Some(self.settings.updates_checked).filter(|time| *time > 0).and_then(local_time);
        let checked = checked.map_or(t("preferences.updates.never"), Into::into);
        let proof = |done: bool| match done {
            true => t("preferences.updates.verified"),
            false => t("preferences.updates.pending"),
        };
        let offer = state.offer.as_ref().map(|offer| {
            v_flex()
                .child(fact("preferences.updates.availableVersion", offer.version.clone().into()))
                .child(fact("preferences.updates.signature", proof(true)))
                .child(fact("preferences.updates.integrity", proof(state.file.is_some())))
                .child(div().pt_3().pb_1().text_sm().font_weight(FontWeight::MEDIUM).child(t("preferences.updates.notes")))
                .child(
                    div()
                        .id("update-notes")
                        .max_h(px(160.))
                        .overflow_y_scroll()
                        .p_3()
                        .rounded_md()
                        .bg(colors.muted.opacity(0.5))
                        .text_xs()
                        .child(offer.notes.clone()),
                )
        });
        let next = state.file.as_ref().map(|_| match kind {
            Kind::Portable => t("app.updates.portable"),
            Kind::Installed => t("preferences.updates.windowsTrustNotice"),
        });
        v_flex()
            .gap_1()
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("preferences.categories.updates")),
            )
            .child(quiet(t("preferences.updates.description")).pb_2())
            .child(status)
            .children(question)
            .children(next.map(|text| quiet(text).py_2()))
            .children(offer)
            .child(setting_row(
                t("preferences.updates.automatic"),
                Some(t("preferences.updates.automaticDetail")),
                automatic.into_any_element(),
                colors,
            ))
            .child(fact("preferences.updates.currentVersion", VERSION.into()))
            .child(fact(
                "preferences.updates.distribution",
                t(&format!("preferences.updates.formats.{}", kind.code())),
            ))
            .child(fact("preferences.updates.platform", "Windows x64".into()))
            .child(fact("preferences.updates.lastCheck", checked))
            .into_any_element()
    }

    /// For the test scripts.
    pub fn updates_state(&self) -> serde_json::Value {
        let state = &self.updates;
        serde_json::json!({
            "phase": format!("{:?}", state.phase),
            "version": state.offer.as_ref().map(|offer| &offer.version),
            "file": state.file,
            "notice": state.notice && self.modal.is_none(),
            "text": self.update_state_text().to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_passes_between_automatic_checks() {
        assert!(is_due(0, now()) && is_due(1_000_000, 1_000_000 + DAY));
        assert!(!is_due(1_000_000, 1_000_000 + DAY - 1));
        assert!(is_due(2_000_000, 1_000_000), "the clock went back");
    }

    #[test]
    fn the_last_check_is_written_in_local_time() {
        let text = local_time(1_700_000_000).unwrap();
        assert!(text.starts_with("2023-11-1") && text.len() == 16, "{text}");
        assert_eq!(local_time(u64::MAX), None);
    }

    /// These keys are built while running, so the general check of the texts does not see them.
    #[test]
    fn every_failure_has_a_text() {
        use Failure::*;
        for failure in [Network, RateLimit, Release, Signature, Incompatible, Integrity, Storage, Install] {
            let key = format!("preferences.updates.errors.{}", failure.code());
            assert_ne!(t(&key), key);
        }
    }
}

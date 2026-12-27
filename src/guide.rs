//! What the program says once: the Welcome Board to a new profile and the news to one that comes from
//! an earlier version. Both count as seen only when the person ends them, so closing the program
//! before that shows them again.
use crate::about::logo;
use crate::chrome::{NARROW, icon};
use crate::commands::{Command, Run, shortcut_of};
use crate::i18n::{LANGUAGES, t, tf};
use crate::modals::{Modal, MoveGuide, PrefsTab, setting_row};
use crate::settings::presets;
use crate::theme::{self, Palette};
use crate::updates::{VERSION, install_id, is_newer};
use crate::workspace::Workspace;
use gpui::{
    AnyElement, AppContext, Context, Empty, FocusHandle, FontWeight, InteractiveElement, IntoElement, Keystroke, MouseButton,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Toggled, Window, div,
    img, prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::kbd::Kbd;
use gpui_component::{ActiveTheme, Sizable, h_flex, v_flex};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// `guide.json` in the profile.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    /// The version whose guide or news the person ended; none while the Welcome Board waits.
    version: Option<String>,
    /// The installation it was in.
    install: Option<String>,
}

#[derive(Debug, PartialEq)]
enum Start {
    First,
    Updated,
    Same,
    Reinstalled,
}

/// `used` tells a profile of a version without this file from a new one.
fn judge(seen: Option<&Seen>, used: bool, version: &str, install: Option<&str>) -> Start {
    let Some(seen) = seen else {
        return if used { Start::Updated } else { Start::First };
    };
    let Some(last) = &seen.version else {
        return Start::First;
    };
    let other = seen.install.is_some() && install.is_some() && seen.install.as_deref() != install;
    if is_newer(version, last) {
        Start::Updated
    } else if other && last == version {
        Start::Reinstalled
    } else {
        Start::Same
    }
}

type Notes = Vec<(String, String)>;

/// The notes of a version, and whether they had to come in English.
fn notes(version: &str, language: &str) -> Option<(Notes, bool)> {
    let text = include_str!("../assets/news.json");
    let mut all: HashMap<String, HashMap<String, Notes>> = serde_json::from_str(text).ok()?;
    let mut own = all.remove(version)?;
    match own.remove(language) {
        Some(notes) => Some((notes, false)),
        None => Some((own.remove("en")?, true)),
    }
}

impl Workspace {
    /// Decides what this start has to say. Documents are already open behind it.
    pub fn greet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.profile.is_first() {
            return;
        }
        let (seen, install) = (self.profile.seen(), install_id());
        match judge(seen.as_ref(), self.profile.used, VERSION, install.as_deref()) {
            Start::First => {
                // From here on this profile is known to be new, whatever else is written to it.
                let _ = self.profile.save_seen(&Seen::default());
                self.open_board(window, cx);
            }
            Start::Updated => {
                // The files of the update are of no more use; one that is running stays.
                crate::updates::prune(&self.profile.updates(), std::time::Duration::ZERO);
                if notes(VERSION, "en").is_some() {
                    let done = cx.focus_handle();
                    done.focus(window, cx);
                    self.modal = Some(Modal::News(done));
                } else {
                    self.record_guide();
                }
            }
            Start::Reinstalled => {
                self.message = tf("app.guide.reinstalled", &[("version", VERSION)]);
                self.record_guide();
            }
            Start::Same if install.is_some() => self.record_guide(),
            Start::Same => {}
        }
        cx.notify();
    }

    fn record_guide(&self) {
        let last = self.profile.seen().and_then(|seen| seen.version);
        // An older version used for a while does not bring old news back.
        let version = last.filter(|last| is_newer(last, VERSION)).unwrap_or(VERSION.into());
        let _ = self.profile.save_seen(&Seen { version: Some(version), install: install_id() });
    }

    pub fn guide_is_open(&self) -> bool {
        matches!(self.modal, Some(Modal::Welcome(..) | Modal::News(_)))
    }

    /// The person ended the guide.
    pub fn guide_seen(&self) {
        if self.guide_is_open() {
            self.record_guide();
        }
    }

    pub fn open_board(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let again = self.profile.seen().is_some_and(|seen| seen.version.is_some());
        let start = cx.focus_handle();
        start.focus(window, cx);
        self.modal = Some(Modal::Welcome(start, again));
        self.guide_moved = Default::default();
        cx.notify();
    }

    /// The top of the guide windows.
    fn guide_header(title: SharedString, lead: Option<SharedString>, movable: bool, cx: &Context<Self>) -> impl IntoElement + use<> {
        let colors = cx.theme().colors;
        let this = cx.weak_entity();
        h_flex()
            .id("guide-header")
            .when(movable, |header| {
                header
                    .cursor_move()
                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        let _ = this.update(cx, |this, _| {
                            this.guide_grab = event.position - this.guide_offset(window);
                        });
                    })
                    .on_drag(MoveGuide, |_, _, _, cx| cx.new(|_| Empty))
            })
            .flex_shrink_0()
            .gap_4()
            .px_6()
            .py_4()
            .bg(colors.primary.opacity(0.08))
            .border_b_1()
            .border_color(colors.border)
            .child(img(logo()).size(px(52.)).flex_shrink_0())
            .child(
                v_flex()
                    .min_w_0()
                    .child(div().text_xl().font_weight(FontWeight::BOLD).child(title))
                    .children(lead.map(|lead| {
                        div().text_sm().text_color(colors.muted_foreground).child(lead)
                    })),
            )
    }

    pub fn render_board(
        &self,
        start: &FocusHandle,
        again: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let wide = f32::from(window.viewport_size().width) >= NARROW;
        let title = |key: &str| div().text_base().font_weight(FontWeight::SEMIBOLD).child(t(key));
        let name = |key: &str| div().text_xs().font_weight(FontWeight::MEDIUM).text_color(colors.muted_foreground).child(t(key));

        let marked = colors.primary.opacity(0.18);
        let language = self.settings.language();
        let languages = LANGUAGES.iter().enumerate().map(|(index, (own, _, name))| {
            Button::new(("board-language", index))
                .outline()
                .small()
                .label(*name)
                .toggled(*own == language)
                .when(*own == language, |button| button.bg(marked).border_color(colors.primary))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run(&Run(Command::Language(Some(index))), window, cx);
                }))
        });
        let languages: Vec<_> = languages.collect();

        let settings = &self.settings;
        let (light, dark) = (theme::find(&settings.light_theme), theme::find(&settings.dark_theme));
        let looks = [
            ("welcome.appearance.light", Some(false), vec![light]),
            ("welcome.appearance.dark", Some(true), vec![dark]),
            ("app.guide.system", None, vec![light, dark]),
        ];
        let looks = looks.into_iter().enumerate().map(|(index, (key, choice, themes))| {
            let on = match choice {
                None => settings.follow_system,
                Some(dark) => !settings.follow_system && settings.dark == dark,
            };
            v_flex()
                .id(("board-look", index))
                .role(Role::RadioButton)
                .aria_label(t(key))
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .tab_index(0)
                .flex_1()
                .min_w_0()
                .gap_1p5()
                .p_1p5()
                .rounded_lg()
                .border_2()
                .border_color(if on { colors.primary } else { colors.border })
                .cursor_pointer()
                .hover(|card| card.bg(colors.accent))
                .focus_visible(|card| card.bg(colors.accent))
                .child(
                    h_flex()
                        .h(px(54.))
                        .rounded_md()
                        .overflow_hidden()
                        .items_stretch()
                        .children(themes.into_iter().flatten().map(sketch)),
                )
                .child(div().text_xs().text_center().truncate().child(t(key)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set(window, cx, |settings| {
                        settings.follow_system = choice.is_none();
                        settings.dark = choice.unwrap_or(settings.dark);
                    });
                }))
        });
        let looks: Vec<_> = looks.collect();

        let current = settings.preset();
        let presets = presets().into_iter().enumerate().map(|(index, (name, _))| {
            let on = current == Some(name);
            Button::new(("board-preset", index))
                .outline()
                .small()
                .label(t(name))
                .toggled(on)
                .when(on, |button| button.bg(marked).border_color(colors.primary))
                .on_click(cx.listener(move |this, _, window, cx| {
                    // The second click goes back to the values the person had.
                    this.set(window, cx, |settings| settings.use_preset((!on).then_some(name)));
                }))
        });
        let presets: Vec<_> = presets.collect();

        let setup = v_flex()
            .when(wide, |side| side.flex_1().min_w_0())
            .gap_4()
            .child(title("app.guide.setup"))
            .child(
                v_flex()
                    .gap_1p5()
                    .child(name("app.view.language"))
                    .child(h_flex().flex_wrap().gap_1p5().children(languages)),
            )
            .child(
                v_flex()
                    .id("board-looks")
                    .role(Role::RadioGroup)
                    .aria_label(t("welcome.appearance.theme"))
                    .gap_1p5()
                    .child(name("welcome.appearance.theme"))
                    .child(h_flex().gap_2().children(looks)),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(name("readingPreset.title"))
                    .child(h_flex().flex_wrap().gap_1p5().children(presets)),
            )
            .child(setting_row(
                t("app.prefs.autoSave"),
                Some(t("app.prefs.autoSaveDesc")),
                Self::toggle("board-autosave", settings.auto_save, |s| &mut s.auto_save, cx),
                colors,
            ))
            .child(
                h_flex().child(
                    Button::new("board-more")
                        .link()
                        .small()
                        .label(t("app.guide.more"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_modal(window, cx);
                            this.open_preferences(PrefsTab::General, window, cx);
                        })),
                ),
            );

        let letter = div().text_base().font_weight(FontWeight::BOLD).child("A").into_any_element();
        let picture = |name: &str| icon(name).size_4().into_any_element();
        let tools = [
            (picture("settings"), Command::Preferences, "app.guide.preferences"),
            (letter, Command::Panel, "app.guide.panel"),
            (picture("code-xml"), Command::ToggleSource, "app.guide.modes"),
            (picture("panel-left"), Command::Sidebar, "app.guide.sidebar"),
            (picture("terminal"), Command::Palette, "app.guide.palette"),
        ];
        let tools = tools.map(|(picture, command, text)| {
            let label = match command {
                Command::ToggleSource => t("welcome.intro.modesTitle"),
                _ => command.label(),
            };
            let key = shortcut_of(command).and_then(|key| Keystroke::parse(key).ok());
            h_flex()
                .items_start()
                .gap_3()
                .child(
                    h_flex()
                        .size(px(30.))
                        .flex_shrink_0()
                        .justify_center()
                        .rounded_md()
                        .bg(colors.primary.opacity(0.14))
                        .text_color(colors.primary)
                        .child(picture),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            h_flex()
                                .gap_2()
                                .justify_between()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(div().min_w_0().child(label))
                                .children(key.map(Kbd::new)),
                        )
                        .child(div().text_xs().text_color(colors.muted_foreground).child(t(text))),
                )
        });
        let tools = v_flex()
            .when(wide, |side| side.w(px(390.)).flex_shrink_0())
            .gap_3()
            .p_4()
            .rounded_lg()
            .bg(colors.muted.opacity(0.5))
            .child(title("app.guide.tools"))
            .children(tools)
            .child(
                div()
                    .pt_1()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(t("welcome.done.reopen")),
            );

        let skip = if again { "dialog.close" } else { "welcome.skip" };
        let footer = h_flex()
            .flex_shrink_0()
            .flex_wrap()
            .justify_end()
            .gap_2()
            .px_6()
            .py_3()
            .border_t_1()
            .border_color(colors.border)
            .child(
                Button::new("board-skip")
                    .ghost()
                    .label(t(skip))
                    .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
            )
            .child(div().flex_1())
            .child(
                Button::new("board-demo")
                    .outline()
                    .icon(icon("book-open"))
                    .label(t("welcome.guide.demo"))
                    .tooltip(t("app.guide.demoNote"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.close_modal(window, cx);
                        this.run(&Run(Command::Demo), window, cx);
                    })),
            )
            .child(
                Button::new("board-start")
                    .primary()
                    .track_focus(start)
                    .label(t("welcome.start"))
                    .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
            );
        let columns = if wide { h_flex().items_start() } else { v_flex() };
        v_flex()
            .w_full()
            .min_h_0()
            .child(Self::guide_header(t("welcome.title"), Some(t("welcome.intro.lead")), true, cx))
            .child(
                div()
                    .id("board-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(columns.gap_6().p_6().child(setup).child(tools)),
            )
            .child(footer)
            .into_any_element()
    }

    pub fn render_news(&self, done: &FocusHandle, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let code = LANGUAGES[self.settings.language() as usize].1;
        let (notes, english) = notes(VERSION, code).unwrap_or_default();
        let notes = notes.into_iter().map(|(title, text)| {
            h_flex()
                .items_start()
                .gap_3()
                .child(icon("sparkles").small().mt_0p5().flex_shrink_0().text_color(colors.primary))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .text_sm()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(div().text_color(colors.muted_foreground).child(text)),
                )
        });
        v_flex()
            .w_full()
            .min_h_0()
            .child(Self::guide_header(tf("welcome.news.title", &[("version", VERSION)]), None, false, cx))
            .child(
                div().id("news-body").flex_1().min_h_0().overflow_y_scroll().child(
                    v_flex()
                        .p_6()
                        .gap_4()
                        .when(english, |list| {
                            let note = div().text_xs().text_color(colors.muted_foreground);
                            list.child(note.child(t("app.guide.english")))
                        })
                        .children(notes),
                ),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .justify_end()
                    .px_6()
                    .py_3()
                    .border_t_1()
                    .border_color(colors.border)
                    .child(
                        Button::new("news-done")
                            .primary()
                            .track_focus(done)
                            .label(t("app.guide.continue"))
                            .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                    ),
            )
            .into_any_element()
    }
}

/// A page in the colors of a theme.
fn sketch(theme: &'static Palette) -> impl IntoElement {
    let line = |width: f32, height: f32, key: &str| {
        div().w(gpui::relative(width)).h(px(height)).rounded_sm().bg(theme.document(key))
    };
    v_flex()
        .flex_1()
        .p_2()
        .gap_1p5()
        .bg(theme.document("background"))
        .child(line(0.5, 6., "h1"))
        .child(line(0.9, 3., "text").opacity(0.7))
        .child(line(0.75, 3., "text").opacity(0.7))
        .child(line(0.3, 3., "link"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_start_is_told_apart() {
        let seen = |version: Option<&str>, install: Option<&str>| Seen {
            version: version.map(Into::into),
            install: install.map(Into::into),
        };
        let judge = |seen: Option<Seen>, used, install| judge(seen.as_ref(), used, "0.5.1", install);
        assert_eq!(judge(None, false, None), Start::First);
        assert_eq!(judge(None, true, None), Start::Updated, "a profile of 0.5.0");
        assert_eq!(judge(Some(seen(None, None)), true, None), Start::First, "closed before the end");
        assert_eq!(judge(Some(seen(Some("0.5.0"), None)), true, None), Start::Updated);
        assert_eq!(judge(Some(seen(Some("0.5.0"), Some("a"))), true, Some("b")), Start::Updated);
        assert_eq!(judge(Some(seen(Some("0.5.1"), Some("a"))), true, Some("a")), Start::Same);
        assert_eq!(judge(Some(seen(Some("0.5.1"), Some("a"))), true, Some("b")), Start::Reinstalled);
        assert_eq!(judge(Some(seen(Some("0.5.1"), None)), true, Some("b")), Start::Same, "was portable");
        assert_eq!(judge(Some(seen(Some("0.6.0"), Some("a"))), true, Some("b")), Start::Same, "older");
    }

    #[test]
    fn this_version_has_news_in_every_language_and_others_fall_back() {
        let counts = LANGUAGES.map(|(_, code, _)| {
            let (list, english) = notes(VERSION, code).expect("notes of this version");
            assert!(!english && list.iter().all(|(title, text)| !title.is_empty() && !text.is_empty()));
            list.len()
        });
        assert!(counts[0] > 0 && counts.iter().all(|count| *count == counts[0]));
        assert!(notes(VERSION, "fr").unwrap().1, "in English, and it says so");
        assert!(notes("0.0.1", "en").is_none());
    }
}

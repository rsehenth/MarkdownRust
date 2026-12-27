//! Drives the real window for `tools/bench.mjs`: `<file> --drive <report.json> [--save] [--dark] [--source]`.
//! `--profile <folder>` before it gives prepared settings; without it the test has an empty one.
//! It uses GPUI's own input path, so no test sends keys to the desktop or touches the clipboard.
use crate::commands::{Command, Run};
use crate::print::Job;
use crate::session::Mode;
use crate::workspace::{Body, Workspace};
use gpui::{
    App, AsyncWindowContext, Entity, EntityInputHandler, KeyUpEvent, Keystroke, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PlatformInput, Window, point, px,
};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::System::Com::{STGM_CREATE, STGM_WRITE};
use windows::Win32::UI::Shell::SHCreateStreamOnFileEx;
use windows::core::HSTRING;

pub struct Script {
    pub report: PathBuf,
    save: bool,
    dark: bool,
    source: bool,
    /// Keys pressed one by one instead of the measurement, while a screen reader listens.
    play: Option<OsString>,
    /// Keys pressed quickly, to prepare a picture.
    keys: Option<OsString>,
    /// A file with editing cases to run instead of the measurement.
    cases: Option<OsString>,
    /// Show the Welcome Board or the news as a normal start does.
    pub guide: bool,
    /// A file with the update channel of the test; see `tools/updatekit.mjs`.
    pub channel: Option<PathBuf>,
}

const KEYS: usize = 20;
const SCROLL_TIME: Duration = Duration::from_millis(2500);

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.
}

impl Script {
    pub fn from_arguments(mut arguments: impl Iterator<Item = OsString>) -> Option<Self> {
        let report = arguments.next()?.into();
        let flags: Vec<_> = arguments.collect();
        let has = |name: &str| flags.iter().any(|flag| flag == name);
        let value = |name: &str| {
            flags
                .iter()
                .skip_while(|flag| *flag != name)
                .nth(1)
                .cloned()
        };
        Some(Self {
            report,
            save: has("--save"),
            dark: has("--dark"),
            source: has("--source"),
            play: value("--play"),
            keys: value("--keys"),
            cases: value("--cases"),
            guide: has("--guide"),
            channel: value("--channel").map(PathBuf::from),
        })
    }

    pub fn run(self, workspace: Entity<Workspace>, window: &mut Window, cx: &mut App) {
        window
            .spawn(cx, async move |cx| {
                let result = self.steps(&workspace, cx).await;
                let text = result.unwrap_or_else(|error| format!("{{\"error\":{error:?}}}"));
                let _ = std::fs::write(self.report.with_extension("tmp"), text);
                let _ = std::fs::rename(self.report.with_extension("tmp"), &self.report);
            })
            .detach();
    }

    async fn steps(
        &self,
        workspace: &Entity<Workspace>,
        cx: &mut AsyncWindowContext,
    ) -> Result<String, String> {
        let painted = workspace.read_with(cx, |this, _| this.painted.clone());
        let pause = |cx: &AsyncWindowContext, time| {
            cx.background_executor().timer(Duration::from_millis(time))
        };
        while painted.get().is_none() {
            pause(cx, 1).await;
        }
        let age = painted.get().map_or(Duration::ZERO, |at| at.elapsed());
        let ready = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            - age;
        std::fs::write(
            self.report.with_extension("ready"),
            milliseconds(ready).to_string(),
        )
        .map_err(|e| e.to_string())?;
        workspace
            .update_in(cx, |this, window, cx| {
                if self.dark {
                    this.set(window, cx, |settings| {
                        settings.follow_system = false;
                        settings.dark = true;
                    });
                }
                if self.source {
                    this.run(&Run(Command::Mode(Mode::Source)), window, cx);
                }
            })
            .map_err(|error| error.to_string())?;
        if let Some(file) = &self.cases {
            return cases(file, workspace, &painted, cx).await;
        }
        if let Some(keys) = &self.keys {
            pause(cx, 1200).await;
            let keys: &'static str = Box::leak(keys.to_string_lossy().into_owned().into());
            for key in keys.split_whitespace() {
                if let Some(name) = key.strip_prefix("wait:") {
                    pause(cx, 500).await;
                    let mark = self.report.with_extension(name);
                    std::fs::write(&mark, state(workspace, cx)).map_err(|error| error.to_string())?;
                    while mark.exists() {
                        pause(cx, 20).await;
                    }
                    continue;
                }
                if let Some(phase) = key.strip_prefix("until:") {
                    let begin = Instant::now();
                    while workspace.read_with(cx, |this, _| this.updates_state()["phase"] != phase) {
                        if begin.elapsed() > Duration::from_secs(20) {
                            return Err(format!("never {phase}: {}", state(workspace, cx)));
                        }
                        pause(cx, 10).await;
                    }
                    continue;
                }
                if key == "prefs:associations" {
                    workspace.update_in(cx, |this, window, cx| {
                        this.open_preferences(crate::modals::PrefsTab::Associations, window, cx);
                    }).map_err(|error| error.to_string())?;
                    continue;
                }
                // The dialog of Windows that chooses the file cannot be driven.
                if let Some(name) = key.strip_prefix("theme:") {
                    let file = self.report.with_file_name(name);
                    let done = workspace.update_in(cx, |this, window, cx| this.import_theme(&file, window, cx));
                    done.map_err(|error| error.to_string())?;
                    continue;
                }
                if key.starts_with("click:") || key.starts_with("rclick:") {
                    // A person clicks what is drawn, however slowly Windows draws.
                    let before = painted.get();
                    workspace.update(cx, |_, cx| cx.notify());
                    while painted.get() == before {
                        pause(cx, 5).await;
                    }
                }
                press(workspace, key, cx)?;
                pause(cx, 120).await;
            }
            pause(cx, 1000).await;
            return Ok(state(workspace, cx));
        }
        // The parent process samples the memory at rest during this pause.
        pause(cx, 5000).await;
        if let Some(play) = &self.play {
            pause(cx, 10_000).await;
            let keys: &'static str = Box::leak(play.to_string_lossy().into_owned().into());
            for key in keys.split_whitespace() {
                press(workspace, key, cx)?;
                pause(cx, 700).await;
            }
            return Ok("{}".into());
        }

        let mut keys = Vec::new();
        for _ in 0..KEYS {
            let begin = Instant::now();
            painted.set(None);
            // Without the key-up of `press`: GPUI draws before it, which would hide the wait for the frame.
            let key = Keystroke::parse("x").map_err(|error| error.to_string())?;
            cx.update(|window, cx| window.dispatch_keystroke(key, cx))
                .map_err(|error| error.to_string())?;
            let handled = begin.elapsed();
            while painted.get().is_none() {
                if begin.elapsed() > Duration::from_secs(20) {
                    return Err("typing did not repaint the window".into());
                }
                pause(cx, 1).await;
            }
            keys.push((
                milliseconds(handled),
                milliseconds(painted.get().unwrap() - begin),
            ));
            pause(cx, 60).await;
        }
        let typed = workspace.read_with(cx, |this, cx| this.text(cx).contains(&"x".repeat(KEYS)));

        // One step per display frame, as requestAnimationFrame does in the 1.3.0 measurement.
        let times = Rc::new(RefCell::new(Vec::new()));
        cx.update(|window, _| scroll_each_frame(workspace.clone(), times.clone(), window))
            .map_err(|error| error.to_string())?;
        pause(cx, SCROLL_TIME.as_millis() as u64 + 500).await;
        let mut frames: Vec<f64> = times
            .borrow()
            .windows(2)
            .map(|pair| milliseconds(pair[1] - pair[0]))
            .collect();
        if frames.is_empty() {
            return Err("scrolling did not repaint the window".into());
        }
        frames.sort_by(f64::total_cmp);
        let offset = workspace.read_with(cx, |this, cx| this.scrolled(cx));
        // Far jump: the text near the end must be laid out, not only estimated.
        painted.set(None);
        let jump = Instant::now();
        workspace.update(cx, |this, cx| this.scroll_by(1e9, cx));
        while painted.get().is_none() && jump.elapsed() < Duration::from_secs(20) {
            pause(cx, 1).await;
        }
        let jumped = milliseconds(jump.elapsed());
        pause(cx, 300).await;
        let saved = self.save && workspace.update(cx, |this, cx| this.save_now(cx).is_ok());
        let list = |values: Vec<f64>| {
            values
                .iter()
                .map(|v| format!("{v:.2}"))
                .collect::<Vec<_>>()
                .join(",")
        };
        Ok(format!(
            "{{\"typed\":{typed},\"saved\":{saved},\"handled\":[{}],\"keys\":[{}],\"frames\":{},\"p50\":{:.2},\"p95\":{:.2},\"scrolled\":{offset},\"jump\":{jumped:.1}}}",
            list(keys.iter().map(|k| k.0).collect()),
            list(keys.iter().map(|k| k.1).collect()),
            frames.len(),
            frames[frames.len() / 2],
            frames[frames.len() * 95 / 100],
        ))
    }
}

/// What a test can know about the window.
fn state(workspace: &Entity<Workspace>, cx: &mut AsyncWindowContext) -> String {
    let (drawn, guide) = cx.update(|window, cx| {
        let view = window.viewport_size();
        let moved = workspace.read(cx).guide_offset(window);
        ([window.scale_factor(), view.width.into(), view.height.into()], [moved.x, moved.y].map(f32::from))
    }).unwrap_or_default();
    let state = workspace.read_with(cx, |this, cx| {
        let tabs = this.tabs.iter().map(|tab| {
            json!({"name": tab.document.name(), "dirty": tab.dirty,
                "waiting": matches!(tab.body, Body::Waiting), "mode": tab.mode,
                "caret": tab.caret(cx), "selection": tab.selection(cx), "text": tab.text(cx),
                "changed": tab.changed_on_disk, "missing": tab.missing.is_some()})
        });
        let look = [this.look.interface, this.look.document, this.look.code].map(|theme| &theme.id);
        json!({"look": look, "guide": guide, "drawn": drawn, "modal": this.modal_name(), "panel": this.shows(Command::Panel), "updates": this.updates_state(),
            "active": this.active, "message": this.message.to_string(),
            "language": crate::i18n::LANGUAGES[this.settings.language() as usize].1,
            "scrolled": this.scrolled(cx), "tree": this.tree_names(), "found": this.found_names(),
            "log": this.tab().and_then(|tab| Some(tab.log.as_ref()?.view.visible.len())), "tabs": tabs.collect::<Vec<_>>()})
    });
    state.to_string()
}

/// A key name, "type:text", "click:x,y" for the left button, "rclick:x,y" for the right one, "wait:name" to hold until the script
/// deletes `<report>.name`, which has the state, "until:Phase" for a phase of the updates, "theme:file" to import a style sheet beside the report, or "ime:step|step|result" for an input-method composition.
fn press(
    workspace: &Entity<Workspace>,
    name: &'static str,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    let send = |key: Keystroke, cx: &mut AsyncWindowContext| {
        cx.update(|window, cx| {
            window.dispatch_keystroke(key.clone(), cx);
            // A button answers when the key goes up.
            window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke: key }), cx);
        })
        .map_err(|error| error.to_string())
    };
    if let Some(text) = name.strip_prefix("type:") {
        for character in text.chars() {
            let key = character.to_string();
            send(
                Keystroke {
                    modifiers: Default::default(),
                    key: key.to_lowercase(),
                    key_char: Some(key),
                },
                cx,
            )?;
        }
        return Ok(());
    }
    let right = name.strip_prefix("rclick:");
    if let Some(place) = right.or_else(|| name.strip_prefix("click:")) {
        let mut place = place.split(',').filter_map(|n| n.parse().ok()).map(px);
        let position = point(place.next().unwrap_or_default(), place.next().unwrap_or_default());
        let button = if right.is_some() { MouseButton::Right } else { MouseButton::Left };
        let click_count = 1;
        let events = [
            PlatformInput::MouseMove(MouseMoveEvent {
                position,
                ..Default::default()
            }),
            PlatformInput::MouseDown(MouseDownEvent {
                button,
                position,
                click_count,
                ..Default::default()
            }),
            PlatformInput::MouseUp(MouseUpEvent {
                button,
                position,
                click_count,
                ..Default::default()
            }),
        ];
        for event in events {
            cx.update(|window, cx| window.dispatch_event(event, cx))
                .map_err(|error| error.to_string())?;
        }
        return Ok(());
    }
    if let Some(steps) = name.strip_prefix("ime:") {
        let mut steps: Vec<_> = steps.split('|').collect();
        let result = steps.pop().unwrap_or_default();
        return workspace
            .update_in(cx, |this, window, cx| {
                let Some(editor) = this.tab().and_then(|tab| tab.live()).cloned() else {
                    return;
                };
                editor.update(cx, |editor, cx| {
                    for step in steps {
                        editor.replace_and_mark_text_in_range(None, step, None, window, cx);
                    }
                    editor.replace_text_in_range(None, result, window, cx);
                });
            })
            .map_err(|error| error.to_string());
    }
    let key = Keystroke::parse(name).map_err(|_| format!("unknown key {name}"))?;
    send(key, cx)
}

/// Runs `[{text, caret, keys}]` in the visual editor and returns the text and selection of each.
async fn cases(
    file: &OsString,
    workspace: &Entity<Workspace>,
    painted: &Cell<Option<Instant>>,
    cx: &mut AsyncWindowContext,
) -> Result<String, String> {
    let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    let cases: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let cases: &'static Value = Box::leak(Box::new(cases));
    let mut results = Vec::new();
    for case in cases.as_array().into_iter().flatten() {
        let text = case["text"].as_str().unwrap_or_default();
        let caret = case["caret"].as_u64().unwrap_or_default() as usize;
        painted.set(None);
        workspace
            .update_in(cx, |this, window, cx| {
                this.show_text(text.to_owned(), window, cx);
                if let Some(editor) = this.tab().and_then(|tab| tab.live()).cloned() {
                    editor.update(cx, |editor, cx| editor.set_cursor(caret, cx));
                }
            })
            .map_err(|error| error.to_string())?;
        next_frame(painted, cx).await;
        for key in case["keys"].as_array().into_iter().flatten() {
            painted.set(None);
            press(workspace, key.as_str().unwrap_or_default(), cx)?;
            next_frame(painted, cx).await;
        }
        results.push(workspace.update_in(cx, |this, window, cx| {
            let Some(editor) = this.tab().and_then(|tab| tab.live()).cloned() else {
                return Value::Null;
            };
            editor.update(cx, |editor, cx| {
                let selection = editor.selected_text_range(false, window, cx);
                let selection = selection.map(|s| (s.range.start, s.range.end));
                json!({"text": editor.text(), "selection": selection})
            })
        }));
    }
    let results: Result<Vec<_>, _> = results.into_iter().collect();
    Ok(Value::from(results.map_err(|error| error.to_string())?).to_string())
}

/// Waits for a repaint, or for long enough to know that nothing changed.
async fn next_frame(painted: &Cell<Option<Instant>>, cx: &mut AsyncWindowContext) {
    let begin = Instant::now();
    while painted.get().is_none() && begin.elapsed() < Duration::from_millis(120) {
        cx.background_executor()
            .timer(Duration::from_millis(1))
            .await;
    }
}

fn scroll_each_frame(
    workspace: Entity<Workspace>,
    times: Rc<RefCell<Vec<Instant>>>,
    window: &mut Window,
) {
    window.on_next_frame(move |window, cx| {
        let now = Instant::now();
        times.borrow_mut().push(now);
        if now - times.borrow()[0] < SCROLL_TIME {
            workspace.update(cx, |this, cx| this.scroll_by(300., cx));
            scroll_each_frame(workspace, times, window);
        }
    });
}

impl Workspace {
    fn scroll_by(&mut self, distance: f32, cx: &mut gpui::Context<Self>) {
        let Some(tab) = self.tab() else {
            return;
        };
        match &tab.body {
            Body::Waiting => {}
            Body::Live(_) => {
                let offset = tab.scroll.offset();
                let end = -tab.scroll.max_offset().y;
                tab.scroll
                    .set_offset(point(offset.x, (offset.y - px(distance)).max(end)));
            }
            Body::Source(editor) => {
                editor.update(cx, |editor, cx| {
                    editor.scroll_by_y_f64(-f64::from(distance), cx)
                });
            }
        }
        cx.notify();
    }

    fn scrolled(&self, cx: &App) -> f32 {
        match self.tab().map(|tab| (tab, &tab.body)) {
            Some((tab, Body::Live(_))) => (-tab.scroll.offset().y).into(),
            Some((_, Body::Source(editor))) => (-editor.read(cx).scroll_offset().y).into(),
            _ => 0.,
        }
    }
}

/// Exports without a window and leaves the time, or the error, beside the PDF. With `print`, the
/// pages go through the Windows print system, always to "Microsoft Print to PDF".
pub fn pdf(file: &Path, output: &Path, print: bool) -> Result<(), String> {
    let start = Instant::now();
    let result = write_pdf(file, output, print);
    let report = match &result {
        Ok(()) => format!("{} ms", start.elapsed().as_millis()),
        Err(error) => error.clone(),
    };
    let _ = std::fs::write(output.with_extension("txt"), report);
    result
}

fn write_pdf(file: &Path, output: &Path, print: bool) -> Result<(), String> {
    let file = std::path::absolute(file).map_err(|error| error.to_string())?;
    let folder = file.parent().unwrap_or(&file);
    let (_, text) = crate::document::Document::open(&file).map_err(|error| format!("{error:?}"))?;
    let options = std::fs::read(output.with_extension("json")).unwrap_or_default();
    let source = crate::export::Source {
        text,
        folder: folder.to_owned(),
        name: "document".into(),
        language: "pt".into(),
        // Options for this file, beside the output: the same form as in the settings.
        options: serde_json::from_slice(&options).unwrap_or_default(),
        net: Default::default(),
    };
    let kind = output.extension().unwrap_or_default().to_string_lossy();
    if kind == "html" {
        let page = crate::html::export(&source, output);
        return std::fs::write(output, page).map_err(|error| error.to_string());
    }
    if let Some(format) = crate::pandoc::FORMATS.iter().find(|format| format.extension == kind) {
        return crate::pandoc::export(&source, format, output).map(|_| ());
    }
    if !print {
        let pdf = crate::pdf::export(&source, None)?;
        return std::fs::write(output, pdf).map_err(|error| error.to_string());
    }
    let print = || -> windows::core::Result<()> {
        let job = Job::to_pdf()?;
        let pdf = crate::pdf::export(&source, Some(job.paper)).map_err(|error| {
            windows::core::Error::new(windows::Win32::Foundation::E_FAIL, error)
        })?;
        let mode = (STGM_CREATE | STGM_WRITE).0;
        let stream =
            unsafe { SHCreateStreamOnFileEx(&HSTRING::from(output), mode, 0, true, None)? };
        job.send("Markdown Rust test", &pdf, Some(&stream))
    };
    print().map_err(|error| error.to_string())
}

//! Drives the real window for `tools/bench.mjs`: `<file> --drive <report.json> [--save] [--dark] [--source]`.
//! It uses GPUI's own input path, so no test sends keys to the desktop or touches the clipboard.
use crate::{Body, ToggleSource, ToggleTheme, Workspace};
use gpui::{App, AsyncWindowContext, Entity, Keystroke, Window, point, px};
use std::cell::RefCell;
use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub struct Script {
    report: PathBuf,
    save: bool,
    dark: bool,
    source: bool,
}

const KEYS: usize = 20;
const SCROLL_TIME: Duration = Duration::from_millis(2500);

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.
}

impl Script {
    pub fn from_arguments(mut arguments: impl Iterator<Item = OsString>) -> Option<Self> {
        (arguments.next()? == "--drive").then_some(())?;
        let report = arguments.next()?.into();
        let flags: Vec<_> = arguments.collect();
        let has = |name: &str| flags.iter().any(|flag| flag == name);
        Some(Self {
            report,
            save: has("--save"),
            dark: has("--dark"),
            source: has("--source"),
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
                    this.toggle_theme(&ToggleTheme, window, cx);
                }
                if self.source {
                    this.toggle_source(&ToggleSource, window, cx);
                }
            })
            .map_err(|error| error.to_string())?;
        // The parent process samples the memory at rest during this pause.
        pause(cx, 5000).await;

        let mut keys = Vec::new();
        for _ in 0..KEYS {
            let begin = Instant::now();
            painted.set(None);
            cx.update(|window, cx| window.dispatch_keystroke(Keystroke::parse("x").unwrap(), cx))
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
        let saved = self.save && workspace.update(cx, |this, cx| this.save(cx));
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
        match &self.body {
            Body::Live(_) => {
                let offset = self.scroll.offset();
                let end = -self.scroll.max_offset().y;
                self.scroll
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
        match &self.body {
            Body::Live(_) => (-self.scroll.offset().y).into(),
            Body::Source(editor) => (-editor.read(cx).scroll_offset().y).into(),
        }
    }
}

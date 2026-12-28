#![windows_subsystem = "windows"]
//! Markdown Rust: a native Markdown editor for Windows x64, entirely in Rust.
mod about;
mod associations;
mod chrome;
mod code;
mod commands;
mod compare;
mod css;
mod diagrams;
mod document;
mod drive;
mod export;
mod find;
mod folders;
mod format;
mod guide;
mod html;
mod i18n;
mod logs;
mod media;
mod modals;
mod net;
mod output;
mod open_dialog;
mod pandoc;
mod panels;
mod pdf;
mod print;
mod quick_insert;
mod scale;
mod search;
mod session;
mod settings;
mod spell;
mod text;
mod theme;
mod theme_menu;
mod update_panel;
mod updates;
mod watch;
mod workspace;

use gpui::{
    App, AppContext, Bounds, Pixels, TaskExt, WindowBounds, WindowOptions, point, px, size,
};
use gpui_component::{Root, TitleBar};
use session::{Profile, Session};
use std::borrow::Cow;
use std::ffi::OsString;
use std::path::PathBuf;
use workspace::Workspace;

const FONTS: [&[u8]; 6] = [
    include_bytes!("../assets/fonts/OpenSans-Regular.ttf"),
    include_bytes!("../assets/fonts/OpenSans-Bold.ttf"),
    include_bytes!("../assets/fonts/OpenSans-Italic.ttf"),
    include_bytes!("../assets/fonts/OpenSans-BoldItalic.ttf"),
    include_bytes!("../assets/fonts/DejaVuSansMono.ttf"),
    include_bytes!("../assets/fonts/DejaVuSansMono-Bold.ttf"),
];

#[derive(Default)]
struct Arguments {
    files: Vec<PathBuf>,
    profile: Option<PathBuf>,
    drive: Option<drive::Script>,
}

/// `[files] [--profile <folder>]`, and for the test scripts `--drive <report> [...]` at the end.
fn arguments(mut from: impl Iterator<Item = OsString>) -> Arguments {
    let mut arguments = Arguments::default();
    while let Some(argument) = from.next() {
        if argument == "--profile" {
            arguments.profile = from.next().map(PathBuf::from);
        } else if argument == "--drive" {
            let drive = drive::Script::from_arguments(&mut from);
            // A test never uses the person's own profile.
            let own = drive
                .as_ref()
                .map(|drive| drive.report.with_extension("profile"));
            arguments.profile = arguments.profile.or(own);
            arguments.drive = drive;
        } else {
            arguments.files.push(argument.into());
        }
    }
    arguments
}

fn profile_folder(chosen: Option<PathBuf>) -> PathBuf {
    let chosen = chosen.or_else(|| std::env::var_os("MARKDOWN_RUST_PROFILE").map(PathBuf::from));
    chosen.unwrap_or_else(|| {
        let data = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or(std::env::temp_dir());
        data.join("Markdown Rust")
    })
}

/// Where the window was, unless its screen is gone.
fn window_bounds(session: &Session, cx: &App) -> WindowBounds {
    let usual = Bounds::centered(None, size(px(1280.), px(840.)), cx);
    let old = session
        .bounds
        .filter(|numbers| numbers.iter().all(|number| number.is_finite()));
    let old = old.map(|[x, y, width, height]| -> Bounds<Pixels> {
        Bounds::new(
            point(px(x), px(y)),
            size(px(width.max(480.)), px(height.max(360.))),
        )
    });
    let visible = |bounds: &Bounds<Pixels>| {
        // The title bar has to be reachable.
        let grip = Bounds::new(bounds.origin, size(bounds.size.width, px(34.)));
        cx.displays().iter().any(|display| {
            let seen = display.bounds().intersect(&grip);
            seen.size.width > px(100.) && seen.size.height > px(20.)
        })
    };
    let bounds = old.filter(visible).unwrap_or(usual);
    if session.maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

fn main() {
    let list: Vec<OsString> = std::env::args_os().skip(1).collect();
    if let [flag, selection] = &list[..]
        && flag == "--setup-register"
    {
        let done = selection.to_str().is_some_and(associations::setup_register);
        std::process::exit(if done { 0 } else { 1 });
    }
    if let [flag, shortcut, expected] = &list[..]
        && flag == "--shortcut-owned"
    {
        let status = associations::shortcut_owned(shortcut.as_ref(), expected.as_ref());
        std::process::exit(status as i32);
    }
    // For the test scripts: `<file> --pdf|--print <output>` works without a window.
    if let [file, kind, output] = &list[..]
        && (kind == "--pdf" || kind == "--print")
    {
        let done = drive::pdf(file.as_ref(), output.as_ref(), kind == "--print");
        std::process::exit(if done.is_ok() { 0 } else { 1 });
    }
    let Arguments {
        files,
        profile,
        drive,
    } = arguments(list.into_iter());
    let profile = Profile::open(profile_folder(profile));
    if let Some(code) = std::env::current_exe()
        .ok()
        .and_then(|exe| std::fs::read_to_string(exe.with_file_name("markdown-rust-language")).ok())
    {
        profile.seed_install_language(code.trim());
    }
    let application = gpui_platform::application().with_assets(gpui_kit_assets::AllAssets);
    application.run(move |cx: &mut App| {
        gpui_component::init(cx);
        zorite_editor::bind_keys(cx);
        commands::bind_keys(cx);
        if let Err(error) = cx
            .text_system()
            .add_fonts(FONTS.map(Cow::Borrowed).to_vec())
        {
            eprintln!("The fonts of the program could not be loaded: {error}");
        }
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let options = WindowOptions {
            window_bounds: Some(window_bounds(&profile.session(), cx)),
            window_min_size: Some(size(px(480.), px(360.))),
            ..TitleBar::window_options()
        };
        cx.open_window(options, move |window, cx| {
            let workspace = cx.new(|cx| {
                let mut workspace = Workspace::new(profile, window, cx);
                workspace.restore(&files, window, cx);
                workspace
            });
            let closing = workspace.clone();
            window.on_window_should_close(cx, move |window, cx| {
                closing.update(cx, |this, cx| {
                    let ask = this.has_unsaved();
                    if ask {
                        this.close_window(window, cx);
                    } else {
                        this.flush(window, cx);
                    }
                    !ask
                })
            });
            // Without anything drawn with the focus, a command starts at the root of the window and the
            // workspace, deeper, never hears it. Then it comes here.
            let (handle, idle) = (window.window_handle(), workspace.downgrade());
            cx.on_action(move |run: &commands::Run, cx| {
                let (run, idle) = (run.clone(), idle.clone());
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        let _ = idle.update(cx, |this, cx| this.run(&run, window, cx));
                    });
                });
            });
            // A test sees the guide and the updates only when it asks for them.
            let (guide, channel) = match &drive {
                Some(script) => (script.guide, script.channel.as_deref().and_then(updates::Channel::test)),
                None => (true, updates::Channel::production()),
            };
            workspace.update(cx, |this, cx| {
                this.start_updates(channel, cx);
                if guide {
                    this.greet(window, cx);
                }
                this.fit_scale(window, cx);
            });
            if let Some(script) = drive {
                script.run(workspace.clone(), window, cx);
            }
            cx.new(|cx| Root::new(workspace, window, cx))
        })
        .detach_and_log_err(cx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_run_never_uses_the_persons_profile() {
        let list = |text: &str| arguments(text.split(' ').map(OsString::from));
        let plain = list("a.md b.md");
        assert_eq!((plain.files.len(), plain.profile), (2, None));
        let driven = list("a.md --drive out/report.json --save");
        assert_eq!(driven.profile, Some("out/report.profile".into()));
        let both = list("--profile p a.md --drive r.json");
        assert_eq!((both.files.len(), both.profile), (1, Some("p".into())));
    }
}

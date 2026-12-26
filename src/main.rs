#![windows_subsystem = "windows"]
//! Technical proof: open, edit and save Markdown with an interface and an editor written in Rust.
mod document;
mod drive;
mod media;
mod pdf;
mod print;

use document::Document;
use gpui::{
    App, AppContext, Bounds, Context, Entity, Focusable, Hsla, InteractiveElement, IntoElement,
    KeyBinding, ParentElement, PathPromptOptions, PromptLevel, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Subscription, TaskExt, TitlebarOptions, Window,
    WindowBounds, WindowOptions, actions, canvas, div, font, hsla, prelude::FluentBuilder, px,
    size,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Editor, EditorState as SourceState, InputEvent};
use gpui_component::{ActiveTheme, Root, Sizable, Theme, ThemeMode};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;
use zorite_editor::{EditorEvent, EditorState as LiveState, SyntaxStyle};

actions!(
    markdown_rust,
    [Open, Save, Export, Print, ToggleSource, ToggleTheme]
);

/// Above this size a file opens in the source editor, which only lays out the visible lines.
const LIVE_LIMIT: usize = 2 * 1024 * 1024;

enum Body {
    Live(Entity<LiveState>),
    Source(Entity<SourceState>),
}

struct Workspace {
    document: Option<Document>,
    body: Body,
    scroll: ScrollHandle,
    dirty: bool,
    message: SharedString,
    /// When the last frame finished painting; the measurements read it.
    painted: Rc<Cell<Option<Instant>>>,
    _changes: Subscription,
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ["md", "markdown", "mdown", "mkd"].contains(&e.to_lowercase().as_str()))
}

fn markdown_style(cx: &App) -> SyntaxStyle {
    let theme = cx.theme();
    SyntaxStyle {
        block_label: None,
        block_label_gen: 0,
        block_ref_count: None,
        marker: theme.muted_foreground.opacity(0.6),
        code: theme.foreground,
        code_bg: theme.muted,
        link: theme.link,
        tag: theme.foreground,
        quote: theme.muted_foreground,
        alert_note: hsla(0.58, 0.8, 0.5, 1.),
        alert_tip: hsla(0.36, 0.6, 0.38, 1.),
        alert_important: hsla(0.74, 0.7, 0.6, 1.),
        alert_warning: hsla(0.12, 0.8, 0.42, 1.),
        alert_caution: hsla(0.01, 0.8, 0.55, 1.),
        alert_icons: None,
        rule: theme.border,
        mark_bg: hsla(0.13, 1., 0.5, 0.4),
        popover_bg: theme.popover,
        popover_border: theme.border,
        popover_fg: theme.popover_foreground,
        popover_hover: theme.accent,
        popover_divider: theme.border,
        popover_danger: theme.danger,
        mono: font("Consolas"),
        property_icon: None,
    }
}

impl Workspace {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (body, changes) = Self::live(String::new(), Path::new(""), window, cx);
        Self {
            document: None,
            body,
            scroll: ScrollHandle::new(),
            dirty: false,
            message: "Open a Markdown file to start (Ctrl+O)".into(),
            painted: Rc::default(),
            _changes: changes,
        }
    }

    fn live(
        text: String,
        folder: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Body, Subscription) {
        let ink: Hsla = cx.theme().foreground;
        let editor = cx.new(|cx| {
            let mut editor = LiveState::new(window, cx).with_text(text);
            editor.set_markdown_style(markdown_style(cx), cx);
            media::install(&mut editor, folder, ink, cx);
            editor
        });
        let changes = cx.subscribe(&editor, |this, _, event: &EditorEvent, cx| {
            if matches!(event, EditorEvent::Changed) {
                this.changed(cx);
            }
        });
        window.focus(&editor.read(cx).focus_handle(cx), cx);
        (Body::Live(editor), changes)
    }

    fn source(text: String, window: &mut Window, cx: &mut Context<Self>) -> (Body, Subscription) {
        let editor = cx.new(|cx| {
            SourceState::new(window, cx)
                .line_number(true)
                .soft_wrap(true)
                .default_value(text)
        });
        let changes = cx.subscribe(&editor, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.changed(cx);
            }
        });
        editor.update(cx, |editor, cx| editor.focus(window, cx));
        (Body::Source(editor), changes)
    }

    fn show(&mut self, text: String, source: bool, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.folder();
        (self.body, self._changes) = if source {
            Self::source(text, window, cx)
        } else {
            Self::live(text, &folder, window, cx)
        };
        cx.notify();
    }

    fn folder(&self) -> PathBuf {
        let path = self
            .document
            .as_ref()
            .and_then(|document| document.path.parent());
        path.map(Path::to_owned).unwrap_or_default()
    }

    fn text(&self, cx: &App) -> String {
        match &self.body {
            Body::Live(editor) => editor.read(cx).text().to_owned(),
            Body::Source(editor) => editor.read(cx).value().to_string(),
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.dirty = true;
        cx.notify();
    }

    fn load(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        match Document::open(path) {
            Ok((document, text)) => {
                let source = !is_markdown(path) || text.len() > LIVE_LIMIT;
                self.document = Some(document);
                self.dirty = false;
                self.message = path.display().to_string().into();
                self.scroll = ScrollHandle::new();
                self.show(text, source, window, cx);
            }
            Err(error) => self.message = error.into(),
        }
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) -> bool {
        let text = self.text(cx);
        let Some(document) = &mut self.document else {
            return false;
        };
        let result = document.save(&text);
        self.dirty = result.is_err();
        self.message = match &result {
            Ok(()) => "Saved".into(),
            Err(error) => format!("Not saved: {error}").into(),
        };
        cx.notify();
        result.is_ok()
    }

    /// Runs `then` unless the person decides to keep the unsaved text.
    fn guard(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if !self.dirty {
            return then(self, window, cx);
        }
        let answers = ["Save", "Don't save", "Cancel"];
        let answer = window.prompt(
            PromptLevel::Warning,
            "Save the changes?",
            None,
            &answers,
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let choice = answer.await.unwrap_or(2);
            let _ = this.update_in(cx, |this, window, cx| {
                if choice == 1 || (choice == 0 && this.save(cx)) {
                    this.dirty = false;
                    then(this, window, cx);
                }
            });
        })
        .detach();
    }

    fn open(&mut self, _: &Open, window: &mut Window, cx: &mut Context<Self>) {
        self.guard(window, cx, |_, window, cx| {
            let paths = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: None,
            });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(Ok(Some(paths))) = paths.await {
                    let _ = this.update_in(cx, |this, window, cx| this.load(&paths[0], window, cx));
                }
            })
            .detach();
        });
    }

    /// What the PDF needs from the document: text, folder, name and language.
    fn pages(&self, cx: &App) -> impl FnOnce((f64, f64)) -> Result<Vec<u8>, String> + Send + use<> {
        let (text, folder, name) = (self.text(cx), self.folder(), self.name());
        // shortcut: the document language is the system one until documents can state their own.
        let locale = sys_locale::get_locale().unwrap_or("en".into());
        let language = locale.split('-').next().unwrap_or("en").to_owned();
        move |paper| pdf::export(&text, &folder, &name, &language, paper)
    }

    fn name(&self) -> String {
        let path = self.document.as_ref().map(|document| &document.path);
        let name = path.and_then(|path| path.file_stem());
        name.map_or("Untitled".into(), |name| name.to_string_lossy().into())
    }

    fn export(&mut self, _: &Export, window: &mut Window, cx: &mut Context<Self>) {
        let name = format!("{}.pdf", self.name());
        let path = cx.prompt_for_new_path(&self.folder(), Some(&name));
        let pages = self.pages(cx);
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = path.await else {
                return;
            };
            let tell = |message: String, cx: &mut gpui::AsyncWindowContext| {
                let _ = this.update(cx, |this, cx| {
                    this.message = message.into();
                    cx.notify();
                });
            };
            tell("Exporting the PDF...".into(), cx);
            let work = async move {
                std::fs::write(&path, pages(pdf::A4)?).map_err(|error| error.to_string())?;
                Ok::<_, String>(path)
            };
            let message = match cx.background_executor().spawn(work).await {
                Ok(path) => format!("Exported: {}", path.display()),
                Err(error) => format!("Not exported: {error}"),
            };
            tell(message, cx);
        })
        .detach();
    }

    fn print(&mut self, _: &Print, window: &mut Window, cx: &mut Context<Self>) {
        let (name, pages) = (self.name(), self.pages(cx));
        cx.spawn_in(window, async move |this, cx| {
            let tell = |message: String, cx: &mut gpui::AsyncWindowContext| {
                let _ = this.update(cx, |this, cx| {
                    this.message = message.into();
                    cx.notify();
                });
            };
            let job = match print::choose() {
                Ok(Some(job)) => job,
                Ok(None) => return,
                Err(error) => return tell(format!("Not printed: {error}"), cx),
            };
            tell("Printing...".into(), cx);
            let (sender, done) = futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let sent = pages(job.paper).and_then(|pdf| {
                    let sent = job.send(&name, &pdf, None);
                    sent.map_err(|error| error.to_string())
                });
                let _ = sender.send(sent);
            });
            tell(
                match done.await {
                    Ok(Ok(())) => "Sent to the printer".into(),
                    Ok(Err(error)) => format!("Not printed: {error}"),
                    Err(_) => "Not printed: the printing task stopped".into(),
                },
                cx,
            );
        })
        .detach();
    }

    fn toggle_source(&mut self, _: &ToggleSource, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let source = matches!(self.body, Body::Live(_));
        self.show(text, source, window, cx);
    }

    fn toggle_theme(&mut self, _: &ToggleTheme, window: &mut Window, cx: &mut Context<Self>) {
        let mode = if cx.theme().is_dark() {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        Theme::change(mode, Some(window), cx);
        if let Body::Live(editor) = &self.body {
            let (editor, folder, ink) = (editor.clone(), self.folder(), cx.theme().foreground);
            editor.update(cx, |editor, cx| {
                editor.set_markdown_style(markdown_style(cx), cx);
                media::install(editor, &folder, ink, cx);
            });
        }
        cx.notify();
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = self
            .document
            .as_ref()
            .and_then(|document| document.path.file_name());
        let name = name.map_or("Untitled".into(), |name| name.to_string_lossy());
        let title = format!(
            "{}{name} - Markdown Rust",
            if self.dirty { "* " } else { "" }
        );
        window.set_window_title(&title);
        let live = matches!(self.body, Body::Live(_));
        let painted = self.painted.clone();
        let theme = cx.theme();
        let bar = div()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .border_color(theme.border);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_action(cx.listener(Self::open))
            .on_action(cx.listener(|this, _: &Save, _, cx| {
                this.save(cx);
            }))
            .on_action(cx.listener(Self::export))
            .on_action(cx.listener(Self::print))
            .on_action(cx.listener(Self::toggle_source))
            .on_action(cx.listener(Self::toggle_theme))
            .child(
                bar.border_b_1()
                    .child(
                        Button::new("open").small().ghost().label("Open").on_click(
                            cx.listener(|this, _, window, cx| this.open(&Open, window, cx)),
                        ),
                    )
                    .child(
                        Button::new("save")
                            .small()
                            .ghost()
                            .label("Save")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.save(cx);
                            })),
                    )
                    .child(
                        Button::new("export")
                            .small()
                            .ghost()
                            .label("Export PDF")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.export(&Export, window, cx)),
                            ),
                    )
                    .child(
                        Button::new("print")
                            .small()
                            .ghost()
                            .label("Print")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.print(&Print, window, cx)),
                            ),
                    )
                    .child(
                        Button::new("mode")
                            .small()
                            .ghost()
                            .label(if live { "Source" } else { "Preview" })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_source(&ToggleSource, window, cx)
                            })),
                    )
                    .child(
                        Button::new("theme")
                            .small()
                            .ghost()
                            .label("Theme")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_theme(&ToggleTheme, window, cx)
                            })),
                    ),
            )
            .child(match &self.body {
                Body::Live(editor) => div()
                    .id("page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(
                        div()
                            .max_w(px(820.))
                            .mx_auto()
                            .p_8()
                            .text_size(px(16.))
                            .child(editor.clone()),
                    )
                    .into_any_element(),
                Body::Source(editor) => div()
                    .flex_1()
                    .min_h_0()
                    .font_family("Consolas")
                    .child(Editor::new(editor).bordered(false).h_full())
                    .into_any_element(),
            })
            .child(
                div()
                    .px_2()
                    .py_1()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .when(self.dirty, |bar| bar.child("Unsaved changes"))
                    .when(!self.dirty, |bar| bar.child(self.message.clone())),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, _, _| painted.set(Some(Instant::now())),
                )
                .absolute()
                .size_0(),
            )
    }
}

fn main() {
    let mut arguments = std::env::args_os().skip(1);
    let file = arguments.next().map(PathBuf::from);
    let mut arguments = arguments.peekable();
    // For the test scripts: `<file> --pdf|--print <output>` works without a window.
    let print = arguments
        .peek()
        .is_some_and(|argument| argument == "--print");
    if arguments
        .next_if(|argument| print || argument == "--pdf")
        .is_some()
    {
        let (Some(file), Some(output)) = (file, arguments.next()) else {
            std::process::exit(2);
        };
        std::process::exit(match drive::pdf(&file, output.as_ref(), print) {
            Ok(()) => 0,
            Err(_) => 1,
        });
    }
    let drive = drive::Script::from_arguments(arguments);
    gpui_platform::application().run(move |cx: &mut App| {
        gpui_component::init(cx);
        zorite_editor::bind_keys(cx);
        cx.bind_keys([
            KeyBinding::new("ctrl-o", Open, None),
            KeyBinding::new("ctrl-s", Save, None),
            KeyBinding::new("ctrl-p", Print, None),
            KeyBinding::new("ctrl-e", ToggleSource, None),
            KeyBinding::new("ctrl-shift-t", ToggleTheme, None),
        ]);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Markdown Rust".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            Theme::change(ThemeMode::Light, Some(window), cx);
            let workspace = cx.new(|cx| {
                let mut workspace = Workspace::new(window, cx);
                if let Some(file) = file {
                    workspace.load(&file, window, cx);
                }
                workspace
            });
            let closing = workspace.clone();
            window.on_window_should_close(cx, move |window, cx| {
                closing.update(cx, |this, cx| {
                    let clean = !this.dirty;
                    if !clean {
                        this.guard(window, cx, |_, window, _| window.remove_window());
                    }
                    clean
                })
            });
            if let Some(script) = drive {
                script.run(workspace.clone(), window, cx);
            }
            cx.new(|cx| Root::new(workspace, window, cx))
        })
        .detach_and_log_err(cx);
    });
}

//! The export window, and what happens after it: PDF, HTML, the printer or Pandoc.
use crate::chrome::icon_button;
use crate::commands::{Command, Output};
use crate::export::{CELLS, Options, PAGES, Page, THEMES};
use crate::i18n::{t, tf};
use crate::modals::{Modal, setting_row};
use crate::settings::Settings;
use crate::workspace::{Workspace, ask};
use crate::{document, html, pandoc, pdf, print};
use futures::channel::oneshot;
use gpui::{
    AnyElement, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, PathPromptOptions, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::menu::{DropdownMenu, PopupMenuItem};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme, Selectable, Sizable, h_flex, v_flex};

pub struct ExportState {
    kind: Output,
    tab: usize,
    /// In the order of `TEXTS`.
    inputs: Vec<Entity<InputState>>,
    _subscriptions: Vec<Subscription>,
}

type Text = fn(&mut Options) -> &mut String;
type Number = fn(&mut Options) -> &mut f32;

const TITLE: usize = 0;
const HEADER: usize = 1;
const FOOTER: usize = 4;
const CONTENTS: usize = 7;
const TEXTS: [(&str, Text); 8] = [
    ("exportSettings.page.pageTitle", |o| &mut o.title),
    ("exportSettings.headerFooter.leftHeaderText", |o| &mut o.header.texts[0]),
    ("exportSettings.headerFooter.mainHeaderText", |o| &mut o.header.texts[1]),
    ("exportSettings.headerFooter.rightHeaderText", |o| &mut o.header.texts[2]),
    ("exportSettings.headerFooter.leftFooterText", |o| &mut o.footer.texts[0]),
    ("exportSettings.headerFooter.mainFooterText", |o| &mut o.footer.texts[1]),
    ("exportSettings.headerFooter.rightFooterText", |o| &mut o.footer.texts[2]),
    ("exportSettings.toc.title", |o| &mut o.toc_title),
];

const TABS: [&str; 5] = [
    "exportSettings.page.label",
    "exportSettings.style.label",
    "exportSettings.theme.label",
    "app.export.strips",
    "exportSettings.toc.label",
];

/// Labels of 1.3.0 that end in a colon, made for another layout.
fn label(key: &str) -> SharedString {
    t(key).trim_end_matches([':', '：', ' ']).to_owned().into()
}

impl Workspace {
    /// A switch for one setting.
    pub fn toggle(
        id: &'static str,
        on: bool,
        change: fn(&mut Settings) -> &mut bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let click = cx.listener(move |this, on: &bool, window, cx| {
            let on = *on;
            this.set(window, cx, |settings| *change(settings) = on);
        });
        Switch::new(id).small().checked(on).on_click(click).into_any_element()
    }

    /// A number between two buttons.
    fn number(
        id: &'static str,
        name: &str,
        value: String,
        step: f32,
        field: Number,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let button = |index: usize, icon, key, step: f32| {
            icon_button((id, index), icon, tf(key, &[("name", &label(name))])).xsmall().on_click(cx.listener(
                move |this, _, window, cx| {
                    this.set(window, cx, |settings| {
                        let value = field(&mut settings.export);
                        *value = ((*value + step) * 10.).round() / 10.;
                    });
                },
            ))
        };
        h_flex()
            .gap_1()
            .child(button(0, "minus", "app.panel.less", -step))
            .child(div().w(px(48.)).text_center().text_xs().child(value))
            .child(button(1, "plus", "app.panel.more", step))
            .into_any_element()
    }

    /// A menu of names, one of them chosen.
    pub fn choice(
        id: &'static str,
        names: Vec<SharedString>,
        chosen: usize,
        pick: fn(&mut Settings, usize),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let this = cx.weak_entity();
        let label = names.get(chosen).cloned().unwrap_or_default();
        let button = Button::new(id).outline().small().dropdown_caret(true).label(label);
        let menu = button.dropdown_menu(move |menu, _, _| {
            let menu = menu.scrollable(true).max_h(px(360.));
            names.iter().enumerate().fold(menu, |menu, (index, name)| {
                let this = this.clone();
                let item = PopupMenuItem::new(name.clone()).checked(index == chosen);
                menu.item(item.on_click(move |_, window, cx| {
                    let _ = this.update(cx, |this, cx| {
                        this.set(window, cx, |settings| pick(settings, index));
                    });
                }))
            })
        });
        menu.into_any_element()
    }

    pub fn open_export(&mut self, kind: Output, window: &mut Window, cx: &mut Context<Self>) {
        if let Output::Pandoc(index) = kind {
            if pandoc::find().is_none() {
                return self.tell(t("app.error.export"), t("app.export.noPandoc"), window, cx);
            }
            return self.save_output(Output::Pandoc(index), window, cx);
        }
        let mut options = self.settings.export.clone();
        let inputs: Vec<_> = TEXTS
            .iter()
            .map(|(_, field)| {
                let text = field(&mut options).clone();
                cx.new(|cx| InputState::new(window, cx).default_value(text))
            })
            .collect();
        let subscriptions = inputs.iter().zip(TEXTS).map(|(input, (_, field))| {
            cx.subscribe(input, move |this: &mut Self, input, event, cx| {
                if let InputEvent::Change = event {
                    *field(&mut this.settings.export) = input.read(cx).value().to_string();
                    this.save_settings(cx);
                }
            })
        });
        let _subscriptions = subscriptions.collect();
        self.modal = Some(Modal::Export(ExportState { kind, tab: 0, inputs, _subscriptions }));
        // The window takes the keys, so the document behind it does not change.
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn render_export(&self, state: &ExportState, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let html = state.kind == Output::Html;
        let tabs = TABS.into_iter().enumerate().filter(|(index, _)| !html || *index != 3);
        let tabs = tabs.map(|(index, name)| {
            let on = index == state.tab;
            Button::new(("export-tab", index))
                .ghost()
                .small()
                .label(t(name))
                .toggled(on)
                .selected(on)
                .when(on, |button| button.bg(colors.primary.opacity(0.18)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(Modal::Export(state)) = &mut this.modal {
                        state.tab = index;
                    }
                    cx.notify();
                }))
        });
        let tabs = h_flex().flex_wrap().gap_1().px_4().py_2().children(tabs);
        let action = match state.kind {
            Output::Print => t("menu.file.print"),
            _ => t("exportSettings.export"),
        };
        let kind = state.kind;
        let content = v_flex().children(self.export_rows(state, cx));
        v_flex()
            .child(
                h_flex()
                    .justify_between()
                    .pl_4()
                    .pr_2()
                    .h(px(44.))
                    .border_b_1()
                    .border_color(colors.border)
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(Command::Export(kind).label())
                    .child(
                        icon_button("export-x", "x", t("dialog.close"))
                            .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                    ),
            )
            .child(tabs)
            .child(div().id("export-body").h(px(360.)).px_4().overflow_y_scroll().child(content))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(colors.border)
                    .child(
                        Button::new("export-cancel")
                            .outline()
                            .label(t("dialog.cancel"))
                            .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                    )
                    .child(Button::new("export-go").primary().label(action).on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.close_modal(window, cx);
                            match kind {
                                Output::Print => this.print(window, cx),
                                kind => this.save_output(kind, window, cx),
                            }
                        },
                    ))),
            )
            .into_any_element()
    }

    fn export_rows(&self, state: &ExportState, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let options = &self.settings.export;
        let colors = cx.theme().colors;
        let muted = colors.muted_foreground;
        let mut rows = Vec::new();
        let text = |index: usize| {
            let input = Input::new(&state.inputs[index]).small().aria_label(label(TEXTS[index].0));
            div().w(px(260.)).child(input).into_any_element()
        };
        let mut row = |name: SharedString, control: AnyElement| {
            rows.push(setting_row(name, None, control, colors).into_any_element());
        };
        let note = |key: &str| {
            div().py_3().text_xs().text_color(muted).child(t(key)).into_any_element()
        };
        match state.tab {
            0 if state.kind == Output::Html => row(label(TEXTS[TITLE].0), text(TITLE)),
            0 => {
                if state.kind != Output::Print {
                    let names = PAGES.iter().map(|page| t(page.1)).collect();
                    let chosen = PAGES.iter().position(|page| page.0 == options.page).unwrap_or(1);
                    let pick = |settings: &mut Settings, index: usize| settings.export.page = PAGES[index].0;
                    let menu = Self::choice("export-page", names, chosen, pick, cx);
                    row(label("exportSettings.page.pageSize"), menu);
                    if options.page == Page::Custom {
                        let [width, height] = options.custom;
                        let width = Self::number("export-width", "exportSettings.page.widthHeight", format!("{width:.0}"), 5., |o| &mut o.custom[0], cx);
                        let height = Self::number("export-height", "exportSettings.page.widthHeight", format!("{height:.0}"), 5., |o| &mut o.custom[1], cx);
                        let both = h_flex().gap_2().child(width).child("×").child(height);
                        row(label("exportSettings.page.widthHeight"), both.into_any_element());
                    }
                    let turn = Self::toggle("export-landscape", options.landscape, |s| &mut s.export.landscape, cx);
                    row(label("exportSettings.page.landscapeOrientation"), turn);
                }
                let sides: [(&str, &str, Number); 4] = [
                    ("app.export.top", "export-top", |o| &mut o.margins[0]),
                    ("app.export.right", "export-right", |o| &mut o.margins[1]),
                    ("app.export.bottom", "export-bottom", |o| &mut o.margins[2]),
                    ("app.export.left", "export-left", |o| &mut o.margins[3]),
                ];
                for ((name, id, field), value) in sides.into_iter().zip(options.margins) {
                    let number = Self::number(id, name, format!("{value:.0} mm"), 1., field, cx);
                    row(t(name), number);
                }
            }
            1 => {
                let own = Self::toggle("export-font-on", options.own_font, |s| &mut s.export.own_font, cx);
                row(label("exportSettings.style.overwriteThemeFont"), own);
                if options.own_font {
                    let fonts = crate::panels::fonts(cx);
                    let chosen = fonts.iter().position(|font| *font == options.font).unwrap_or(0);
                    let names = fonts.iter().map(|font| SharedString::from(*font)).collect();
                    let pick = |settings: &mut Settings, index: usize| {
                        // The list was made by the call above.
                        if let Some(font) = crate::panels::FONTS.get().and_then(|fonts| fonts.get(index)) {
                            settings.export.font = (*font).into();
                        }
                    };
                    let menu = Self::choice("export-font", names, chosen, pick, cx);
                    row(label("exportSettings.style.fontFamily"), menu);
                    let size = Self::number("export-size", "exportSettings.style.fontSize", format!("{:.0} px", options.size), 1., |o| &mut o.size, cx);
                    row(label("exportSettings.style.fontSize"), size);
                    let line = Self::number("export-line", "exportSettings.style.lineHeight", format!("{:.1}", options.line_height), 0.1, |o| &mut o.line_height, cx);
                    row(label("exportSettings.style.lineHeight"), line);
                }
                let numbers = Self::toggle("export-numbers", options.numbering, |s| &mut s.export.numbering, cx);
                row(label("exportSettings.autoNumberingHeadings"), numbers);
                let matter = Self::toggle("export-matter", options.front_matter, |s| &mut s.export.front_matter, cx);
                row(label("exportSettings.showFrontMatter"), matter);
            }
            2 => {
                let names = THEMES.iter().map(|theme| t(theme.1)).collect();
                let chosen = THEMES.iter().position(|theme| theme.0 == options.theme).unwrap_or(0);
                let pick = |settings: &mut Settings, index: usize| settings.export.theme = THEMES[index].0;
                let menu = Self::choice("export-theme", names, chosen, pick, cx);
                row(label("exportSettings.theme.theme"), menu);
            }
            3 => {
                for (name, id, first, strip) in [
                    ("exportSettings.headerFooter.headerType", "export-header", HEADER, &options.header),
                    ("exportSettings.headerFooter.footerType", "export-footer", FOOTER, &options.footer),
                ] {
                    let names = CELLS.iter().map(|cells| t(cells.1)).collect();
                    let chosen = CELLS.iter().position(|cells| cells.0 == strip.cells).unwrap_or(0);
                    let pick: fn(&mut Settings, usize) = match first {
                        HEADER => |s, index| s.export.header.cells = CELLS[index].0,
                        _ => |s, index| s.export.footer.cells = CELLS[index].0,
                    };
                    let menu = Self::choice(id, names, chosen, pick, cx);
                    row(label(name), menu);
                    let fields = match chosen {
                        0 => 0..0,
                        1 => first + 1..first + 2,
                        _ => first..first + 3,
                    };
                    for index in fields {
                        row(label(TEXTS[index].0), text(index));
                    }
                }
                let line = Self::toggle("export-strip-line", options.strip_line, |s| &mut s.export.strip_line, cx);
                row(t("app.export.line"), line);
                let size = Self::number("export-strip-size", "exportSettings.headerFooter.fontSize", format!("{:.0} px", options.strip_size), 1., |o| &mut o.strip_size, cx);
                row(label("exportSettings.headerFooter.fontSize"), size);
                rows.push(note("app.export.pageHint"));
            }
            _ => {
                row(label(TEXTS[CONTENTS].0), text(CONTENTS));
                let top = Self::toggle("export-top-heading", options.toc_top, |s| &mut s.export.toc_top, cx);
                row(label("exportSettings.toc.includeTopHeading"), top);
                rows.push(note("exportSettings.toc.description"));
            }
        }
        rows
    }

    /// Asks where, writes the file outside the interface thread and says how it went.
    fn save_output(&mut self, kind: Output, window: &mut Window, cx: &mut Context<Self>) {
        let extension = match kind {
            Output::Html => "html",
            Output::Pandoc(index) => pandoc::FORMATS[index].extension,
            _ => "pdf",
        };
        let source = self.outgoing(cx);
        let path = cx.prompt_for_new_path(&source.folder, Some(&format!("{}.{extension}", source.name)));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = path.await else {
                return;
            };
            let open = this.read_with(cx, |this, _| {
                let mut paths = this.tabs.iter().filter_map(|tab| tab.document.path.as_ref());
                paths.any(|own| *own == path)
            });
            if open.unwrap_or(true) {
                let title = t("app.error.export");
                ask(&title, Some(&t("app.export.source")), &[t("dialog.close")], cx).await;
                return;
            }
            Self::say(&this, t("app.status.exporting"), cx);
            let (sender, done) = oneshot::channel();
            // Not the shared executor: Pandoc and the network can take long.
            std::thread::spawn(move || {
                let write = |bytes: &[u8]| document::write(&path, bytes).map_err(|error| error.to_string());
                let result = match kind {
                    Output::Html => write(html::export(&source, &path).as_bytes()).map(|()| String::new()),
                    Output::Pandoc(index) => pandoc::export(&source, &pandoc::FORMATS[index], &path),
                    _ => pdf::export(&source, None).and_then(|pdf| write(&pdf)).map(|()| String::new()),
                };
                let _ = sender.send(result.map(|notes| (path, notes)));
            });
            match done.await.unwrap_or_else(|_| Err("the export stopped".into())) {
                Ok((path, notes)) => {
                    let path = path.display().to_string();
                    Self::say(&this, tf("app.status.exported", &[("path", &path)]), cx);
                    if !notes.is_empty() {
                        let notes: String = notes.chars().take(1200).collect();
                        ask(&t("dialog.exportWarning"), Some(&notes), &[t("dialog.close")], cx).await;
                    }
                }
                Err(error) => {
                    Self::say(&this, t("app.error.export"), cx);
                    ask(&t("app.error.export"), Some(&error), &[t("dialog.close")], cx).await;
                }
            }
        })
        .detach();
    }

    fn print(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.outgoing(cx);
        cx.spawn_in(window, async move |this, cx| {
            let work = async {
                // Outside an update: the dialog runs its own message loop.
                let Some(job) = print::choose().map_err(|error| error.to_string())? else {
                    return Ok(false);
                };
                Self::say(&this, t("app.status.printing"), cx);
                let (sender, done) = oneshot::channel();
                std::thread::spawn(move || {
                    let sent = pdf::export(&source, Some(job.paper)).and_then(|pdf| {
                        job.send(&source.name, &pdf, None)
                            .map_err(|error| error.to_string())
                    });
                    let _ = sender.send(sent);
                });
                done.await
                    .map_err(|_| String::from("the printing task stopped"))??;
                Ok::<_, String>(true)
            };
            match work.await {
                Ok(true) => Self::say(&this, t("app.status.printed"), cx),
                Ok(false) => {}
                Err(error) => {
                    Self::say(&this, t("app.error.print"), cx);
                    ask(&t("app.error.print"), Some(&error), &[t("dialog.close")], cx).await;
                }
            }
        })
        .detach();
    }

    /// Opens a document of another format as a new Markdown one; the file stays as it is.
    pub fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if pandoc::find().is_none() {
            return self.tell(t("app.file.import"), t("app.export.noPandoc"), window, cx);
        }
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.pop() else {
                return;
            };
            let (sender, done) = oneshot::channel();
            std::thread::spawn(move || sender.send(pandoc::import(&path)));
            let error = match done.await {
                Ok(Some(Ok(text))) => {
                    let _ = this.update_in(cx, |this, window, cx| this.new_tab(&text, window, cx));
                    return;
                }
                Ok(Some(Err(error))) => error.into(),
                _ => t("app.file.importKinds"),
            };
            ask(&t("dialog.importWarning"), Some(&error), &[t("dialog.close")], cx).await;
        })
        .detach();
    }
}

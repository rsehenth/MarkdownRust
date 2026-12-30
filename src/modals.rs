//! Native overlays: Command Palette, Search in Open Documents, Bookmarks, and Preferences.
use crate::chrome::{icon, icon_button};
use crate::scale::{MAX_SCALE, MIN_SCALE, SCALE_STEP, normalize_scale};
use crate::theme_menu::Part;
use crate::commands::{self, Command, Run};
use crate::document::Document;
use crate::find::{SearchOptions, compile_matcher, find_ranges};
use crate::i18n::{self, t, tf};
use crate::net::valid_server;
use crate::output::ExportState;
use crate::session::Bookmark;
use crate::settings::{LAYOUTS, presets};
use crate::spell;
use crate::workspace::Workspace;
use gpui::{
    AnyElement, AppContext, Context, DragMoveEvent, Entity, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point, Role, SharedString,
    Size, StatefulInteractiveElement, Styled, Subscription, Window, WindowControlArea, div, point,
    prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::menu::{DropdownMenu, PopupMenuItem};
use gpui_component::slider::{Slider, SliderEvent, SliderState};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme, Disableable, FocusTrapElement, Selectable, Sizable, TITLE_BAR_HEIGHT, h_flex, v_flex};
use std::path::PathBuf;

pub enum Modal {
    Palette(PaletteState),
    OpenSearch(OpenSearchState),
    Bookmarks,
    Preferences(PrefsTab),
    Compare(crate::compare::Comparison),
    /// With the focus of its Close button.
    About(gpui::FocusHandle),
    Export(ExportState),
    /// The Welcome Board and the news of a version, with the focus of their main button.
    /// `true` when it was opened again, from the Help menu.
    Welcome(gpui::FocusHandle, bool),
    News(gpui::FocusHandle),
}

pub struct PaletteState {
    pub query: Entity<InputState>,
    pub selected: usize,
    _sub: Subscription,
}

pub struct OpenHit {
    pub tab_index: usize,
    pub path: Option<PathBuf>,
    pub doc_name: String,
    pub line: usize,
    pub offset: usize,
    pub preview: String,
}

pub struct OpenSearchState {
    pub query: Entity<InputState>,
    pub options: SearchOptions,
    pub hits: Vec<OpenHit>,
    pub error: Option<String>,
    _sub: Subscription,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrefsTab {
    #[default]
    General,
    Editor,
    Theme,
    Logs,
    Spelling,
    Privacy,
    Safety,
    Updates,
    Shortcuts,
    Associations,
}

fn line_preview(text: &str, offset: usize) -> (usize, String) {
    let safe = text.floor_char_boundary(offset.min(text.len()));
    let line_start = text[..safe].rfind('\n').map_or(0, |at| at + 1);
    let line_end = text[safe..].find('\n').map_or(text.len(), |at| safe + at);
    let line_no = text[..line_start].matches('\n').count() + 1;
    let snippet = text[line_start..line_end].trim();
    let preview: String = snippet.chars().take(120).collect();
    (line_no, preview)
}

/// A name, what it means and its control.
pub fn setting_row(
    label: SharedString,
    desc: Option<SharedString>,
    control: AnyElement,
    colors: gpui_component::ThemeColor,
) -> gpui::Div {
    h_flex()
        .w_full()
        .py_2()
        .gap_4()
        .items_center()
        .border_b_1()
        .border_color(colors.border.opacity(0.6))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label))
                .children(desc.map(|d| {
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(d)
                })),
        )
        .child(control)
}

/// Marks the drag of the guide by its header.
pub struct MoveGuide;

const GUIDE_WIDTH: Pixels = px(900.);
const GUIDE_TOP: Pixels = px(44.);
const MODAL_MARGIN: Pixels = px(16.);

/// Keep the whole width visible and leave room for the header, scrolling body and footer.
fn guide_place(moved: Point<Pixels>, view: Size<Pixels>) -> Point<Pixels> {
    let aside = ((view.width - GUIDE_WIDTH) / 2. - MODAL_MARGIN).max(px(0.));
    let up = TITLE_BAR_HEIGHT - GUIDE_TOP;
    let down = (view.height - GUIDE_TOP - MODAL_MARGIN - px(260.)).max(up);
    point(moved.x.clamp(-aside, aside), moved.y.clamp(up, down))
}

impl Workspace {
    pub fn guide_offset(&self, window: &Window) -> Point<Pixels> {
        guide_place(self.guide_moved, window.viewport_size())
    }

    pub fn close_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.guide_seen();
        self.scale_slider = None;
        self.scale_preview = None;
        if self.modal.take().is_some() {
            self.focus_editor(window, cx);
            cx.notify();
        }
    }

    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t("app.palette.placeholder"))
        });
        let sub = cx.subscribe_in(&query, window, |this, _, event, window, cx| match event {
            InputEvent::Change => {
                if let Some(Modal::Palette(state)) = &mut this.modal {
                    state.selected = 0;
                }
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.run_palette_selected(window, cx),
            _ => {}
        });
        query.update(cx, |input, cx| input.focus(window, cx));
        self.modal = Some(Modal::Palette(PaletteState {
            query,
            selected: 0,
            _sub: sub,
        }));
        cx.notify();
    }

    fn filtered_palette(&self, query: &str) -> Vec<Command> {
        let needle = query.trim().to_lowercase();
        commands::palette_commands()
            .into_iter()
            .filter(|cmd| {
                if needle.is_empty() {
                    return true;
                }
                cmd.label().to_lowercase().contains(&needle)
            })
            .collect()
    }

    pub fn step_palette(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(Modal::Palette(state)) = &self.modal else {
            return;
        };
        let query = state.query.read(cx).value().to_string();
        let count = self.filtered_palette(&query).len();
        if count == 0 {
            return;
        }
        if let Some(Modal::Palette(state)) = &mut self.modal {
            state.selected =
                (state.selected as isize + delta).rem_euclid(count as isize) as usize;
        }
        cx.notify();
    }

    pub fn run_palette_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = match &self.modal {
            Some(Modal::Palette(state)) => {
                let query = state.query.read(cx).value().to_string();
                self.filtered_palette(&query).get(state.selected).copied()
            }
            _ => None,
        };
        self.modal = None;
        if let Some(cmd) = chosen {
            self.run(&Run(cmd), window, cx);
        }
        cx.notify();
    }

    pub fn open_search_in_docs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t("navigation.searchOpenPlaceholder"))
        });
        let sub = cx.subscribe_in(&query, window, |this, _, event, _, cx| {
            if let InputEvent::Change = event {
                this.recompute_open_search(cx);
            }
        });
        query.update(cx, |input, cx| input.focus(window, cx));
        self.modal = Some(Modal::OpenSearch(OpenSearchState {
            query,
            options: SearchOptions::default(),
            hits: Vec::new(),
            error: None,
            _sub: sub,
        }));
        cx.notify();
    }

    pub fn recompute_open_search(&mut self, cx: &mut Context<Self>) {
        let (query, opts) = match &self.modal {
            Some(Modal::OpenSearch(state)) => (state.query.read(cx).value().to_string(), state.options),
            _ => return,
        };
        let matcher = match compile_matcher(&query, opts) {
            Ok(Some(m)) => m,
            Ok(None) => {
                if let Some(Modal::OpenSearch(state)) = &mut self.modal {
                    state.hits.clear();
                    state.error = None;
                }
                return cx.notify();
            }
            Err(err) => {
                if let Some(Modal::OpenSearch(state)) = &mut self.modal {
                    state.hits.clear();
                    state.error = Some(err);
                }
                return cx.notify();
            }
        };
        const MAX_HITS: usize = 300;
        let mut hits = Vec::new();
        for (idx, tab) in self.tabs.iter().enumerate() {
            if hits.len() >= MAX_HITS {
                break;
            }
            let text = match &tab.body {
                crate::workspace::Body::Waiting => {
                    let Some(path) = &tab.document.path else {
                        continue;
                    };
                    Document::open(path).map(|(_, t)| t).unwrap_or_default()
                }
                _ => tab.text(cx),
            };
            let name = tab.document.name();
            for range in find_ranges(&text, &matcher) {
                let (line, preview) = line_preview(&text, range.start);
                hits.push(OpenHit {
                    tab_index: idx,
                    path: tab.document.path.clone(),
                    doc_name: name.clone(),
                    line,
                    offset: range.start,
                    preview,
                });
                if hits.len() >= MAX_HITS {
                    break;
                }
            }
        }
        if let Some(Modal::OpenSearch(state)) = &mut self.modal {
            state.hits = hits;
            state.error = None;
        }
        cx.notify();
    }

    pub fn open_bookmarks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = Some(Modal::Bookmarks);
        self.modal_focus.focus(window, cx);
        cx.notify();
    }

    pub fn toggle_bookmark(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tab() else {
            return;
        };
        let Some(path) = tab.document.path.clone() else {
            self.message = t("app.bookmarks.saveFirst");
            return cx.notify();
        };
        let text = tab.text(cx);
        let offset = tab.caret(cx);
        let (line, preview) = line_preview(&text, offset);
        let label = if preview.is_empty() {
            format!("{} : {line}", tab.document.name())
        } else {
            preview
        };
        let added = self.session.toggle_bookmark(Bookmark {
            path,
            line,
            offset,
            label,
        });
        self.message = if added {
            tf("app.bookmarks.added", &[("line", &line.to_string())])
        } else {
            tf("app.bookmarks.removed", &[("line", &line.to_string())])
        };
        self.save_session(window, cx);
        cx.notify();
    }

    pub fn open_preferences(&mut self, tab: PrefsTab, window: &mut Window, cx: &mut Context<Self>) {
        if tab == PrefsTab::Associations {
            self.associations = crate::associations::states();
            self.association_error = false;
            self.update_assoc_notice();
        }
        if tab == PrefsTab::General {
            let current = self.settings.scale as f32;
            match &self.scale_slider {
                Some((slider, _)) => {
                    slider.update(cx, |state, cx| state.set_value(current, window, cx));
                }
                None => {
                    let slider = cx.new(|_| {
                        SliderState::new()
                            .min(MIN_SCALE as f32)
                            .max(MAX_SCALE as f32)
                            .step(SCALE_STEP as f32)
                            .default_value(current)
                    });
                    let sub = cx.subscribe_in(&slider, window, |this, _, event, window, cx| {
                        match event {
                            SliderEvent::Change(value) => {
                                let next = normalize_scale(value.end().round() as u32);
                                this.scale_preview = Some(next);
                                cx.notify();
                            }
                            SliderEvent::Release(value) => {
                                let next = normalize_scale(value.end().round() as u32);
                                this.scale_preview = None;
                                if this.settings.scale != next {
                                    this.set(window, cx, |settings| settings.scale = next);
                                } else {
                                    cx.notify();
                                }
                            }
                        }
                    });
                    self.scale_slider = Some((slider, sub));
                }
            }
            self.scale_preview = None;
        } else {
            self.scale_slider = None;
            self.scale_preview = None;
        }
        self.server = (tab == PrefsTab::Privacy).then(|| {
            let server = self.settings.plantuml_server.clone();
            let input = cx.new(|cx| InputState::new(window, cx).default_value(server));
            let changes = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
                let server = input.read(cx).value().to_string();
                if let (InputEvent::Change, Some(server)) = (event, valid_server(&server)) {
                    this.set(window, cx, |settings| settings.plantuml_server = server);
                }
                cx.notify();
            });
            (input, changes)
        });
        self.updates.confirm = false;
        // Going from one page to another keeps the keyboard where it is.
        if !matches!(self.modal.replace(Modal::Preferences(tab)), Some(Modal::Preferences(_))) {
            self.modal_focus.focus(window, cx);
        }
        cx.notify();
    }

    /// For the test scripts.
    pub fn modal_name(&self) -> Option<&'static str> {
        Some(match self.modal.as_ref()? {
            Modal::Palette(_) => "palette",
            Modal::OpenSearch(_) => "open-search",
            Modal::Bookmarks => "bookmarks",
            Modal::Preferences(_) => "preferences",
            Modal::Compare(_) => "compare",
            Modal::About(_) => "about",
            Modal::Export(_) => "export",
            Modal::Welcome(..) => "welcome",
            Modal::News(_) => "news",
        })
    }

    pub fn modal_has_focus(&self, window: &Window, cx: &gpui::App) -> bool {
        match &self.modal {
            Some(Modal::Palette(state)) => state.query.focus_handle(cx).is_focused(window),
            Some(Modal::OpenSearch(state)) => state.query.focus_handle(cx).is_focused(window),
            _ => false,
        }
    }

    pub fn render_modal(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let modal = self.modal.as_ref()?;
        let colors = cx.theme().colors;
        let card = match modal {
            Modal::Palette(state) => self.render_palette(state, cx),
            Modal::OpenSearch(state) => self.render_open_search(state, cx),
            Modal::Bookmarks => self.render_bookmarks(cx),
            Modal::Preferences(tab) => self.render_preferences(*tab, window, cx),
            Modal::About(close) => self.render_about(close, cx),
            Modal::Export(state) => self.render_export(state, cx),
            Modal::Compare(state) => self.render_comparison(state, cx),
            Modal::Welcome(start, again) => self.render_board(start, *again, window, cx),
            Modal::News(done) => self.render_news(done, cx),
        };
        let guide = self.guide_is_open();
        let moved = matches!(modal, Modal::Welcome(..)).then(|| self.guide_offset(window));
        // The guide has more to show, so it may use the whole height.
        let (top, tallest) = match guide {
            true => {
                let available = window.viewport_size().height - GUIDE_TOP - moved.unwrap_or_default().y - MODAL_MARGIN;
                (GUIDE_TOP, available.min(px(760.)))
            }
            false => (px(56.), (window.viewport_size().height - px(68.)).min(px(620.))),
        };
        // Everything behind goes dark, but the window still moves and closes: only its own buttons,
        // at the right of the title bar, stay within reach.
        let shade = div().absolute().inset_0().bg(gpui::black().opacity(0.35));
        let grip = div()
            .id("modal-grip")
            .absolute()
            .top_0()
            .left_0()
            .right(px(if self.focus_reading { 0. } else { 102. }))
            .h(TITLE_BAR_HEIGHT)
            .occlude()
            .window_control_area(WindowControlArea::Drag);
        let widest = match modal {
            Modal::Preferences(_) | Modal::Compare(_) => px(820.),
            Modal::Welcome(..) => GUIDE_WIDTH,
            Modal::News(_) => px(560.),
            Modal::About(_) => px(480.),
            _ => px(620.),
        };
        let backdrop = div()
            .id("modal-backdrop")
            .absolute()
            .top(TITLE_BAR_HEIGHT)
            .left_0()
            .right_0()
            .bottom_0()
            .flex()
            .items_start()
            .justify_center()
            .pt(top - TITLE_BAR_HEIGHT)
            .px_4()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                // The guide ends only with one of its buttons or Escape, not with a stray click.
                cx.listener(move |this, _, window, cx| match guide {
                    true => window.prevent_default(),
                    false => this.close_modal(window, cx),
                }),
            )
            .child(
                div()
                    .id("modal-card")
                    .focus_trap("modal", &self.modal_focus)
                    .role(Role::Dialog)
                    .w_full()
                    .max_w(widest)
                    .max_h(tallest)
                    .when_some(moved, |card, moved| card.relative().left(moved.x).top(moved.y))
                    .bg(colors.popover)
                    .text_color(colors.popover_foreground)
                    .border_1()
                    .border_color(colors.border)
                    .rounded_lg()
                    .shadow_xl()
                    .map(|card| match modal {
                        // Their buttons stay in sight and what is between them scrolls.
                        Modal::Welcome(..) | Modal::News(_) | Modal::Preferences(_) => {
                            card.flex().flex_col().overflow_hidden()
                        }
                        _ => card.overflow_y_scroll(),
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(card),
            );
        let all = div()
            .absolute()
            .inset_0()
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<MoveGuide>, window, cx| {
                let moved = guide_place(event.event.position - this.guide_grab, window.viewport_size());
                if moved != this.guide_moved {
                    this.guide_moved = moved;
                    cx.notify();
                }
            }))
            .child(shade)
            .child(grip)
            .child(backdrop);
        Some(all.into_any_element())
    }

    fn render_palette(&self, state: &PaletteState, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let query = state.query.read(cx).value().to_string();
        let items = self.filtered_palette(&query);
        let selected = state.selected.min(items.len().saturating_sub(1));
        let rows = items.iter().enumerate().map(|(idx, cmd)| {
            let cmd = *cmd;
            let on = idx == selected;
            let shortcut = commands::shortcut_of(cmd).unwrap_or("");
            h_flex()
                .id(("palette-item", idx))
                .w_full()
                .h(px(34.))
                .px_3()
                .gap_2()
                .rounded_md()
                .cursor_pointer()
                .text_sm()
                .when(on, |r| r.bg(colors.primary.opacity(0.18)))
                .hover(|r| r.bg(colors.accent))
                .child(div().flex_1().min_w_0().truncate().child(cmd.label()))
                .when(!shortcut.is_empty(), |r| {
                    r.child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded_sm()
                            .bg(colors.muted)
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(shortcut.to_uppercase()),
                    )
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.modal = None;
                    this.run(&Run(cmd), window, cx);
                    cx.notify();
                }))
        });
        v_flex()
            .p_3()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(icon("terminal").small().text_color(colors.primary))
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&state.query).small().aria_label(t("app.palette.title"))),
                    )
                    .child(
                        icon_button("palette-close", "x", t("dialog.close"))
                            .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                    ),
            )
            .child(if items.is_empty() {
                div()
                    .px_3()
                    .py_4()
                    .text_sm()
                    .text_color(colors.muted_foreground)
                    .child(t("commandPalette.noResults"))
                    .into_any_element()
            } else {
                v_flex()
                    .id("palette-list")
                    .max_h(px(380.))
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            })
            .into_any_element()
    }

    fn render_open_search(&self, state: &OpenSearchState, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let opts = state.options;
        let toggle = |id: &'static str, icon_name: &'static str, label: &'static str, on: bool, flip: fn(&mut SearchOptions)| {
            icon_button(id, icon_name, t(label))
                .toggled(on)
                .selected(on)
                .when(on, |b| b.text_color(colors.primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(Modal::OpenSearch(st)) = &mut this.modal {
                        flip(&mut st.options);
                    }
                    this.recompute_open_search(cx);
                }))
        };
        let count_text = if let Some(err) = &state.error {
            SharedString::from(err.clone())
        } else {
            tf(
                "app.searchOpen.count",
                &[("count", &state.hits.len().to_string())],
            )
        };
        let rows = state.hits.iter().enumerate().map(|(idx, hit)| {
            let (tab_index, offset, path) = (hit.tab_index, hit.offset, hit.path.clone());
            v_flex()
                .id(("open-hit", idx))
                .w_full()
                .px_3()
                .py_1p5()
                .gap_0p5()
                .rounded_md()
                .cursor_pointer()
                .hover(|r| r.bg(colors.accent))
                .child(
                    h_flex()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(colors.primary)
                                .child(hit.doc_name.clone()),
                        )
                        .child(
                            div()
                                .text_color(colors.muted_foreground)
                                .child(format!(":{}", hit.line)),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(crate::theme::CODE_FONT)
                        .truncate()
                        .child(hit.preview.clone()),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.record_nav(cx);
                    this.modal = None;
                    if let Some(p) = &path {
                        this.open_path(p, window, cx);
                    } else if tab_index < this.tabs.len() {
                        this.activate(tab_index, window, cx);
                    }
                    this.go_to(offset, true, window, cx);
                    this.focus_editor(window, cx);
                }))
        });
        v_flex()
            .p_3()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("navigation.searchOpenDocuments")),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_xs()
                            .text_color(if state.error.is_some() {
                                colors.danger
                            } else {
                                colors.muted_foreground
                            })
                            .child(count_text),
                    )
                    .child(
                        icon_button("open-search-close", "x", t("dialog.close"))
                            .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .child(
                                Input::new(&state.query)
                                    .small()
                                    .aria_label(t("navigation.searchOpenPlaceholder")),
                            ),
                    )
                    .child(toggle("os-case", "case-sensitive", "search.caseSensitive", opts.match_case, |o| o.match_case = !o.match_case))
                    .child(toggle("os-word", "whole-word", "search.wholeWord", opts.whole_word, |o| o.whole_word = !o.whole_word))
                    .child(toggle("os-regex", "regex", "search.useRegex", opts.use_regex, |o| o.use_regex = !o.use_regex)),
            )
            .child(if state.hits.is_empty() {
                div()
                    .px_3()
                    .py_4()
                    .text_sm()
                    .text_color(colors.muted_foreground)
                    .child(t("app.find.none"))
                    .into_any_element()
            } else {
                v_flex()
                    .id("open-search-list")
                    .max_h(px(380.))
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            })
            .into_any_element()
    }

    fn render_bookmarks(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let rows = self.session.bookmarks.iter().enumerate().map(|(idx, bm)| {
            let name = bm
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let path = bm.path.clone();
            let offset = bm.offset;
            h_flex()
                .id(("bm-row", idx))
                .w_full()
                .px_3()
                .py_1p5()
                .gap_2()
                .rounded_md()
                .cursor_pointer()
                .hover(|r| r.bg(colors.accent))
                .child(icon("bookmark").small().text_color(colors.primary))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            h_flex()
                                .gap_1p5()
                                .text_xs()
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                                .child(
                                    div()
                                        .text_color(colors.muted_foreground)
                                        .child(format!(":{}", bm.line)),
                                ),
                        )
                        .child(div().text_xs().truncate().child(bm.label.clone())),
                )
                .child(
                    icon_button(("bm-del", idx), "trash", t("navigation.removeBookmark")).on_click(
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.session.remove_bookmark(idx);
                            this.save_session(window, cx);
                            cx.notify();
                        }),
                    ),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.record_nav(cx);
                    this.modal = None;
                    this.open_path(&path, window, cx);
                    this.go_to(offset, true, window, cx);
                    this.focus_editor(window, cx);
                }))
        });
        let has_doc = self.tab().is_some_and(|tab| tab.document.path.is_some());
        v_flex()
            .p_3()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(icon("bookmark").small().text_color(colors.primary))
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("navigation.bookmarks")),
                    )
                    .child(
                        Button::new("bm-add")
                            .outline()
                            .xsmall()
                            .disabled(!has_doc)
                            .label(t("navigation.addBookmark"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_bookmark(window, cx)
                            })),
                    )
                    .child(
                        icon_button("bm-close", "x", t("dialog.close"))
                            .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                    ),
            )
            .child(if self.session.bookmarks.is_empty() {
                div()
                    .px_3()
                    .py_4()
                    .text_sm()
                    .text_color(colors.muted_foreground)
                    .child(t("navigation.noBookmarks"))
                    .into_any_element()
            } else {
                v_flex()
                    .id("bm-list")
                    .max_h(px(380.))
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            })
            .into_any_element()
    }

    fn render_preferences(&self, active_tab: PrefsTab, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let cats: [(PrefsTab, &str, &str); 10] = [
            (PrefsTab::General, "settings", "preferences.categories.general"),
            (PrefsTab::Editor, "type", "preferences.categories.editor"),
            (PrefsTab::Theme, "palette", "preferences.categories.appearance"),
            (PrefsTab::Logs, "scroll-text", "logAnalysis.title"),
            (PrefsTab::Spelling, "spell-check", "app.spelling.title"),
            (PrefsTab::Privacy, "shield", "app.privacy.title"),
            (PrefsTab::Safety, "save", "app.prefs.safety"),
            (PrefsTab::Updates, "refresh-cw", "preferences.categories.updates"),
            (PrefsTab::Shortcuts, "keyboard", "preferences.categories.keybindings"),
            (PrefsTab::Associations, "file-text", "app.associations.title"),
        ];
        let nav = v_flex()
            .id("prefs-nav")
            .w(px(if window.viewport_size().width < px(480.) { 120. } else { 196. }))
            .h_full()
            .overflow_y_scroll()
            .flex_shrink_0()
            .p_2()
            .gap_0p5()
            .bg(colors.sidebar)
            .border_r_1()
            .border_color(colors.border)
            .children(cats.into_iter().map(|(tab, icon_name, label)| {
                let on = tab == active_tab;
                h_flex()
                    .id(("pref-cat", tab as usize))
                    .role(Role::Button)
                    .aria_label(t(label))
                    .aria_selected(on)
                    .tab_index(0)
                    .focus_visible(|r| r.bg(colors.accent))
                    .w_full()
                    .h(px(32.))
                    .flex_shrink_0()
                    .px_2p5()
                    .gap_2()
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .when(on, |r| {
                        r.bg(colors.primary.opacity(0.18))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .hover(|r| r.bg(colors.accent))
                    .child(icon(icon_name).small())
                    .child(div().truncate().child(t(label)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_preferences(tab, window, cx);
                    }))
            }));
        let content = self.render_prefs_body(active_tab, cx);
        v_flex()
            .h(px(520.))
            .max_h_full()
            .min_h_0()
            .child(
                h_flex()
                    .h(px(44.))
                    .flex_shrink_0()
                    .px_4()
                    .gap_2()
                    .border_b_1()
                    .border_color(colors.border)
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("preferences.title")),
                    )
                    .when(self.settings.scale != 100, |header| header.child(
                        icon_button("pref-scale-reset", "rotate-ccw", Command::ResetScale.label())
                            .tooltip_with_action(Command::ResetScale.label(), &Run(Command::ResetScale), None)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.run(&Run(Command::ResetScale), window, cx)
                            })),
                    ))
                    .child(
                        icon_button("prefs-close", "x", t("dialog.close"))
                            .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .child(nav)
                    .child(
                        div()
                            .id("prefs-body")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scroll()
                            .p_4()
                            .child(content),
                    ),
            )
            .into_any_element()
    }

    fn render_prefs_body(&self, tab: PrefsTab, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let settings = &self.settings;
        let row = |label, desc, control| setting_row(label, desc, control, colors);
        let section_title = |title: SharedString| {
            div()
                .pb_2()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title)
        };
        match tab {
            PrefsTab::General => {
                let current_lang = settings
                    .language
                    .as_deref()
                    .and_then(|code| i18n::LANGUAGES.iter().find(|(_, c, _)| *c == code))
                    .map(|(_, _, name)| SharedString::from(*name))
                    .unwrap_or_else(|| t("app.view.systemLanguage"));
                let selected_lang = settings.language.clone();
                let lang_btn = Button::new("pref-lang")
                    .outline()
                    .small()
                    .dropdown_caret(true)
                    .label(current_lang)
                    .dropdown_menu(move |menu, _, _| {
                        let mut m = menu.menu_with_check(
                            t("app.view.systemLanguage"),
                            selected_lang.is_none(),
                            Box::new(Run(Command::Language(None))),
                        );
                        for (idx, (_, code, name)) in i18n::LANGUAGES.iter().enumerate() {
                            m = m.menu_with_check(
                                *name,
                                selected_lang.as_deref() == Some(*code),
                                Box::new(Run(Command::Language(Some(idx)))),
                            );
                        }
                        m
                    });
                let shown = self.scale_preview.unwrap_or(settings.scale);
                let scale_row = v_flex()
                    .w_full()
                    .py_2()
                    .gap_2()
                    .border_b_1()
                    .border_color(colors.border.opacity(0.6))
                    .child(
                        h_flex()
                            .w_full()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(t("app.prefs.scale")),
                            )
                            .child(
                                div()
                                    .id("pref-scale-value")
                                    .flex_shrink_0()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format!("{shown}%")),
                            )
                            .child(
                                Button::new("pref-scale-default")
                                    .outline()
                                    .xsmall()
                                    .disabled(settings.scale == 100 && self.scale_preview.is_none())
                                    .tooltip_with_action(
                                        t("app.prefs.scaleReset"),
                                        &Run(Command::ResetScale),
                                        None,
                                    )
                                    .label("100%")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run(&Run(Command::ResetScale), window, cx)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(t("app.prefs.scaleDesc")),
                    )
                    .when_some(self.scale_slider.as_ref(), |box_el, (slider, _)| {
                        box_el.child(
                            h_flex()
                                .w_full()
                                // Half of the thumb goes past each end.
                                .gap_3()
                                .items_center()
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(colors.muted_foreground)
                                        .child(format!("{MIN_SCALE}%")),
                                )
                                .child(
                                    div().flex_1().min_w(px(60.)).child(
                                        Slider::new(slider)
                                            .horizontal()
                                            .accessibility_label(t("app.prefs.scale")),
                                    ),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(colors.muted_foreground)
                                        .child(format!("{MAX_SCALE}%")),
                                ),
                        )
                    });
                let clear_recent = Button::new("pref-clear-recent")
                    .outline()
                    .small()
                    .disabled(settings.recent.is_empty())
                    .label(t("menu.file.clearRecentlyUsed"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.run(&Run(Command::ClearRecent), window, cx)
                    }));
                v_flex()
                    .gap_1()
                    .child(section_title(t("preferences.categories.general")))
                    .child(row(
                        t("app.view.language"),
                        Some(t("app.prefs.languageDesc")),
                        lang_btn.into_any_element(),
                    ))
                    .child(scale_row)
                    .child(row(
                        t("menu.file.openRecent"),
                        Some(tf(
                            "app.prefs.recentCount",
                            &[("count", &settings.recent.len().to_string())],
                        )),
                        clear_recent.into_any_element(),
                    ))
                    .into_any_element()
            }
            PrefsTab::Editor => {
                let layout = settings.layout;
                let layout_btn = Button::new("pref-layout")
                    .outline()
                    .small()
                    .dropdown_caret(true)
                    .label(Command::Layout(layout).label())
                    .dropdown_menu(move |menu, _, _| {
                        LAYOUTS.iter().fold(menu, |m, (own, _)| {
                            let cmd = Command::Layout(*own);
                            m.menu_with_check(cmd.label(), *own == layout, Box::new(Run(cmd)))
                        })
                    });
                let current_preset = settings.preset();
                let preset_label = t(current_preset.unwrap_or("readingPreset.custom"));
                let this = cx.weak_entity();
                let preset_btn = Button::new("pref-preset")
                    .outline()
                    .small()
                    .dropdown_caret(true)
                    .label(preset_label)
                    .dropdown_menu(move |mut menu, _, _| {
                        for (name, _) in presets() {
                            let this = this.clone();
                            let item = PopupMenuItem::new(t(name))
                                .checked(current_preset == Some(name));
                            menu = menu.item(item.on_click(move |_, window, cx| {
                                let _ = this.update(cx, |this, cx| {
                                    this.set(window, cx, |s| s.use_preset(Some(name)));
                                });
                            }));
                        }
                        let this = this.clone();
                        menu.separator().item(
                            PopupMenuItem::new(t("readingPreset.custom"))
                                .checked(current_preset.is_none())
                                .on_click(move |_, window, cx| {
                                    let _ = this.update(cx, |this, cx| {
                                        this.set(window, cx, |s| s.use_preset(None));
                                    });
                                }),
                        )
                    });
                let stepper = |id: &'static str, name: &str, value: String, step: f32, field: fn(&mut crate::settings::Typography) -> &mut f32| {
                    let named = |key| tf(key, &[("name", &t(name))]);
                    h_flex()
                        .gap_1()
                        .child(icon_button((id, 0usize), "minus", named("app.panel.less")).xsmall().on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.set(window, cx, |s| {
                                    let v = field(&mut s.typography);
                                    *v = ((*v - step) * 10.).round() / 10.;
                                });
                            }),
                        ))
                        .child(div().w(px(44.)).text_center().text_xs().child(value))
                        .child(icon_button((id, 1usize), "plus", named("app.panel.more")).xsmall().on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.set(window, cx, |s| {
                                    let v = field(&mut s.typography);
                                    *v = ((*v + step) * 10.).round() / 10.;
                                });
                            }),
                        ))
                        .into_any_element()
                };
                let tval = &settings.typography;
                v_flex()
                    .gap_1()
                    .child(section_title(t("preferences.categories.editor")))
                    .child(row(t("readingPreset.title"), None, preset_btn.into_any_element()))
                    .child(row(t("app.view.layout"), None, layout_btn.into_any_element()))
                    .child(row(t("app.panel.size"), None, stepper("p-size", "app.panel.size", format!("{:.0}", tval.size), 1., |t| &mut t.size)))
                    .child(row(t("app.panel.lineHeight"), None, stepper("p-lh", "app.panel.lineHeight", format!("{:.1}", tval.line_height), 0.1, |t| &mut t.line_height)))
                    .child(row(t("readingPreset.paragraphSpacing"), None, stepper("p-para", "readingPreset.paragraphSpacing", format!("{:.1}", tval.paragraph), 0.1, |t| &mut t.paragraph)))
                    .child(row(t("app.panel.width"), None, stepper("p-width", "app.panel.width", format!("{:.0}", tval.width), 20., |t| &mut t.width)))
                    .child(row(t("readingPreset.pageMargin"), None, stepper("p-margin", "readingPreset.pageMargin", format!("{:.0}", tval.margin), 4., |t| &mut t.margin)))
                    .child(row(t("app.panel.codeSize"), None, stepper("p-code", "app.panel.codeSize", format!("{:.0}", tval.code_size), 1., |t| &mut t.code_size)))
                    .child(row(
                        t("statusBar.viewLineNumbers"),
                        None,
                        Switch::new("pref-ln")
                            .small()
                            .checked(settings.line_numbers)
                            .on_click(cx.listener(|this, on: &bool, window, cx| {
                                let on = *on;
                                this.set(window, cx, |s| s.line_numbers = on);
                            }))
                            .into_any_element(),
                    ))
                    .child(row(
                        t("statusBar.viewWrap"),
                        None,
                        Switch::new("pref-wrap")
                            .small()
                            .checked(settings.wrap)
                            .on_click(cx.listener(|this, on: &bool, window, cx| {
                                let on = *on;
                                this.set(window, cx, |s| s.wrap = on);
                            }))
                            .into_any_element(),
                    ))
                    .child(row(
                        t("app.view.guides"),
                        None,
                        Switch::new("pref-guides")
                            .small()
                            .checked(settings.line_guides)
                            .on_click(cx.listener(|this, on: &bool, window, cx| {
                                let on = *on;
                                this.set(window, cx, |s| s.line_guides = on);
                            }))
                            .into_any_element(),
                    ))
                    .child(row(
                        t("app.prefs.autoPairs"),
                        Some(t("app.prefs.autoPairsDesc")),
                        Switch::new("pref-autopairs")
                            .small()
                            .checked(settings.auto_pairs)
                            .on_click(cx.listener(|this, on: &bool, window, cx| {
                                let on = *on;
                                this.set(window, cx, |s| s.auto_pairs = on);
                            }))
                            .into_any_element(),
                    ))
                    .child(row(
                        t("app.prefs.quickInsert"),
                        Some(t("app.prefs.quickInsertDesc")),
                        Switch::new("pref-quick")
                            .small()
                            .checked(settings.quick_insert)
                            .on_click(cx.listener(|this, on: &bool, window, cx| {
                                let on = *on;
                                this.set(window, cx, |s| s.quick_insert = on);
                            }))
                            .into_any_element(),
                    ))
                    .into_any_element()
            }
            PrefsTab::Theme => {
                let own = Self::own_themes().enumerate().map(|(index, (id, name))| {
                    let label = tf("app.theme.remove", &[("name", &name)]);
                    let forget = crate::chrome::mini_button(("forget-theme", index), "x", label);
                    let forget = forget.on_click(cx.listener(move |this, _, window, cx| this.remove_theme(&id, window, cx)));
                    h_flex().gap_1().pl_2().rounded_md().bg(colors.muted).text_sm().child(name).child(forget)
                });
                let own: Vec<_> = own.collect();
                let list = |id, label: SharedString, part, cx: &mut Context<Self>| {
                    let button = Button::new(id).outline().small().dropdown_caret(true).label(label);
                    self.theme_control(id, button, part, cx).into_any_element()
                };
                let named = |own: &Option<String>, name: &str, same| match own {
                    Some(_) => SharedString::from(name.to_owned()),
                    None => t(same),
                };
                let ui_btn = list("pref-ui-theme", self.chosen.interface.name.clone().into(), Part::Interface, cx);
                let doc_label = named(&settings.document_theme, &self.chosen.document.name, "app.theme.sameInterface");
                let doc_btn = list("pref-doc-theme", doc_label, Part::Document, cx);
                let code_label = named(&settings.code_theme, &self.chosen.code.name, "app.theme.sameDocument");
                let code_btn = list("pref-code-theme", code_label, Part::Code, cx);
                v_flex()
                    .gap_1()
                    .child(section_title(t("preferences.categories.appearance")))
                    .child(row(
                        t("app.theme.system"),
                        None,
                        Switch::new("pref-follow")
                            .small()
                            .checked(settings.follow_system)
                            .on_click(cx.listener(|this, on: &bool, window, cx| {
                                let on = *on;
                                this.set(window, cx, |s| s.follow_system = on);
                            }))
                            .into_any_element(),
                    ))
                    .child(row(t("app.theme.interface"), None, ui_btn))
                    .child(row(t("app.theme.document"), None, doc_btn))
                    .child(row(t("app.theme.code"), None, code_btn))
                    .child(row(
                        t("app.theme.own"),
                        Some(t("app.theme.ownDesc")),
                        Button::new("import-theme")
                            .outline()
                            .small()
                            .label(t("app.theme.import"))
                            .on_click(cx.listener(|this, _, window, cx| this.choose_theme(window, cx)))
                            .into_any_element(),
                    ))
                    .child(h_flex().flex_wrap().gap_2().py_1().children(own))
                    .child(
                        div()
                            .pt_3()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(t("app.prefs.themeNote")),
                    )
                    .into_any_element()
            }
            PrefsTab::Logs => v_flex()
                .gap_1()
                .child(section_title(t("logAnalysis.title")))
                .child(row(
                    t("app.prefs.autoLog"),
                    Some(t("app.prefs.autoLogDesc")),
                    Switch::new("pref-auto-log")
                        .small()
                        .checked(settings.auto_log_analysis)
                        .on_click(cx.listener(|this, on: &bool, window, cx| {
                            let on = *on;
                            this.set(window, cx, |s| s.auto_log_analysis = on);
                        }))
                        .into_any_element(),
                ))
                .into_any_element(),
            PrefsTab::Spelling => {
                let known = spell::languages();
                let mut names = vec![t("app.view.systemLanguage")];
                names.extend(known.iter().map(|tag| SharedString::from(tag.clone())));
                let chosen = settings.spelling_language.as_ref();
                let chosen = chosen.and_then(|own| known.iter().position(|tag| tag == own));
                let menu = Self::choice("spell-language", names, chosen.map_or(0, |at| at + 1), |settings, index| {
                    let known = index.checked_sub(1).and_then(|at| spell::languages().get(at));
                    settings.spelling_language = known.cloned();
                }, cx);
                let missing = settings.spelling && spell::language(settings).is_none();
                let words = settings.words.iter().enumerate().map(|(index, word)| {
                    let label = tf("app.spelling.forget", &[("word", word)]);
                    h_flex()
                        .gap_1()
                        .pl_2()
                        .rounded_md()
                        .bg(colors.muted)
                        .text_sm()
                        .child(word.clone())
                        .child(crate::chrome::mini_button(("forget", index), "x", label).on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.set(window, cx, |settings| {
                                    if index < settings.words.len() {
                                        settings.words.remove(index);
                                    }
                                });
                            }),
                        ))
                });
                let words: Vec<_> = words.collect();
                let quiet = |key: &str| div().py_2().text_xs().text_color(colors.muted_foreground).child(t(key));
                v_flex()
                    .gap_1()
                    .child(section_title(t("app.spelling.title")))
                    .child(row(
                        t("app.spelling.on"),
                        Some(t("app.spelling.onDesc")),
                        Self::toggle("spell-on", settings.spelling, |s| &mut s.spelling, cx),
                    ))
                    .child(row(t("app.spelling.language"), Some(t("app.spelling.languageDesc")), menu))
                    .when(missing, |page| {
                        page.child(div().py_2().text_xs().text_color(colors.danger).child(t("app.spelling.missing")))
                    })
                    .child(row(
                        t("app.spelling.hidden"),
                        None,
                        Self::toggle("spell-hidden", settings.spelling_hidden, |s| &mut s.spelling_hidden, cx),
                    ))
                    .child(div().pt_4().text_sm().font_weight(FontWeight::MEDIUM).child(t("app.spelling.words")))
                    .child(quiet("app.spelling.wordsDesc"))
                    .child(h_flex().flex_wrap().gap_2().children(words))
                    .into_any_element()
            }
            PrefsTab::Privacy => {
                let server = self.server.as_ref().map(|(input, _)| input.clone());
                let wrong = server.as_ref().is_some_and(|input| valid_server(&input.read(cx).value()).is_none());
                let field = server.map(|input| {
                    let label = t("app.privacy.server");
                    div().w(px(250.)).child(Input::new(&input).small().aria_label(label)).into_any_element()
                });
                v_flex()
                    .gap_1()
                    .child(section_title(t("app.privacy.title")))
                    .child(div().pb_2().text_xs().text_color(colors.muted_foreground).child(t("app.privacy.desc")))
                    .child(row(
                        t("app.privacy.images"),
                        Some(t("app.privacy.imagesDesc")),
                        Self::toggle("net-images", settings.remote_images, |s| &mut s.remote_images, cx),
                    ))
                    .child(row(
                        t("app.privacy.plantuml"),
                        Some(t("app.privacy.plantumlDesc")),
                        Self::toggle("net-plantuml", settings.plantuml_online, |s| &mut s.plantuml_online, cx),
                    ))
                    .children(field.map(|field| row(t("app.privacy.server"), None, field)))
                    .when(wrong, |page| {
                        page.child(div().text_xs().text_color(colors.danger).child(t("app.privacy.serverWrong")))
                    })
                    .into_any_element()
            }
            PrefsTab::Safety => {
                let delay = settings.auto_save_delay;
                let named = |key| tf(key, &[("name", &t("app.prefs.autoSave"))]);
                let delay_ctl = h_flex()
                    .gap_1()
                    .child(
                        icon_button("as-less", "minus", named("app.panel.less"))
                            .xsmall()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.set(window, cx, |s| {
                                    s.auto_save_delay = s.auto_save_delay.saturating_sub(1).max(1)
                                });
                            })),
                    )
                    .child(
                        div()
                            .w(px(48.))
                            .text_center()
                            .text_xs()
                            .child(format!("{delay} s")),
                    )
                    .child(
                        icon_button("as-more", "plus", named("app.panel.more"))
                            .xsmall()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.set(window, cx, |s| {
                                    s.auto_save_delay = (s.auto_save_delay + 1).min(120)
                                });
                            })),
                    );
                v_flex()
                    .gap_1()
                    .child(section_title(t("app.prefs.safety")))
                    .child(row(
                        t("app.prefs.autoSave"),
                        Some(t("app.prefs.autoSaveDesc")),
                        Switch::new("pref-autosave")
                            .small()
                            .checked(settings.auto_save)
                            .on_click(cx.listener(|this, on: &bool, window, cx| {
                                let on = *on;
                                this.set(window, cx, |s| s.auto_save = on);
                            }))
                            .into_any_element(),
                    ))
                    .child(row(
                        t("app.prefs.autoSaveDelay"),
                        Some(t("app.prefs.autoSaveDelayDesc")),
                        delay_ctl.into_any_element(),
                    ))
                    .into_any_element()
            }
            PrefsTab::Updates => self.render_updates(cx),
            PrefsTab::Associations => {
                use crate::associations::{EXTENSIONS, State};
                let unavailable = self.associations[0] == State::Unavailable;
                let selected_count = self
                    .assoc_selected
                    .iter()
                    .enumerate()
                    .filter(|&(index, &on)| on && self.associations[index] == State::NotRegistered)
                    .count();
                let controls = EXTENSIONS.into_iter().zip(self.associations).enumerate().map(
                    |(index, (extension, status))| {
                        let (label, tone) = match status {
                            State::Unavailable => (t("app.associations.unavailable"), colors.muted_foreground),
                            State::NotRegistered => (t("app.associations.unlisted"), colors.muted_foreground),
                            State::Listed => (t("app.associations.listed"), colors.popover_foreground),
                            State::Default => (t("app.associations.default"), colors.popover_foreground),
                        };
                        let control: AnyElement = match status {
                            State::NotRegistered => Checkbox::new(("assoc-check", index))
                                .checked(self.assoc_selected[index])
                                .accessibility_label(extension)
                                .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                    this.assoc_selected[index] = *checked;
                                    cx.notify();
                                }))
                                .into_any_element(),
                            State::Default => icon("check")
                                .small()
                                .text_color(colors.primary)
                                .into_any_element(),
                            State::Listed => icon("external-link")
                                .small()
                                .text_color(colors.primary)
                                .into_any_element(),
                            State::Unavailable => div().into_any_element(),
                        };
                        h_flex()
                            .w_full()
                            .py_2()
                            .gap_3()
                            .items_center()
                            .border_b_1()
                            .border_color(colors.border.opacity(0.5))
                            .when(!unavailable, |row| {
                                row.child(
                                    div()
                                        .w(px(22.))
                                        .flex_shrink_0()
                                        .flex()
                                        .justify_center()
                                        .child(control),
                                )
                            })
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(extension),
                                    )
                                    .child(div().text_xs().text_color(tone).child(label)),
                            )
                    },
                );
                let apply_btn = {
                    let btn = Button::new("apply-associations")
                        .small()
                        .disabled(unavailable || selected_count == 0)
                        .label(Command::ApplyFileTypes.label())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.run(&Run(Command::ApplyFileTypes), window, cx);
                        }));
                    if selected_count > 0 && !unavailable {
                        btn.primary()
                    } else {
                        btn.outline()
                    }
                };
                v_flex()
                    .gap_2()
                    .child(section_title(t("app.associations.title")))
                    .child(
                        div()
                            .text_sm()
                            .text_color(colors.muted_foreground)
                            .child(t("app.associations.instructions")),
                    )
                    .when(unavailable, |page| {
                        page.child(
                            div()
                                .p_2()
                                .rounded_md()
                                .bg(colors.muted)
                                .text_sm()
                                .child(t("app.associations.portable")),
                        )
                    })
                    .when(self.association_error, |page| {
                        page.child(
                            div()
                                .p_2()
                                .rounded_md()
                                .bg(colors.danger.opacity(0.12))
                                .text_sm()
                                .text_color(colors.danger)
                                .child(t("app.associations.error")),
                        )
                    })
                    .when_some(self.assoc_notice.clone(), |page, notice| {
                        page.child(
                            div()
                                .p_2()
                                .rounded_md()
                                .bg(colors.primary.opacity(0.12))
                                .text_sm()
                                .child(notice),
                        )
                    })
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .child(apply_btn)
                            .child(
                                Button::new("open-default-apps")
                                    .outline()
                                    .small()
                                    .label(Command::OpenDefaultApps.label())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run(&Run(Command::OpenDefaultApps), window, cx);
                                    })),
                            )
                            .child(
                                icon_button(
                                    "refresh-associations",
                                    "refresh-cw",
                                    Command::RefreshFileTypes.label(),
                                )
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.run(&Run(Command::RefreshFileTypes), window, cx);
                                })),
                            ),
                    )
                    .children(controls)
                    .into_any_element()
            }
            PrefsTab::Shortcuts => {
                let rows = commands::shortcuts().into_iter().map(|(cmd, key)| {
                    h_flex()
                        .w_full()
                        .py_1()
                        .border_b_1()
                        .border_color(colors.border.opacity(0.5))
                        .text_xs()
                        .child(div().flex_1().child(cmd.label()))
                        .child(
                            div()
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .bg(colors.muted)
                                .text_color(colors.muted_foreground)
                                .child(key.to_uppercase()),
                        )
                });
                v_flex()
                    .gap_1()
                    .child(section_title(t("preferences.categories.keybindings")))
                    .children(rows)
                    .into_any_element()
            }
        }
    }
}

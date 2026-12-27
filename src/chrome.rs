//! What surrounds the document: title bar, tabs, status bar and path bar.
use crate::commands::{Command, Output, Run, menus};
use crate::document::Kind;
use crate::i18n::{t, tf};
use crate::session::Mode;
use crate::settings::{LAYOUTS, Layout};
use crate::theme;
use crate::workspace::{Tab, Workspace};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, Menu, MouseButton,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_component::{
    ActiveTheme, Disableable, GlobalState, Icon, Selectable, Sizable, TitleBar, h_flex, v_flex,
};
use std::path::Path;

/// Below this width the menus fold and the side panels cover the page.
pub const NARROW: f32 = 900.;
/// Below this width the title bar keeps only icons.
const COMPACT: f32 = 1180.;

pub fn icon(name: &str) -> Icon {
    Icon::empty().path(format!("icons/{name}.svg"))
}

/// A button with only an icon; `label` is its tooltip and what a screen reader says.
pub fn icon_button(id: impl Into<gpui::ElementId>, name: &str, label: SharedString) -> Button {
    let button = Button::new(id)
        .ghost()
        .small()
        .compact()
        .child(icon(name).size_4());
    button.tooltip(label.clone()).accessibility_label(label)
}

/// The same for the tight places: rows of a list and of numbers.
pub fn mini_button(id: impl Into<gpui::ElementId>, name: &str, label: SharedString) -> Button {
    let button = Button::new(id)
        .ghost()
        .xsmall()
        .compact()
        .child(icon(name).size_3p5());
    button.tooltip(label.clone()).accessibility_label(label)
}

/// An icon button for a command, with its shortcut in the tooltip.
pub fn tool(id: &'static str, name: &str, command: Command) -> Button {
    with_command(icon_button(id, name, command.label()), command)
}

fn with_command(button: Button, command: Command) -> Button {
    button
        .tooltip_with_action(command.label(), &Run(command), None)
        .on_click(move |_, window, cx| window.dispatch_action(Box::new(Run(command)), cx))
}

pub fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Markdown => "file-text",
        Kind::Text => "file",
        Kind::Log => "scroll-text",
        Kind::Configuration => "file-cog",
    }
}

/// Light and dark themes as two groups of one menu.
pub fn theme_menu(
    menu: PopupMenu,
    first: Command,
    first_checked: bool,
    current: Option<&str>,
    code: bool,
    of: fn(usize) -> Command,
) -> PopupMenu {
    let mut menu = menu
        .scrollable(true)
        .max_h(px(480.))
        .menu_with_check(first.label(), first_checked, Box::new(Run(first)))
        .separator();
    for (dark, label) in [
        (false, "menu.theme.lightThemes"),
        (true, "menu.theme.darkThemes"),
    ] {
        menu = menu.label(t(label));
        for (index, theme) in theme::all().iter().enumerate() {
            if theme.dark == dark && (code || theme.is_complete()) {
                let checked = current == Some(theme.id.as_str());
                let action = Box::new(Run(of(index)));
                menu = menu.menu_with_check(theme.name.clone(), checked, action);
            }
        }
    }
    menu
}

impl Workspace {
    /// Rebuilds the menus when something they show changed.
    fn sync_menus(&mut self, folded: bool, cx: &mut Context<Self>) {
        let tab = self.tab();
        let state = format!(
            "{folded}{:?}{:?}{:?}{:?}{}{}",
            self.settings,
            self.look.interface.id,
            tab.map(|tab| (tab.mode, tab.document.crlf, tab.is_visual())),
            self.overlay,
            self.nav_back.is_empty(),
            self.nav_forward.is_empty(),
        );
        if self.menu_state != state {
            self.menu_state = state;
            let menus = menus(self, folded).into_iter().map(Menu::owned).collect();
            GlobalState::global_mut(cx).set_app_menus(menus);
            self.menu_bar.update(cx, |bar, cx| bar.reload(cx));
        }
    }

    pub fn render_title_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let width = f32::from(window.viewport_size().width);
        let (narrow, compact) = (width < NARROW, width < COMPACT);
        self.sync_menus(compact, cx);
        let colors = cx.theme().colors;
        let tab = self.tab();
        let some = tab.is_some();
        let name = tab
            .map(|tab| tab.document.name())
            .unwrap_or("Markdown Rust".into());
        let mode = tab.map(|tab| tab.mode);
        let visual = tab.is_some_and(Tab::is_visual);
        let segment = |id, name, own: Mode| {
            let (command, on) = (Command::Mode(own), mode == Some(own));
            let button = Button::new(id).ghost().small().compact().icon(icon(name));
            button
                .when(!compact, |button| button.label(command.label()))
                .accessibility_label(command.label())
                .when(compact, |button| button.tooltip(command.label()))
                .toggled(on)
                .selected(on)
                .when(on, |button| button.bg(colors.primary.opacity(0.18)))
                .disabled(!some || (own == Mode::Editing && !visual))
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(Run(command)), cx);
                })
        };
        let segments = h_flex()
            .id("mode")
            .role(Role::Group)
            .aria_label(t("toolbar.viewMode"))
            .p(px(1.))
            .gap(px(1.))
            .border_1()
            .border_color(colors.border)
            .rounded_md()
            .child(segment("reading", "book-open", Mode::Reading))
            .child(segment("editing", "pencil", Mode::Editing))
            .child(segment("source", "code-xml", Mode::Source))
            .child(segment("logs", "scroll-text", Mode::LogAnalysis));
        let (follow, theme_id) = (self.settings.follow_system, self.look.interface.id.as_str());
        let themes =
            icon_button("theme", "palette", t("toolbar.theme")).dropdown_menu(move |menu, _, _| {
                let first = Command::FollowSystem;
                theme_menu(
                    menu,
                    first,
                    follow,
                    Some(theme_id),
                    false,
                    Command::InterfaceTheme,
                )
            });
        let panel = self.shows(Command::Panel);
        let outline = self.shows(Command::Sidebar);
        let left = h_flex()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .child(div().flex_shrink_0().h_full().child(self.menu_bar.clone()))
            .child(tool("outline", "panel-left", Command::Sidebar).toggled(outline))
            .child(tool("new", "file-plus", Command::NewTab))
            .child(tool("open", "folder-open", Command::Open))
            .child(tool("save", "save", Command::Save).disabled(!some))
            .when(!narrow, |bar| {
                bar.child(tool("print", "printer", Command::Export(Output::Print)).disabled(!some))
                    .child(
                        tool("nav-back", "arrow-left", Command::GoBack)
                            .disabled(self.nav_back.is_empty()),
                    )
                    .child(
                        tool("nav-forward", "arrow-right", Command::GoForward)
                            .disabled(self.nav_forward.is_empty()),
                    )
            });
        let right = h_flex()
            .flex_1()
            .min_w_0()
            .justify_end()
            .gap(px(4.))
            .pr_2()
            .when(!narrow, |bar| {
                bar.child(
                    with_command(
                        match compact {
                            true => icon_button("copy-all", "copy", Command::CopyAll.label()),
                            false => Button::new("copy-all")
                                .ghost()
                                .small()
                                .icon(icon("copy"))
                                .label(Command::CopyAll.label()),
                        },
                        Command::CopyAll,
                    )
                    .disabled(!some),
                )
            })
            .child(segments)
            .child(themes)
            .child(tool("prefs", "settings", Command::Preferences))
            .child(with_command(
                Button::new("panel")
                    .ghost()
                    .small()
                    .compact()
                    .accessibility_label(Command::Panel.label())
                    // The letter of 1.3.0, which stands for text formatting.
                    .child(
                        div()
                            .px_0p5()
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                            .child("A"),
                    )
                    .toggled(panel),
                Command::Panel,
            ));
        TitleBar::new().pl(px(6.)).child(
            h_flex()
                .size_full()
                .gap_2()
                .child(left)
                .when(width >= 720., |bar| {
                    bar.child(
                        div()
                            .flex_shrink_1()
                            .max_w(px(300.))
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(name),
                    )
                })
                .child(right),
        )
    }

    /// The folder that tells two open files with the same name apart.
    fn folder_hint(&self, index: usize) -> Option<String> {
        let tab = &self.tabs[index];
        let name = tab.document.name();
        let same = |tab: &Tab| tab.document.name() == name;
        if self.tabs.iter().filter(|tab| same(tab)).count() < 2 {
            return None;
        }
        Some(tab.folder().file_name()?.to_string_lossy().into_owned())
    }

    fn tab_menu(
        &self,
        index: usize,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu) -> PopupMenu + use<> {
        let this = cx.weak_entity();
        let id = self.tabs[index].id;
        let path = self.tabs[index].document.path.clone();
        let ids = |keep: &dyn Fn(&Tab) -> bool| -> Vec<u64> {
            self.tabs
                .iter()
                .filter(|tab| keep(tab))
                .map(|tab| tab.id)
                .collect()
        };
        let groups = [
            ("contextMenu.tabs.close", vec![id]),
            ("contextMenu.tabs.closeOthers", ids(&|tab| tab.id != id)),
            ("contextMenu.tabs.closeSavedTabs", ids(&|tab| !tab.dirty)),
            ("contextMenu.tabs.closeAllTabs", ids(&|_| true)),
        ];
        move |mut menu| {
            for (label, ids) in groups.clone() {
                let (this, none) = (this.clone(), ids.is_empty());
                let close = PopupMenuItem::new(t(label)).disabled(none);
                menu = menu.item(close.on_click(move |_, window, cx| {
                    let _ = this.update(cx, |this, cx| this.close_tabs(ids.clone(), window, cx));
                }));
            }
            let Some(path) = path.clone() else {
                return menu;
            };
            let shown = path.clone();
            let copy = PopupMenuItem::new(t("contextMenu.tabs.copyPath"));
            let show = PopupMenuItem::new(t("contextMenu.tabs.showInFolder"));
            menu.separator()
                .item(copy.on_click(move |_, _, cx| {
                    let text = path.display().to_string();
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                }))
                .item(show.on_click(move |_, _, cx| cx.reveal_path(&shown)))
        }
    }

    pub fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = cx.theme().colors;
        let count = self.tabs.len();
        let tabs = (0..count).map(|index| {
            let tab = &self.tabs[index];
            let (id, active) = (tab.id, index == self.active);
            let name = tab.document.name();
            let spoken = match tab.dirty {
                true => tf("app.tabs.unsaved", &[("name", &name)]),
                false => name.clone().into(),
            };
            let menu = self.tab_menu(index, cx);
            let close = tf("app.tabs.close", &[("name", &name)]);
            let close = mini_button(("close-tab", id), "x", close).on_click(cx.listener(
                move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.close_tab(id, window, cx);
                },
            ));
            h_flex()
                .id(("tab", id))
                .group("tab")
                .role(Role::Tab)
                .aria_label(spoken)
                .aria_selected(active)
                .aria_position_in_set(index + 1)
                .aria_size_of_set(count)
                .relative()
                .flex_shrink_0()
                .h_full()
                .gap_1p5()
                .pl_3()
                .pr_1p5()
                .text_sm()
                .cursor_pointer()
                .text_color(if active {
                    colors.foreground
                } else {
                    colors.muted_foreground
                })
                .hover(|tab| tab.bg(colors.accent))
                .child(
                    icon(kind_icon(tab.document.kind()))
                        .small()
                        .text_color(if active {
                            colors.primary
                        } else {
                            colors.muted_foreground
                        }),
                )
                .child(div().max_w(px(220.)).truncate().child(name))
                .children(self.folder_hint(index).map(|folder| {
                    div()
                        .max_w(px(120.))
                        .truncate()
                        .text_xs()
                        .opacity(0.8)
                        .child(folder)
                }))
                .child(
                    // The dot of unsaved text gives its place to the close button under the pointer.
                    div()
                        .relative()
                        .size_5()
                        .when(tab.dirty, |place| {
                            place.child(
                                h_flex()
                                    .absolute()
                                    .inset_0()
                                    .justify_center()
                                    .group_hover("tab", |dot| dot.opacity(0.))
                                    .child(div().size_2().rounded_full().bg(colors.primary)),
                            )
                        })
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .when(tab.dirty || !active, |close| close.opacity(0.))
                                .group_hover("tab", |close| close.opacity(1.))
                                .child(close),
                        ),
                )
                .when(active, |tab| {
                    let line = div().absolute().left_0().right_0().bottom_0().h(px(2.));
                    tab.child(line.bg(colors.primary))
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(index) = this.position(id) {
                        this.activate(index, window, cx);
                    }
                }))
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(move |this, _, window, cx| this.close_tab(id, window, cx)),
                )
                .context_menu(move |popup, _, _| menu(popup))
        });
        h_flex()
            .flex_shrink_0()
            .h(px(32.))
            .bg(colors.title_bar)
            .border_b_1()
            .border_color(colors.border)
            .child(
                h_flex()
                    .id("tabs")
                    .role(Role::TabList)
                    .h_full()
                    .min_w_0()
                    .overflow_x_scroll()
                    .track_scroll(&self.tab_scroll)
                    .children(tabs),
            )
            .child(div().px_1().child(tool("new-tab", "plus", Command::NewTab)))
    }

    pub fn render_status(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let tab = self.tab()?;
        let colors = cx.theme().colors;
        let narrow = self.narrow;
        let count = |key, value: usize| tf(key, &[("count", &value.to_string())]);
        let (state, dot) = if tab.dirty {
            (t("statusBar.unsaved"), colors.primary)
        } else {
            (t("statusBar.saved"), gpui::transparent_black())
        };
        let format = t(match tab.document.kind() {
            Kind::Markdown => "statusBar.formatMarkdown",
            Kind::Text => "statusBar.formatPlainText",
            Kind::Log => "statusBar.formatLog",
            Kind::Configuration => "statusBar.formatConfig",
        });
        let ending = if tab.document.crlf { "CRLF" } else { "LF" };
        let format = format!("{format} · {} · {ending}", tab.document.encoding());
        let settings = self.settings.clone();
        let options = [
            (Command::LineGuides, settings.line_guides),
            (Command::LineNumbers, settings.line_numbers),
            (Command::WrapLines, settings.wrap),
        ];
        let view = icon_button("view-options", "eye", t("statusBar.viewOptions")).xsmall();
        let view = view.dropdown_menu(move |menu, _, _| {
            options.iter().fold(menu, |menu, (command, on)| {
                menu.menu_with_check(command.label(), *on, Box::new(Run(*command)))
            })
        });
        let layout = settings.layout;
        let label = Command::Layout(layout).label();
        let layouts = Button::new("layout")
            .ghost()
            .xsmall()
            .accessibility_label(format!("{}: {label}", t("app.view.layout")))
            .tooltip(t("app.view.layout"))
            .label(label)
            .dropdown_menu(move |menu, _, _| {
                LAYOUTS.iter().fold(menu, |menu, (own, _)| {
                    let command = Command::Layout(*own);
                    menu.menu_with_check(command.label(), *own == layout, Box::new(Run(command)))
                })
            });
        let analysis = &tab.analysis;
        let bar = h_flex()
            .id("status")
            .flex_shrink_0()
            .h(px(26.))
            .px_3()
            .gap_4()
            .overflow_hidden()
            .whitespace_nowrap()
            .bg(colors.title_bar)
            .border_t_1()
            .border_color(colors.border)
            .text_xs()
            .child(
                h_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .size(px(9.))
                            .rounded_full()
                            .border_1()
                            .border_color(if tab.dirty {
                                dot
                            } else {
                                colors.muted_foreground
                            })
                            .bg(dot),
                    )
                    .child(state),
            )
            .child(Command::Mode(tab.mode).label())
            .when(!narrow, |bar| bar.child(format))
            .child(
                div()
                    .id("message")
                    .role(Role::Status)
                    .aria_label(self.message.clone())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(colors.muted_foreground)
                    .child(self.message.clone()),
            )
            .child(count("statusBar.lines", analysis.lines))
            .when(!narrow, |bar| {
                bar.child(count("statusBar.characters", analysis.characters))
            })
            .child(count("app.status.words", analysis.words))
            .child(
                h_flex()
                    .gap_1()
                    .child(view)
                    .child(tool("focus-reading", "book-open-text", Command::FocusReading).xsmall())
                    .child(layouts),
            );
        Some(bar.into_any_element())
    }

    /// The place of the file, as in the address bar of the Explorer.
    pub fn render_path(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let path = self.tab()?.document.path.clone()?;
        let colors = cx.theme().colors;
        let mut parts: Vec<String> = Vec::new();
        for part in path.components() {
            match part {
                std::path::Component::RootDir => {}
                part => parts.push(part.as_os_str().to_string_lossy().into_owned()),
            }
        }
        let last = parts.len().saturating_sub(1);
        let row = parts.into_iter().enumerate().map(|(index, part)| {
            h_flex()
                .min_w_0()
                .when(index == last, |part| part.flex_shrink_0())
                .gap_1()
                .when(index > 0, |part| part.child(icon("chevron-right").xsmall()))
                .child(
                    div()
                        .truncate()
                        .when(index == last, |part| part.text_color(colors.foreground))
                        .child(part),
                )
        });
        let shown = path.display().to_string();
        let bar = h_flex()
            .id("path")
            .role(Role::Group)
            .aria_label(shown)
            .flex_shrink_0()
            .h(px(24.))
            .px_3()
            .gap_1()
            .overflow_hidden()
            .bg(colors.title_bar)
            .border_t_1()
            .border_color(colors.border)
            .text_xs()
            .text_color(colors.muted_foreground)
            .children(row);
        Some(bar.into_any_element())
    }

    /// The file on the disk is not the one that was read.
    pub fn render_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let missing = self.tab().filter(|tab| tab.changed_on_disk)?.missing.is_some();
        let text = t(if missing { "app.disk.missing" } else { "app.disk.changed" });
        let colors = cx.theme().colors;
        let banner = h_flex()
            .id("disk")
            .role(Role::Alert)
            .aria_label(text.clone())
            .flex_shrink_0()
            .gap_2()
            .px_3()
            .py_1p5()
            .text_sm()
            .bg(colors.background.blend(colors.warning.opacity(0.15)))
            .border_b_1()
            .border_color(colors.border)
            .child(icon("info").small())
            .child(div().flex_1().child(text));
        if missing {
            return Some(banner.into_any_element());
        }
        let banner = banner
            .child(
                Button::new("compare")
                    .small()
                    .label(t("app.disk.compare"))
                    .on_click(cx.listener(|this, _, window, cx| this.open_comparison(window, cx))),
            )
            .child(
                Button::new("reload")
                    .small()
                    .label(t("app.disk.reload"))
                    .on_click(cx.listener(|this, _, window, cx| this.reload(window, cx))),
            )
            .child(
                Button::new("keep")
                    .small()
                    .label(t("app.disk.keep"))
                    .on_click(cx.listener(|this, _, window, cx| this.keep_mine(window, cx))),
            );
        Some(banner.into_any_element())
    }

    /// Progress, text size and the way out while everything else is hidden.
    pub fn render_focus_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let tab = self.tab().filter(|_| self.focus_reading)?;
        let colors = cx.theme().colors;
        let progress = tab.progress();
        let percent = tf("app.status.progress", &[("percent", &progress.to_string())]);
        let size = |name: SharedString, id, icon, step: f32| {
            icon_button(id, icon, name).on_click(cx.listener(move |this, _, window, cx| {
                this.set(window, cx, |settings| settings.typography.size += step);
            }))
        };
        let label = t("app.panel.size");
        let named = |key| tf(key, &[("name", &label)]);
        let bar = v_flex()
            .id("focus-bar")
            .flex_shrink_0()
            .bg(colors.title_bar)
            .child(
                div()
                    .h(px(2.))
                    .w(gpui::relative(progress as f32 / 100.))
                    .bg(colors.primary),
            )
            .child(
                h_flex()
                    .h(px(34.))
                    .px_3()
                    .gap_1()
                    .text_xs()
                    .child(div().flex_1().child(percent))
                    .child(size(named("app.panel.less"), "smaller", "minus", -1.))
                    .child(size(named("app.panel.more"), "larger", "plus", 1.))
                    .child(
                        icon_button("leave-focus", "x", t("focusReading.exit")).on_click(
                            cx.listener(|this, _, window, cx| this.leave_focus(window, cx)),
                        ),
                    ),
            );
        Some(bar.into_any_element())
    }

    pub fn render_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let recent = self
            .settings
            .recent
            .iter()
            .take(8)
            .enumerate()
            .map(|(index, path)| {
                let name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let folder = path.parent().unwrap_or(Path::new("")).display().to_string();
                let command = Command::OpenRecent(index);
                h_flex()
                    .id(("recent", index))
                    .role(Role::Button)
                    .aria_label(path.display().to_string())
                    .tab_index(0)
                    .w_full()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|row| row.bg(colors.accent))
                    .focus_visible(|row| row.bg(colors.accent))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(Run(command)), cx)
                    })
                    .child(
                        icon("file-text")
                            .small()
                            .text_color(colors.muted_foreground),
                    )
                    .child(div().flex_shrink_0().max_w(px(240.)).truncate().child(name))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(folder),
                    )
            });
        let recent: Vec<_> = recent.collect();
        v_flex()
            .id("empty")
            .size_full()
            .items_center()
            .justify_center()
            .gap_4()
            .p_6()
            .child(
                v_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("recent.noTabsOpen")),
                    )
                    .child(
                        div()
                            .text_color(colors.muted_foreground)
                            .child(t("app.empty.hint")),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(with_command(
                        Button::new("empty-open")
                            .primary()
                            .icon(icon("folder-open"))
                            .label(Command::Open.label()),
                        Command::Open,
                    ))
                    .child(with_command(
                        Button::new("empty-new")
                            .outline()
                            .icon(icon("file-plus"))
                            .label(t("recent.newFile")),
                        Command::NewTab,
                    )),
            )
            .when(!recent.is_empty(), |page| {
                page.child(
                    v_flex()
                        .w_full()
                        .max_w(px(440.))
                        .child(
                            div()
                                .px_2()
                                .pb_1()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .child(t("menu.file.openRecent")),
                        )
                        .children(recent),
                )
            })
            .into_any_element()
    }

    /// Whether the rows around the document are hidden.
    pub fn bare(&self) -> bool {
        self.focus_reading || self.settings.layout == Layout::Focus
    }
}

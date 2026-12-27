//! The panel on the left, with the outline, and the formatting panel on the right.
use crate::chrome::{icon, icon_button, mini_button, theme_menu, tool};
use crate::commands::{ALERTS, Command, Run, Wrap};
use crate::format::Place;
use crate::i18n::{t, tf};
use crate::session::Mode;
use crate::settings::{LAYOUTS, Layout, Settings, Side, Typography, presets};
use crate::text::Heading;
use crate::workspace::{Tab, Workspace};
use gpui::{
    AnyElement, AppContext, Context, DragMoveEvent, Empty, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window,
    div, prelude::FluentBuilder, px, uniform_list,
};
use gpui_component::button::Button;
use gpui_component::menu::{ContextMenuExt, DropdownMenu, PopupMenuItem};
use gpui_component::scroll::ScrollableElement;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme, Disableable, Selectable, Sizable, h_flex, v_flex};
use zorite_editor::TurnKind;

/// Marks the drag of the outline's edge.
struct Resize;

/// Which headings the outline shows: a closed one hides those under it.
fn shown(headings: &[Heading], closed: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut rows = Vec::new();
    let mut inside: Option<usize> = None;
    for (index, heading) in headings.iter().enumerate() {
        if inside.is_some_and(|level| heading.level > level) {
            continue;
        }
        inside = closed(index).then_some(heading.level);
        rows.push(index);
    }
    rows
}

fn has_children(headings: &[Heading], index: usize) -> bool {
    headings
        .get(index + 1)
        .is_some_and(|next| next.level > headings[index].level)
}

/// The fonts offered for the document, of those in the program or in Windows.
pub static FONTS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();

pub fn fonts(cx: &gpui::App) -> &'static [&'static str] {
    FONTS.get_or_init(|| {
        let known = cx.text_system().all_font_names();
        let mut fonts = vec![
            "Open Sans",
            "Segoe UI",
            "Calibri",
            "Arial",
            "Verdana",
            "Georgia",
            "Cambria",
            "Times New Roman",
            "Consolas",
            "DejaVu Sans Mono",
        ];
        fonts.retain(|font| known.iter().any(|name| name == font));
        fonts
    })
}

type Value = fn(&mut Typography) -> &mut f32;

/// The numbers of the appearance section: text, step, decimals and the value they change.
const NUMBERS: [(&str, f32, usize, Value); 6] = [
    ("app.panel.size", 1., 0, |values| &mut values.size),
    ("app.panel.lineHeight", 0.1, 1, |values| {
        &mut values.line_height
    }),
    ("readingPreset.paragraphSpacing", 0.1, 1, |values| {
        &mut values.paragraph
    }),
    ("app.panel.width", 20., 0, |values| &mut values.width),
    ("readingPreset.pageMargin", 4., 0, |values| {
        &mut values.margin
    }),
    ("app.panel.codeSize", 1., 0, |values| &mut values.code_size),
];

impl Workspace {
    /// Whether the panel on the left or the formatting panel is open.
    pub fn shows(&self, side: Command) -> bool {
        if self.bare() {
            return false;
        }
        if self.narrow {
            return self.overlay == Some(side);
        }
        match side {
            Command::Sidebar => self.settings.outline,
            _ => self.settings.panel,
        }
    }

    pub fn toggle_side(&mut self, side: Command, window: &mut Window, cx: &mut Context<Self>) {
        // Focus hides the panels, so asking for one leaves it, as in 1.3.0.
        let hidden = self.bare();
        if hidden {
            self.leave_focus(window, cx);
            if self.shows(side) {
                return;
            }
        }
        if self.narrow {
            self.overlay = (self.overlay != Some(side)).then_some(side);
            return cx.notify();
        }
        self.set(window, cx, |settings| match side {
            Command::Sidebar => settings.outline = !settings.outline,
            _ => settings.panel = !settings.panel,
        });
    }

    fn heading(text: SharedString) -> gpui::Div {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .child(text)
    }

    /// The buttons and the headings of the document.
    fn render_outline(&mut self, cx: &mut Context<Self>) -> Option<(Vec<AnyElement>, AnyElement)> {
        let tab = self.tab()?;
        let colors = cx.theme().colors;
        let (id, editing) = (tab.id, tab.mode == Mode::Editing);
        let analysis = tab.analysis.clone();
        let current = tab.current_heading(cx);
        let headings = &analysis.headings;
        let rows = shown(headings, |index| {
            self.closed_headings.contains(&(id, index))
        });
        let least = headings
            .iter()
            .map(|heading| heading.level)
            .min()
            .unwrap_or(1);
        // Inside a closed heading, the one that holds it is marked.
        let active = current.and_then(|current| rows.iter().rposition(|index| *index <= current));
        if self.outline_active != (id, active) {
            self.outline_active = (id, active);
            if let Some(row) = active {
                self.outline_scroll
                    .scroll_to_item(row, gpui::ScrollStrategy::Nearest);
            }
        }
        let this = cx.weak_entity();
        let insert = icon_button(
            "insert-heading",
            "plus",
            match editing {
                true => t("sideBar.toc.insertHeading"),
                false => t("sideBar.toc.insertHeadingReadOnly"),
            },
        )
        .disabled(!editing)
        .dropdown_menu(move |menu, _, _| {
            (1..=6).fold(menu, |menu, level| {
                let key = match level {
                    1 => "sideBar.toc.headingTitle",
                    _ => "sideBar.toc.headingSubtitle",
                };
                let this = this.clone();
                let label = tf(key, &[("level", &level.to_string())]);
                let item = PopupMenuItem::new(label).icon(icon(&format!("heading-{level}")));
                menu.item(item.on_click(move |_, window, cx| {
                    let _ = this.update(cx, |this, cx| this.insert_heading(level, window, cx));
                }))
            })
        });
        let parents: Vec<usize> = (0..headings.len())
            .filter(|index| has_children(headings, *index))
            .collect();
        let any_closed = self.closed_headings.iter().any(|(tab, _)| *tab == id);
        let fold = if any_closed {
            icon_button("expand-all", "chevrons-up-down", t("sideBar.toc.expandAll"))
        } else {
            icon_button(
                "collapse-all",
                "chevrons-down-up",
                t("sideBar.toc.collapseAll"),
            )
        };
        let nothing = parents.is_empty();
        let fold = fold
            .disabled(nothing)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.closed_headings.retain(|(tab, _)| *tab != id);
                if !any_closed {
                    this.closed_headings
                        .extend(parents.iter().map(|index| (id, *index)));
                }
                cx.notify();
            }));
        let empty = rows.is_empty();
        let count = rows.len();
        let this_row = cx.weak_entity();
        let list = uniform_list(
            "headings",
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let colors = cx.theme().colors;
                let row = |row: usize| {
                    let index = rows[row];
                    let heading = &analysis.headings[index];
                    let closed = this.closed_headings.contains(&(id, index));
                    let parent = has_children(&analysis.headings, index);
                    let on = active == Some(row);
                    let fold = cx.listener(move |this: &mut Self, _, _, cx| {
                        cx.stop_propagation();
                        if !this.closed_headings.remove(&(id, index)) {
                            this.closed_headings.insert((id, index));
                        }
                        cx.notify();
                    });
                    let label = match closed {
                        true => t("sideBar.toc.expand"),
                        false => t("sideBar.toc.collapse"),
                    };
                    let arrow = if closed {
                        "chevron-right"
                    } else {
                        "chevron-down"
                    };
                    h_flex()
                        .id(("heading", index))
                        .role(Role::TreeItem)
                        .aria_label(heading.text.clone())
                        .aria_level(heading.level)
                        .aria_selected(on)
                        .when(parent, |row| row.aria_expanded(!closed))
                        .tab_index(0)
                        .h(px(28.))
                        .w_full()
                        .pl(px(4. + 14. * (heading.level - least) as f32))
                        .pr_2()
                        .gap_1()
                        .rounded_md()
                        .cursor_pointer()
                        .text_sm()
                        .hover(|row| row.bg(colors.accent))
                        .focus_visible(|row| row.bg(colors.accent))
                        .when(on, |row| {
                            row.bg(colors.primary.opacity(0.18))
                                .font_weight(FontWeight::MEDIUM)
                        })
                        .child(div().size_5().flex_shrink_0().when(parent, |place| {
                            let button = mini_button(("fold", index), arrow, label);
                            place.child(button.tab_stop(false).on_click(fold))
                        }))
                        .child(div().min_w_0().truncate().child(heading.text.clone()))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.overlay = None;
                            this.show_heading(index, window, cx);
                        }))
                        .context_menu({
                            let this_menu = this_row.clone();
                            move |menu, _, _| {
                                let t_copy = this_menu.clone();
                                let mut menu = menu.item(
                                    PopupMenuItem::new(t("navigation.copySection")).on_click(
                                        move |_, _, cx| {
                                            let _ = t_copy.update(cx, |this, cx| {
                                                this.copy_section(index, cx);
                                            });
                                        },
                                    ),
                                );
                                if parent {
                                    let t_fold = this_menu.clone();
                                    let fold_label = match closed {
                                        true => t("navigation.expandSection"),
                                        false => t("navigation.collapseSection"),
                                    };
                                    menu = menu.item(PopupMenuItem::new(fold_label).on_click(
                                        move |_, _, cx| {
                                            let _ = t_fold.update(cx, |this, cx| {
                                                if !this.closed_headings.remove(&(id, index)) {
                                                    this.closed_headings.insert((id, index));
                                                }
                                                cx.notify();
                                            });
                                        },
                                    ));
                                }
                                menu
                            }
                        })
                };
                range.map(row).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.outline_scroll)
        .size_full();
        let body = if empty {
            div()
                .px_3()
                .text_sm()
                .text_color(colors.muted_foreground)
                .child(t("sideBar.toc.empty"))
                .into_any_element()
        } else {
            div()
                .id("heading-tree")
                .role(Role::Tree)
                .aria_label(t("sideBar.toc.title"))
                .relative()
                .flex_1()
                .min_h_0()
                .px_1p5()
                .child(list)
                .vertical_scrollbar(&self.outline_scroll)
                .into_any_element()
        };
        Some((vec![insert.into_any_element(), fold.into_any_element()], body))
    }

    /// The panel on the left: files, headings or search.
    pub fn render_side(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let side = self.settings.side;
        let (buttons, body) = match side {
            Side::Files => (self.folder_buttons(cx), self.render_files(cx)),
            Side::Contents => self.render_outline(cx)?,
            Side::Search => (Vec::new(), self.render_search(cx)),
        };
        let colors = cx.theme().colors;
        let label = |side| match side {
            Side::Files => t("sideBar.icons.files"),
            Side::Contents => t("sideBar.toc.title"),
            Side::Search => t("sideBar.icons.search"),
        };
        let sides = [(Side::Files, "folder"), (Side::Contents, "list-tree"), (Side::Search, "search")];
        let sides = sides.into_iter().enumerate().map(|(index, (own, name))| {
            let on = own == side;
            let button = icon_button(("side", index), name, label(own)).toggled(on).selected(on);
            button.on_click(cx.listener(move |this, _, window, cx| match own {
                Side::Search => this.open_folder_search(window, cx),
                _ => this.show_side(own, cx),
            }))
        });
        let sides: Vec<_> = sides.collect();
        let panel = v_flex()
            .id("outline-panel")
            .role(Role::Navigation)
            .aria_label(label(side))
            .relative()
            .flex_shrink_0()
            .w(px(self.settings.outline_width))
            .h_full()
            .bg(colors.sidebar)
            .text_color(colors.sidebar_foreground)
            .border_r_1()
            .border_color(colors.border)
            .child(
                h_flex()
                    .h(px(40.))
                    .px_1p5()
                    .children(sides)
                    .child(div().flex_1())
                    .children(buttons)
                    .child(tool("hide-outline", "chevrons-left", Command::Sidebar)),
            )
            .child(body)
            .child(
                div()
                    .id("outline-edge")
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .w(px(5.))
                    .cursor_col_resize()
                    .hover(|edge| edge.bg(colors.primary.opacity(0.4)))
                    .on_drag(Resize, |_, _, _, cx| cx.new(|_| Empty)),
            );
        Some(panel.into_any_element())
    }

    /// Follows the drag of the outline's edge, over the area that holds the panels.
    pub fn resize_outline(
        area: gpui::Stateful<gpui::Div>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        area.on_drag_move(cx.listener(|this, event: &DragMoveEvent<Resize>, _, cx| {
            let width = event.event.position.x - event.bounds.left();
            this.settings.outline_width = f32::from(width).clamp(180., 480.);
            this.save_settings(cx);
            cx.notify();
        }))
    }

    pub fn render_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let colors = cx.theme().colors;
        let tab = self.tab();
        let editing = tab
            .filter(|tab| tab.mode == Mode::Editing)
            .and_then(Tab::live);
        let (kind, formats) = match editing {
            Some(editor) => editor.read(cx).formats(),
            None => (TurnKind::Text, Default::default()),
        };
        let blocked = editing.is_none().then(|| {
            t(match tab.map(|tab| (tab.is_visual(), tab.mode)) {
                None => "app.panel.noDocument",
                Some((_, Mode::LogAnalysis)) => "app.panel.blockedLog",
                Some((false, _)) => "formatPanel.blocked.plainText",
                Some((_, Mode::Reading)) => "formatPanel.blocked.readOnly",
                Some(_) => "formatPanel.blocked.source",
            })
        });
        let place = editing.map(|editor| Place::of(editor.read(cx)));
        let table = place.as_ref().is_some_and(|place| place.table);
        let can = |command| place.as_ref().is_some_and(|place| place.takes(command));
        let button = |id, icon, command: Command, on: bool| {
            let (can, on) = (can(command), on && place.is_some());
            let name = command.label();
            tool(id, icon, command)
                .disabled(!can)
                .when(!can && place.is_some(), |button| {
                    button.tooltip(tf("formatPanel.unavailableHere", &[("name", &name)]))
                })
                .toggled(on)
                .selected(on)
                .when(on, |button| button.bg(colors.primary.opacity(0.18)))
        };
        let wrap = |id, icon, wrap, on| button(id, icon, Command::Wrap(wrap), on);
        let turn = |id, icon, own| button(id, icon, Command::Turn(own), kind == own);
        let plain = |id, icon, command| button(id, icon, command, false);
        let section = |title: &str| {
            v_flex()
                .w_full()
                .gap_2()
                .px_3()
                .py_3()
                .border_b_1()
                .border_color(colors.border)
                .child(Self::heading(t(title)))
        };
        let row = || h_flex().w_full().flex_wrap().gap_1();
        let text = section("formatPanel.text")
            .children(blocked.map(|reason| {
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(reason)
            }))
            .child(
                row()
                    .child(wrap("bold", "bold", Wrap::Bold, formats.bold))
                    .child(wrap("italic", "italic", Wrap::Italic, formats.italic))
                    .child(wrap(
                        "underline",
                        "underline",
                        Wrap::Underline,
                        formats.underline,
                    ))
                    .child(wrap(
                        "strike",
                        "strikethrough",
                        Wrap::Strike,
                        formats.strike,
                    ))
                    .child(wrap(
                        "highlight",
                        "highlighter",
                        Wrap::Highlight,
                        formats.highlight,
                    ))
                    .child(wrap("code", "code", Wrap::Code, formats.code))
                    .child(button("link", "link", Command::Link, formats.link))
                    .child(plain("clear", "remove-formatting", Command::ClearFormat)),
            )
            .child(
                row()
                    .child(turn("text", "pilcrow", TurnKind::Text))
                    .child(turn("h1", "heading-1", TurnKind::H1))
                    .child(turn("h2", "heading-2", TurnKind::H2))
                    .child(turn("h3", "heading-3", TurnKind::H3))
                    .child(turn("h4", "heading-4", TurnKind::H4))
                    .child(turn("h5", "heading-5", TurnKind::H5))
                    .child(turn("h6", "heading-6", TurnKind::H6)),
            );
        let paragraph = section("formatPanel.paragraph").child(
            row()
                .child(turn("bullet", "list", TurnKind::Bullet))
                .child(turn("numbered", "list-ordered", TurnKind::Numbered))
                .child(turn("todo", "list-todo", TurnKind::Todo))
                .child(turn("quote", "text-quote", TurnKind::Quote)),
        );
        let alerts = icon_button("alerts", "info", t("menu.paragraph.githubAlerts"))
            .disabled(!can(Command::Alert(0)))
            .dropdown_menu(|menu, _, _| {
                (0..ALERTS.len()).fold(menu, |menu, index| {
                    let command = Command::Alert(index);
                    menu.menu(command.label(), Box::new(Run(command)))
                })
            });
        let insert = section("formatPanel.insert").child(
            row()
                .child(button("table", "table", Command::Table, table))
                .child(plain("image", "image", Command::Image))
                .child(plain("rule", "separator-horizontal", Command::Rule))
                .child(turn("code-block", "square-code", TurnKind::Code))
                .child(wrap("formula", "square-function", Wrap::Math, false))
                .child(turn("math-block", "sigma", TurnKind::Math))
                .child(alerts),
        );
        let panel = v_flex()
            .id("format-panel")
            .role(Role::Complementary)
            .aria_label(t("formatPanel.title"))
            .flex_shrink_0()
            .w(px(252.))
            .h_full()
            .bg(colors.sidebar)
            .text_color(colors.sidebar_foreground)
            .border_l_1()
            .border_color(colors.border)
            .child(
                h_flex()
                    .h(px(40.))
                    .flex_shrink_0()
                    .pl_3()
                    .pr_1p5()
                    .child(Self::heading(t("formatPanel.title")))
                    .child(
                        tool("hide-panel", "chevrons-right", Command::Panel)
                            .tooltip(t("formatPanel.hide"))
                            .accessibility_label(t("formatPanel.hide")),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("panel-sections")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.panel_scroll)
                            .child(text)
                            .child(paragraph)
                            .child(insert)
                            .child(self.render_appearance(cx)),
                    )
                    .vertical_scrollbar(&self.panel_scroll),
            );
        Some(panel.into_any_element())
    }

    fn render_appearance(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = cx.theme().colors;
        let settings = &self.settings;
        let name = |key: &str| {
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .child(t(key))
                .into_any_element()
        };
        let choice = |id, label: SharedString, name: &str| {
            Button::new(id)
                .outline()
                .small()
                .w_full()
                .justify_start()
                .dropdown_caret(true)
                .accessibility_label(format!("{}: {label}", t(name)))
                .label(label)
        };
        let field = |key: &str, control: AnyElement| {
            v_flex().w_full().gap_1().child(name(key)).child(control)
        };

        let current = settings.preset();
        let own = settings.custom.clone().unwrap_or_default();
        let own = if current.is_none() {
            settings.typography.clone()
        } else {
            own
        };
        let presets = presets()
            .into_iter()
            .map(|(name, values)| (Some(name), values));
        let presets = presets
            .chain([(None, own)])
            .enumerate()
            .map(|(index, (name, values))| {
                let on = current == name;
                let label = t(name.unwrap_or("readingPreset.custom"));
                let numbers = format!("{} px · {:.1}", values.size, values.line_height);
                h_flex()
                    .id(("preset", index))
                    .role(Role::RadioButton)
                    .aria_label(format!("{label}, {numbers}"))
                    .aria_toggled(if on {
                        gpui::Toggled::True
                    } else {
                        gpui::Toggled::False
                    })
                    .tab_index(0)
                    .w_full()
                    .h(px(28.))
                    .px_2()
                    .gap_2()
                    .rounded_md()
                    .cursor_pointer()
                    .text_xs()
                    .hover(|row| row.bg(colors.accent))
                    .focus_visible(|row| row.bg(colors.accent))
                    .when(on, |row| {
                        row.bg(colors.primary.opacity(0.18))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(
                        div()
                            .w(px(26.))
                            .font_family(values.font.clone())
                            .text_size(px(values.size.min(19.)))
                            .child("Aa"),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .child(div().text_color(colors.muted_foreground).child(numbers))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set(window, cx, |settings| settings.use_preset(name));
                    }))
            });
        let presets = v_flex()
            .id("presets")
            .role(Role::RadioGroup)
            .aria_label(t("readingPreset.title"))
            .w_full()
            .children(presets);

        let this = cx.weak_entity();
        let font = settings.typography.font.clone();
        let label = SharedString::from(font.clone());
        let fonts = choice("font", label, "app.panel.font").dropdown_menu(move |menu, _, cx| {
            fonts(cx).iter().fold(menu, |menu, name| {
                let this = this.clone();
                let item = PopupMenuItem::new(*name).checked(*name == font);
                menu.item(item.on_click(move |_, window, cx| {
                    let _ = this.update(cx, |this, cx| {
                        this.set(window, cx, |s| s.typography.font = (*name).into());
                    });
                }))
            })
        });

        let mut values = settings.typography.clone();
        let full = matches!(settings.layout, Layout::Wide | Layout::Technical);
        let numbers = NUMBERS
            .iter()
            .enumerate()
            .map(|(index, (key, step, decimals, value))| {
                let (label, step, value) = (t(key), *step, *value);
                let shown = format!("{:.*}", decimals, value(&mut values));
                let named = |key| tf(key, &[("name", &label)]);
                let change = |id, name, icon, step: f32| {
                    icon_button((id, index), icon, name)
                        .xsmall()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set(window, cx, |settings| {
                                let value = value(&mut settings.typography);
                                // The steps stay on round numbers.
                                *value = ((*value + step) * 10.).round() / 10.;
                            });
                        }))
                };
                h_flex()
                    .w_full()
                    .gap_1()
                    .text_xs()
                    .child(div().flex_1().min_w_0().child(label.clone()))
                    .child(change("less", named("app.panel.less"), "minus", -step))
                    .child(div().w(px(32.)).text_center().child(shown))
                    .child(change("more", named("app.panel.more"), "plus", step))
            });
        let numbers = v_flex()
            .w_full()
            .gap_1()
            .children(numbers)
            .when(full, |list| {
                let note = t("formatPanel.widthOverridden");
                list.child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(note),
                )
            });

        let theme = |id,
                     key,
                     label: SharedString,
                     first: Command,
                     code,
                     of: fn(usize) -> Command,
                     current: Option<String>| {
            let menu = choice(id, label, key).dropdown_menu(move |menu, _, _| {
                theme_menu(menu, first, current.is_none(), current.as_deref(), code, of)
            });
            field(key, menu.into_any_element())
        };
        let named = |own: &Option<String>, name: &str, first: Command| match own {
            Some(_) => SharedString::from(name.to_owned()),
            None => first.label(),
        };
        let interface = {
            let (id, follow) = (self.look.interface.id.clone(), settings.follow_system);
            let label = self.look.interface.name.clone().into();
            let menu = choice("interface-theme", label, "app.theme.interface");
            let menu = menu.dropdown_menu(move |menu, _, _| {
                let first = Command::FollowSystem;
                theme_menu(
                    menu,
                    first,
                    follow,
                    Some(&id),
                    false,
                    Command::InterfaceTheme,
                )
            });
            field("app.theme.interface", menu.into_any_element())
        };
        let first = Command::DocumentTheme(None);
        let document = theme(
            "document-theme",
            "app.theme.document",
            named(&settings.document_theme, &self.look.document.name, first),
            first,
            false,
            |index| Command::DocumentTheme(Some(index)),
            settings.document_theme.clone(),
        );
        let first = Command::CodeTheme(None);
        let code = theme(
            "code-theme",
            "app.theme.code",
            named(&settings.code_theme, &self.look.code.name, first),
            first,
            true,
            |index| Command::CodeTheme(Some(index)),
            settings.code_theme.clone(),
        );

        let layout = settings.layout;
        let label = Command::Layout(layout).label();
        let layouts =
            choice("panel-layout", label, "app.view.layout").dropdown_menu(move |menu, _, _| {
                LAYOUTS.iter().fold(menu, |menu, (own, _)| {
                    let command = Command::Layout(*own);
                    menu.menu_with_check(command.label(), *own == layout, Box::new(Run(command)))
                })
            });
        let switches = [
            (
                Command::LineGuides,
                settings.line_guides,
                (|s| &mut s.line_guides) as Flag,
            ),
            (Command::LineNumbers, settings.line_numbers, |s| {
                &mut s.line_numbers
            }),
            (Command::WrapLines, settings.wrap, |s| &mut s.wrap),
        ];
        let switches = switches
            .into_iter()
            .enumerate()
            .map(|(index, (command, on, flag))| {
                Switch::new(("view", index))
                    .small()
                    .checked(on)
                    .label(command.label())
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        let on = *on;
                        this.set(window, cx, |settings| *flag(settings) = on);
                    }))
            });
        v_flex()
            .w_full()
            .gap_3()
            .p_3()
            .child(Self::heading(t("formatPanel.appearance")))
            .child(field("readingPreset.title", presets.into_any_element()))
            .child(field("app.panel.font", fonts.into_any_element()))
            .child(numbers)
            .child(field("app.view.layout", layouts.into_any_element()))
            .child(interface)
            .child(document)
            .child(code)
            .child(v_flex().gap_2().children(switches))
    }
}

type Flag = fn(&mut Settings) -> &mut bool;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_heading_hides_only_what_is_under_it() {
        let headings: Vec<Heading> = [1, 2, 3, 2, 1, 2]
            .into_iter()
            .map(|level| Heading {
                level,
                text: String::new(),
                offset: 0,
            })
            .collect();
        assert_eq!(shown(&headings, |_| false).len(), 6);
        assert_eq!(shown(&headings, |index| index == 1), [0, 1, 3, 4, 5]);
        assert_eq!(
            shown(&headings, |index| index == 0 || index == 1),
            [0, 4, 5]
        );
        assert!(has_children(&headings, 0) && !has_children(&headings, 2));
    }
}

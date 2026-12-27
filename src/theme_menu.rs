//! The list of themes a control opens. The theme under the pointer or the keys is shown at once,
//! but nothing is chosen or saved until the person confirms it.
use crate::chrome::icon;
use crate::commands::{Command, Run};
use crate::i18n::t;
use crate::settings::Settings;
use crate::theme::{self, Look};
use crate::workspace::{Workspace, is_dark};
use gpui::{
    Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Task, WeakEntity, Window, div,
    prelude::FluentBuilder, px,
};
use gpui_component::button::Button;
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme, Sizable, h_flex, v_flex};
use std::rc::Rc;
use std::time::Duration;

/// The pointer crosses many themes on its way to one; only where it rests is shown.
const REST: Duration = Duration::from_millis(80);

/// What a control gives a theme to.
#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Interface,
    Document,
    Code,
}

#[derive(Clone)]
enum Row {
    Title(&'static str),
    Theme { command: Command, name: SharedString, chosen: bool },
}

pub struct ThemeMenu {
    id: &'static str,
    rows: Rc<Vec<Row>>,
    scroll: ScrollHandle,
    /// The row under the pointer or the keys.
    at: Option<usize>,
    _rest: Option<Task<()>>,
}

fn rows(part: Part, settings: &Settings, look: Look) -> Vec<Row> {
    let (first, on, current): (_, _, Option<&str>) = match part {
        Part::Interface => (Command::FollowSystem, settings.follow_system, Some(&look.interface.id)),
        Part::Document => (Command::DocumentTheme(None), settings.document_theme.is_none(), settings.document_theme.as_deref()),
        Part::Code => (Command::CodeTheme(None), settings.code_theme.is_none(), settings.code_theme.as_deref()),
    };
    let mut rows = vec![Row::Theme { command: first, name: first.label(), chosen: on }];
    for (dark, title) in [(false, "menu.theme.lightThemes"), (true, "menu.theme.darkThemes")] {
        rows.push(Row::Title(title));
        for (index, theme) in theme::all().iter().enumerate() {
            if theme.dark == dark && (part == Part::Code || theme.is_complete()) {
                let command = match part {
                    Part::Interface => Command::InterfaceTheme(index),
                    Part::Document => Command::DocumentTheme(Some(index)),
                    Part::Code => Command::CodeTheme(Some(index)),
                };
                let chosen = current == Some(theme.id.as_str());
                rows.push(Row::Theme { command, name: theme.name.clone().into(), chosen });
            }
        }
    }
    rows
}

/// The row a key leads to; the titles are passed over.
fn step(rows: &[Row], at: Option<usize>, key: &str) -> Option<usize> {
    let themes: Vec<usize> = (0..rows.len()).filter(|row| matches!(rows[*row], Row::Theme { .. })).collect();
    // Without a mark, the keys start from the chosen theme, which comes after the first entry.
    let chosen = || rows.iter().rposition(|row| matches!(row, Row::Theme { chosen: true, .. }));
    let place = at.or_else(chosen).and_then(|at| themes.iter().position(|row| *row == at)).unwrap_or(0);
    let last = themes.len() - 1;
    let place = match key {
        "down" if place == last => 0,
        "down" => place + 1,
        "up" => place.checked_sub(1).unwrap_or(last),
        "home" => 0,
        "end" => last,
        _ => return None,
    };
    Some(themes[place])
}

/// What a theme command changes in the settings.
pub fn choose(settings: &mut Settings, command: Command, system_dark: bool) {
    let id = |index: Option<usize>| index.and_then(|index| theme::all().get(index)).map(|theme| theme.id.clone());
    match command {
        Command::FollowSystem => {
            settings.dark = Look::new(settings, system_dark).interface.dark;
            settings.follow_system = !settings.follow_system;
        }
        Command::InterfaceTheme(index) => {
            let Some(theme) = theme::all().get(index) else {
                return;
            };
            // A theme of the other kind ends following Windows.
            settings.follow_system &= theme.dark == system_dark;
            settings.dark = theme.dark;
            let slot = if theme.dark { &mut settings.dark_theme } else { &mut settings.light_theme };
            *slot = theme.id.clone();
        }
        Command::DocumentTheme(index) => settings.document_theme = id(index),
        Command::CodeTheme(index) => settings.code_theme = id(index),
        _ => {}
    }
}

impl Workspace {
    /// `button` opens the themes of `part`.
    pub fn theme_control(&self, id: &'static str, button: Button, part: Part, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let this = cx.weak_entity();
        let menu = self.theme_menu.as_ref().filter(|menu| menu.id == id);
        let control = Popover::new((id, 1usize)).trigger(button).p_1().open(menu.is_some());
        // Known before it opens, because the focus moves at once.
        let control = control.track_focus(&self.theme_focus).on_open_change({
            let this = this.clone();
            move |open, window, cx| {
                let _ = this.update(cx, |this, cx| match open {
                    true => this.open_theme_menu(id, part, cx),
                    false => this.close_theme_menu(window, cx),
                });
            }
        });
        let Some(menu) = menu else {
            return control;
        };
        let (rows, at, focus, scroll) = (menu.rows.clone(), menu.at, self.theme_focus.clone(), menu.scroll.clone());
        control.content(move |_, window, cx| {
            let colors = cx.theme().colors;
            let act = |this: &WeakEntity<Self>, act: fn(&mut Self, Option<usize>, &mut Window, &mut Context<Self>), row| {
                let this = this.clone();
                move |window: &mut Window, cx: &mut gpui::App| {
                    let _ = this.update(cx, |this, cx| act(this, row, window, cx));
                }
            };
            let list = rows.iter().enumerate().map(|(index, row)| match row {
                Row::Title(title) => div()
                    .px_2()
                    .pt_2()
                    .pb_1()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(t(title))
                    .into_any_element(),
                Row::Theme { name, chosen, .. } => {
                    let (point, take) = (act(&this, Self::point_theme, Some(index)), act(&this, Self::take_theme, Some(index)));
                    h_flex()
                        .id(("theme", index))
                        .role(Role::ListBoxOption)
                        .aria_label(name.clone())
                        .aria_selected(*chosen)
                        .h(px(26.))
                        .flex_shrink_0()
                        .px_2()
                        .gap_2()
                        .rounded_md()
                        .cursor_pointer()
                        .when(at == Some(index), |row| row.bg(colors.primary).text_color(colors.primary_foreground))
                        .child(div().size_4().when(*chosen, |place| place.child(icon("check").small())))
                        .child(name.clone())
                        // Rows that pass under a pointer at rest, because the keys scroll them, stay unmarked.
                        .on_mouse_move(move |_, window, cx| point(window, cx))
                        .on_click(move |_, window, cx| take(window, cx))
                        .into_any_element()
                }
            });
            let (leave, keys) = (act(&this, Self::point_theme, None), this.clone());
            v_flex()
                .id("themes")
                .role(Role::ListBox)
                .aria_label(t("toolbar.theme"))
                .track_focus(&focus)
                .track_scroll(&scroll)
                .overflow_y_scroll()
                .min_w(px(230.))
                .max_h(px(440.).min(window.viewport_size().height * 0.7))
                .text_sm()
                .on_hover(move |inside, window, cx| {
                    if !inside {
                        leave(window, cx);
                    }
                })
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let _ = keys.update(cx, |this, cx| {
                        if this.theme_key(&event.keystroke.key, window, cx) {
                            cx.stop_propagation();
                        }
                    });
                })
                .children(list)
        })
    }

    fn open_theme_menu(&mut self, id: &'static str, part: Part, cx: &mut Context<Self>) {
        let rows = rows(part, &self.settings, self.chosen);
        let scroll = ScrollHandle::new();
        if let Some(chosen) = rows.iter().rposition(|row| matches!(row, Row::Theme { chosen: true, .. })) {
            scroll.scroll_to_item(chosen);
        }
        self.theme_menu = Some(ThemeMenu { id, rows: Rc::new(rows), scroll, at: None, _rest: None });
        cx.notify();
    }

    /// Closes the list without choosing: the themes from before come back.
    pub fn close_theme_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.theme_menu.take().is_some() {
            self.show_theme(None, window, cx);
            cx.notify();
        }
    }

    fn theme_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(menu) = &self.theme_menu else {
            return false;
        };
        if matches!(key, "enter" | "space") {
            self.take_theme(menu.at, window, cx);
            return true;
        }
        let to = step(&menu.rows, menu.at, key);
        if let Some(to) = to {
            menu.scroll.scroll_to_item(to);
            self.point_theme(Some(to), window, cx);
        }
        to.is_some()
    }

    fn point_theme(&mut self, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.theme_menu.as_mut().filter(|menu| menu.at != at) else {
            return;
        };
        menu.at = at;
        menu._rest = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(REST).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let menu = this.theme_menu.as_ref();
                let command = menu.and_then(|menu| match menu.rows.get(menu.at?) {
                    Some(Row::Theme { command, .. }) => Some(*command),
                    _ => None,
                });
                this.show_theme(command, window, cx);
            });
        }));
        cx.notify();
    }

    /// Shows what a theme command would do; `None` shows what is chosen.
    fn show_theme(&mut self, command: Option<Command>, window: &mut Window, cx: &mut Context<Self>) {
        let mut settings = self.settings.clone();
        if let Some(command) = command {
            choose(&mut settings, command, is_dark(window));
        }
        if !self.look.is(&Look::new(&settings, is_dark(window))) {
            self.dress(&settings, true, window, cx);
        }
    }

    fn take_theme(&mut self, row: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.theme_menu.take() else {
            return;
        };
        match row.and_then(|row| menu.rows.get(row)) {
            Some(Row::Theme { command, .. }) => self.run(&Run(*command), window, cx),
            _ => self.show_theme(None, window, cx),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(id: &str) -> usize {
        theme::all().iter().position(|theme| theme.id == id).unwrap()
    }

    #[test]
    fn a_theme_changes_only_its_part() {
        let before = Settings { follow_system: false, ..Settings::default() };
        let after = |command| {
            let mut settings = before.clone();
            choose(&mut settings, command, false);
            Look::new(&settings, false)
        };
        let look = Look::new(&before, false);
        let nord = index("nord");
        let code = after(Command::CodeTheme(Some(nord)));
        assert_eq!((&*code.interface.id, &*code.document.id, &*code.code.id), (&*look.interface.id, &*look.document.id, "nord"));
        let page = after(Command::DocumentTheme(Some(nord)));
        assert_eq!((&*page.interface.id, &*page.document.id), (&*look.interface.id, "nord"));
        assert_eq!(after(Command::InterfaceTheme(nord)).interface.id, "nord");
        assert!(after(Command::InterfaceTheme(9999)).is(&look));
    }

    #[test]
    fn keys_pass_over_the_titles_and_go_round() {
        let settings = Settings { follow_system: false, ..Settings::default() };
        let rows = rows(Part::Interface, &settings, Look::new(&settings, false));
        assert!(matches!(rows[1], Row::Title(_)));
        assert_eq!(step(&rows, Some(0), "down"), Some(2));
        assert_eq!(step(&rows, Some(2), "up"), Some(0));
        assert_eq!(step(&rows, Some(0), "up"), Some(rows.len() - 1));
        assert_eq!(step(&rows, Some(rows.len() - 1), "down"), Some(0));
        assert_eq!(step(&rows, Some(2), "a"), None);
        // The first key starts from the chosen theme.
        let chosen = rows.iter().rposition(|row| matches!(row, Row::Theme { chosen: true, .. }));
        assert_eq!(step(&rows, None, "home"), Some(0));
        assert_eq!(step(&rows, chosen, "down"), step(&rows, None, "down"));
    }
}

//! The bar above the document: find, replace and "go to line".
use crate::chrome::{icon_button, tool};
use crate::commands::Command;
use crate::i18n::{t, tf};
use crate::workspace::{Body, Workspace};
use gpui::{
    AnyElement, AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement,
    ParentElement, Role, StatefulInteractiveElement, Styled, Subscription, Window, div,
    prelude::FluentBuilder, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme, Selectable, Sizable, h_flex, v_flex};
use std::ops::Range;
use zorite_editor::{EditorEvent, find_in_source};

pub struct Find {
    pub query: Entity<InputState>,
    replacement: Entity<InputState>,
    replace: bool,
    /// The bar asks for a line number.
    line: bool,
    match_case: bool,
    /// For the visual editor; the source editor keeps its own.
    matches: Vec<Range<usize>>,
    current: usize,
    _subscriptions: [Subscription; 2],
}

fn search(text: &str, query: &str, match_case: bool) -> Vec<Range<usize>> {
    if !match_case {
        return find_in_source(text, query);
    }
    if query.is_empty() {
        return Vec::new();
    }
    text.match_indices(query)
        .map(|(at, found)| at..at + found.len())
        .collect()
}

impl Workspace {
    fn open_bar(&mut self, line: bool, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tab() else {
            return;
        };
        let replace = replace && tab.mode != crate::session::Mode::Reading;
        let selected = match &tab.body {
            Body::Live(editor) => {
                let editor = editor.read(cx);
                editor.text()[editor.selection()].to_owned()
            }
            Body::Source(editor) => {
                let editor = editor.read(cx);
                editor.text().slice(editor.selected_range()).to_string()
            }
            Body::Waiting => return,
        };
        let old = self
            .find
            .as_ref()
            .map(|find| (find.query.read(cx).value(), find.match_case));
        let (old, match_case) = old.unwrap_or_default();
        let usable = !line && !selected.is_empty() && !selected.contains('\n');
        let text = if usable { selected } else { old.to_string() };
        let field = |placeholder, text: String, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(t(placeholder))
                    .default_value(text)
            })
        };
        let hint = if line {
            "navigation.goToLinePlaceholder"
        } else {
            "search.searchPlaceholder"
        };
        let query = field(hint, if line { String::new() } else { text }, window, cx);
        let replacement = field("search.replacementPlaceholder", String::new(), window, cx);
        let typed = cx.subscribe_in(&query, window, |this, _, event, window, cx| match event {
            InputEvent::Change => this.search_again(true, cx),
            InputEvent::PressEnter { shift, .. } => {
                if this.find.as_ref().is_some_and(|find| find.line) {
                    this.go_to_line(window, cx);
                } else {
                    this.find_next(!shift, window, cx);
                }
            }
            _ => {}
        });
        let entered = cx.subscribe_in(&replacement, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.replace_one(window, cx);
            }
        });
        query.update(cx, |query, cx| {
            query.focus(window, cx);
            query.set_selected_range(0..query.value().len(), cx);
        });
        self.find = Some(Find {
            query,
            replacement,
            replace,
            line,
            match_case,
            matches: Vec::new(),
            current: 0,
            _subscriptions: [typed, entered],
        });
        self.search_again(true, cx);
        cx.notify();
    }

    pub fn open_find(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open_bar(false, replace, window, cx);
    }

    pub fn open_go_to_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_bar(true, false, window, cx);
    }

    pub fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(find) = self.find.take() else {
            return;
        };
        match self.tab().map(|tab| &tab.body) {
            Some(Body::Live(editor)) => editor.update(cx, |editor, cx| {
                editor.set_search(Vec::new(), None, cx);
                // The person goes on from what was found.
                if let Some(range) = find.matches.get(find.current) {
                    editor.select(range.clone(), cx);
                }
            }),
            Some(Body::Source(editor)) => editor.update(cx, |editor, cx| {
                let matcher = &editor.search_session().matcher;
                let found = matcher
                    .matched_ranges()
                    .get(matcher.current_match_index())
                    .cloned();
                if let Some(range) = found.filter(|_| !find.line) {
                    editor.set_selected_range(range, cx);
                }
                editor.close_search(cx);
            }),
            _ => {}
        }
        self.focus_editor(window, cx);
        cx.notify();
    }

    /// The query or the text changed. `moved` goes to the first match from the caret on.
    pub fn search_again(&mut self, moved: bool, cx: &mut Context<Self>) {
        let Some(find) = self.find.as_ref().filter(|find| !find.line) else {
            return;
        };
        let (query, match_case) = (find.query.read(cx).value(), find.match_case);
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        match &tab.body {
            Body::Live(editor) => {
                let editor = editor.clone();
                let (matches, caret) = {
                    let editor = editor.read(cx);
                    (
                        search(editor.text(), &query, match_case),
                        editor.selection().start,
                    )
                };
                let Some(find) = &mut self.find else {
                    return;
                };
                if moved {
                    find.current = matches.iter().position(|m| m.start >= caret).unwrap_or(0);
                }
                find.current = find.current.min(matches.len().saturating_sub(1));
                find.matches = matches.clone();
                let current = find.current;
                editor.update(cx, |editor, cx| {
                    editor.set_search(matches, Some(current), cx)
                });
                if moved {
                    self.show_match(cx);
                }
            }
            Body::Source(editor) => editor.clone().update(cx, |editor, cx| {
                editor.set_search_query(query, !match_case, cx);
            }),
            Body::Waiting => {}
        }
        cx.notify();
    }

    fn show_match(&mut self, cx: &mut Context<Self>) {
        let found = self
            .find
            .as_ref()
            .and_then(|find| find.matches.get(find.current))
            .cloned();
        if let Some(range) = found {
            self.reveal(range.start, cx);
        }
    }

    pub fn find_next(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.as_ref().is_none_or(|find| find.line) {
            return self.open_find(false, window, cx);
        }
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        match &tab.body {
            Body::Live(editor) => {
                let editor = editor.clone();
                let Some(find) = self.find.as_mut().filter(|find| !find.matches.is_empty()) else {
                    return;
                };
                let count = find.matches.len();
                find.current = (find.current + if forward { 1 } else { count - 1 }) % count;
                let (matches, current) = (find.matches.clone(), find.current);
                editor.update(cx, |editor, cx| {
                    editor.set_search(matches, Some(current), cx)
                });
                self.show_match(cx);
            }
            Body::Source(editor) => editor.clone().update(cx, |editor, cx| {
                if forward {
                    editor.next_search_match(cx);
                } else {
                    editor.previous_search_match(cx);
                }
            }),
            Body::Waiting => {}
        }
        cx.notify();
    }

    fn replace_one(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_matches(false, window, cx);
    }

    fn replace_matches(&mut self, all: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(find), Some(tab)) = (&self.find, self.tabs.get(self.active)) else {
            return;
        };
        if tab.mode == crate::session::Mode::Reading {
            return;
        }
        let new = find.replacement.read(cx).value();
        match &tab.body {
            Body::Live(editor) => {
                let chosen = if all {
                    &find.matches[..]
                } else {
                    find.matches
                        .get(find.current..find.current + 1)
                        .unwrap_or_default()
                };
                let (Some(first), Some(last)) = (chosen.first(), chosen.last()) else {
                    return;
                };
                let (chosen, whole) = (chosen.to_vec(), first.start..last.end);
                // One edit, so one undo brings everything back.
                editor.clone().update(cx, |editor, cx| {
                    let mut text = String::new();
                    let mut from = whole.start;
                    for range in &chosen {
                        text.push_str(&editor.text()[from..range.start]);
                        text.push_str(&new);
                        from = range.end;
                    }
                    editor.replace_range(whole, &text, cx);
                    cx.emit(EditorEvent::Changed);
                });
                // The replaced text is behind the caret now.
                self.search_again(true, cx);
            }
            Body::Source(editor) => editor.clone().update(cx, |editor, cx| {
                if all {
                    editor.replace_all_search_matches(&new, window, cx);
                } else {
                    editor.replace_current_search_match(&new, window, cx);
                }
            }),
            Body::Waiting => {}
        }
        cx.notify();
    }

    /// The offset of the line typed in the bar.
    fn typed_line(&self, cx: &gpui::App) -> Option<usize> {
        let line: usize = self
            .find
            .as_ref()?
            .query
            .read(cx)
            .value()
            .trim()
            .parse()
            .ok()?;
        let text = self.text(cx);
        let mut starts = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1));
        starts.nth(line.checked_sub(1)?)
    }

    fn go_to_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(offset) = self.typed_line(cx) {
            self.find = None;
            self.go_to(offset, true, window, cx);
            self.focus_editor(window, cx);
        }
    }

    pub fn render_find(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let find = self.find.as_ref()?;
        let tab = self.tab()?;
        let query = find.query.read(cx).value();
        let (count, current) = match &tab.body {
            Body::Source(editor) => {
                let matcher = &editor.read(cx).search_session().matcher;
                (matcher.len(), matcher.current_match_index())
            }
            _ => (find.matches.len(), find.current),
        };
        let wrong_line = find.line && !query.is_empty() && self.typed_line(cx).is_none();
        let state = if find.line {
            let lines = tab.analysis.lines.max(1).to_string();
            let key = if wrong_line {
                "navigation.goToLineError"
            } else {
                "navigation.goToLineRange"
            };
            tf(key, &[("count", &lines)])
        } else if query.is_empty() {
            Default::default()
        } else if count == 0 {
            t("app.find.none")
        } else {
            let (current, count) = ((current + 1).to_string(), count.to_string());
            tf(
                "app.find.count",
                &[("current", &current), ("count", &count)],
            )
        };
        let failed = wrong_line || (!find.line && !query.is_empty() && count == 0);
        let colors = cx.theme().colors;
        let field = |input: &Entity<InputState>, label: &str| {
            div()
                .w(px(280.))
                .flex_shrink_1()
                .min_w(px(120.))
                .child(Input::new(input).small().aria_label(t(label)))
        };
        let name = if find.line {
            "navigation.goToLine"
        } else {
            "search.searchPlaceholder"
        };
        let first = h_flex()
            .gap_1()
            .child(field(&find.query, name))
            .when(!find.line, |row| {
                let case = find.match_case;
                row.child(
                    icon_button("find-case", "case-sensitive", t("search.caseSensitive"))
                        .toggled(case)
                        .selected(case)
                        .when(case, |button| button.text_color(colors.primary))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(find) = &mut this.find {
                                find.match_case = !case;
                            }
                            this.search_again(true, cx);
                        })),
                )
                .child(tool("find-previous", "arrow-up", Command::FindPrevious))
                .child(tool("find-next", "arrow-down", Command::FindNext))
            })
            .child(
                div()
                    .id("find-state")
                    .role(Role::Status)
                    .aria_label(state.clone())
                    .min_w(px(96.))
                    .px_1()
                    .text_xs()
                    .text_color(if failed {
                        colors.danger
                    } else {
                        colors.muted_foreground
                    })
                    .child(state),
            )
            .child(div().flex_1())
            .child(
                icon_button("find-close", "x", t("app.find.close"))
                    .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx))),
            );
        let bar = v_flex()
            .id("find-bar")
            .role(Role::Search)
            .flex_shrink_0()
            .gap_1()
            .px_3()
            .py_1p5()
            .bg(colors.title_bar)
            .border_b_1()
            .border_color(colors.border)
            .child(first)
            .when(find.replace, |bar| {
                let one = icon_button("replace-one", "replace", t("search.replaceSingle"));
                let all = icon_button("replace-all", "replace-all", t("search.replaceAll"));
                bar.child(
                    h_flex()
                        .gap_1()
                        .child(field(&find.replacement, "search.replacementPlaceholder"))
                        .child(one.on_click(
                            cx.listener(|this, _, window, cx| this.replace_one(window, cx)),
                        ))
                        .child(all.on_click(cx.listener(|this, _, window, cx| {
                            this.replace_matches(true, window, cx)
                        }))),
                )
            });
        Some(bar.into_any_element())
    }

    /// Whether the keyboard is in the bar.
    pub fn find_has_focus(&self, window: &Window, cx: &gpui::App) -> bool {
        self.find.as_ref().is_some_and(|find| {
            find.query.focus_handle(cx).is_focused(window)
                || find.replacement.focus_handle(cx).is_focused(window)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_case_matters_only_when_asked() {
        assert_eq!(search("Ação ação", "AÇÃO", false).len(), 2);
        assert_eq!(search("Ação ação", "ação", true), [7..13]);
        assert!(search("abc", "", true).is_empty() && search("abc", "", false).is_empty());
    }
}

//! The bar above the document: find, replace and "go to line", with Unicode case-insensitive,
//! whole-word and regular-expression matching across Visual, Source and Log Analysis modes.
use crate::chrome::{icon_button, tool};
use crate::commands::Command;
use crate::i18n::{t, tf};
use crate::workspace::{Body, Workspace};
use gpui::{
    AnyElement, AppContext, Context, Entity, EntityInputHandler, Focusable, InteractiveElement,
    IntoElement, ParentElement, Role, StatefulInteractiveElement, Styled, Subscription, Window,
    div, prelude::FluentBuilder, px,
};
use gpui_component::input::{self, Input, InputEvent, InputState};
use gpui_component::{ActiveTheme, Selectable, Sizable, h_flex, v_flex};
use regex::{Regex, RegexBuilder};
use std::ops::Range;
use zorite_editor::{EditorEvent, find_in_source};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchOptions {
    pub match_case: bool,
    pub whole_word: bool,
    pub use_regex: bool,
}

pub enum Matcher {
    Plain { query: String, match_case: bool },
    Regex(Regex),
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn at_word_boundary(text: &str, range: &Range<usize>) -> bool {
    let left_ok = text[..range.start]
        .chars()
        .next_back()
        .is_none_or(|c| !is_word_char(c));
    let right_ok = text[range.end..]
        .chars()
        .next()
        .is_none_or(|c| !is_word_char(c));
    left_ok && right_ok
}

pub fn compile_matcher(query: &str, opts: SearchOptions) -> Result<Option<Matcher>, String> {
    if query.is_empty() {
        return Ok(None);
    }
    if opts.use_regex {
        let pattern = if opts.whole_word {
            format!(r"\b(?:{query})\b")
        } else {
            query.to_owned()
        };
        let regex = RegexBuilder::new(&pattern)
            .case_insensitive(!opts.match_case)
            .unicode(true)
            .build()
            .map_err(|_| tf("search.invalidRegex", &[("pattern", query)]).to_string())?;
        return Ok(Some(Matcher::Regex(regex)));
    }
    if opts.whole_word {
        let pattern = format!(r"\b{}\b", regex::escape(query));
        let regex = RegexBuilder::new(&pattern)
            .case_insensitive(!opts.match_case)
            .unicode(true)
            .build()
            .map_err(|_| tf("search.invalidRegex", &[("pattern", query)]).to_string())?;
        return Ok(Some(Matcher::Regex(regex)));
    }
    Ok(Some(Matcher::Plain {
        query: query.to_owned(),
        match_case: opts.match_case,
    }))
}

pub fn find_ranges(text: &str, matcher: &Matcher) -> Vec<Range<usize>> {
    match matcher {
        Matcher::Plain {
            query,
            match_case: true,
        } => text
            .match_indices(query)
            .map(|(at, found)| at..at + found.len())
            .collect(),
        Matcher::Plain {
            query,
            match_case: false,
        } if query.is_ascii() && text.is_ascii() => {
            let hay = text.as_bytes();
            let needle = query.as_bytes();
            if needle.is_empty() || needle.len() > hay.len() {
                return Vec::new();
            }
            let mut out = Vec::new();
            let mut i = 0;
            let limit = hay.len() - needle.len();
            while i <= limit {
                if hay[i..i + needle.len()].eq_ignore_ascii_case(needle) {
                    out.push(i..i + needle.len());
                    i += needle.len();
                } else {
                    i += 1;
                }
            }
            out
        }
        Matcher::Plain {
            query,
            match_case: false,
        } => find_in_source(text, query),
        Matcher::Regex(regex) => regex
            .find_iter(text)
            .filter(|m| m.start() < m.end())
            .map(|m| m.start()..m.end())
            .collect(),
    }
}

pub fn search_with(text: &str, query: &str, opts: SearchOptions) -> Result<Vec<Range<usize>>, String> {
    let Some(matcher) = compile_matcher(query, opts)? else {
        return Ok(Vec::new());
    };
    let ranges = find_ranges(text, &matcher);
    if opts.whole_word && !opts.use_regex {
        Ok(ranges
            .into_iter()
            .filter(|r| at_word_boundary(text, r))
            .collect())
    } else {
        Ok(ranges)
    }
}

pub struct Find {
    pub query: Entity<InputState>,
    replacement: Entity<InputState>,
    replace: bool,
    /// The bar asks for a line number.
    line: bool,
    pub options: SearchOptions,
    pub error: Option<String>,
    /// Match byte ranges (always populated for Visual, and for Source when using whole-word, regex, or non-ASCII case-folding).
    pub matches: Vec<Range<usize>>,
    pub current: usize,
    /// True when `Body::Source` uses our matcher instead of gpui-base's built-in ASCII matcher.
    source_custom: bool,
    _subscriptions: [Subscription; 2],
}

fn line_col_of(text: &str, offset: usize) -> (u32, u32) {
    let before = &text[..text.floor_char_boundary(offset.min(text.len()))];
    let line = before.matches('\n').count() as u32;
    let col = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count() as u32;
    (line, col)
}

impl Workspace {
    fn open_bar(&mut self, line: bool, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tab() else {
            return;
        };
        if !line && tab.mode == crate::session::Mode::LogAnalysis {
            if let Some(state) = &tab.log {
                state.focus_search(window, cx);
            }
            return;
        }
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
            .map(|find| (find.query.read(cx).value(), find.options));
        let (old, options) = old.unwrap_or_default();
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
            options,
            error: None,
            matches: Vec::new(),
            current: 0,
            source_custom: false,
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
                if let Some(range) = find.matches.get(find.current) {
                    editor.select(range.clone(), cx);
                }
            }),
            Some(Body::Source(editor)) => editor.update(cx, |editor, cx| {
                if !find.source_custom {
                    let matcher = &editor.search_session().matcher;
                    let found = matcher
                        .matched_ranges()
                        .get(matcher.current_match_index())
                        .cloned();
                    if let Some(range) = found.filter(|_| !find.line) {
                        editor.set_selected_range(range, cx);
                    }
                } else if let Some(range) = find.matches.get(find.current).filter(|_| !find.line) {
                    editor.set_selected_range(range.clone(), cx);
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
        let (query, opts) = (find.query.read(cx).value().to_string(), find.options);
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        match &tab.body {
            Body::Live(editor) => {
                let editor = editor.clone();
                let (result, caret) = {
                    let editor = editor.read(cx);
                    (search_with(editor.text(), &query, opts), editor.selection().start)
                };
                let Some(find) = &mut self.find else {
                    return;
                };
                let matches = match result {
                    Ok(m) => {
                        find.error = None;
                        m
                    }
                    Err(err) => {
                        find.error = Some(err);
                        Vec::new()
                    }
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
            Body::Source(editor) => {
                let editor = editor.clone();
                // Use our own Unicode-aware matcher whenever whole-word, regex, or non-ASCII case folding is needed.
                let use_custom =
                    opts.whole_word || opts.use_regex || (!opts.match_case && !query.is_ascii());
                if use_custom {
                    let (result, caret) = {
                        let editor = editor.read(cx);
                        let value = editor.value();
                        (search_with(&value, &query, opts), editor.selected_range().start)
                    };
                    let Some(find) = &mut self.find else {
                        return;
                    };
                    find.source_custom = true;
                    let matches = match result {
                        Ok(m) => {
                            find.error = None;
                            m
                        }
                        Err(err) => {
                            find.error = Some(err);
                            Vec::new()
                        }
                    };
                    if moved {
                        find.current = matches.iter().position(|m| m.start >= caret).unwrap_or(0);
                    }
                    find.current = find.current.min(matches.len().saturating_sub(1));
                    find.matches = matches;
                    // Only a search moves the selection: while the person types, the next key would write over it.
                    let range = find.matches.get(find.current).filter(|_| moved).cloned();
                    editor.update(cx, |editor, cx| {
                        editor.close_search(cx);
                        if let Some(range) = range {
                            editor.set_selected_range(range, cx);
                        }
                    });
                } else {
                    if let Some(find) = &mut self.find {
                        find.source_custom = false;
                        find.error = None;
                        find.matches.clear();
                    }
                    editor.update(cx, |editor, cx| {
                        editor.set_search_query(query, !opts.match_case, cx);
                    });
                }
            }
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
            Body::Source(editor) => {
                let editor = editor.clone();
                let custom = self.find.as_ref().is_some_and(|f| f.source_custom);
                if custom {
                    let Some(find) = self.find.as_mut().filter(|find| !find.matches.is_empty())
                    else {
                        return;
                    };
                    let count = find.matches.len();
                    find.current = (find.current + if forward { 1 } else { count - 1 }) % count;
                    let range = find.matches[find.current].clone();
                    editor.update(cx, |editor, cx| {
                        let (line, col) = line_col_of(&editor.value(), range.start);
                        editor.set_cursor_position(input::Position::new(line, col), window, cx);
                        editor.set_selected_range(range, cx);
                    });
                } else {
                    editor.update(cx, |editor, cx| {
                        if forward {
                            editor.next_search_match(cx);
                        } else {
                            editor.previous_search_match(cx);
                        }
                    });
                }
            }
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
        if tab.mode == crate::session::Mode::Reading || find.error.is_some() {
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
                self.search_again(true, cx);
            }
            Body::Source(editor) => {
                let custom = find.source_custom;
                let chosen = if custom {
                    if all {
                        find.matches.clone()
                    } else {
                        find.matches
                            .get(find.current..find.current + 1)
                            .unwrap_or_default()
                            .to_vec()
                    }
                } else {
                    Vec::new()
                };
                editor.clone().update(cx, |editor, cx| {
                    if !custom {
                        if all {
                            editor.replace_all_search_matches(&new, window, cx);
                        } else {
                            editor.replace_current_search_match(&new, window, cx);
                        }
                    } else if let (Some(first), Some(last)) = (chosen.first(), chosen.last()) {
                        let source = editor.value().to_string();
                        let mut text = String::new();
                        let mut from = first.start;
                        for range in &chosen {
                            text.push_str(&source[from..range.start]);
                            text.push_str(&new);
                            from = range.end;
                        }
                        let whole_utf16 = {
                            let s = source[..first.start].encode_utf16().count();
                            let e = s + source[first.start..last.end].encode_utf16().count();
                            s..e
                        };
                        editor.replace_text_in_range(Some(whole_utf16), &text, window, cx);
                    }
                });
                if custom {
                    self.search_again(true, cx);
                }
            }
            Body::Waiting => {}
        }
        cx.notify();
    }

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
            self.record_nav(cx);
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
            Body::Source(editor) if !find.source_custom => {
                let matcher = &editor.read(cx).search_session().matcher;
                (matcher.len(), matcher.current_match_index())
            }
            _ => (find.matches.len(), find.current),
        };
        let wrong_line = find.line && !query.is_empty() && self.typed_line(cx).is_none();
        let state = if let Some(err) = &find.error {
            SharedString::from(err.clone())
        } else if find.line {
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
        let failed = find.error.is_some()
            || wrong_line
            || (!find.line && !query.is_empty() && count == 0);
        let colors = cx.theme().colors;
        let field = |input: &Entity<InputState>, label: &str| {
            div()
                .w(px(260.))
                .flex_shrink_1()
                .min_w(px(120.))
                .child(Input::new(input).small().aria_label(t(label)))
        };
        let name = if find.line {
            "navigation.goToLine"
        } else {
            "search.searchPlaceholder"
        };
        let opts = find.options;
        let opt_btn = |id: &'static str, icon_name: &'static str, label: &'static str, on: bool, flip: fn(&mut SearchOptions)| {
            icon_button(id, icon_name, t(label))
                .toggled(on)
                .selected(on)
                .when(on, |button| button.text_color(colors.primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(find) = &mut this.find {
                        flip(&mut find.options);
                    }
                    this.search_again(true, cx);
                }))
        };
        let first = h_flex()
            .gap_1()
            .flex_wrap()
            .child(field(&find.query, name))
            .when(!find.line, |row| {
                row.child(opt_btn(
                    "find-case",
                    "case-sensitive",
                    "search.caseSensitive",
                    opts.match_case,
                    |o| o.match_case = !o.match_case,
                ))
                .child(opt_btn(
                    "find-word",
                    "whole-word",
                    "search.wholeWord",
                    opts.whole_word,
                    |o| o.whole_word = !o.whole_word,
                ))
                .child(opt_btn(
                    "find-regex",
                    "regex",
                    "search.useRegex",
                    opts.use_regex,
                    |o| o.use_regex = !o.use_regex,
                ))
                .child(tool("find-previous", "arrow-up", Command::FindPrevious))
                .child(tool("find-next", "arrow-down", Command::FindNext))
            })
            .child(
                div()
                    .id("find-state")
                    .role(Role::Status)
                    .aria_label(state.clone())
                    .min_w(px(88.))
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

    pub fn find_has_focus(&self, window: &Window, cx: &gpui::App) -> bool {
        self.find.as_ref().is_some_and(|find| {
            find.query.focus_handle(cx).is_focused(window)
                || find.replacement.focus_handle(cx).is_focused(window)
        })
    }
}

use gpui::SharedString;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_case_whole_word_and_regex_search() {
        let plain = SearchOptions::default();
        assert_eq!(search_with("Ação ação", "AÇÃO", plain).unwrap().len(), 2);
        assert_eq!(
            search_with(
                "Ação ação",
                "ação",
                SearchOptions {
                    match_case: true,
                    ..plain
                }
            )
            .unwrap(),
            [7..13]
        );
        // Whole word excludes substrings inside larger words.
        let word = SearchOptions {
            whole_word: true,
            ..plain
        };
        assert_eq!(search_with("log catalog logger log.", "log", word).unwrap(), [0..3, 19..22]);
        // Unicode regex.
        let rx = SearchOptions {
            use_regex: true,
            ..plain
        };
        assert_eq!(search_with("ERR-10 ERR-200 info", r"ERR-\d+", rx).unwrap().len(), 2);
        assert!(search_with("abc", "[unclosed", rx).is_err());
        assert!(search_with("abc", "", plain).unwrap().is_empty());
    }
}

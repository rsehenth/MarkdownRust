//! Quick insert menus triggered by `/` (blocks & diagrams) and `@` (headings & bookmarks)
//! while typing in visual Editing mode.
use crate::chrome::icon;
use crate::i18n::t;
use crate::workspace::{Body, Workspace};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Role, SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use gpui_component::{ActiveTheme, Sizable, h_flex, v_flex};
use zorite_editor::EditorEvent;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Slash,
    At,
}

pub struct QuickInsert {
    pub trigger: Trigger,
    /// Byte offset of the `/` or `@` character in the document.
    pub start: usize,
    /// Filter query typed after the trigger.
    pub query: String,
    pub selected: usize,
}

struct Item {
    icon: &'static str,
    label: SharedString,
    snippet: String,
    /// Caret offset relative to the start of `snippet`.
    caret: usize,
}

fn slash_items() -> Vec<Item> {
    let fixed = |icon, key, snippet: &str| Item {
        icon,
        label: t(key),
        caret: snippet.len(),
        snippet: snippet.to_owned(),
    };
    let block = |icon, key, snippet: &str, caret: usize| Item {
        icon,
        label: t(key),
        snippet: snippet.to_owned(),
        caret,
    };
    vec![
        fixed("heading-1", "menu.paragraph.heading1", "# "),
        fixed("heading-2", "menu.paragraph.heading2", "## "),
        fixed("heading-3", "menu.paragraph.heading3", "### "),
        fixed("list", "menu.paragraph.bulletList", "- "),
        fixed("list-ordered", "menu.paragraph.orderedList", "1. "),
        fixed("list-todo", "menu.paragraph.taskList", "- [ ] "),
        fixed("text-quote", "menu.paragraph.quoteBlock", "> "),
        fixed("separator-horizontal", "menu.paragraph.horizontalRule", "---\n\n"),
        block(
            "table",
            "menu.paragraph.table",
            "| Col 1 | Col 2 |\n| --- | --- |\n|  |  |\n",
            2,
        ),
        block("square-code", "menu.paragraph.codeFences", "```\n\n```", 4),
        block("sigma", "menu.paragraph.mathBlock", "$$\n\n$$", 3),
        block("info", "app.insert.alertNote", "> [!NOTE]\n> ", 12),
        block(
            "git-branch",
            "app.quick.mermaid",
            "```mermaid\nflowchart LR\n  A --> B\n```",
            11,
        ),
        block(
            "workflow",
            "app.quick.flowchart",
            "```flow\nst=>start: Start\ne=>end: End\nst->e\n```",
            8,
        ),
        block(
            "arrow-left-right",
            "app.quick.sequence",
            "```sequence\nAlice->Bob: Hello\nBob-->>Alice: OK\n```",
            12,
        ),
        block(
            "chart-bar",
            "app.quick.vegaLite",
            "```vega-lite\n{\"data\":{\"values\":[{\"x\":\"A\",\"y\":10},{\"x\":\"B\",\"y\":25}]},\"mark\":\"bar\",\"encoding\":{\"x\":{\"field\":\"x\"},\"y\":{\"field\":\"y\"}}}\n```",
            13,
        ),
    ]
}

fn slug(text: &str) -> String {
    text.to_lowercase()
        .replace(' ', "-")
        .chars()
        .filter(|c| c.is_alphanumeric() || "-_".contains(*c))
        .collect()
}

/// Detects an active `/query` or `@query` token ending at `caret`.
pub fn detect(text: &str, caret: usize) -> Option<(Trigger, usize, String)> {
    let caret = text.floor_char_boundary(caret.min(text.len()));
    let line_start = text[..caret].rfind('\n').map_or(0, |at| at + 1);
    let before = &text[line_start..caret];
    let trigger_pos = before.rfind(['/', '@'])?;
    let trigger_byte = line_start + trigger_pos;
    let ch = text[trigger_byte..].chars().next()?;
    let trigger = match ch {
        '/' => Trigger::Slash,
        '@' => Trigger::At,
        _ => return None,
    };
    let prev = before[..trigger_pos].chars().next_back();
    if trigger == Trigger::Slash && prev.is_some_and(|p| !p.is_whitespace()) {
        return None;
    }
    if trigger == Trigger::At && prev.is_some_and(|p| p.is_alphanumeric() || p == '_') {
        return None;
    }
    let query = &before[trigger_pos + ch.len_utf8()..];
    if query.len() > 32 || query.contains(' ') || query.contains('\t') {
        return None;
    }
    Some((trigger, trigger_byte, query.to_owned()))
}

impl Workspace {
    pub fn update_quick_insert(&mut self, cx: &mut Context<Self>) {
        if !self.settings.quick_insert {
            self.quick = None;
            return;
        }
        let Some(tab) = self.tab() else {
            self.quick = None;
            return;
        };
        if tab.mode != crate::session::Mode::Editing {
            self.quick = None;
            return;
        }
        let Body::Live(editor) = &tab.body else {
            self.quick = None;
            return;
        };
        let editor = editor.read(cx);
        let sel = editor.selection();
        if !sel.is_empty() {
            self.quick = None;
            return;
        }
        let found = detect(editor.text(), sel.start);
        match found {
            Some((trigger, start, query)) => {
                let selected = self
                    .quick
                    .as_ref()
                    .filter(|q| q.trigger == trigger && q.start == start && q.query == query)
                    .map_or(0, |q| q.selected);
                self.quick = Some(QuickInsert {
                    trigger,
                    start,
                    query,
                    selected,
                });
            }
            None => self.quick = None,
        }
    }

    fn quick_items(&self, state: &QuickInsert) -> Vec<Item> {
        let needle = state.query.to_lowercase();
        let all = match state.trigger {
            Trigger::Slash => slash_items(),
            Trigger::At => {
                let mut items = Vec::new();
                if let Some(tab) = self.tab() {
                    for h in &tab.analysis.headings {
                        let snippet = format!("[{}](#{})", h.text, slug(&h.text));
                        items.push(Item {
                            icon: "hash",
                            label: SharedString::from(h.text.clone()),
                            caret: snippet.len(),
                            snippet,
                        });
                    }
                }
                for bm in &self.session.bookmarks {
                    let snippet = format!("[{}]({})", bm.label, bm.path.display());
                    items.push(Item {
                        icon: "bookmark",
                        label: SharedString::from(bm.label.clone()),
                        caret: snippet.len(),
                        snippet,
                    });
                }
                items
            }
        };
        all.into_iter()
            .filter(|item| needle.is_empty() || item.label.to_lowercase().contains(&needle))
            .collect()
    }

    pub fn step_quick(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(state) = &self.quick else {
            return;
        };
        let count = self.quick_items(state).len();
        if count == 0 {
            return;
        }
        if let Some(state) = &mut self.quick {
            state.selected = (state.selected as isize + delta).rem_euclid(count as isize) as usize;
        }
        cx.notify();
    }

    pub fn accept_quick(&mut self, index: Option<usize>, cx: &mut Context<Self>) -> bool {
        let Some(state) = self.quick.take() else {
            return false;
        };
        let items = self.quick_items(&state);
        let idx = index.unwrap_or(state.selected);
        let Some(item) = items.get(idx) else {
            return false;
        };
        let Some(editor) = self.tab().and_then(|t| t.live()).cloned() else {
            return false;
        };
        let start = state.start;
        let end = start + 1 + state.query.len();
        let snippet = item.snippet.clone();
        let caret = start + item.caret.min(snippet.len());
        editor.update(cx, |e, cx| {
            let text_len = e.text().len();
            let s = e.text().floor_char_boundary(start.min(text_len));
            let t = e.text().floor_char_boundary(end.min(text_len));
            e.replace_range(s..t, &snippet, cx);
            let safe_caret = e.text().floor_char_boundary(caret.min(e.text().len()));
            e.set_cursor(safe_caret, cx);
            cx.emit(EditorEvent::Changed);
        });
        self.quick = None;
        cx.notify();
        true
    }

    pub fn render_quick_insert(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.quick.as_ref()?;
        let items = self.quick_items(state);
        if items.is_empty() {
            return None;
        }
        let colors = cx.theme().colors;
        let selected = state.selected.min(items.len().saturating_sub(1));
        let heading = t(match state.trigger {
            Trigger::Slash => "app.quick.slashTitle",
            Trigger::At => "app.quick.atTitle",
        });
        let rows = items.iter().enumerate().map(|(idx, item)| {
            let on = idx == selected;
            h_flex()
                .id(("qi-item", idx))
                .w_full()
                .h(px(30.))
                .px_2p5()
                .gap_2()
                .rounded_md()
                .cursor_pointer()
                .text_xs()
                .when(on, |r| {
                    r.bg(colors.primary.opacity(0.18))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .hover(|r| r.bg(colors.accent))
                .child(icon(item.icon).small().text_color(colors.primary))
                .child(div().flex_1().min_w_0().truncate().child(item.label.clone()))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.accept_quick(Some(idx), cx);
                    }),
                )
        });
        let popup = v_flex()
            .id("quick-insert")
            .role(Role::ListBox)
            .aria_label(heading.clone())
            .absolute()
            .bottom(px(58.))
            .left(px(280.))
            .w(px(280.))
            .max_h(px(320.))
            .p_1p5()
            .gap_0p5()
            .bg(colors.popover)
            .text_color(colors.popover_foreground)
            .border_1()
            .border_color(colors.border)
            .rounded_lg()
            .shadow_xl()
            .occlude()
            .child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.muted_foreground)
                    .child(heading),
            )
            .child(
                v_flex()
                    .id("qi-list")
                    .max_h(px(270.))
                    .overflow_y_scroll()
                    .children(rows),
            );
        Some(popup.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_slash_and_at_triggers() {
        assert_eq!(detect("/tab", 4), Some((Trigger::Slash, 0, "tab".into())));
        assert_eq!(detect("hi /h1", 6), Some((Trigger::Slash, 3, "h1".into())));
        assert_eq!(detect("https://a/b", 11), None);
        assert_eq!(detect("@int", 4), Some((Trigger::At, 0, "int".into())));
        assert_eq!(detect("a@b", 3), None);
        assert_eq!(detect("see @sec", 8), Some((Trigger::At, 4, "sec".into())));
    }
}

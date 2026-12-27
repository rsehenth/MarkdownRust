//! Quick insert menus: `/` alone in a paragraph offers blocks and diagrams, as in 1.3.0, and `@`
//! offers links to the headings of the document and to the bookmarks.
use crate::chrome::icon;
use crate::commands::ALERTS;
use crate::format;
use crate::i18n::t;
use crate::session::Mode;
use crate::text::anchors;
use crate::workspace::{Tab, Workspace};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Pixels, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme, Sizable, h_flex, v_flex};
use std::ops::Range;
use zorite_editor::{EditorEvent, TurnKind};

const WIDTH: f32 = 280.;
const HEIGHT: f32 = 320.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Slash,
    At,
}

/// Where the menu goes: under the line it belongs to, or over it near the end of the window.
#[derive(Clone, Copy, PartialEq)]
struct Spot {
    left: Pixels,
    /// From the top of the window when `under`, from its bottom otherwise.
    edge: Pixels,
    under: bool,
}

pub struct QuickInsert {
    pub trigger: Trigger,
    /// Byte offset of the `/` or `@` character in the document.
    pub start: usize,
    /// Filter query typed after the trigger.
    pub query: String,
    pub selected: usize,
    /// Known after the line is painted; until then the menu is not drawn.
    spot: Option<Spot>,
    scroll: ScrollHandle,
}

struct Item {
    icon: &'static str,
    label: SharedString,
    /// Other names to find it by, in any language of the interface.
    words: &'static str,
    text: String,
    /// What to select in `text`. Without it the caret goes after the block.
    inside: Option<Range<usize>>,
    /// Drawn only in part: the menu says so.
    partial: bool,
}

fn slash_items() -> Vec<Item> {
    let item = |icon, key, words, text: String, inside| Item {
        icon,
        label: t(key),
        words,
        text,
        inside,
        partial: false,
    };
    // The caret goes to the end of a short block and selects the sample of a diagram.
    let start = |icon, key, words, text: &str| {
        item(
            icon,
            key,
            words,
            text.to_owned(),
            Some(text.len()..text.len()),
        )
    };
    let fence = |icon, key, words, open: &str, body: &str, close: &str| {
        let from = open.len() + 1;
        let text = format!("{open}\n{body}\n{close}");
        item(icon, key, words, text, Some(from..from + body.len()))
    };
    let (table, cell) = format::table();
    let mut list = vec![
        start(
            "heading-1",
            "menu.paragraph.heading1",
            "h1 heading title",
            "# ",
        ),
        start(
            "heading-2",
            "menu.paragraph.heading2",
            "h2 heading title",
            "## ",
        ),
        start(
            "heading-3",
            "menu.paragraph.heading3",
            "h3 heading title",
            "### ",
        ),
        start(
            "heading-4",
            "menu.paragraph.heading4",
            "h4 heading title",
            "#### ",
        ),
        start(
            "heading-5",
            "menu.paragraph.heading5",
            "h5 heading title",
            "##### ",
        ),
        start(
            "heading-6",
            "menu.paragraph.heading6",
            "h6 heading title",
            "###### ",
        ),
        start("list", "menu.paragraph.bulletList", "bullet list ul", "- "),
        start(
            "list-ordered",
            "menu.paragraph.orderedList",
            "ordered numbered list ol",
            "1. ",
        ),
        start(
            "list-todo",
            "menu.paragraph.taskList",
            "task todo check list",
            "- [ ] ",
        ),
        start(
            "text-quote",
            "menu.paragraph.quoteBlock",
            "quote blockquote",
            "> ",
        ),
        item(
            "separator-horizontal",
            "menu.paragraph.horizontalRule",
            "horizontal rule line hr",
            "---".into(),
            None,
        ),
        item("table", "menu.paragraph.table", "table", table, Some(cell)),
        fence(
            "square-code",
            "menu.paragraph.codeFences",
            "code",
            "```",
            "",
            "```",
        ),
        fence(
            "sigma",
            "menu.paragraph.mathBlock",
            "math formula",
            "$$",
            "",
            "$$",
        ),
    ];
    list.extend(ALERTS.iter().enumerate().map(|(index, (_, key))| {
        let (text, inside) = format::alert(index);
        item("info", key, "alert callout", text, Some(inside))
    }));
    list.extend([
        fence(
            "git-branch",
            "app.quick.mermaid",
            "mermaid",
            "```mermaid",
            "flowchart LR\n  A --> B",
            "```",
        ),
        fence(
            "workflow",
            "app.quick.flowchart",
            "flowchart",
            "```flowchart",
            "st=>start: Start\ne=>end: End\nst->e",
            "```",
        ),
        fence(
            "arrow-left-right",
            "app.quick.sequence",
            "sequence",
            "```sequence",
            "Alice->Bob: Hello\nBob-->>Alice: OK",
            "```",
        ),
        Item {
            partial: true,
            ..fence(
                "chart-bar",
                "app.quick.vegaLite",
                "chart vega",
                "```vega-lite",
                concat!(
                    "{\n  \"data\": {\"values\": [{\"x\": \"A\", \"y\": 10}, {\"x\": \"B\", \"y\": 25}]},\n",
                    "  \"mark\": \"bar\",\n",
                    "  \"encoding\": {\"x\": {\"field\": \"x\"}, \"y\": {\"field\": \"y\"}}\n}"
                ),
                "```",
            )
        },
    ]);
    list
}

/// Lower case without accents: `codigo` finds "Código".
fn fold(text: &str) -> String {
    let plain = |c| match c {
        'á' | 'à' | 'â' | 'ã' => 'a',
        'é' | 'ê' => 'e',
        'í' => 'i',
        'ó' | 'ô' | 'õ' => 'o',
        'ú' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    };
    text.to_lowercase().chars().map(plain).collect()
}

/// Finds the `/query` or `@query` that ends at `caret`. A `/` only counts alone in its line: in
/// the middle of a text it is just a slash.
pub fn detect(text: &str, caret: usize) -> Option<(Trigger, usize, String)> {
    let caret = text.floor_char_boundary(caret.min(text.len()));
    let line_start = text[..caret].rfind('\n').map_or(0, |at| at + 1);
    let before = &text[line_start..caret];
    let word = |query: &str| query.len() <= 32 && !query.contains(char::is_whitespace);
    if let Some(query) = before.strip_prefix('/') {
        let alone = text[caret..].chars().next().is_none_or(|c| c == '\n');
        return (alone && word(query)).then(|| (Trigger::Slash, line_start, query.to_owned()));
    }
    let at = before.rfind('@')?;
    let (left, query) = (&before[..at], &before[at + 1..]);
    let address = left.ends_with(|c: char| c.is_alphanumeric() || c == '_');
    (!address && word(query)).then(|| (Trigger::At, line_start + at, query.to_owned()))
}

impl Workspace {
    pub fn update_quick_insert(&mut self, cx: &mut Context<Self>) {
        let old = self.quick.take();
        let editing = self.tab().filter(|tab| tab.mode == Mode::Editing);
        let Some(editor) = editing.and_then(Tab::live) else {
            return;
        };
        let editor = editor.read(cx);
        let caret = editor.selection();
        if !self.settings.quick_insert || !caret.is_empty() {
            return;
        }
        let Some((trigger, start, query)) = detect(editor.text(), caret.start) else {
            return;
        };
        // Code and formulas are literal, and a block needs a plain paragraph to take its place.
        let fits = match editor.formats().0 {
            TurnKind::Code | TurnKind::Math => false,
            kind => trigger == Trigger::At || kind == TurnKind::Text,
        };
        if !fits {
            return;
        }
        let old = old.filter(|old| old.trigger == trigger && old.start == start);
        let same = old.as_ref().filter(|old| old.query == query);
        let state = QuickInsert {
            trigger,
            start,
            selected: same.map_or(0, |old| old.selected),
            query,
            spot: old.as_ref().and_then(|old| old.spot),
            scroll: old.map(|old| old.scroll).unwrap_or_default(),
        };
        // Without anything to offer, the keys go on to the editor.
        if !self.quick_items(&state).is_empty() {
            self.quick = Some(state);
        }
    }

    fn quick_items(&self, state: &QuickInsert) -> Vec<Item> {
        let mut all = match state.trigger {
            Trigger::Slash => slash_items(),
            Trigger::At => self.links(),
        };
        let needle = fold(&state.query);
        let names = |item: &Item| format!("{} {}", fold(&item.label), item.words);
        all.retain(|item| names(item).contains(&needle));
        // Words that begin with the query come first.
        all.sort_by_key(|item| {
            let names = names(item);
            let mut words = names.split([' ', '(']);
            !words.any(|word| word.starts_with(&needle))
        });
        all
    }

    /// Links to the headings and to the places marked in files.
    fn links(&self) -> Vec<Item> {
        let link = |icon, label: &str, address: String| {
            let name = label.replace('[', "\\[").replace(']', "\\]");
            Item {
                icon,
                label: label.to_owned().into(),
                words: "",
                text: format!("[{name}]({address})"),
                inside: None,
                partial: false,
            }
        };
        let Some(tab) = self.tab() else {
            return Vec::new();
        };
        let headings = &tab.analysis.headings;
        let folder = tab.folder();
        let headings = headings.iter().zip(anchors(headings));
        let headings = headings.map(|(h, anchor)| link("hash", &h.text, format!("#{anchor}")));
        let marks = self.session.bookmarks.iter();
        let marks = marks.map(|mark| {
            link(
                "bookmark",
                &mark.label,
                format::address(&mark.path, &folder),
            )
        });
        headings.chain(marks).collect()
    }

    /// After each paint: the line of the menu has a place now.
    pub fn place_quick(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(start) = self.quick.as_ref().map(|state| state.start) else {
            return;
        };
        let line = self.tab().and_then(Tab::live);
        let Some(line) = line.and_then(|editor| editor.read(cx).offset_screen_bounds(start)) else {
            return;
        };
        let view = window.viewport_size();
        let room = px(HEIGHT + 8.);
        let under = line.bottom() + room <= view.height || line.top() < room;
        let gap = px(4.);
        let spot = Spot {
            left: line.left().min(view.width - px(WIDTH + 8.)).max(px(8.)),
            edge: if under {
                line.bottom() + gap
            } else {
                view.height - line.top() + gap
            },
            under,
        };
        if let Some(state) = &mut self.quick
            && state.spot != Some(spot)
        {
            state.spot = Some(spot);
            window.on_next_frame(|window, _| window.refresh());
        }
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
            state.scroll.scroll_to_item(state.selected);
        }
        cx.notify();
    }

    pub fn accept_quick(&mut self, index: Option<usize>, cx: &mut Context<Self>) -> bool {
        // The text may have changed since the menu was drawn.
        self.update_quick_insert(cx);
        let Some(state) = self.quick.take() else {
            return false;
        };
        let items = self.quick_items(&state);
        let idx = index.unwrap_or(state.selected);
        let Some(item) = items.get(idx) else {
            return false;
        };
        let Some(editor) = self.tab().and_then(Tab::live).cloned() else {
            return false;
        };
        let range = state.start..state.start + 1 + state.query.len();
        editor.update(cx, |editor, cx| match state.trigger {
            Trigger::Slash => {
                format::replace_line(editor, range, &item.text, item.inside.clone(), cx)
            }
            Trigger::At => {
                let end = range.start + item.text.len();
                editor.replace_range(range, &item.text, cx);
                editor.set_cursor(end, cx);
                cx.emit(EditorEvent::Changed);
            }
        });
        cx.notify();
        true
    }

    pub fn render_quick_insert(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.quick.as_ref()?;
        let spot = state.spot?;
        let items = self.quick_items(state);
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
                .role(Role::ListBoxOption)
                .aria_label(item.label.clone())
                .aria_selected(on)
                .flex_shrink_0()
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
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(item.label.clone()),
                )
                .when(item.partial, |row| {
                    row.tooltip(|window, cx| {
                        Tooltip::new(t("app.quick.partialDesc")).build(window, cx)
                    })
                    .child(
                        div()
                            .text_color(colors.muted_foreground)
                            .child(t("app.quick.partial")),
                    )
                })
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
            .left(spot.left)
            .map(|menu| match spot.under {
                true => menu.top(spot.edge),
                false => menu.bottom(spot.edge),
            })
            .w(px(WIDTH))
            .max_h(px(HEIGHT))
            .p_1p5()
            .gap_0p5()
            .bg(colors.popover)
            .text_color(colors.popover_foreground)
            .border_1()
            .border_color(colors.border)
            .rounded_lg()
            .shadow_xl()
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.quick = None;
                cx.notify();
            }))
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
                    .track_scroll(&state.scroll)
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
        // In the middle of a text, a list or a quote it is only a slash.
        for text in ["hi /h1", "- /h1", "> /h1", "/usr bin"] {
            assert_eq!(detect(text, text.len()), None, "{text}");
        }
        assert_eq!(detect("/tab after", 4), None);
        assert_eq!(detect("a\n/t\nb", 4), Some((Trigger::Slash, 2, "t".into())));
        assert_eq!(detect("https://a/b", 11), None);
        assert_eq!(detect("@int", 4), Some((Trigger::At, 0, "int".into())));
        assert_eq!(detect("a@b", 3), None);
        assert_eq!(detect("see @sec", 8), Some((Trigger::At, 4, "sec".into())));
    }
}

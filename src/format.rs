//! Formatting and insertion in the visual editor. The editor knows the block rules; this file
//! only decides what to write.
use crate::commands::{ALERTS, Command, Wrap};
use crate::i18n::tf;
use gpui::{Context, Window};
use zorite_editor::{EditorEvent, EditorState, TurnKind};

const HEADINGS: [TurnKind; 6] = [
    TurnKind::H1,
    TurnKind::H2,
    TurnKind::H3,
    TurnKind::H4,
    TurnKind::H5,
    TurnKind::H6,
];

fn markers(wrap: Wrap) -> (&'static str, &'static str) {
    match wrap {
        Wrap::Bold => ("**", "**"),
        Wrap::Italic => ("*", "*"),
        Wrap::Underline => ("<u>", "</u>"),
        Wrap::Strike => ("~~", "~~"),
        Wrap::Highlight => ("==", "=="),
        Wrap::Code => ("`", "`"),
        Wrap::Math => ("$", "$"),
    }
}

/// The heading `step` levels away; past the smallest one there is plain text.
fn shifted(kind: TurnKind, step: isize) -> Option<TurnKind> {
    let level = HEADINGS.iter().position(|own| *own == kind);
    match level {
        Some(level) => {
            let next = level.checked_add_signed(step)?;
            Some(HEADINGS.get(next).copied().unwrap_or(TurnKind::Text))
        }
        None => (kind == TurnKind::Text && step < 0).then_some(TurnKind::H6),
    }
}

/// Writes a block of its own after the one with the caret, or in its place when that is an empty
/// line. Selects `selected` inside the block, or puts the caret after it.
pub fn insert_block(
    editor: &mut EditorState,
    block: &str,
    selected: Option<&str>,
    cx: &mut Context<EditorState>,
) {
    let text = editor.text();
    let caret = editor.selection().end;
    let start = text[..caret].rfind('\n').map_or(0, |at| at + 1);
    let line_end = text[caret..].find('\n').map_or(text.len(), |at| caret + at);
    let (range, before) = if text[start..line_end].trim().is_empty() {
        // An empty line needs another one above it only when text is right above.
        let gap = if start == 0 || text[..start].ends_with("\n\n") {
            ""
        } else {
            "\n"
        };
        (start..line_end, gap)
    } else {
        // A paragraph, list or table goes on until the next empty line.
        let end = text[line_end..]
            .find("\n\n")
            .map_or(text.trim_end().len(), |at| line_end + at);
        (end.max(line_end)..end.max(line_end), "\n\n")
    };
    let rest = &text[range.end..];
    let after = match rest.bytes().take_while(|byte| *byte == b'\n').count() {
        _ if rest.is_empty() => "\n",
        0 => "\n\n",
        1 if rest.len() > 1 => "\n",
        _ => "",
    };
    let begin = range.start + before.len();
    editor.replace_range(range, &format!("{before}{block}{after}"), cx);
    let found = selected.and_then(|part| block.find(part).map(|at| (at, part.len())));
    match found {
        Some((at, length)) => editor.select(begin + at..begin + at + length, cx),
        None => {
            let next = (begin + block.len() + 1).min(editor.text().len());
            editor.set_cursor(next, cx);
        }
    }
    cx.emit(EditorEvent::Changed);
}

pub fn insert_heading(editor: &mut EditorState, level: usize, cx: &mut Context<EditorState>) {
    let key = if level == 1 {
        "sideBar.toc.headingTitle"
    } else {
        "sideBar.toc.headingSubtitle"
    };
    let title = tf(key, &[("level", &level.to_string())]);
    insert_block(
        editor,
        &format!("{} {title}", "#".repeat(level)),
        Some(&title),
        cx,
    );
}

/// `[text](address)` around the selection, with the part still missing selected.
fn insert_link(editor: &mut EditorState, cx: &mut Context<EditorState>) {
    let range = editor.selection();
    let text = editor.text()[range.clone()].replace('\n', " ");
    editor.replace_range(range.clone(), &format!("[{text}](https://)"), cx);
    let caret = if text.is_empty() {
        range.start + 1
    } else {
        range.start + text.len() + 3 + "https://".len()
    };
    editor.set_cursor(caret, cx);
    cx.emit(EditorEvent::Changed);
}

pub fn insert_image(editor: &mut EditorState, address: &str, cx: &mut Context<EditorState>) {
    let range = editor.selection();
    let text = editor.text()[range.clone()].replace('\n', " ");
    let address = address
        .replace('\\', "/")
        .replace(' ', "%20")
        .replace(')', "%29");
    editor.replace_range(range, &format!("![{text}]({address})"), cx);
    cx.emit(EditorEvent::Changed);
}

pub fn run(
    editor: &mut EditorState,
    command: Command,
    column: &str,
    window: &mut Window,
    cx: &mut Context<EditorState>,
) {
    let (kind, _) = editor.formats();
    match command {
        // Choosing the kind the block already has brings back plain text.
        Command::Turn(next) if next == kind => editor.turn_into(TurnKind::Text, window, cx),
        Command::Turn(next) => editor.turn_into(next, window, cx),
        Command::Promote | Command::Demote => {
            let step = if command == Command::Promote { -1 } else { 1 };
            if let Some(next) = shifted(kind, step) {
                editor.turn_into(next, window, cx);
            }
        }
        Command::Wrap(wrap) => {
            let (open, close) = markers(wrap);
            editor.toggle_wrap_pair(open, close, cx);
        }
        Command::ClearFormat => clear(editor, cx),
        Command::Link => insert_link(editor, cx),
        Command::Table => {
            let names = [1, 2, 3].map(|n| format!("{column} {n}"));
            let row = "|  |  |  |";
            let table = format!(
                "| {} |\n| --- | --- | --- |\n{row}\n{row}",
                names.join(" | ")
            );
            insert_block(editor, &table, Some(&names[0]), cx);
        }
        Command::Alert(index) => {
            let name = ALERTS[index.min(ALERTS.len() - 1)].0;
            let range = editor.selection();
            let text = editor.text()[range.clone()].trim().to_owned();
            if text.is_empty() {
                insert_block(editor, &format!("> [!{name}]\n> "), Some(""), cx);
                let end = editor.selection().start + name.len() + 8;
                editor.set_cursor(end.min(editor.text().len()), cx);
            } else {
                let text = text.replace('\n', "\n> ");
                editor.replace_range(range, &format!("> [!{name}]\n> {text}"), cx);
                cx.emit(EditorEvent::Changed);
            }
        }
        Command::Rule => insert_block(editor, "---", None, cx),
        _ => {}
    }
}

/// Takes off the formats around the caret or the selection, one marker pair at a time.
fn clear(editor: &mut EditorState, cx: &mut Context<EditorState>) {
    let all = [
        Wrap::Bold,
        Wrap::Italic,
        Wrap::Underline,
        Wrap::Strike,
        Wrap::Highlight,
        Wrap::Code,
    ];
    for _ in 0..all.len() {
        let (_, now) = editor.formats();
        let on = [
            now.bold,
            now.italic,
            now.underline,
            now.strike,
            now.highlight,
            now.code,
        ];
        let Some(first) = on.iter().position(|on| *on) else {
            break;
        };
        let (open, close) = markers(all[first]);
        let before = editor.text().len();
        editor.toggle_wrap_pair(open, close, cx);
        if editor.text().len() > before {
            // Written with other markers, such as `__`: put the text back.
            editor.toggle_wrap_pair(open, close, cx);
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    /// `^` marks the caret or both ends of the selection.
    fn after(
        cx: &mut TestAppContext,
        text: &str,
        act: impl FnOnce(&mut EditorState, &mut Window, &mut Context<EditorState>) + 'static,
    ) -> String {
        let window = cx.add_window(EditorState::new);
        let settings = crate::settings::Settings::default();
        let style = crate::theme::Look::new(&settings, false).syntax(&settings);
        let parts: Vec<_> = text.split('^').map(str::to_owned).collect();
        let (start, end) = (parts[0].len(), parts[..parts.len() - 1].concat().len());
        window
            .update(cx, |editor, window, cx| {
                editor.set_markdown_style(style, cx);
                editor.set_text(parts.concat(), cx);
                editor.select(start..end, cx);
                act(editor, window, cx);
                let (mut shown, chosen) = (editor.text().to_owned(), editor.selection());
                shown.insert(chosen.end, '^');
                if !chosen.is_empty() {
                    shown.insert(chosen.start, '^');
                }
                shown
            })
            .unwrap()
    }

    #[gpui::test]
    fn blocks_are_inserted_apart_from_their_neighbors(cx: &mut TestAppContext) {
        let rule = |e: &mut EditorState, _: &mut Window, cx: &mut Context<EditorState>| {
            insert_block(e, "---", None, cx)
        };
        assert_eq!(after(cx, "^", rule), "---\n^");
        assert_eq!(
            after(cx, "one^ two\nthree\n\nnext\n", rule),
            "one two\nthree\n\n---\n^\nnext\n"
        );
        assert_eq!(after(cx, "one\n\n^\n\nnext", rule), "one\n\n---\n^\nnext");
        assert_eq!(after(cx, "one^", rule), "one\n\n---\n^");
        crate::i18n::set(crate::i18n::Language::English);
        let heading = after(cx, "one^\n", |e, _, cx| insert_heading(e, 2, cx));
        assert_eq!(heading, "one\n\n## ^Subtitle H2^\n");
    }

    #[gpui::test]
    fn commands_write_the_expected_markdown(cx: &mut TestAppContext) {
        for (text, command, expected) in [
            ("# a^", Command::Turn(TurnKind::H1), "a^"),
            ("a^", Command::Turn(TurnKind::Bullet), "- a^"),
            ("## a^", Command::Promote, "# a^"),
            ("###### a^", Command::Demote, "a^"),
            ("^a^", Command::Link, "[a](https://^)"),
            ("**^a^**", Command::ClearFormat, "^a^"),
            ("^", Command::Alert(1), "> [!TIP]\n> ^\n"),
            ("a ^b^", Command::Wrap(Wrap::Code), "a `^b^`"),
        ] {
            let shown = after(cx, text, move |e, w, cx| run(e, command, "Column", w, cx));
            assert_eq!(shown, expected, "{command:?} on {text}");
        }
        let table = after(cx, "^", |e, w, cx| run(e, Command::Table, "C", w, cx));
        assert!(
            table.starts_with("| ^C 1^ | C 2 | C 3 |\n| --- |"),
            "{table}"
        );
    }
}

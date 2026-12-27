//! Formatting and insertion in the visual editor. The editor knows the block rules; this file
//! only decides what to write.
use crate::commands::{ALERTS, Command, Wrap};
use crate::i18n::tf;
use gpui::{Context, Window};
use std::ops::Range;
use std::path::Path;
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

/// What is around the caret, as far as the commands care.
pub struct Place {
    kind: TurnKind,
    pub table: bool,
    /// The selection goes over more than one line.
    lines: bool,
    /// The selection takes a border between two cells.
    cells: bool,
}

impl Place {
    pub fn of(editor: &EditorState) -> Self {
        let chosen = editor.selection();
        Self {
            kind: editor.formats().0,
            table: editor.in_table(),
            lines: editor.text()[chosen.clone()].contains('\n'),
            cells: editor.crosses_cells(&chosen),
        }
    }

    /// Whether the command makes sense here. The panel turns the others off, as in 1.3.0, and the
    /// menus and keys explain it instead of breaking the block.
    pub fn takes(&self, command: Command) -> bool {
        match command {
            // Code and formulas are literal; only the block itself can be taken off.
            _ if matches!(self.kind, TurnKind::Code | TurnKind::Math) => {
                command == Command::Turn(self.kind) || command == Command::Turn(TurnKind::Text)
            }
            Command::Link | Command::Image => !self.lines && !self.cells,
            Command::Wrap(_) | Command::ClearFormat => self.lines || !self.cells,
            _ => !self.table,
        }
    }
}

/// Writes a block of its own after the one with the caret, or in its place when that is an empty
/// line. Selects the part `inside` the block, or puts the caret after it.
pub fn insert_block(
    editor: &mut EditorState,
    block: &str,
    inside: Option<Range<usize>>,
    cx: &mut Context<EditorState>,
) {
    let text = editor.text();
    let caret = editor.selection().end;
    let start = text[..caret].rfind('\n').map_or(0, |at| at + 1);
    let line_end = text[caret..].find('\n').map_or(text.len(), |at| caret + at);
    if text[start..line_end].trim().is_empty() {
        return replace_line(editor, start..line_end, block, inside, cx);
    }
    // A paragraph, list or table goes on until the next empty line.
    let end = text[line_end..]
        .find("\n\n")
        .map_or(text.trim_end().len(), |at| line_end + at)
        .max(line_end);
    write_block(editor, end..end, "\n\n", block, inside, cx);
}

/// The same in place of a whole line.
pub fn replace_line(
    editor: &mut EditorState,
    line: Range<usize>,
    block: &str,
    inside: Option<Range<usize>>,
    cx: &mut Context<EditorState>,
) {
    // It needs an empty line above only when text is right above.
    let above = &editor.text()[..line.start];
    let gap = if above.is_empty() || above.ends_with("\n\n") {
        ""
    } else {
        "\n"
    };
    write_block(editor, line, gap, block, inside, cx);
}

fn write_block(
    editor: &mut EditorState,
    range: Range<usize>,
    before: &str,
    block: &str,
    inside: Option<Range<usize>>,
    cx: &mut Context<EditorState>,
) {
    let rest = &editor.text()[range.end..];
    let after = match rest.bytes().take_while(|byte| *byte == b'\n').count() {
        _ if rest.is_empty() => "\n",
        0 => "\n\n",
        1 if rest.len() > 1 => "\n",
        _ => "",
    };
    let begin = range.start + before.len();
    editor.replace_range(range, &format!("{before}{block}{after}"), cx);
    match inside {
        Some(part) => editor.select(begin + part.start..begin + part.end, cx),
        None => {
            let next = (begin + block.len() + 1).min(editor.text().len());
            editor.set_cursor(next, cx);
        }
    }
    cx.emit(EditorEvent::Changed);
}

/// An empty table and the place of its first cell. The cells start empty, as in 1.3.0: Tab and
/// typing fill them one by one.
pub fn table() -> (String, Range<usize>) {
    let row = "|  |  |  |";
    (format!("{row}\n| --- | --- | --- |\n{row}\n{row}"), 2..2)
}

/// A GitHub alert and the place of its text.
pub fn alert(index: usize) -> (String, Range<usize>) {
    let name = ALERTS[index.min(ALERTS.len() - 1)].0;
    let block = format!("> [!{name}]\n> ");
    let end = block.len();
    (block, end..end)
}

pub fn insert_heading(editor: &mut EditorState, level: usize, cx: &mut Context<EditorState>) {
    let key = if level == 1 {
        "sideBar.toc.headingTitle"
    } else {
        "sideBar.toc.headingSubtitle"
    };
    let title = tf(key, &[("level", &level.to_string())]);
    let block = format!("{} {title}", "#".repeat(level));
    insert_block(editor, &block, Some(level + 1..block.len()), cx);
}

/// Where the link with the caret is in `line`, and its text.
fn link_around(line: &str, column: usize) -> Option<(Range<usize>, &str)> {
    let link = regex::Regex::new(r"\[((?:\\.|[^\[\]\\])*)\]\([^()\s]*\)").ok()?;
    let found = link.captures_iter(line).find(|found| {
        let all = found.get(0).unwrap().range();
        all.start <= column && column <= all.end && !line[..all.start].ends_with('!')
    })?;
    Some((found.get(0)?.range(), found.get(1)?.as_str()))
}

/// `[text](address)` around the selection, with the part still missing selected. On a link, takes
/// it off and keeps its text.
fn toggle_link(editor: &mut EditorState, cx: &mut Context<EditorState>) {
    let range = editor.selection();
    let start = editor.text()[..range.start]
        .rfind('\n')
        .map_or(0, |at| at + 1);
    let line = editor.text()[start..]
        .split('\n')
        .next()
        .unwrap_or_default();
    if let Some((link, text)) = link_around(line, range.start - start) {
        let (link, text) = (start + link.start..start + link.end, text.to_owned());
        let caret = range
            .start
            .saturating_sub(1)
            .clamp(link.start, link.start + text.len());
        editor.replace_range(link, &text, cx);
        editor.set_cursor(caret, cx);
        return cx.emit(EditorEvent::Changed);
    }
    if editor.formats().1.link {
        return; // A bare address is a link by itself.
    }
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

/// The address of a file for a link or picture. Relative when it is beside or below the document,
/// so both can move together.
pub fn address(path: &Path, folder: &Path) -> String {
    let near = path.strip_prefix(folder).unwrap_or(path);
    let mut address = near.display().to_string();
    if near.is_absolute() {
        address.insert_str(0, "file:///");
    }
    let codes = [
        ("%", "%25"),
        ("\\", "/"),
        (" ", "%20"),
        ("(", "%28"),
        (")", "%29"),
        ("#", "%23"),
    ];
    codes
        .iter()
        .fold(address, |text, (from, to)| text.replace(from, to))
}

pub fn insert_image(editor: &mut EditorState, address: &str, cx: &mut Context<EditorState>) {
    let range = editor.selection();
    let text = editor.text()[range.clone()].replace('\n', " ");
    editor.replace_range(range, &format!("![{text}]({address})"), cx);
    cx.emit(EditorEvent::Changed);
}

pub fn run(
    editor: &mut EditorState,
    command: Command,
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
        Command::Link => toggle_link(editor, cx),
        Command::Table => {
            let (table, cell) = table();
            insert_block(editor, &table, Some(cell), cx);
        }
        Command::Alert(index) => {
            let range = editor.selection();
            let (block, inside) = alert(index);
            let text = editor.text()[range.clone()].trim().to_owned();
            if text.is_empty() {
                insert_block(editor, &block, Some(inside), cx);
            } else {
                let text = text.replace('\n', "\n> ");
                editor.replace_range(range, &format!("{block}{text}"), cx);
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
            (
                "see [si^te](https://a.b) now",
                Command::Link,
                "see si^te now",
            ),
            ("Hel^lo", Command::Turn(TurnKind::H2), "## Hel^lo"),
            (
                "^one\n\ntwo^",
                Command::Turn(TurnKind::Bullet),
                "^- one\n\n- two^",
            ),
            (
                "^# One\n\n- two\n- [ ] three^",
                Command::Wrap(Wrap::Bold),
                "# ^**One**\n\n- **two**\n- [ ] **three**^",
            ),
            (
                "# ^**One**\n\n- **two**^",
                Command::Wrap(Wrap::Bold),
                "# ^One\n\n- two^",
            ),
            ("**^a^**", Command::Wrap(Wrap::Italic), "***^a^***"),
            ("***^a^***", Command::Wrap(Wrap::Italic), "**^a^**"),
            ("^a ^b", Command::Wrap(Wrap::Bold), "**^a^** b"),
            // Literal text and tables stay whole.
            ("```\na^b\n```", Command::Wrap(Wrap::Bold), "```\na^b\n```"),
            (
                "| a^ |\n| --- |\n| b |",
                Command::Turn(TurnKind::H1),
                "| a^ |\n| --- |\n| b |",
            ),
            ("**^a^**", Command::ClearFormat, "^a^"),
            ("^", Command::Alert(1), "> [!TIP]\n> ^\n"),
            ("a ^b^", Command::Wrap(Wrap::Code), "a `^b^`"),
        ] {
            let shown = after(cx, text, move |e, w, cx| run(e, command, w, cx));
            assert_eq!(shown, expected, "{command:?} on {text}");
        }
        let table = after(cx, "^", |e, w, cx| run(e, Command::Table, w, cx));
        assert!(table.starts_with("| ^ |  |  |\n| --- |"), "{table}");
    }

    #[gpui::test]
    fn commands_are_off_where_they_would_break_the_block(cx: &mut TestAppContext) {
        let (h1, bold) = (Command::Turn(TurnKind::H1), Command::Wrap(Wrap::Bold));
        for (text, command, expected) in [
            ("a^", h1, true),
            ("| a^ |\n| --- |", h1, false),
            ("| a^ |\n| --- |", Command::Table, false),
            ("| a^ |\n| --- |", bold, true),
            ("^| a |^\n| --- |", bold, false),
            ("| ^a | b^ |\n| --- | --- |", Command::Link, false),
            ("```\na^\n```", bold, false),
            ("```\na^\n```", Command::Turn(TurnKind::Code), true),
            ("$$\na^\n$$", Command::Link, false),
            ("^a\nb^", Command::Link, false),
            ("^a\nb^", bold, true),
        ] {
            after(cx, text, move |e, _, _| {
                assert_eq!(
                    Place::of(e).takes(command),
                    expected,
                    "{command:?} on {text}"
                )
            });
        }
    }

    #[gpui::test]
    fn the_caret_stays_in_the_cells_of_a_table(cx: &mut TestAppContext) {
        let text = "| a |  |\n| --- | --- |\n| b |  |";
        let window = cx.add_window(|window, cx| EditorState::new(window, cx).with_text(text));
        let places = window
            .update(cx, |editor, _, cx| {
                let mut places = vec![editor.cursor()];
                // Before the first border, in the blank cell, on the `|---|` line, after the end.
                for offset in [0, 7, 12, text.len()] {
                    editor.set_cursor(offset, cx);
                    places.push(editor.cursor());
                }
                places
            })
            .unwrap();
        assert_eq!(places, [2, 2, 6, 6, text.len() - 2]);
    }

    #[test]
    fn addresses_survive_spaces_and_signs() {
        let folder = Path::new(r"C:\My notes");
        let near = address(Path::new(r"C:\My notes\a (1) #2.md"), folder);
        assert_eq!(near, "a%20%281%29%20%232.md");
        let far = address(Path::new(r"D:\x y.md"), folder);
        assert_eq!(far, "file:///D:/x%20y.md");
        assert_eq!(
            crate::media::local_image(folder, &far),
            Some(r"D:\x y.md".into())
        );
    }
}

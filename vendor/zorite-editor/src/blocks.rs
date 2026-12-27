//! Editing rules between blocks, taken from the behavior of Markdown Core 1.3.0: Enter opens a new
//! paragraph, a table cell never lets its row break, and removing a marker leaves valid Markdown.
//! Each rule is one change of the text, so one undo.
use crate::{EditorState, markdown_syntax as syntax};
use gpui::Context;
use std::ops::Range;

fn is_fence(line: &str) -> bool {
    line.trim_start().starts_with("```")
}

impl EditorState {
    fn line(&self, row: usize) -> Option<&str> {
        let start = *self.line_starts().get(row)?;
        Some(&self.content[start..self.line_end(row)])
    }

    /// One change that leaves the caret `caret` bytes after the start of the new text.
    pub(crate) fn change(
        &mut self,
        range: Range<usize>,
        text: &str,
        caret: usize,
        cx: &mut Context<Self>,
    ) {
        let start = range.start;
        self.replace_range(range, text, cx);
        self.selected_range = start + caret..start + caret;
        cx.emit(crate::EditorEvent::Changed);
    }

    /// The contents of the table cells of a line, as document offsets. Empty outside a table.
    fn cells(&self, row: usize) -> Vec<Range<usize>> {
        let scan = self.scan_data();
        let in_table = scan.tables.iter().any(|table| table.lines.contains(&row));
        let (true, Some(line)) = (in_table, self.line(row)) else {
            return Vec::new();
        };
        let start = self.line_starts()[row];
        let cells = syntax::table_cell_ranges(line).into_iter();
        cells
            .map(|cell| start + cell.start..start + cell.end)
            .collect()
    }

    /// The table cell that holds `offset`.
    pub(crate) fn cell_at(&self, offset: usize) -> Option<Range<usize>> {
        let cells = self.cells(self.row_col(offset).0);
        cells
            .into_iter()
            .find(|cell| cell.start <= offset && offset <= cell.end)
    }

    /// The nearest place of a caret inside a cell. Before the first `|`, between two cells or on
    /// the `|---|` line, typing would break the table, and that line shows it all as source.
    pub(crate) fn caret_in_cell(&self, offset: usize) -> usize {
        let row = self.row_col(offset).0;
        let scan = self.scan_data();
        let Some(table) = scan.tables.iter().find(|t| t.lines.contains(&row)) else {
            return offset;
        };
        let separator = row == table.lines.start + 1;
        let cells = self.cells(if separator { table.lines.start } else { row });
        let near = |cell: &Range<usize>| offset.clamp(cell.start, cell.end);
        cells
            .iter()
            .map(near)
            .min_by_key(|place| place.abs_diff(offset))
            .unwrap_or(offset)
    }

    /// A drawn diagram takes the place of its opening fence. A caret put there goes to the first
    /// line of the source, or the first key would break the fence.
    pub(crate) fn caret_in_drawing(&self, offset: usize) -> usize {
        let row = self.row_col(offset).0;
        let scan = self.scan_data();
        let fence = |(rows, _): &&(Range<usize>, String)| rows.start == row && rows.len() > 2;
        match scan.mermaid.iter().find(fence) {
            Some(_) => self.line_starts()[row + 1],
            None => offset,
        }
    }

    /// Whether a range takes a border of a table, or goes from a cell to the text outside.
    pub fn crosses_cells(&self, range: &Range<usize>) -> bool {
        let (start, end) = (self.cell_at(range.start), self.cell_at(range.end));
        start != end || start.is_none() && !self.cells(self.row_col(range.start).0).is_empty()
    }

    /// What to write over `range` instead of `text`, and where the text itself is inside it, when the
    /// text alone would break the block around it.
    pub(crate) fn fit_text(
        &self,
        range: &Range<usize>,
        text: &str,
    ) -> Option<(String, Range<usize>)> {
        if let Some((text, typed)) = self.text_for_table(range, text) {
            return Some((text, 0..typed));
        }
        // On the empty line between two blocks, a new paragraph needs its own empty lines.
        let (row, _) = self.row_col(range.start);
        let empty =
            range.is_empty() && self.line(row) == Some("") && self.soft_break != Some(range.start);
        if !empty
            || text.trim().is_empty()
            || text.starts_with('\n')
            || self.markdown_style.is_none()
        {
            return None;
        }
        let scan = self.scan_data();
        if scan.fence_odd.get(row) == Some(&true)
            || scan.math.iter().any(|math| math.range.contains(&row))
        {
            return None;
        }
        let touches = |row: Option<usize>| {
            row.and_then(|row| self.line(row))
                .is_some_and(|line| !line.trim().is_empty())
        };
        let before = if touches(row.checked_sub(1)) {
            "\n"
        } else {
            ""
        };
        let after = if touches(Some(row + 1)) { "\n" } else { "" };
        let start = before.len();
        Some((format!("{before}{text}{after}"), start..start + text.len()))
    }

    /// `text` as it can be written over `range` without breaking a table: a pipe is escaped, a line
    /// break becomes a space, and the borders between selected cells of one table stay. Also returns
    /// the length of the typed part.
    fn text_for_table(&self, range: &Range<usize>, text: &str) -> Option<(String, usize)> {
        let first = self.cell_at(range.start)?;
        let mut safe = String::with_capacity(text.len());
        for character in text.trim_end_matches(['\r', '\n']).chars() {
            match character {
                '|' if safe.ends_with('\\') || self.content[..range.start].ends_with('\\') => {
                    safe.push('|')
                }
                '|' => safe.push_str("\\|"),
                '\n' => safe.push(' '),
                '\r' => {}
                _ => safe.push(character),
            }
        }
        let typed = safe.len();
        if range.end > first.end {
            let (from, to) = (self.row_col(range.start).0, self.row_col(range.end).0);
            let same_table = self
                .scan_data()
                .tables
                .iter()
                .any(|t| t.lines.contains(&from) && t.lines.contains(&to));
            if !same_table {
                return None;
            }
            let mut kept = first.end;
            for cell in (from..=to)
                .flat_map(|row| self.cells(row))
                .filter(|cell| cell.start >= first.end)
            {
                if cell.start >= range.end {
                    break;
                }
                safe.push_str(&self.content[kept..cell.start]);
                kept = cell.end.min(range.end);
            }
            safe.push_str(&self.content[kept..range.end.max(kept)]);
        }
        Some((safe, typed))
    }

    /// Enter outside lists, tables and property panels.
    pub(crate) fn open_block(&mut self, cx: &mut Context<Self>) {
        let range = self.selected_range.clone();
        let (row, col) = self.row_col(range.start);
        let line = self.line(row).unwrap_or_default().to_owned();
        let starts = self.line_starts();
        let scan = self.scan_data();
        let lines = || self.content.split('\n');
        if self.markdown_style.is_none() {
            return self.change(range, "\n", 1, cx);
        }
        let in_code = scan.fence_odd.get(row) == Some(&true);
        if in_code || is_fence(&line) {
            let indent = &line[..line.len() - line.trim_start().len()];
            // An opening fence without its pair gets one, so the text below stays out of the code.
            let open = !in_code
                && col == line.len()
                && lines().skip(row + 1).filter(|line| is_fence(line)).count() % 2 == 0;
            let text = if open {
                format!("\n{indent}\n{indent}```")
            } else {
                format!("\n{}", &indent[..indent.len().min(col)])
            };
            let caret = 1 + indent.len().min(col);
            return self.change(range, &text, caret, cx);
        }
        let dollars = |line: &str| line.trim() == "$$";
        if dollars(&line) && col == line.len() {
            let before = lines().take(row).filter(|line| dollars(line)).count();
            let after = lines().skip(row + 1).filter(|line| dollars(line)).count();
            let text = if before % 2 == 0 && after % 2 == 0 {
                "\n\n$$"
            } else {
                "\n"
            };
            return self.change(range, text, 1, cx);
        }
        if scan.math.iter().any(|math| math.range.contains(&row)) || syntax::html_block(&line) {
            return self.change(range, "\n", 1, cx);
        }
        if let Some(prefix) = syntax::blockquote_prefix(&line).filter(|prefix| col >= *prefix) {
            if !line[prefix..].trim().is_empty() {
                let marker = &line[..prefix];
                let text = format!("\n{}\n{marker}", marker.trim_end());
                return self.change(range, &text, text.len(), cx);
            }
            // An empty line of the quote leaves it, together with the empty one that opened it.
            let above = row
                .checked_sub(1)
                .filter(|row| self.line(*row).is_some_and(|line| line.trim() == ">"));
            let start = starts[above.unwrap_or(row)];
            let text = if start == 0 { "" } else { "\n" };
            return self.change(start..self.line_end(row), text, text.len(), cx);
        }
        // One line break would keep the text in the same paragraph.
        let text = if line[..col].trim().is_empty() && line.trim().is_empty() {
            "\n"
        } else {
            "\n\n"
        };
        self.change(range, text, text.len(), cx);
    }

    /// A new item after `row` in an ordered list, with the numbers below it corrected.
    /// `marker` starts with the line break.
    pub(crate) fn open_ordered_item(
        &mut self,
        row: usize,
        marker: &str,
        number: u32,
        cx: &mut Context<Self>,
    ) {
        let start = self.cursor_offset();
        let indent = self
            .line(row)
            .and_then(syntax::list_prefix)
            .map_or(0, |(_, indent, ..)| indent);
        let mut end = self.line_end(row);
        let mut text = format!("{marker}{}", &self.content[start..end]);
        let mut next = number + 1;
        let mut below = row + 1;
        while let Some(line) = self.line(below) {
            let item = syntax::list_prefix(line);
            match item {
                Some((_, ws, true, old)) if ws == indent => {
                    if old == next {
                        break;
                    }
                    let digits = line[ws..].bytes().take_while(u8::is_ascii_digit).count();
                    text.push_str(&format!("\n{}{next}{}", &line[..ws], &line[ws + digits..]));
                    next += 1;
                }
                // Nested items and continuation lines stay as they are.
                _ if line.len() - line.trim_start().len() > indent => {
                    text.push('\n');
                    text.push_str(line);
                }
                _ => break,
            }
            end = self.line_end(below);
            below += 1;
        }
        self.change(start..end, &text, marker.len(), cx);
    }

    /// Backspace at the start of the text of a list item or quote removes the marker.
    /// Returns false when the caret is elsewhere.
    pub(crate) fn remove_marker(&mut self, cx: &mut Context<Self>) -> bool {
        let (row, col) = self.row_col(self.cursor_offset());
        let Some(line) = self.line(row) else {
            return false;
        };
        let prefix = self.hidden_prefix_len(row);
        if prefix == 0 || col != prefix || self.scan_data().fence_odd.get(row) == Some(&true) {
            return false;
        }
        let marked = |line: Option<&str>| {
            line.is_some_and(|line| {
                syntax::list_prefix(line).is_some() || syntax::blockquote_prefix(line).is_some()
            })
        };
        let above = row.checked_sub(1).and_then(|row| self.line(row));
        let item = syntax::list_prefix(line);
        // After an item, the text becomes a second paragraph of that item, as in 1.3.0.
        let text = match (above, item) {
            (Some(above), Some((width, ..))) if marked(Some(above)) => {
                format!("\n{}", " ".repeat(width))
            }
            (Some(above), None) if marked(Some(above)) => "\n".to_owned(),
            _ => String::new(),
        };
        let start = self.line_starts()[row];
        let end = self.line_end(row);
        let separate = marked(self.line(row + 1));
        let caret = text.len();
        let text = format!(
            "{text}{}{}",
            &line[prefix..],
            if separate { "\n" } else { "" }
        );
        self.change(start..end, &text, caret, cx);
        true
    }

    /// The line breaks between the paragraph before the caret and the one after it, when joining
    /// them must leave one paragraph. `None` leaves the usual removal of one character.
    pub(crate) fn paragraph_gap(&self, offset: usize, forward: bool) -> Option<Range<usize>> {
        self.markdown_style.as_ref()?;
        let before = self.content[..offset].trim_end_matches('\n');
        let after = self.content[offset..].trim_start_matches('\n');
        let (start, end) = (before.len(), self.content.len() - after.len());
        if (if forward {
            start != offset
        } else {
            end != offset && !after.is_empty()
        }) || start == 0
        {
            return None;
        }
        let (above, below) = (self.row_col(start).0, self.row_col(end).0);
        let scan = self.scan_data();
        let plain = |row: usize, heading: bool| {
            let line = self.line(row).unwrap_or_default();
            let block = scan.fence_odd.get(row) == Some(&true)
                || is_fence(line)
                || scan.tables.iter().any(|table| table.lines.contains(&row))
                || scan.math.iter().any(|math| math.range.contains(&row))
                || syntax::list_prefix(line).is_some()
                || syntax::blockquote_prefix(line).is_some()
                || syntax::image_line(line).is_some()
                || syntax::thematic_break(line)
                || syntax::html_block(line)
                || line.starts_with(' ');
            !block && (heading || syntax::line_heading_level(line).is_none())
        };
        if !plain(above, true) || !plain(below, false) {
            return None;
        }
        // Two breaks separate paragraphs; more of them hold empty paragraphs, removed one by one.
        match end - start {
            0 | 1 => None,
            2 | 3 => Some(start..end),
            _ if forward => Some(start..start + 2),
            _ => Some(end - 2..end),
        }
    }
}

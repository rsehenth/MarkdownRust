//! What a screen reader receives: the text as it is displayed, line by line, with its structure
//! (headings, list items, quotes, code, tables), the caret and the selection.
//!
//! AccessKit offers the text only when the editor's node has `TextRun` descendants. One run is one
//! visual row of a line, or one table cell, so that "read the current line" matches the screen.
//! Lines out of view have no geometry beyond their rectangle, and one run each.
use crate::element::{PrepaintState, row_inset};
use crate::{EditorState, line_pos, markdown_syntax as syntax};
use gpui::accesskit::{
    self, Node, NodeId, Role, TextDirection, TextPosition, TextSelection, Toggled,
};
use gpui::{A11ySubtreeBuilder, Bounds, Font, Hsla, Pixels, px};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;
use unicode_segmentation::UnicodeSegmentation;

/// AccessKit stores word starts as `u8`.
const RUN_CHARACTERS: usize = u8::MAX as usize;

#[derive(Clone, Copy, PartialEq, Hash)]
enum Kind {
    Text,
    Heading(u8),
    Item,
    Task(bool),
    Quote,
    Code,
    Cell { header: bool },
}

/// One line as displayed. Kept between frames: only changed lines are described again.
struct Line {
    kind: Kind,
    /// The displayed text and, for each of its bytes and its end, the byte of the source line.
    /// Table lines have one part per cell.
    parts: Vec<(String, Vec<usize>)>,
    /// The links with an address, each at its bytes of the source line.
    links: Vec<(Range<usize>, String)>,
}

/// Characters of one part that share a visual row.
struct Run {
    row: usize,
    part: usize,
    text: String,
    lengths: Vec<u8>,
    /// Document offset of each character, and of the end.
    offsets: Vec<usize>,
    word_starts: Vec<u8>,
    /// Left edge and width of each character, relative to `bounds`.
    geometry: Option<(Vec<f32>, Vec<f32>)>,
    bounds: accesskit::Rect,
    /// The next run is on the same visual row.
    continues: bool,
    /// The place in `Line::links` of the link that this run is part of.
    link: Option<usize>,
}

#[derive(Default)]
pub(crate) struct Accessibility {
    lines: Vec<(u64, Option<Rc<Line>>)>,
    runs: Vec<Run>,
    selection: Option<(usize, usize)>,
    /// The run of each node, to answer a request that names one.
    nodes: HashMap<NodeId, usize>,
}

fn hash(value: impl Hash) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Describes a line that is not under the caret; `caret` shows the markers around it, as on screen.
fn describe(
    line: &str,
    kind: Kind,
    number: (u32, usize),
    caret: Option<usize>,
    editor: &EditorState,
) -> Line {
    let whole = |text: &str, from: usize| (text.to_owned(), (from..=from + text.len()).collect());
    let links: Vec<_> = if kind == Kind::Code {
        Vec::new()
    } else {
        let found = syntax::links(line).into_iter();
        found
            .filter_map(|(range, hit)| match hit {
                syntax::LinkHit::Url(url) => Some((range, url)),
                _ => None,
            })
            .collect()
    };
    let Some(style) = editor
        .markdown_style
        .as_ref()
        .filter(|_| kind != Kind::Code)
    else {
        return Line {
            kind,
            parts: vec![whole(line, 0)],
            links,
        };
    };
    if matches!(kind, Kind::Cell { .. }) {
        let cells = syntax::table_cell_ranges(line);
        return Line {
            kind,
            parts: cells
                .into_iter()
                .map(|cell| {
                    let caret = caret
                        .filter(|at| cell.start <= *at && *at <= cell.end)
                        .map(|at| at - cell.start);
                    let (font, color) = (Font::default(), Hsla::default());
                    let (text, _, map) =
                        syntax::cell_runs(&line[cell.clone()], &font, color, caret, style);
                    (text, map.into_iter().map(|at| cell.start + at).collect())
                })
                .collect(),
            links,
        };
    }
    let (prefix, kind) = if let Some((length, _, checked)) = syntax::task_prefix(line) {
        (
            Some((
                length,
                if checked { "\u{2611} " } else { "\u{2610} " }.to_owned(),
            )),
            Kind::Task(checked),
        )
    } else if let Some((length, _, ordered, _)) = syntax::list_prefix(line) {
        let marker = if ordered {
            zorite_markdown::syntax::ordered_marker(number.1, number.0)
        } else {
            "\u{2022}".to_owned()
        };
        (Some((length, marker + " ")), Kind::Item)
    } else if let Some(length) = syntax::blockquote_prefix(line) {
        (Some((length, String::new())), Kind::Quote)
    } else {
        (None, kind)
    };
    // With the caret inside the prefix the screen shows the source marker.
    let prefix = prefix.filter(|(length, _)| caret.is_none_or(|caret| caret >= *length));
    let hidden = prefix.as_ref().map_or(0, |(length, _)| *length);
    let revealed = if prefix.is_none() {
        caret.map_or(0, |_| line.len())
    } else {
        0
    };
    let (body, _, map) = syntax::hidden_runs(
        line,
        &Font::default(),
        Hsla::default(),
        &[],
        &editor.diagnostic_style,
        None,
        caret,
        if syntax::line_heading_level(line).is_some() {
            0
        } else {
            revealed
        },
        hidden,
        false,
        style,
    );
    let (mut text, mut offsets) = (String::new(), Vec::new());
    if let Some((_, marker)) = prefix {
        offsets.resize(marker.len(), 0);
        text = marker;
    }
    text.push_str(&body);
    offsets.extend(map);
    // A picture alone on its line is announced by its description.
    if let Some(image) = syntax::image_line(line).filter(|_| caret.is_none())
        && let (Some(open), Some(close)) = (line.find("!["), line.find("]("))
        && open + 2 <= close
        && !image.0.is_empty()
    {
        let label = format!("{}: ", editor.labels.image);
        let mut offsets = vec![0; label.len()];
        offsets.extend(open + 2..=close);
        *offsets.last_mut().unwrap() = line.len();
        return Line {
            kind,
            parts: vec![(label + &line[open + 2..close], offsets)],
            links,
        };
    }
    Line {
        kind,
        parts: vec![(text, offsets)],
        links,
    }
}

/// The kind of each line, or `None` for a line that is not displayed at all.
fn kinds(editor: &EditorState, lines: &[&str]) -> Vec<Option<Kind>> {
    let scan = editor.scan_data();
    let mut kinds: Vec<_> = lines
        .iter()
        .enumerate()
        .map(|(row, line)| {
            let fence = line.trim_start().starts_with("```");
            Some(if fence || scan.fence_odd.get(row) == Some(&true) {
                Kind::Code
            } else {
                syntax::line_heading_level(line)
                    .map_or(Kind::Text, |(level, _)| Kind::Heading(level))
            })
        })
        .collect();
    let mut set = |rows: Range<usize>, kind: Option<Kind>| {
        if let Some(slice) = kinds.get_mut(rows.start..rows.end.min(lines.len())) {
            slice.fill(kind);
        }
    };
    for region in &scan.math {
        set(region.range.clone(), Some(Kind::Code));
    }
    for table in &scan.tables {
        let rows = table.lines.clone();
        set(rows.clone(), Some(Kind::Cell { header: false }));
        set(
            rows.start..rows.start + 1,
            Some(Kind::Cell { header: true }),
        );
        set(rows.start + 1..rows.start + 2, None);
    }
    for section in syntax::heading_fold_regions(&editor.content, &editor.folded_headings) {
        set(section.start + 1..section.end, None);
    }
    kinds
}

/// Collects the runs of this frame from the layout that is about to be painted.
pub(crate) fn capture(
    editor: &EditorState,
    layout: &PrepaintState,
    bounds: Bounds<Pixels>,
    scale: f32,
    focused: bool,
) {
    let mut state = editor.accessibility.borrow_mut();
    let lines: Vec<&str> = editor.content.split('\n').collect();
    let kinds = kinds(editor, &lines);
    let ordered = &editor.scan_data().ordered;
    let number = |row: usize| ordered.get(row).copied().unwrap_or_default();
    let caret = focused.then(|| editor.row_col(editor.cursor_offset()));
    let key = |row: usize| {
        let caret = caret.filter(|(at, _)| *at == row).map(|(_, column)| column);
        hash((lines[row], kinds[row], number(row), caret))
    };

    // Lines before and after the edited ones keep their description.
    let old = std::mem::take(&mut state.lines);
    let keys: Vec<u64> = (0..lines.len()).map(key).collect();
    let same = keys
        .iter()
        .zip(&old)
        .take_while(|(key, old)| **key == old.0)
        .count();
    let tail = keys[same..].iter().rev().zip(old[same..].iter().rev());
    let same_end = tail.take_while(|(key, old)| **key == old.0).count();
    let shift = old.len() as isize - lines.len() as isize;
    state.lines = keys
        .into_iter()
        .enumerate()
        .map(|(row, key)| {
            let line = if row < same {
                old[row].1.clone()
            } else if row >= lines.len() - same_end {
                old[(row as isize + shift) as usize].1.clone()
            } else {
                let caret = caret.filter(|(at, _)| *at == row).map(|(_, column)| column);
                kinds[row]
                    .map(|kind| Rc::new(describe(lines[row], kind, number(row), caret, editor)))
            };
            (key, line)
        })
        .collect();

    // For large documents, emit full accessibility runs only near the viewport and caret
    // so typing stays fast with a screen reader connected.
    const FULL_TREE_LIMIT: usize = 400;
    const BUFFER_ROWS: usize = 20;
    let caret_row = focused.then(|| editor.row_col(editor.cursor_offset()).0);
    let visible_rows: Range<usize> = if lines.len() <= FULL_TREE_LIMIT {
        0..lines.len()
    } else if let Some((y_lo, y_hi)) = editor.shape_band.get() {
        let lo = layout
            .line_tops
            .partition_point(|&top| f32::from(top) < y_lo)
            .saturating_sub(BUFFER_ROWS);
        let hi = (layout
            .line_tops
            .partition_point(|&top| f32::from(top) <= y_hi)
            + BUFFER_ROWS)
            .min(lines.len());
        let (lo, hi) = if let Some(cr) = caret_row {
            (
                lo.min(cr.saturating_sub(BUFFER_ROWS)),
                hi.max((cr + BUFFER_ROWS + 1).min(lines.len())),
            )
        } else {
            (lo, hi)
        };
        lo..hi.max(lo)
    } else if let Some(cr) = caret_row {
        cr.saturating_sub(80)..(cr + 80).min(lines.len())
    } else {
        0..120.min(lines.len())
    };

    let mut runs: Vec<Run> = Vec::new();
    let mut start = 0;
    for (row, line) in lines.iter().enumerate() {
        if visible_rows.contains(&row)
            && let Some(described) = state.lines[row].1.clone()
        {
            let last_row = row + 1 == lines.len();
            push_line(
                &mut runs,
                row,
                start,
                line.len(),
                &described,
                last_row,
                layout,
                bounds,
                scale,
            );
        }
        start += line.len() + 1;
    }
    state.runs = runs;
    state.selection = Some(if editor.selection_reversed {
        (editor.selected_range.end, editor.selected_range.start)
    } else {
        (editor.selected_range.start, editor.selected_range.end)
    });
}

#[allow(clippy::too_many_arguments)]
fn push_line(
    runs: &mut Vec<Run>,
    row: usize,
    start: usize,
    length: usize,
    line: &Line,
    last_row: bool,
    layout: &PrepaintState,
    bounds: Bounds<Pixels>,
    scale: f32,
) {
    let pixels = |value: Pixels| f64::from(f32::from(value) * scale);
    let top = bounds.top() + layout.line_tops.get(row).copied().unwrap_or_default();
    let height = layout.line_heights.get(row).copied().unwrap_or_default();
    let rows = layout.wrap_rows.get(row).copied().unwrap_or(1).max(1);
    let table = layout.tables.get(row).and_then(Option::as_ref);
    let wrapped = layout.wrapped.get(row);
    let bidi = layout.rtl.get(row).and_then(Option::as_ref);
    let inset = row_inset(
        layout.backgrounds.get(row).copied().flatten(),
        layout.marks.get(row).copied().flatten(),
    ) + bidi
        .and_then(|bidi| bidi.shifts.first().copied())
        .unwrap_or_default();
    let count = line.parts.len();
    for (part, (text, map)) in line.parts.iter().enumerate() {
        let last_part = part + 1 == count;
        // Only a line shaped in this frame has positions, and only if it shows this same text.
        let body = wrapped.filter(|wrapped| {
            table.is_none() && !wrapped.text.is_empty() && text.ends_with(wrapped.text.as_ref())
        });
        let prefix = body.map_or(0, |wrapped| text.len() - wrapped.text.len());
        let place = |byte: usize| {
            body.and_then(|wrapped| line_pos(wrapped, bidi, byte.saturating_sub(prefix), height))
        };
        let (cell_left, cell_width) = table.map_or((px(0.), bounds.size.width), |table| {
            let left = table
                .col_widths
                .iter()
                .take(part)
                .fold(px(0.), |sum, width| sum + *width);
            (
                left,
                table.col_widths.get(part).copied().unwrap_or_default(),
            )
        });
        let mut characters: Vec<(&str, usize)> = text
            .grapheme_indices(true)
            // Longer than AccessKit can describe: split into characters.
            .flat_map(|(at, grapheme)| {
                let split = grapheme.len() > RUN_CHARACTERS;
                let characters = grapheme.char_indices().filter(move |_| split);
                let characters =
                    characters.map(move |(i, c)| (&grapheme[i..i + c.len_utf8()], at + i));
                characters.chain((!split).then_some((grapheme, at)))
            })
            .collect();
        // A line keeps its line break and a cell is separated from the next one.
        if !last_part {
            characters.push(("\t", text.len()));
        } else if !last_row {
            characters.push(("\n", text.len()));
        }
        let new_run = |visual_row: usize| Run {
            row,
            part,
            text: String::new(),
            lengths: Vec::new(),
            offsets: Vec::new(),
            word_starts: Vec::new(),
            geometry: body.map(|_| Default::default()),
            bounds: accesskit::Rect {
                x0: pixels(bounds.left() + inset + cell_left),
                x1: pixels(bounds.left() + inset + cell_left + cell_width),
                y0: pixels(top + height * visual_row),
                y1: pixels(
                    top + if body.is_some() {
                        height * (visual_row + 1)
                    } else {
                        height * rows
                    },
                ),
            },
            continues: false,
            link: None,
        };
        let mut visual_row = 0;
        let mut run = new_run(0);
        let mut space = true;
        for (index, (character, byte)) in characters.iter().enumerate() {
            let at = place(*byte);
            // The layout gives the end of a row to the row above; the text continues below.
            let next = characters.get(index + 1).and_then(|(_, byte)| place(*byte));
            let mut character_row = at.map_or(visual_row, |at| (at.y / height).round() as usize);
            let mut left = at.map_or(px(0.), |at| at.x);
            if let (Some(at), Some(next)) = (at, next)
                && next.y > at.y
                && next.x > px(0.)
                && *byte > prefix
            {
                character_row = (next.y / height).round() as usize;
                left = px(0.);
            }
            let wraps = character_row > visual_row;
            let link = line
                .links
                .iter()
                .position(|(range, _)| range.contains(&map[*byte]));
            let other = link != run.link && !run.lengths.is_empty();
            if wraps || other || run.lengths.len() == RUN_CHARACTERS {
                visual_row = character_row.max(visual_row);
                run.continues = !wraps;
                run.offsets.push(start + map[*byte]);
                runs.push(std::mem::replace(&mut run, new_run(visual_row)));
            }
            run.link = link;
            let blank = character.chars().all(char::is_whitespace);
            if space && !blank {
                run.word_starts.push(run.lengths.len() as u8);
            }
            space = blank;
            if let Some((lefts, widths)) = &mut run.geometry {
                let right = next
                    .filter(|_| character_row == visual_row)
                    .map_or(left, |next| next.x);
                lefts.push(f32::from(left) * scale);
                widths.push(f32::from((right - left).max(px(0.))) * scale);
            }
            run.lengths.push(character.len() as u8);
            run.offsets.push(start + map[*byte]);
            run.text.push_str(character);
        }
        run.continues = !last_part;
        run.offsets
            .push(start + if last_part { length } else { map[text.len()] });
        runs.push(run);
    }
}

impl Accessibility {
    /// The run and character shown for a document offset.
    fn position(&self, offset: usize) -> (usize, usize) {
        let after = self.runs.partition_point(|run| run.offsets[0] <= offset);
        let index = after.saturating_sub(1);
        // A list marker or a cell can start at the same offset as the previous run ends.
        let run = &self.runs[index];
        (
            index,
            run.offsets[..run.lengths.len()].partition_point(|at| *at < offset),
        )
    }

    /// What some runs say, without the drawn box of a task.
    fn name(&self, runs: Range<usize>) -> String {
        let text: String = self.runs[runs]
            .iter()
            .map(|run| run.text.as_str())
            .collect();
        text.trim_start_matches(['\u{2610}', '\u{2611}'])
            .trim()
            .to_owned()
    }

    fn offset(&self, position: &TextPosition) -> Option<usize> {
        let run = self.runs.get(*self.nodes.get(&position.node)?)?;
        run.offsets.get(position.character_index).copied()
    }

    /// The (anchor, focus) document offsets of a selection asked by assistive technology.
    pub(crate) fn requested(&self, selection: &TextSelection) -> Option<(usize, usize)> {
        Some((
            self.offset(&selection.anchor)?,
            self.offset(&selection.focus)?,
        ))
    }

    pub(crate) fn push(&mut self, builder: &mut A11ySubtreeBuilder) {
        if self.runs.is_empty() {
            return;
        }
        let ids: Vec<NodeId> = {
            let mut piece = 0;
            let mut previous = (usize::MAX, 0);
            let runs = self.runs.iter().map(|run| {
                piece = if previous == (run.row, run.part) {
                    piece + 1
                } else {
                    0
                };
                previous = (run.row, run.part);
                builder.synthetic_node_id(("run", run.row, run.part, piece))
            });
            runs.collect()
        };
        self.nodes = ids.iter().copied().zip(0..).collect();
        // Other children of the editor, such as an open menu.
        let mut children = builder.parent_node().children().to_vec();
        let mut table: Option<(usize, NodeId, Node, usize, usize)> = None;
        let mut index = 0;
        while index < self.runs.len() {
            let row = self.runs[index].row;
            let end = index
                + self.runs[index..]
                    .iter()
                    .take_while(|run| run.row == row)
                    .count();
            let kind = self.lines[row]
                .1
                .as_ref()
                .map_or(Kind::Text, |line| line.kind);
            let mut bounds = self.runs[index].bounds;
            for at in index..end {
                let run = &self.runs[at];
                bounds = bounds.union(run.bounds);
                let mut node = Node::new(Role::TextRun);
                node.set_text_direction(TextDirection::LeftToRight);
                node.set_value(run.text.as_str());
                node.set_character_lengths(run.lengths.as_slice());
                node.set_word_starts(run.word_starts.as_slice());
                node.set_bounds(run.bounds);
                if let Some((lefts, widths)) = &run.geometry {
                    node.set_character_positions(lefts.as_slice());
                    node.set_character_widths(widths.as_slice());
                }
                if run.continues {
                    node.set_next_on_line(ids[at + 1]);
                }
                if at > index && self.runs[at - 1].continues {
                    node.set_previous_on_line(ids[at - 1]);
                }
                builder.push_child(ids[at], node);
            }
            // The runs of one link go into a node of their own, in every kind of line.
            let mut inside = Vec::new();
            for at in index..end {
                let run = &self.runs[at];
                let url = run.link.and_then(|link| {
                    let line = self.lines[row].1.as_ref()?;
                    Some(line.links.get(link)?.1.as_str())
                });
                let Some(url) = url else {
                    inside.push((run.part, ids[at]));
                    continue;
                };
                let first = at == index
                    || (self.runs[at - 1].part, self.runs[at - 1].link) != (run.part, run.link);
                if !first {
                    continue;
                }
                let same = |other: &&Run| (other.part, other.link) == (run.part, run.link);
                let count = self.runs[at..end].iter().take_while(same).count();
                let mut link = Node::new(Role::Link);
                link.set_url(url);
                link.set_label(self.name(at..at + count));
                link.set_children(&ids[at..at + count]);
                let parts = self.runs[at..at + count].iter().map(|run| run.bounds);
                link.set_bounds(parts.reduce(|a, b| a.union(b)).unwrap_or(run.bounds));
                let id = builder.synthetic_node_id(("link", row, at));
                builder.push_child(id, link);
                inside.push((run.part, id));
            }
            let whole: Vec<NodeId> = inside.iter().map(|(_, id)| *id).collect();
            let id = builder.synthetic_node_id(("line", row));
            let group = |role: Role, runs: &[NodeId]| {
                let mut node = Node::new(role);
                node.set_children(runs);
                node.set_bounds(bounds);
                node
            };
            // Rows of one table are consecutive, except for the hidden line under the header.
            if let Some((_, table_id, mut node, rows, cols)) = table.take_if(|(last, _, _, rows, _)| {
                let gap = if *rows == 1 { 2 } else { 1 };
                !matches!(kind, Kind::Cell { header: false }) || row > *last + gap
            }) {
                node.set_role(Role::Table);
                node.set_row_count(rows);
                node.set_column_count(cols);
                builder.push_child(table_id, node);
            }
            match kind {
                Kind::Text | Kind::Code => {
                    children.extend(whole);
                }
                Kind::Heading(level) => {
                    let mut node = group(Role::Heading, &whole);
                    // Counted from zero. The weight makes the heading a separate stretch of format.
                    node.set_level(level as usize - 1);
                    node.set_font_weight(700.);
                    builder.push_child(id, node);
                    children.push(id);
                }
                Kind::Task(checked) => {
                    let mut cb = Node::new(Role::CheckBox);
                    cb.set_toggled(if checked {
                        Toggled::True
                    } else {
                        Toggled::False
                    });
                    cb.set_label(self.name(index..end));
                    cb.set_children(whole);
                    cb.set_bounds(bounds);
                    let cb_id = builder.synthetic_node_id(("task", row));
                    builder.push_child(cb_id, cb);
                    let mut item = group(Role::ListItem, &[cb_id]);
                    item.set_bounds(bounds);
                    builder.push_child(id, item);
                    children.push(id);
                }
                Kind::Item | Kind::Quote => {
                    let role = if kind == Kind::Item {
                        Role::ListItem
                    } else {
                        Role::Blockquote
                    };
                    let node = group(role, &whole);
                    builder.push_child(id, node);
                    children.push(id);
                }
                Kind::Cell { header } => {
                    let mut cells = Vec::new();
                    let mut at = index;
                    let mut col_idx = 0usize;
                    let row_idx = table.as_ref().map_or(0, |(_, _, _, rows, _)| *rows);
                    while at < end {
                        let part = self.runs[at].part;
                        let next = at
                            + self.runs[at..end]
                                .iter()
                                .take_while(|run| run.part == part)
                                .count();
                        let role = if header {
                            Role::ColumnHeader
                        } else {
                            Role::Cell
                        };
                        let content: Vec<NodeId> = inside
                            .iter()
                            .filter(|(of, _)| *of == part)
                            .map(|(_, id)| *id)
                            .collect();
                        let mut cell = group(role, &content);
                        cell.set_bounds(self.runs[at].bounds);
                        cell.set_row_index(row_idx);
                        cell.set_column_index(col_idx);
                        let id = builder.synthetic_node_id(("cell", row, part));
                        builder.push_child(id, cell);
                        cells.push(id);
                        col_idx += 1;
                        at = next;
                    }
                    let mut node = group(Role::Row, &cells);
                    node.set_row_index(row_idx);
                    builder.push_child(id, node);
                    let (last, _, node, rows, cols) = table.get_or_insert_with(|| {
                        let id = builder.synthetic_node_id(("table", row));
                        children.push(id);
                        (row, id, Node::new(Role::Table), 0, 0)
                    });
                    *last = row;
                    *rows += 1;
                    *cols = (*cols).max(col_idx);
                    node.push_child(id);
                }
            }
            index = end;
        }
        if let Some((_, id, mut node, rows, cols)) = table {
            node.set_row_count(rows);
            node.set_column_count(cols);
            builder.push_child(id, node);
        }
        let selection = self.selection.map(|(anchor, focus)| {
            let position = |offset| {
                let (run, character_index) = self.position(offset);
                TextPosition {
                    node: ids[run],
                    character_index,
                }
            };
            TextSelection {
                anchor: position(anchor),
                focus: position(focus),
            }
        });
        let editor = builder.parent_node();
        editor.set_children(children);
        if let Some(selection) = selection {
            editor.set_text_selection(selection);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn links_and_cells_are_described_as_shown(cx: &mut gpui::TestAppContext) {
        let editor = cx.add_window(EditorState::new);
        editor
            .update(cx, |editor, _, cx| {
                editor.set_markdown_style(crate::markdown_syntax::tests::test_style(), cx);
                let line = "| [Pens](https://example.com/p) | **7** |";
                let kind = Kind::Cell { header: false };
                let cells = describe(line, kind, (0, 0), None, editor);
                let shown: Vec<_> = cells.parts.iter().map(|(text, _)| text.as_str()).collect();
                assert_eq!(shown, ["Pens", "7"]);
                assert_eq!(cells.parts[1].1[0], line.find('7').unwrap());
                let url = "https://example.com/p".to_owned();
                assert_eq!(cells.links, [(2..31, url)]);
                let code = describe("[a](https://b.c)", Kind::Code, (0, 0), None, editor);
                assert!(code.links.is_empty());
            })
            .unwrap();
    }
}

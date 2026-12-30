# Changes in this fork

Origin: `zorite-editor` 0.11.17 from crates.io (MIT, commit `6971721ecfe4dc05150782ae48da961c00ff9ac4`), copied on 2026-12-26. The demo example and its dependencies were left out.

- **Undo**: 256 copies of the text became recorded changes. `EditorState::edit` replaces `record_edit` and is the only place that changes the text. One input-method composition is one step; before, undoing it brought back the unfinished text.
- **Screen readers**: new `a11y.rs`. The text as displayed, headings, lists, quotes, tables, caret and selection go to AccessKit, and a selection asked by assistive technology is applied. New labels `editor` and `image`.
- **Block rules**: new `blocks.rs`. Typing never breaks the block around it: text inside a table cell is escaped, a selection cannot cross cells, Home and End stay in the cell, Ctrl+Enter adds a row and Shift+Enter a `<br/>`; Enter starts a real paragraph, continues or leaves a list, and renumbers ordered items; Backspace removes a whole list or quote marker; code fences are closed. The cases are in `tools/editing/cases.mjs`.
- **Loading**: a text is shown exactly as it was read; nothing is normalized when a document opens.
- **Style**: `SyntaxStyle` also takes the colors of each heading level, strong, emphasis and quote bar, the line height, the space between blocks and optional line guides. Inline code uses the code font.
- **Commands for a host**: `turn_into` with H1 to H6, `formats` (what is on at the caret), `toggle_wrap_pair`, `select`, `selection`, `set_read_only`.
- **Tables**: cells show bold, italic, code, links and the others, and hide their markers until the caret is in the cell; the caret and clicks still find the place in the source. Wide tables wrap their longest columns, down to the longest word, and only then scroll. They line up with the text.
- **Speed**: places for the pointer over links are made only for the visible lines. For every link of a 919 KB document they took 5 ms of each frame.
- **Mode-switch history**: new `History`, `EditorState::take_history`, `EditorState::restore_history`, and `History::push_external_change` so undo/redo steps survive switching between visual Editing and Source mode without copying the document.
- **Unicode safety**: `revert` clamps restored caret offsets with `floor_char_boundary`. Added a unit test covering combining accents and multibyte deltas in `History::push_external_change`.
- **Stage 4 parity**: opt-in automatic bracket/quote pairs (`set_auto_pairs`), closer skip-over and empty-pair backspace; diagram fence routing (`flow`, `flowchart`, `sequence`, `seq`, `vega`, `vega-lite`) through `block_mermaid`; safe inline HTML subset (`<b>`/`<strong>`, `<i>`/`<em>`, `<s>`/`<del>`, `<code>`, `<kbd>`, `<sup>`, `<sub>`, `<br>`/`<br/>`, `<details>`, `<summary>`, HTML comments) plus inline `^sup^` and `~sub~`; viewport-only AccessKit tree for documents over 400 lines, real `Role::Link` and `Role::CheckBox` task nodes, and table `row_count`/`column_count`/`row_index`/`column_index`.

## Corrected in stage 4

- **Caret**: it never rests at the border of a table row outside a cell, nor on the opening fence of a drawn diagram.
- **Formatting**: `toggle_wrap_pair` writes markers on each line of a selection, keeps spaces outside, and does nothing in code, formulas or across cells. `turn_into` leaves tables alone. New `in_table` and `offset_screen_bounds`; bold inside italics is recognized.
- **Tables**: a blank cell takes text after its first space; columns are one pixel wider than their text, so that a bold part never wraps.
- **Screen readers**: one named link node for each link with an address, also in cells, lists and headings; cells without hidden markers; named task boxes.
## Stage 5  - **Spelling menu**: `EditorEvent::Teach(word)` and `Labels.teach`, for an "Add to dictionary" row under the suggestions; the host keeps the words. - **Diagrams**: `plantuml` and `puml` fences are diagrams.

## Corrected in the audit of 0.5.5

- **Tables**: moving a row up or down (arrows, Enter) keeps the caret on a whole character of the other cell. It could rest inside an accented letter, and the next key ended the program.
- **Tests**: random keys over a document with every kind of block, with undo and redo of all of it. `ROUNDS` and `SEED` choose how many and which.

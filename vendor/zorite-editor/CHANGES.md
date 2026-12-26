# Changes in this fork

Origin: `zorite-editor` 0.11.17 from crates.io (MIT, commit `6971721ecfe4dc05150782ae48da961c00ff9ac4`), copied on 2026-12-26. The demo example and its dependencies were left out.

- **Undo**: 256 copies of the text became recorded changes. `EditorState::edit` replaces `record_edit` and is the only place that changes the text. One input-method composition is one step; before, undoing it brought back the unfinished text.
- **Screen readers**: new `a11y.rs`. The text as displayed, headings, lists, quotes, tables, caret and selection go to AccessKit, and a selection asked by assistive technology is applied. New labels `editor` and `image`.
- **Block rules**: new `blocks.rs`. Typing never breaks the block around it: text inside a table cell is escaped, a selection cannot cross cells, Home and End stay in the cell, Ctrl+Enter adds a row and Shift+Enter a `<br/>`; Enter starts a real paragraph, continues or leaves a list, and renumbers ordered items; Backspace removes a whole list or quote marker; code fences are closed. The cases are in `tools/editing/cases.mjs`.

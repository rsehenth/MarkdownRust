# Stage 4: Editor parity

Done on 2026-12-26, corrected on 2026-12-27 after the owner's first test. **Approved by the owner on 2026-12-27.** Reference: Markdown Core 1.3.0. Stage 3 was approved by the owner on 2026-12-26. The state of every feature is in the [parity matrix](PARITY.md).

![Stage 4 showcase in light theme](images/stage4.png)

| Stage 4 showcase (dark) | Quick insert (`/`) |
| --- | --- |
| ![Stage 4 dark](images/stage4-dark.png) | ![Quick insert](images/quick.png) |
| **Sequence diagram and the whole Vega-Lite chart** | **The same, dark** |
| ![Sequence and chart](images/stage4-charts.png) | ![Sequence and chart, dark](images/stage4-charts-dark.png) |
| **A table made with `/`, filled in place** | **Formatting panel on a selection** |
| ![Table](images/quick-table.png) | ![Formatting panel](images/format.png) |

The pictures were taken from the delivered release executable (`target/release/markdown-rust.exe`) by `tools/shots.mjs` on a separate Windows desktop with disposable profiles and invented documents.

## Corrected after the first test

| Seen | Cause | Now |
| --- | --- | --- |
| `/table` showed Markdown instead of a table | The menu also opened after text, in lists, quotes and code. `Hello \| Col 1 \| ...` is not a table | As in 1.3.0, `/` counts only alone in a plain paragraph. The table has empty cells and the caret starts in the first |
| Typing or bold broke a table | Arrows, clicks or opening could leave the caret before the first `\|` | The caret always lands in a cell |
| `A` did nothing in Log Analysis and in the Focus layout | The command went to an editor that was not drawn; in Focus the panel was hidden | It opens in both. In Log Analysis, or without a document, the panel says why formatting is off |
| Panel buttons damaged the text | Bold on several paragraphs wrote one pair around all; a link went inside a link; block commands broke tables; markers were written inside code | Markers go on each line; the link button removes a link; what does not apply at the caret is disabled, with a tooltip, and the shortcut says so |
| The first key typed in a clicked diagram broke its fence | The caret was put before the backticks | It lands on the first line of the source; leaving draws the diagram again |
| `Ctrl+End` left the page where it was (also in stage 3) | The refresh after scrolling was asked for while painting, when GPUI ignores it | The page follows at once, and the `/` menu follows its line |
| A row grew when a part of a cell became bold | The column had exactly the width of the text, and rounding wrapped it | One pixel of slack |
| Numbers of chart axes were cut (`12` for 12.5); long sequence notes left the drawing | Rounding; the notes were not counted in the width | Corrected |
| Screen readers got no link for `[text](address)`, and the whole paragraph as a link for a bare address. Cells were read with their markers. The editor was called "Document theme" | The tree looked for an address in the shown text | One named link node for each link, also in cells, lists and headings; cells as shown; named task boxes; the editor is called "Document" |

## Delivered

- **Automatic pairs (`vendor/zorite-editor/src/lib.rs`, `src/settings.rs`).** Opt-in `auto_pairs` (enabled by default, toggleable in **Preferences → Editor and Reading**). Typing `(`, `[`, `{`, `"`, `` ` ``, or `'` (outside contractions such as `don't`) inserts the matching pair and places the caret inside; typing the matching closing character skips over it; Backspace between an empty pair removes both characters in one undoable edit. Selection-wrapping stays active.
- **Quick insert (`src/quick_insert.rs`).** Toggleable in **Preferences → Editor and Reading** (`quick_insert`, enabled by default).
  - Typing `/` alone in a plain paragraph line opens a menu at that line: headings 1 to 6, lists, tasks, quote, rule, table, code, formula, five alerts, Mermaid, flowchart.js, js-sequence, and Vega-Lite, which is marked as partial support. Search ignores accents.
  - Typing `@` after whitespace links to the headings of the document, with the addresses that GitHub gives them, and to saved bookmarks.
  - Full keyboard navigation (`Up`, `Down`, `Enter`/`Tab`, `Escape`) and mouse click; inserts cleanly as one edit.
- **Pure-Rust native diagrams (`src/diagrams.rs`, `src/media.rs`).** Routed through the existing background cache (`block_mermaid`, shared 96 MiB limit, idle GPU release), with zero network access and zero new dependencies:
  - **`flowchart.js`** (`flow`, `flowchart`): `start`, `end`, `operation`, `subroutine`, `condition`, `inputoutput`, chained arrows, edge labels, and dashed back-edges.
  - **`js-sequence`** (`sequence`, `seq`): titles, participants, solid/dashed arrows, self-messages, and `left`/`right`/`over` notes.
  - **`Vega-Lite` / `Vega`** (`vega-lite`, `vega`): core inline `data.values` subset (`bar`, `line`, `point`, `circle`, `area`, `arc`/pie, `rule`) with titles, gridlines, ticks, and color series. Specs referencing remote `data.url` are refused (`None`) so opening a document never starts network traffic.
  - Unsupported or invalid blocks leave the literal source visible.
- **Safe raw HTML subset & inline sup/sub (`vendor/zorite-editor/src/markdown_syntax.rs`).**
  - Styles inline `<b>`/`<strong>`, `<i>`/`<em>`, `<s>`/`<del>`, `<code>`, `<kbd>`, `<u>`, `<mark>`, `<span>`, `<sup>`, `<sub>`, `<summary>`, and dims `<details>` and HTML comments `<!-- ... -->`.
  - `<br>` / `<br/>` (including inside table cells) stays visibly dimmed in monospace so adjacent words never collide (`Line 1<br/>Line 2`).
  - Inline `^sup^` and `~sub~` are styled with color differentiation while preserving `~~strike~~` and backslash escapes (`\~~s\~~`).
- **Accessibility improvements (`vendor/zorite-editor/src/a11y.rs`).**
  - **Viewport-only tree** for documents over 400 lines using `editor.shape_band` plus caret row and a 20-line buffer, avoiding full-document AccessKit rebuilds on every keystroke.
  - **Real `Role::CheckBox` nodes** for task items (`- [ ]` / `- [x]`) with `Toggled::True` / `Toggled::False`.
  - **Real `Role::Link` nodes**, named and with their address, for every link of the text.
  - **Table metadata**: `row_count` and `column_count` on `Role::Table`; `row_index` and `column_index` on `Role::Row` / `Role::ColumnHeader` / `Role::Cell`.
- **Localization.** All new interface strings added in `en`, `pt`, and `es` in `assets/locales/app.json`.

## UI review

The first delivery had caught two issues in the pictures:
1. Dark-theme `flowchart.js` `Start`/`End` nodes used `#38bdf8` with white text (~2.1:1 contrast); changed dark accent to `#0f766e` (5.4:1 with white text, matching the app's teal identity).
2. Hiding `<br/>` inside table cells merged adjacent words (`Line 1Line 2`); switched `<br>` / `<br/>` to dimmed monospace so words stay separated.

## Checks

All on the release executable of 2026-12-27, except the unit tests and clippy.

| Check | Result |
| --- | --- |
| `markdown-rust` unit tests | **36 passed, 0 failed** (1 ignored log benchmark) |
| `zorite-editor` unit tests | **107 passed, 0 failed** |
| `cargo clippy --bin markdown-rust -- -D warnings` | **0 warnings** |
| `node tools/flows.mjs --pictures` (new) | **47 of 47**: every option of `/` and `@`, by keyboard and mouse, on an empty line and beside text, saved and opened again; undo and redo; a file with BOM and CRLF; the panel; automatic pairs; editing a diagram by click |
| `node tools/session.mjs` | **8 runs, all as expected** |
| `node tools/shots.mjs` | `stage4`, `stage4-dark`, `stage4-charts`, `stage4-charts-dark`, `quick`, `quick-dark` (Portuguese), `quick-narrow`, `table`, `format`, looked at one by one |
| `node tools/screenreader.mjs` | Links, tasks, table, rows and headers are in the tree that Windows gives a screen reader |

No dependency changed, so `tools/licenses.mjs` was not run again.

`tools/screenreader.mjs` opened the program without `--profile`, and so with the person's own profile. That happened once, on 2026-12-27: it added the test document `a11y.md` to the open tabs and to the recent files. `tools/launch.mjs` now gives a new profile to every start without one.

## Performance

Compared with the approved stage 3 executable, `node tools/versus.mjs <stage 3> <new> 5`: medians of 5 alternating pairs, lowest and highest in parentheses. No difference is larger than the spread.

| Document | Ready (ms) | Rest (MiB) | Used (MiB) | Key (ms) | Scroll p95 (ms) |
| --- | --- | --- | --- | --- | --- |
| `small.md` | 413 (348-733) → 353 (341-472) | 36.9 (35.4-37.2) → 36.4 (35.9-37.0) | 36.8 (36.3-37.1) → 36.7 (36.3-37.1) | 7.3 (6.7-9.7) → 8.1 (6.7-8.4) | 13.9 (13.6-14.7) → 13.6 (13.6-14.5) |
| `large.md` | 665 (646-669) → 652 (641-665) | 66.5 (66.4-68.3) → 66.8 (66.5-68.4) | 82.6 (80.8-84.4) → 81.8 (70.9-84.3) | 19.9 (18.6-20.6) → 19.6 (18.8-20.1) | 13.5 (13.5-13.6) → 13.5 (13.5-13.7) |
| `log-10k.log` | 376 (372-392) → 370 (364-419) | 30.4 (30.2-30.7) → 30.4 (30.4-30.9) | 31.8 (30.0-32.1) → 30.9 (29.9-32.1) | 8.5 (8.1-8.9) → 7.7 (6.3-9.0) | 13.6 (13.5-13.6) → 13.6 (13.5-15.1) |
| `log-100k.log` | 399 (396-416) → 393 (370-436) | 50.9 (50.9-51.1) → 51.1 (50.8-51.3) | 50.4 (50.1-50.7) → 50.0 (49.9-50.7) | 174.4 (1.9-188.1) → 176.4 (174.3-187.8) | 265.4 (264.9-265.8) → 265.5 (265.3-265.8) |

Key and scroll of `log-100k.log` are not usable here: Windows drew only about four frames a second for both programs. A first run with 2 pairs gave 10.0 → 9.7 ms and 14.3 → 14.2 ms.

Executable: 105,091,072 bytes (stage 3) → 105,311,232 bytes. The comparison ran on the build before the last two changes: the place of the `/` menu, and the test driver.

## Pending and not tested

- **Still open / partial:**
  - `PlantUML` (stays literal source; no offline renderer and zero network access by default).
  - Full `Vega` / `Vega-Lite` transforms, facets, layers, and expressions beyond the inline `data.values` subset.
  - Arbitrary HTML block layouts, interactive `<details>` collapse state, and remote `<img>`.
  - Vertical glyph offset for `^sup^` / `~sub~` / `<sup>` / `<sub>` (currently color-differentiated inline text).
  - Rich YAML front matter card, emoji shortcodes, picture viewer / paste-to-folder / animated GIF, typewriter mode, paste as Markdown.
  - `/` has no size picker for the table (1.3.0 has one; here it has 3 columns and 3 rows, and grows in place), and no options for front matter, an HTML block or PlantUML.
  - Italic around a longer bold run that shares its closing stars (`***a** b*`) is not shown as both.
- **Not tested:**
  - **NVDA and Narrator.** NVDA is not on this computer, and Narrator would speak on the owner's desktop. What was checked is the tree of Windows, not the speech, the reading order in use, or the keys of a reader.
  - The speed of a screen reader on a document of 919 KB.
  - `tools/editing/compare.mjs` against Markdown Core 1.3.0 with automatic pairs on.
  - A scale other than 100%, several monitors, a real printer.

## Manual test

1. Open `homologation/stage4.md`, light and dark. Look at the inline HTML, the table and the three diagrams.
2. On an empty line type `/table` and Enter; fill the cells with Tab. Undo, redo, save, close and open again. Try the other options, with the mouse too.
3. Type `/` after a word: the menu must not open. Type `@` and choose a heading.
4. Press **A**. Apply bold and a heading at the caret and to a selection; put the caret in a table and in code and see what is disabled. Open a log and press **A**.
5. Click a diagram, change it, and click outside.
6. Type `don't`, `(`, `[`; Backspace in an empty pair; select a word and type `(`.
7. Open `homologation/crlf-bom.md`, change a word and save: encoding and line endings stay as they were.

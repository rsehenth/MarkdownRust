# Stage 4: Editor parity

Done on 2026-12-26. Waits for the owner. Reference: Markdown Core 1.3.0. Stage 3 was approved by the owner on 2026-12-26. The state of every feature is in the [parity matrix](PARITY.md).

![Stage 4 showcase in light theme](images/stage4.png)

| Stage 4 showcase (dark) | Quick insert (`/`) |
| --- | --- |
| ![Stage 4 dark](images/stage4-dark.png) | ![Quick insert](images/quick.png) |
| **Sequence diagram & Vega-Lite chart** | |
| ![Sequence and chart](images/stage4-charts.png) | |

The pictures were taken from the delivered release executable (`target/release/markdown-rust.exe`) by `tools/shots.mjs` on a separate Windows desktop with disposable profiles and invented documents.

## Delivered

- **Automatic pairs (`vendor/zorite-editor/src/lib.rs`, `src/settings.rs`).** Opt-in `auto_pairs` (enabled by default, toggleable in **Preferences → Editor and Reading**). Typing `(`, `[`, `{`, `"`, `` ` ``, or `'` (outside contractions such as `don't`) inserts the matching pair and places the caret inside; typing the matching closing character skips over it; Backspace between an empty pair removes both characters in one undoable edit. Selection-wrapping stays active.
- **Quick insert (`src/quick_insert.rs`).** Toggleable in **Preferences → Editor and Reading** (`quick_insert`, enabled by default).
  - Typing `/` at line start or after whitespace opens a filterable popover for headings, lists, task list, quote, horizontal rule, table, code fence, math block, callout note, Mermaid, flowchart.js, js-sequence, and Vega-Lite.
  - Typing `@` after whitespace opens links to the current document's headings and saved bookmarks.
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
  - **Real `Role::Link` nodes** for HTTP/HTTPS URLs with `set_url`.
  - **Table metadata**: `row_count` and `column_count` on `Role::Table`; `row_index` and `column_index` on `Role::Row` / `Role::ColumnHeader` / `Role::Cell`.
- **Localization.** All new interface strings added in `en`, `pt`, and `es` in `assets/locales/app.json`.

## UI review

Visual inspection of the captured screenshots caught two issues, both fixed before the final build:
1. Dark-theme `flowchart.js` `Start`/`End` nodes used `#38bdf8` with white text (~2.1:1 contrast); changed dark accent to `#0f766e` (5.4:1 with white text, matching the app's teal identity).
2. Hiding `<br/>` inside table cells merged adjacent words (`Line 1Line 2`); switched `<br>` / `<br/>` to dimmed monospace so words stay separated.

## Checks

| Check | Result |
| --- | --- |
| `markdown-rust` unit tests | **32 passed, 0 failed** (1 ignored log benchmark) |
| `zorite-editor` unit tests | **105 passed, 0 failed** (including `backslash_escapes_stay_literal` fix) |
| `cargo clippy --bin markdown-rust -- -D warnings` | **0 warnings** |
| `node tools/session.mjs` (release binary) | **8 runs, all as expected** |
| `node tools/licenses.mjs` | **601 crates**, all accepted (**0 new dependencies**) |
| `node tools/shots.mjs` | `stage4`, `stage4-dark`, `stage4-charts`, `quick` |

## Performance

Compared against the approved stage 3 executable (`results/stage-03/MarkdownRust.exe`) with `node tools/versus.mjs results/stage-03/MarkdownRust.exe target/release/markdown-rust.exe 2` (2 alternating pairs after 1 discarded warmup pair). Values are medians with min–max in parentheses.

| Document | Ready (ms) | Rest (MiB) | Used (MiB) | Key (ms) | Scroll p95 (ms) |
| --- | --- | --- | --- | --- | --- |
| `small.md` | 382 (377–382) → 386 (360–386) | 36.7 (36.3–36.7) → 36.5 (36.4–36.5) | 36.7 (36.5–36.7) → 36.5 (36.5–36.5) | 9.4 (7.6–9.4) → 8.3 (8.1–8.3) | 14.0 (13.7–14.0) → 13.8 (13.8–13.8) |
| `large.md` | 674 (649–674) → 660 (660–660) | 77.3 (74.3–77.3) → 74.5 (73.9–74.5) | 85.4 (81.6–85.4) → 71.8 (71.3–71.8) | 20.2 (19.3–20.2) → 21.3 (19.0–21.3) | 13.9 (13.8–13.9) → 13.8 (13.6–13.8) |
| `log-10k.log` | 416 (371–416) → 425 (411–425) | 30.4 (30.3–30.4) → 30.6 (30.4–30.6) | 31.3 (30.8–31.3) → 31.0 (30.1–31.0) | 10.0 (8.5–10.0) → 8.5 (8.0–8.5) | 13.8 (13.6–13.8) → 13.8 (13.8–13.8) |
| `log-100k.log` | 422 (420–422) → 458 (408–458) | 51.2 (51.2–51.2) → 51.3 (51.1–51.3) | 51.1 (50.9–51.1) → 51.1 (50.9–51.1) | 10.7 (7.5–10.7) → 8.5 (8.1–8.5) | 13.7 (13.6–13.7) → 13.8 (13.8–13.8) |

Executable size: 105,091,072 bytes (stage 3) → 105,245,696 bytes (stage 4, **+151 KiB** / +0.15%).

## Pending and not tested

- **Still open / partial:**
  - `PlantUML` (stays literal source; no offline renderer and zero network access by default).
  - Full `Vega` / `Vega-Lite` transforms, facets, layers, and expressions beyond the inline `data.values` subset.
  - Arbitrary HTML block layouts, interactive `<details>` collapse state, and remote `<img>`.
  - Vertical glyph offset for `^sup^` / `~sub~` / `<sup>` / `<sub>` (currently color-differentiated inline text).
  - Rich YAML front matter card, emoji shortcodes, picture viewer / paste-to-folder / animated GIF, typewriter mode, paste as Markdown.
- **Not tested in this stage:**
  - Live **NVDA / Narrator** walkthrough verifying the new `Role::CheckBox`, `Role::Link`, table indices, and viewport-only tree latency on a 919 KB document.
  - Interactive editing check of `tools/editing/compare.mjs` against Markdown Core 1.3.0 with `auto_pairs` enabled.
  - DPI scales other than 100%, multi-monitor setups, physical printing.
  - Scroll position in `stage4-charts.png` clipped the Vega-Lite chart below the fold; the Vega-Lite bar and pie SVG renderers were verified by unit tests (`diagrams::tests::renders_vega_lite_and_refuses_remote_url`).
- `homologation/MarkdownRust.exe` and `homologation/stage4.md` are updated for owner review.

## Manual test

1. Open `homologation/stage4.md` in light and dark themes: inspect `<kbd>`, `<sub>`, `<sup>`, `<mark>`, `<del>`, `<br/>` in the table, `flowchart.js`, `js-sequence`, and the Vega-Lite bar chart.
2. Click inside any diagram block to edit its source; click outside to re-render the SVG.
3. Type `/fl`, `/seq`, `/vega`, `/tab` and `@` in Editing mode to test Quick insert; toggle **Automatic pairs** and **Quick insert** in **Preferences → Editor and Reading**.
4. Test automatic pairs: `(`, `[`, `{`, `"`, `'`, `` ` ``, typing the closer to skip over it, Backspace inside an empty pair, and contractions like `don't`.
5. Test with Narrator/NVDA on a document with links, task items, and a table.

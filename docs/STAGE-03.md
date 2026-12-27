# Stage 3: Logs, search and navigation

Done on 2026-12-26. Approved by the owner on 2026-12-26. Reference: the published Markdown Core 1.3.0. The state of every feature is in the [parity matrix](PARITY.md).

![Log Analysis dark theme](images/logs.png)

| Log Analysis (light) | Log Analysis (Portuguese) |
| --- | --- |
| ![Log Analysis light](images/logs-light.png) | ![Log Analysis Portuguese](images/logs-pt.png) |
| **Preferences (light)** | **Preferences (dark)** |
| ![Preferences light](images/prefs.png) | ![Preferences dark](images/prefs-dark.png) |
| **Command palette** | **Search in open documents** |
| ![Command palette](images/palette.png) | ![Search in open documents](images/searchopen.png) |
| **Bookmarks** | **Log Analysis (narrow)** |
| ![Bookmarks](images/bookmarks.png) | ![Log Analysis narrow](images/logs-narrow.png) |

The pictures were taken from the delivered release executable (`target/release/markdown-rust.exe`) by `tools/shots.mjs` on a separate Windows desktop with disposable profiles and invented documents.

## Stage 2 priority fixes

### Undo/redo history across mode switches
- Added compact delta-based `History` (`take_history`, `restore_history`, `push_external_change`) to `vendor/zorite-editor/src/lib.rs`, documented in `vendor/zorite-editor/CHANGES.md`.
- Switching from Editing to Source (or Log Analysis) saves the visual editor's undo/redo delta stacks on the `Tab` without copying the document text.
- Returning to Editing restores the history and appends any edit made in Source mode as one minimal char-boundary-aligned delta step, preserving undo/redo across mode switches.

### Review of the 7 editing differences against Markdown Core 1.3.0

All 7 differences from `results/editing.json` were reviewed. None is a bug to reproduce from 1.3.0:

| Case | 1.3.0 (Muya) | Markdown Rust | Decision |
| --- | --- | --- | --- |
| Paragraph: Select all and type | `"x\n\ntwo\n"` (selects block first) | `"x"` | **Intentional**: standard select-all behavior |
| Paragraph: Ctrl+Delete deletes a word | `"onetwo\n"` (deletes only space) | `"one\n"` | **Intentional**: standard Windows word delete; avoids 1.3.0 bug |
| Heading: Enter before the text | `"\n\n# Title\n\nx\n"` | `"# Title\n\n\nx\n"` | **Intentional**: blank line between blocks is a real line in the raw-text model |
| Format: Type bold by hand | `"a **b** c**\n"` (extra `**`) | `"a **b** c\n"` | **Intentional**: avoids 1.3.0 bug |
| Format: Pair of parentheses | `"(a)\n"` | `"(a\n"` | **Deferred to stage 4**: automatic pairs (`ROADMAP.md`) |
| List: Tab nests the item | `"- a\n- b    \n"` (spaces at end) | `"- a\n    - b\n"` | **Intentional**: avoids 1.3.0 bug |
| Unicode: Backspace over combined accent | `"aeb\n"` (splits grapheme) | `"ab\n"` | **Intentional**: grapheme-cluster deletion via `unicode-segmentation`, consistent with emoji ZWJ and flags |

### Unicode integrity and combining accents
- Hardened `revert()` in `vendor/zorite-editor/src/lib.rs` to clamp restored caret offsets with `floor_char_boundary`.
- Added unit test `external_history_change_preserves_unicode_boundaries` covering decomposed combining accents (`Cafe\u{0301}`) and multibyte Portuguese characters (`ação`).
- Fixed ASCII-only case folding in Source mode search (`src/find.rs`), routing non-ASCII case-insensitive, whole-word, and regex searches through our Unicode-aware matcher.

### Theme contrast audit and documentation count reconciliation

Audited all **33 complete themes** in `assets/themes.json` against WCAG 2.1 AA (4.5:1):

| Pair | Stage 2 raw themes below 4.5:1 | Stage 3 (after `ensure_contrast`) |
| --- | --- | --- |
| `ui.muted` on `ui.sidebar` | **8** (`ayu-light`, `catppuccin-latte`, `everforest-light`, `graphite`, `gruvbox-light`, `rose-pine-dawn`, `solarized-light`, `tokyo-night-light`) | **0** |
| `ui.accent` on `ui.background` | **12** | **0** |
| `document.link` on `document.background` | **9** | **0** |
| `document.quote` on `document.background` | **16** | **0** |
| `document.link` OR `document.quote` on `document.background` | **19** | **0** |
| `document.strong` on `document.background` | **1** (`ulysses`) | **0** |
| `document.emphasis` on `document.background` | **9** | **0** |
| `document.h1`–`h6` on `document.background` | **9–13** (`h1`: 13, `h2`: 9, `h3`: 10, `h4`: 9, `h5`: 10, `h6`: 9) | **0** |

The previous divergence between "8 themes" and "19 themes" in stage 2 documentation occurred because they measured different pairs (`ui.muted` on `ui.sidebar` vs `document.link` or `document.quote` on `document.background`). Both `docs/STAGE-02.md` and this report now record the exact counts.

`src/theme.rs` applies `ensure_contrast` at runtime, preserving hue and saturation while adjusting lightness minimally toward white or black until each text/link/heading/quote/muted color reaches 4.5:1 on its actual rendered surface (including blended `sidebar`, `title_bar`, and `popover` surfaces). `assets/themes.json` stays untouched as the faithful 1.3.0 conversion.

### PowerShell and Visual Basic syntax highlighting
- Added lightweight, zero-dependency tokenizers (`tokenize_powershell` and `tokenize_vb`) directly in `src/code.rs` without adding Oniguruma or extra grammar blobs.
- Added `detect_language()` for automatic detection of fenced code blocks without a tag and plain text files opened in Source mode.
- All 25 non-mermaid offered languages now produce syntax tokens (verified by `code::tests::offered_languages_have_colors` and `code::tests::detects_common_languages`).

## Delivered in stage 3

- **Log Analysis (`src/logs.rs`).** Reused the structured-log rules evaluated in `research/rust-anything/unit/rust/facade-rs/src/log_analysis.rs` (MIT), storing byte spans directly for O(1) Unicode-safe highlighting. Supports:
  - Dedicated mode (`Ctrl+Shift+L` and mode selector), auto-enabled for `.log` files (configurable in Preferences).
  - 10 severity levels (`FATAL`, `CRITICAL`, `ERROR`, `FAIL`, `WARN`, `SUCCESS`, `PASS`, `INFO`, `DEBUG`, `TRACE`), English and Portuguese keywords, JSON lines, `key=value` pairs, pipe-delimited records, timestamps, logger fields, and zero-count exclusion (`Failed: 0`).
  - Level counters and multi-level filter chips, combined with Unicode case-insensitive / whole-word / regex search.
  - Prev/Next occurrence navigation, original 1-based line numbers, multiline message and stack-trace preservation, copy and export of filtered results.
  - Background analysis thread + virtualized `uniform_list` + WCAG AA semantic colors.
- **Search and navigation (`src/find.rs`, `src/modals.rs`, `src/workspace.rs`, `src/panels.rs`, `src/session.rs`).**
  - Whole-word, regular expression, and Unicode case-insensitive search across Visual, Source, and Log Analysis.
  - Search in open documents (`Ctrl+Shift+F`), clicking jumps to the exact file and offset.
  - Bookmarks / favorites (`Ctrl+Alt+B` toggle, `Ctrl+Shift+B` list/jump/delete), persisted in `session.json`.
  - Back/forward navigation history (`Ctrl+Alt+Left` / `Ctrl+Alt+Right` and title-bar buttons).
  - Smart reading position restoration (`Place.heading` + `Place.anchor` fallback via `resolve_place_offset`).
  - Table of contents context menu: copy section Markdown, collapse/expand section.
  - Command palette (`Ctrl+Shift+P` / `F1`) with live filtering, keyboard navigation, and shortcut badges.
- **Preferences window (`src/modals.rs`, `Ctrl+,`).** Six working categories modeled on Markdown Core 1.3.0: General, Editor and Reading, Appearance, Log Analysis, Saving and Safety (safe atomic auto-save with configurable 1–120 s delay that never saves untitled files or overwrites externally changed files), and Keyboard shortcuts (read-only table derived directly from `commands.rs`). No placeholder controls for unimplemented features.
- **Localization.** All new interface strings added in `en`, `pt`, and `es` in `assets/locales/app.json`, reusing existing 1.3.0 keys from `assets/locales/{en,pt,es}.json`. Verified by `i18n::tests::every_text_is_translated`.

## UI review

Visual inspection of the captured screenshots caught three issues, all fixed before the final release build:
1. Preferences sidebar and body pane were vertically centered by `h_flex()` instead of stretching full height (`items_stretch()` + `h_full()`).
2. `"Saving & Safety"` dropped `&` because `i18n::t()` strips Windows menu mnemonics; changed to `"Saving and Safety"`.
3. Command Palette did not display `CTRL-SHIFT-L` for `Log Analysis`; `shortcut_of()` now maps `Mode(Source/Reading/LogAnalysis)` to their toggle shortcuts.

## Checks

| Check | Result |
| --- | --- |
| `markdown-rust` unit tests | **28 passed, 0 failed** (1 ignored benchmark) |
| `zorite-editor` unit tests | **105 passed, 0 failed** |
| `cargo clippy --bin markdown-rust -- -D warnings` | **0 warnings** |
| `node tools/session.mjs` (final release binary) | **8 runs, all as expected** |
| `node tools/licenses.mjs` | **601 crates**, all accepted (0 new dependencies) |
| `node tools/shots.mjs` | Light, dark, narrow, PT-BR, ES, Log Analysis (dark/light/narrow/PT), Preferences (light/dark), Command palette, Search in open docs, Bookmarks |

## Performance

### Log Analysis engine (optimized `--profile fast`, `bench_10k_and_100k_lines`)

| Size | Analyze | Combined filter (`ERROR` + `"timeout"`) | Visible / Occurrences |
| --- | --- | --- | --- |
| 10,000 lines | **11.47 ms** | **1.31 ms** (down from 6.55 ms after ASCII fast path) | 3,000 / 1,000 |
| 100,000 lines | **69.07 ms** | **11.76 ms** (down from 60.58 ms after ASCII fast path) | 30,000 / 10,000 |

For comparison, the unoptimized research port took 98.8 ms at 100k lines (114.2 ms JS without pauses, 268.6 ms JS with pauses in 1.3.0).

### Application benchmark: Stage 2 vs Stage 3

`node tools/versus.mjs results/stage-02/MarkdownRust.exe target/release/markdown-rust.exe 2` (2 alternating pairs after 1 discarded warmup pair). `tools/versus.mjs` was updated to pass `{"auto_log_analysis":false}` and `--source` for `.log` files so raw typing/scrolling stays apples-to-apples now that `.log` defaults to read-only Log Analysis. Values are medians with min–max in parentheses.

| Document | Ready (ms) | Rest (MiB) | Used (MiB) | Key (ms) | Scroll p95 (ms) |
| --- | --- | --- | --- | --- | --- |
| `small.md` | 358 (348–358) → 364 (363–364) | 35.7 (35.6–35.7) → 36.9 (36.5–36.9) | 36.0 (35.9–36.0) → 37.2 (36.5–37.2) | 8.0 (7.7–8.0) → 10.0 (8.8–10.0) | 14.1 (14.1–14.1) → 14.1 (13.9–14.1) |
| `large.md` | 707 (682–707) → 722 (668–722) | 73.7 (73.7–73.7) → 75.6 (74.4–75.6) | 69.8 (69.7–69.8) → 83.8 (71.3–83.8) | 22.1 (18.7–22.1) → 20.9 (19.2–20.9) | 15.0 (13.8–15.0) → 14.4 (13.7–14.4) |
| `log-10k.log` | 377 (368–377) → 383 (372–383) | 29.9 (29.7–29.9) → 30.4 (30.3–30.4) | 30.1 (29.9–30.1) → 30.7 (29.8–30.7) | 7.5 (6.5–7.5) → 10.6 (8.4–10.6) | 14.0 (14.0–14.0) → 14.3 (14.1–14.3) |
| `log-100k.log` | 476 (434–476) → 447 (427–447) | 51.1 (50.8–51.1) → 51.3 (51.2–51.3) | 51.6 (50.7–51.6) → 51.9 (51.1–51.9) | 8.5 (7.0–8.5) → 8.5 (6.8–8.5) | 14.2 (13.9–14.2) → 14.2 (13.6–14.2) |

Executable size: 104,435,712 bytes (stage 2) → 105,089,024 bytes (stage 3, **+638 KiB** / +0.6%).

## Dependencies

Still **601 crates**, all permissive or MPL-2.0 (`cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext`). Enabling direct `regex = "1"` and `serde_json` feature `"raw_value"` reused crates already in `Cargo.lock`, adding zero new dependencies. Known advisories remain unchanged from stages 1–2 (`quick-xml` 0.38.4 RUSTSEC-2026-0194/0195 inside Typst bibliography parsing, which the program never invokes; unmaintained crates `bincode`, `instant`, `paste`, `rustybuzz`, `ttf-parser`, `unsafe-libyaml`, `yaml-rust`).

## Limits and not verified

- **Deferred to stage 4:** automatic pairs (`()`, `[]`, quotes), quick insert (`/` and `@`), Vega/Vega-Lite/flowchart.js/js-sequence/PlantUML, safe raw HTML subset, screen-reader incremental tree and links/tasks/table UI Automation patterns.
- **Not verified in this stage:** live Narrator/NVDA walkthrough of the new Log Analysis and Preferences modals, DPI scales other than 100%, multi-monitor setups, physical printing, and manual interactive drag/scroll testing of a 100k-line log inside Log Analysis UI (only the engine benchmark and Source-mode `versus.mjs` were executed).
- `LogAnalysis` filter executes synchronously on the UI thread (1.3 ms at 10k lines, 11.8 ms at 100k lines for ASCII queries; Unicode/complex regex on 100k lines could take longer and is a candidate for background execution if needed).
- `homologation/MarkdownRust.exe` and `homologation/sample.log` are updated for owner review.

## Manual test

1. **Log Analysis:** open `homologation/sample.log`, toggle level pills, search with case/whole-word/regex (e.g. `ERR|timeout`), step occurrences, copy and export filtered lines.
2. **Mode-switch undo:** edit in Editing, switch to Source, edit again, switch back to Editing, press Ctrl+Z twice and Ctrl+Y twice.
3. **Search & open docs:** test Ctrl+F (case, whole word, regex, accented words like `ação`/`AÇÃO`) in Editing and Source, and Ctrl+Shift+F across open tabs.
4. **Navigation:** jump via TOC, click Back/Forward (`Ctrl+Alt+Left`/`Right`), toggle bookmarks (`Ctrl+Alt+B`, `Ctrl+Shift+B`), right-click a heading to copy/collapse/expand a section.
5. **Command palette:** press `Ctrl+Shift+P` or `F1`, search commands, navigate with arrows and Enter.
6. **Preferences & auto-save:** press `Ctrl+,`, check all 6 categories in EN/PT-BR/ES, enable auto-save with a short delay on a saved copy, verify untitled and externally modified files are never overwritten.
7. **Themes & code:** inspect `solarized-light`, `ayu-light`, `nord`, and `gruvbox-light` for readability, plus PowerShell/VB fenced code blocks.

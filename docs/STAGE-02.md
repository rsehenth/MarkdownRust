# Stage 2: The application

Done on 2026-12-26. Waits for the owner. Reference: the published Markdown Core 1.3.0. The state of every feature is in the [parity matrix](PARITY.md).

![Light theme with both panels](images/light.png)

| Dark | Portuguese, with line guides |
| ---- | ---- |
| ![Dark theme](images/dark.png) | ![Portuguese](images/portuguese.png) |
| **Source** | **Find and replace** |
| ![Source](images/source.png) | ![Find and replace](images/find.png) |
| **Technical layout, Nord document** | **Focus reading** |
| ![Technical layout](images/technical-nord.png) | ![Focus reading](images/focus.png) |
| **Menu** | **Narrow window** |
| ![Edit menu](images/menu.png) | ![Narrow window](images/narrow.png) |

The pictures were taken from the delivered program by `tools/shots.mjs`, with invented documents.

## Delivered

- **Window.** Menus, quick actions, tabs with icons by type and an unsaved mark, status bar, path bar, and an empty window with recent files. Everything folds in small windows.
- **Panels.** Table of contents with "+" for headings; formatting panel opened by "A". Both close, and the first can be resized.
- **Modes.** Reading, Editing and Source. Layouts Document, Wide, Technical Editor and Focus.
- **Appearance.** 33 themes for interface and document and 35 for code, chosen separately; five reading presets; font, sizes, spacing, width, margin, line guides and line numbers.
- **Languages.** English, Brazilian Portuguese and Spanish, changed without restarting.
- **Editing.** Commands for all common Markdown; tables that show formatting and fit the page; code colors for 23 languages.
- **Find.** Find, replace and go to line, on the page and in Source.
- **Documents.** Encodings, byte order mark and line endings are kept byte by byte. Session, reading position and unsaved text return. A file changed by another program is never overwritten without asking.
- **Start.** Welcome Board and demo document in the three languages.

## Checked

| Check | Result |
| ----- | ------ |
| Tests of the program and of the editor | 23 and 104 passed |
| `tools/session.mjs`: 8 runs, ended by force with unsaved text, UTF-8 with mark, Windows-1252 and CRLF, reading position, file changed outside | As expected |
| `tools/look.mjs`: 20 letters typed and saved, page and Source, light and dark | Every other byte unchanged |
| `tools/editing/compare.mjs` against Muya | 60 of 67 equal, the same 7 differences as in stage 1 |
| Buttons and menus clicked with the mouse (mode, menu, "A", bold) | Work, also in the title bar |
| PDF read with MuPDF | Tags, outline, links; no missing glyph |
| Contrast of the interface primary, secondary and strong texts on the background, and button text on primary, in all 33 themes | At least 4.5:1 (other combinations were not all checked; `muted` on `sidebar` is below 4.5:1 in 8 themes) |
| Clippy | No warnings |

Two faults were found this way and corrected: after a forced end only the changed documents came back, and a recovered document lost its place among the tabs.

**Design review** with the Impeccable and MengTo skills. Corrected: the selected row of the table of contents was hard to read in the dark theme, the state of a button disappeared under the pointer, a text sign stood for the folded menu, and the Edit menu did not show its shortcuts. Sculta was not needed: all icons are Lucide or the official one.

## Performance

Compared against the approved stage 1 executable (`results/stage-01/MarkdownRust.exe`) with `node tools/versus.mjs results/stage-01/MarkdownRust.exe target/release/markdown-rust.exe 3`: three alternating pairs per document, first pair discarded, no other heavy processes running. Values are medians with lowest–highest in parentheses.

| Document | Ready (ms) | Rest (MiB) | Used (MiB) | Key (ms) | Scroll p95 (ms) |
| -------- | ---------- | ---------- | ---------- | -------- | --------------- |
| `small.md` | 346 (345–356) → 374 (369–382) | 17.4 (17.3–17.5) → 35.6 (35.5–36.5) | 18.1 (18.1–18.2) → 35.9 (35.9–36.0) | 6.5 (5.7–7.0) → 7.2 (6.4–8.2) | 13.9 (13.8–14.1) → 13.7 (13.7–14.0) |
| `large.md` | 682 (675–737) → 764 (755–1404) | 43.4 (43.4–43.7) → 74.4 (64.9–76.3) | 57.4 (57.4–57.7) → 80.5 (69.5–80.7) | 21.5 (20.0–23.8) → 19.8 (18.6–20.5) | 14.6 (14.4–18.1) → 15.7 (13.9–17.2) |
| `log-10k.log` | 381 (379–431) → 404 (396–787) | 24.7 (24.6–24.8) → 29.7 (29.3–29.8) | 24.9 (24.7–25.5) → 30.7 (30.0–31.0) | 8.4 (6.8–10.4) → 7.6 (6.7–9.7) | 15.4 (14.2–19.7) → 14.6 (13.8–14.9) |
| `log-100k.log` | 397 (390–437) → 407 (400–436) | 45.4 (45.3–45.4) → 50.8 (50.8–50.8) | 46.3 (45.4–46.4) → 51.6 (51.6–51.6) | 7.5 (7.3–7.5) → 8.3 (6.9–9.9) | 13.9 (13.7–14.0) → 13.7 (13.7–13.8) |

**Regressions in stage 2.** Opening is slower in all four documents (+10 to +82 ms at the median, with single-run spikes up to 1404 ms on `large.md` and 787 ms on `log-10k.log`). Memory is higher in all four: at rest (sampled 2.5 s after ready), +18.2 MiB on `small.md`, +31.0 MiB on `large.md`, +5.0 MiB on `log-10k.log` and +5.4 MiB on `log-100k.log`; after typing and scrolling, +17.8, +23.1, +5.8 and +5.3 MiB respectively. Typing and scroll p95 stayed close to stage 1.

**Idle release of code grammars.** `src/code.rs` colors one block at a time and releases the `syntect`/`two-face` grammar set after 20 s without use. `versus.mjs` measures rest at 2.5 s, while the grammars are still loaded for `small.md` (it has a `js` fence) and `large.md`. Measured separately at 5 s and 37 s after opening (confirming each document opened via `--keys shift`):

| Case | 5 s (MiB) | 37 s (MiB) | Note |
| ---- | --------- | ---------- | ---- |
| `small.md` (stage 1) | 17.5 | 17.8 | Reference |
| Empty window | 18.5 | 18.5 | Grammars never loaded |
| `plain.md` (no code block) | 19.9 | 19.8 | Grammars never loaded |
| `rust.md` (1 `rust` block) | 26.2 | 20.6 | Released after 20 s |
| `small.md` (1 `js` block) | 33.4 | 21.3 | Released after 20 s |
| `large.md` (919 KB) | 66.9 | 49.3 | Released after 20 s |

So the permanent overhead over stage 1 is ~2–5 MiB; the larger spike right after opening documents with code blocks comes from the grammar set held for 20 s.

## Dependencies

601 crates, all with permissive licenses or MPL-2.0. OSV lists for the Windows program the same as in stage 1: `quick-xml` 0.38.4 (RUSTSEC-2026-0194 and 0195, denial of service, reached only by bibliography styles, which the program never makes) and unmaintained crates (`bincode`, `instant`, `paste`, `rustybuzz`, `ttf-parser`, `unsafe-libyaml`, `yaml-rust`). Entries for `zvariant`, `zbus_names` and `rustls-pemfile` concern crates that are not in the Windows program.

## Limits

- **Not there yet:** Log Analysis, search in open documents, bookmarks, preferences window, HTML export, installer, associations, updater. The matrix has the complete list.
- Changing between the page and Source forgets the undo steps from before the change.
- In Source, "ignore case" covers only A to Z. There is no whole word or regular expression.
- PowerShell and Visual Basic code has no colors.
- Links and quotes keep the official colors. In 19 of the 33 document themes one of them has less than 4.5:1, as in 1.3.0 (9 for `link`, 16 for `quote`, 19 combined; separately, `ui.muted` on `ui.sidebar` was below 4.5:1 in 8 themes and `ui.accent` on `ui.background` in 12). Resolved in stage 3.
- **Not checked:** the interface with Narrator or NVDA in this stage (the page was, in stage 1), a scale other than 100%, several monitors, a real printer, a second window open for long.

## Manual test

`homologation/MarkdownRust.exe` changes no file association. Settings and session go to `%APPDATA%\Markdown Rust`. Use the copies beside it, not your own documents.

1. **First start:** language, "Help", then the welcome and demo documents.
2. **Panels:** the table of contents and its "+"; "A" and each part of the formatting panel.
3. **Appearance:** three themes, the presets, another document theme, line guides, the four layouts.
4. **Modes:** Reading, Editing and Source with `sample.md`; edit in each and save.
5. **Tables:** edit a cell with **bold**, add a row and a column with the right button.
6. **Find:** Ctrl+F and Ctrl+R on the page and in Source.
7. **Recovery:** type without saving, end the program in the Task Manager and open it again.
8. **Changed file:** change `sample.md` in Notepad while it is open here.
9. **Large document:** `large.md`, typing and scrolling.
10. **Small window** and, if you can, another screen scale.

# Stage 1: Native architecture

Done on 2026-12-26. Waits for the owner. Reference: the published Markdown Core 1.3.0.

| Risk | Result | Structural limit of GPUI? |
| ---- | ------ | ------------------------- |
| Screen readers | **Feasible.** NVDA reads the document, follows the caret and hears typed text | No. The gaps are in the AccessKit adapter, which we now keep as a fork |
| Printing and PDF | **Feasible.** Tagged PDF with outline; printing as vectors through Windows | No. GPUI takes no part in either |
| Editor compared with Muya | **Feasible.** 60 of 67 cases identical, the other 7 explained below | No |

No reason was found to change the architecture. This does not mean parity: see [what is missing](#what-is-missing).

## 1. Screen readers

GPUI already speaks to UI Automation, but the visual editor said nothing. The fork now reports the text as it is displayed, not its Markdown markers: headings with levels, list items, quotes, code, tables with cells, picture descriptions, visual lines, caret and selection.

Tested with NVDA 2026.3.3, a portable copy with a disposable profile, on a separate desktop: it read all 32 lines of `fixtures/reading.md` in 0.7 s ("heading level 2", "Image: ..."), followed the caret and announced what was typed. 1.3.0 reads the raw markers to the user (`# `, `**`), but reports lists and checkboxes as elements.

Cost with a client connected, 919 KB document, 3 runs each: a key takes 51-53 ms instead of 18-20 ms, and scrolling p95 goes from 18 to 93-400 ms. The tree covers the whole document at every frame. It must cover only what is near the screen; this goes with the layout work of stage 3.

Missing: links and task state as elements, table navigation commands, bold and italic, a spoken form of formulas and diagrams. **Not tested: Narrator**, and speech heard by a person.

## 2. PDF and printing

**PDF.** Markdown becomes Typst source and Typst lays it out. All document text is passed as string literals, so it cannot become code. Nothing is downloaded, and only local pictures are read. MuPDF, which shares no code with the program, confirmed for `fixtures/printing.md`: title, language, outline, tags (headings, lists, table header and cells, figures, notes), working links, no missing glyph in 9 scripts. Formulas and Mermaid stay vectors.

| Document | Export time |
| -------- | ----------- |
| `printing.md`, 4 pages, 9 scripts | 115-119 ms |
| 919 KB, 360 pages | 0.8 s |

**Printing.** The Windows dialog chooses printer, pages and paper. Windows draws the pages of that same PDF into Direct2D and the print system receives them as vectors. Printed only to "Microsoft Print to PDF": 4 pages, text as vectors, and at most 0.61% of the pixels of a page clearly different from the export. 1.9 to 2.4 s for 4 pages; during development some jobs took 4 to 6 s, and one 14 s. **No real printer was used.** The dialog was opened and closed; a job started from the dialog was not run, so driver settings such as duplex are untested.

Known limits: Windows turns emoji with gradients into bitmaps, so pages are drawn four times larger to keep them sharp, and their colors shift slightly. Flag emoji show as letters, as everywhere in Windows. The PDF has one style, and the document language is taken from Windows.

Alternatives considered: `krilla` with a layout of our own (smaller program, much more code) and drawing the pages directly with Direct2D (a second layout to maintain).

**Cost:** the program grew from 64.5 to 98.9 MB, and from 470 to 600 crates. Fonts are read only during an export.

## 3. Editor compared with Muya

`tools/editing/compare.mjs` types the same keys in the published 1.3.0 and in this program and compares the Markdown. It covers paragraphs, headings, formatting, lists, quotes, code, tables, undo, Unicode and composition. Before the corrections 31 cases were identical.

| Different case | 1.3.0 | Markdown Rust |
| -------------- | ----- | ------------- |
| Select all | Selects step by step, block first | Selects everything |
| Ctrl+Delete | Deletes only the space | Deletes the space and the word |
| Enter before a heading | Caret enters the heading | The blank line is also a place for the caret |
| `**b**` typed by hand | Leaves an extra `**` | Correct |
| Typing `(` | Closes the pair | Does not. **To do** |
| Tab at the end of an item | Inserts spaces | Nests the item |
| Backspace on a combined accent | Leaves the letter | Removes the whole character |

Serious defects of the original component that were found and fixed: tables broken by `|`, by Home and End or by a selection across cells; Enter that did not start a paragraph; damaged list and quote markers; code fences left open; undo that brought back an unfinished composition.

**Bytes.** Seven documents, with BOM, with CRLF, without final newline, the 919 KB one, a 10,000-line log and the two samples. In each, 20 letters were typed and saved, and every other byte stayed identical.

**Changed by another program.** The file is not overwritten: the program compares its content before saving and says so. If it was deleted, saving reports the error. There is no watching, comparing or reloading yet (stage 2).

**Input methods.** Composition was simulated through GPUI's own input path. Real dead keys and a real Japanese or Chinese input method still need a person.

## 4. Performance

Same computer, warm start, order alternated, first pair discarded. Median (lowest-highest). Memory is the private working set of all processes. Small samples: read them as an order of magnitude.

| Document | Runs | Version | First text, ms | Memory at rest, MiB | One key, ms | Scroll p95, ms |
| -------- | ---- | ------- | -------------- | ------------------- | ----------- | -------------- |
| Small | 5 | 1.3.0 | 914 (896-933) | 196 (193-198) | 13.9 (12.6-16.5) | **13.4** (13.4-13.5) |
| | | Rust | **363** (357-398) | **17** (17-18) | **7.5** (6.3-8.8) | 14.4 (14.2-18.0) |
| Markdown, 919 KB | 4 | 1.3.0 | 3239 (3154-3392) | 658 (656-664) | 93.9 (83.4-100.6) | 53.3 (40.0-53.3) |
| | | Rust | **783** (722-840) | **49** (44-50) | **19.9** (19.4-22.0) | **19.2** (17.0-43.0) |
| Log, 10,000 lines | 4 | 1.3.0 | 896 (819-921) | 256 (250-256) | 9.9 (9.0-10.0) | **13.5** (13.4-13.5) |
| | | Rust | **427** (389-437) | **25** (25-25) | **7.8** (7.4-7.9) | 15.1 (15.0-15.1) |
| Log, 10 MB | 4 | 1.3.0 | 1287 (1179-1905) | 606 (501-614) | 86.4 (82.4-86.5) | **13.4** (13.4-13.5) |
| | | Rust | **431** (418-436) | **46** (45-46) | **8.2** (7.3-8.5) | 14.4 (14.1-14.5) |

1.3.0 has many more features, so part of its cost is work this program does not do yet. Memory of the graphics card is not included for either. The two programs measure a key at slightly different points, both after the frame.

A key in the 919 KB document costs 20 ms because each edit scans the whole text again. That is above one frame at 75 Hz and is the first optimization of the editor in stage 3.

Built in this stage because the validation needed it: undo by recorded changes (at most 32 MiB), pictures rendered outside the interface thread with a bounded cache. In a document with 40 diagrams, first text went from 617-855 to 379-692 ms (4 runs each). The rest is planned in [PLAN.md](PLAN.md#14-performance-from-the-start).

## 5. Dependencies

No refused license among the 600 crates. `quick-xml` 0.38.4, brought by Typst, has two known denial-of-service flaws (RUSTSEC-2026-0194 and 0195). It only reads bibliography styles, which the program never makes. Seven crates are marked unmaintained: `bincode`, `instant`, `paste`, `rustybuzz`, `ttf-parser`, `unsafe-libyaml`, `yaml-rust`. Rust Anything was not used: nothing in this stage was a port of a pure function.

## What is missing

Shown as source, therefore **not finished**: Vega, Vega-Lite, flowchart.js, js-sequence, PlantUML, raw HTML. Emphasis inside table cells shows its markers. No tabs, session, recovery, settings, languages or encodings besides UTF-8 yet. The interface texts are only in English; EN-US and PT-BR come with the interface in stage 4. The whole list is in [ROADMAP.md](../ROADMAP.md).

## Manual test

`homologation/MarkdownRust.exe` changes no file association. It needs the Visual C++ runtime, which this computer has. Use the copies beside it, not your own documents.

1. **Editing** (`sample.md`): paragraphs, lists, tables, Ctrl+Z and Ctrl+Y. Type `ã`, `é`, `ç` with your keyboard, and with an input method if you use one.
2. **Narrator** (Ctrl+Win+Enter): open `reading.md`, move with the arrows and with H between headings.
3. **PDF**: "Export PDF" with `printing.md`. Look at the outline, links and table.
4. **Print** (Ctrl+P) with `printing.md`: first "Microsoft Print to PDF", then your printer. Try a page range and landscape.
5. **Changed file**: open `sample.md`, change it in Notepad, then save here. It must refuse.
6. **Close with unsaved text**: Save, Don't save and Cancel.
7. **Large document**: `large.md`, typing and scrolling.

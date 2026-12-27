# Roadmap

Reference: Markdown Core 1.3.0. The state of every feature is in the [parity matrix](docs/PARITY.md); gates and criteria are in [docs/PLAN.md](docs/PLAN.md).

| Stage | Delivers | State |
| ----- | -------- | ----- |
| 0. Proof | Open, edit and save in a native window | Approved 2026-12-26 |
| 1. Native architecture | Screen readers, printing and PDF, editor compared with Muya | Approved 2026-12-26: [results](docs/STAGE-01.md) |
| 2. The application | Complete window, modes, tabs, panels, themes, presets, layouts, three languages, find and replace, encodings, session and recovery | Approved 2026-12-26: [results](docs/STAGE-02.md) |
| **3. Logs, search and navigation** | Log Analysis with filters, search and export of the result; colors for logs and reports; whole word and regular expression; search in open documents; bookmarks, back and forward; copy and fold sections; language detection; command palette; preferences window; automatic saving; undo history across mode switch; WCAG AA contrast; PowerShell and VB colors | **Done, waiting for the owner**: [results](docs/STAGE-03.md) |
| 4. Editor parity | Raw HTML subset, front matter, superscript, remaining diagrams, picture tools, paste as Markdown, automatic pairs, typewriter mode, the 7 differences from Muya; layout and parsing only near the screen; links, tasks and tables for screen readers | Waiting |
| 5. Output and folders | PDF and print options, HTML, Pandoc, spelling, folders, watching, search in files, theme import | Waiting |
| 6. Windows package | Installer, portable, associations and icons, import of 1.x data, several windows, own signed updater | Waiting |
| 7. Preview | Use beside 1.3.0 and corrections | Waiting |

## Changed in stage 2

The owner asked for the interface first. Stage 2 took the window, appearance and languages from the old stage 4 and kept the document safety of the old stage 2. Import of 1.x data moved to stage 6, beside the installer, because it must run at the first start of an installed program.

**Dropped by the owner:** 11 of the 14 interface languages. English, Brazilian Portuguese and Spanish remain. Nothing else was dropped.

## Changed in stage 3

Stage 3 completed the priority items carried over from stage 2 alongside the stage 3 scope: undo/redo history preserved across mode switches, WCAG AA contrast adjustment for all 33 complete themes (keeping `assets/themes.json` faithful to 1.3.0), PowerShell and Visual Basic syntax tokenizers, and review of the 7 editing differences against Muya (6 intentional, 1 automatic-pairs feature on stage 4).

## Not finished, although something is shown

| Feature | Today | Missing | Stage |
| ------- | ----- | ------- | ----- |
| Vega, Vega-Lite, flowchart.js, js-sequence, PlantUML | Source; the PDF adds a notice | Drawing | 4 |
| Raw HTML, including `<br/>` in cells | Source | A safe subset | 4 |
| Automatic pairs (`()`, `[]`, quotes) | Not added yet | Auto-pairing in visual editor | 4 |
| Links and task state for screen readers | Read as text | Real elements | 4 |
| Large documents with a screen reader | Slow: 51 ms a key at 919 KB | Report only what is near the screen | 4 |
| Table navigation for screen readers | Cells are read in order | UI Automation table patterns | 4 |
| PDF and print options | A4 or the paper of the printer, one style | Margins, headers, footers, themes, table of contents | 5 |
| Changed files | Never overwritten; checked when the window becomes active | Permanent watching, comparison | 5 |
| User CSS themes | Not supported | Evaluate an import tool | 5 |

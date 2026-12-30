# Roadmap

Reference: Markdown Core 1.3.0. The state of every feature is in the [parity matrix](docs/PARITY.md); gates and criteria are in [docs/PLAN.md](docs/PLAN.md).

| Stage | Delivers | State |
| ----- | -------- | ----- |
| 0. Proof | Open, edit and save in a native window | Approved 2026-12-26 |
| 1. Native architecture | Screen readers, printing and PDF, editor compared with Muya | Approved 2026-12-26: [results](docs/STAGE-01.md) |
| 2. The application | Complete window, modes, tabs, panels, themes, presets, layouts, three languages, find and replace, encodings, session and recovery | Approved 2026-12-26: [results](docs/STAGE-02.md) |
| 3. Logs, search and navigation | Log Analysis with filters, search and export of the result; colors for logs and reports; whole word and regular expression; search in open documents; bookmarks, back and forward; copy and fold sections; language detection; command palette; preferences window; automatic saving; undo history across mode switch; WCAG AA contrast; PowerShell and VB colors | Approved 2026-12-26: [results](docs/STAGE-03.md) |
| 4. Editor parity | Automatic pairs; quick insert (`/` and `@`); native SVG rendering for `flowchart.js`, `js-sequence` and inline `Vega-Lite` subset; safe inline HTML subset (`<kbd>`, `<sub>`, `<sup>`, `<b>`, `<i>`, `<s>`, `<del>`, `<code>`, `<mark>`, `<br/>`, `<details>`, `<summary>`, comments); `^sup^`/`~sub~`; viewport-only screen-reader tree with real Link/CheckBox roles and table row/col indices | Approved 2026-12-27, after corrections: [results](docs/STAGE-04.md) |
| **5. Output and folders** | PDF, print and HTML options; HTML and Pandoc export, Pandoc import; spelling; folders, search in files; watching and comparison; import of the colors of CSS themes; pictures from the web and PlantUML by choice; the About window | **Waiting for the owner**. [Stage 5 results](docs/STAGE-05.md), [0.5.1 update work](docs/UPDATE-0.5.1.md), [0.5.2 homologation fixes](docs/HOMOLOGATION-0.5.2.md) |
| 6. Windows package | Installer, portable, associations and icons, import of 1.x data, several windows, signing key and first signed release for the updater | Packaging subset prepared at the owner's request. The owner tested setup, removal, portable copies and file types on another computer: [0.5.3 homologation](docs/HOMOLOGATION-0.5.3.md). Install and UI improvements (desktop shortcut option, batch file-association flow with Windows 11 Settings deep-link, 50%–150% UI scale slider, native Open file filter) were audited: [report](docs/INSTALL-AND-UI-IMPROVEMENTS.md). The owner approved the build on 2026-12-28; the real Setup, the associations of an installed copy and a complete update are open: [0.5.5 homologation](docs/HOMOLOGATION-0.5.5.md). The signing key is in use since 0.5.4. Other items are waiting. |
| 7. Preview | Use beside 1.3.0 and corrections | Waiting |

The [0.5.5 audit](docs/AUDIT-0.5.5.md) records fixes and comparisons against the published prerelease. The owner approved those fixes and the Save As dialog on 2026-12-30; they ship in the 0.5.6 Preview. What stays open is in the [0.5.6 homologation](docs/HOMOLOGATION-0.5.6.md).

The native Save As dialog offers the supported filename extensions and All files. It preserves a typed extension and asks before replacing the final destination. See the [document safety checks](docs/PARITY.md#documents-and-safety).

## Changed in stage 2

The owner asked for the interface first. Stage 2 took the window, appearance and languages from the old stage 4 and kept the document safety of the old stage 2. Import of 1.x data moved to stage 6, beside the installer, because it must run at the first start of an installed program.

**Dropped by the owner:** 11 of the 14 interface languages. English, Brazilian Portuguese and Spanish remain. Nothing else was dropped.

## Changed in stage 3

Stage 3 completed the priority items carried over from stage 2 alongside the stage 3 scope: undo/redo history preserved across mode switches, WCAG AA contrast adjustment for all 33 complete themes (keeping `assets/themes.json` faithful to 1.3.0), PowerShell and Visual Basic syntax tokenizers, and review of the 7 editing differences against Muya (6 intentional, 1 automatic-pairs feature on stage 4).

## Changed in 0.5.1

On 2026-12-27 the owner asked for the updater before the Windows package. The program side came forward from stage 6: checking, verification, download and hand-over, tried only with invented releases. The signing key and the first release stay in stage 6: [docs/UPDATES.md](docs/UPDATES.md).

## Changed in 0.5.2

The Stage 5 homologation build adds a draggable Welcome Board, live theme previews, visible view and formatting controls, file and heading context actions, and an interface scale setting. See the [checks and limits](docs/HOMOLOGATION-0.5.2.md).

## Not finished, although something is shown

| Feature | Today | Missing | Stage |
| ------- | ----- | ------- | ----- |
| Vega / Vega-Lite | Inline `data.values` subset (`bar`, `line`, `point`, `circle`, `area`, `arc`, `rule`) drawn natively, also in PDF and HTML | Transforms, layers, facets, expressions, the full Vega grammar | After 5 |
| PlantUML | Drawn by a server the person chooses, off by default (`src/net.rs`); otherwise its source | A renderer that works offline | After 5 |
| Raw HTML | A safe inline subset on the page; a larger one in the HTML export, a simpler one in the PDF | Blocks with a layout and `<details>` that closes on the page; HTML blocks with a layout in the PDF | After 5 |
| Front matter, emoji names, picture tools, paste as Markdown, typewriter mode | Front matter shown as text, and left out or written in the exports | A card for the front matter, picture viewer, paste to a folder, animated GIF, emoji names, typewriter mode | After 5 |
| Screen readers | Links, tasks, tables and the new panels are in the tree of Windows | NVDA and Narrator used by a person, the table patterns of UIA, vertical offset of super and subscript | After 5 |
| User CSS themes | Their colors are imported to a native theme, with a report of what stayed behind (`src/css.rs`) | Fonts, spacing and other rules: there is no CSS here. Style sheets for the exports | After 5 |
| Folder tree | Open, new, rename, Recycle Bin, sort, watch | Copy, cut, paste and drag inside the tree; the list of open files; show the current file in the tree | After 5 |
| Spelling | The checker of Windows on the page, in one language at a time | Source mode; guessing the language of each document | After 5 |
| Pandoc | Export to 9 formats and import, when Pandoc is installed | Pictures inside an imported document; the options of 1.3.0 for each format | After 5 |
| Updates | The page in Preferences, on since 0.5.4, which has the public key and offers only stable releases. Everything was tried with a test key and a server on this computer | A published stable release and an update of an installed copy from end to end; decisions in [docs/UPDATES.md](docs/UPDATES.md) | 6 |
| Printing | Through the dialog of Windows, with the options of the PDF | A trial on a real printer | 7 |

"After 5" has no stage yet: stage 6 is the Windows package. The owner decides whether these enter a new stage before the preview (stage 7) or are dropped.

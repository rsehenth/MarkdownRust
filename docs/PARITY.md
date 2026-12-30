# Parity with Markdown Core 1.3.0

See the [0.5.5 audit](AUDIT-0.5.5.md) for regression checks and remaining test gaps before new work. The Owner column records approvals of the builds used in each homologation.

One row for each feature of the reference. The state changes in the same commit as the feature.

- **Done**: does what 1.3.0 does. **Partial**: useful today, with the named part missing. **Open**: not there. **Dropped**: removed by a decision of the owner.
- A button, a placeholder or another way of showing something is never **Done**.
- **Owner** is the approval after using the executable: `Approved`, `Waiting` (delivered in the open stage) or `-` (nothing to approve yet).

## Interface

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| Menus | File, Edit, View, Insert, Help with shortcuts | `src/commands.rs`: one list of commands feeds menus, buttons and keys. They fold into "Menu" below 1180 px | Done | Approved |
| Quick actions | New, open, save, print, copy all, mode, theme, "A" | Title bar in `src/chrome.rs`. Buttons handle a held mouse press on the custom title bar. The active mode and open panel have distinct states. At very small widths, the expanded actions remain in the menus. | Done | Approved |
| Tabs | Several documents, icon by type, unsaved mark, close, folder shown for equal names | `src/chrome.rs`, `src/workspace.rs` | Partial: no reordering, renaming or moving to another window | Approved |
| Status bar | Saved or not, mode, encoding, line endings, counts, layout | `render_status` | Done | Approved |
| Path bar | The path of the shown file | `render_path`. Read only | Done | Approved |
| Table of contents | Headings, current one marked, collapse, go to, "+" inserts a heading | Virtual list in `src/panels.rs` with go to, copy, fold and confirmed undoable removal of section text. One of the three sides of the panel (`Ctrl+K`). | Done | Waiting |
| Formatting panel | Text, paragraph, insert, appearance; opened by "A"; explains when it is blocked | `src/panels.rs` uses a docked panel or a narrow overlay and explains unavailable editing commands. | Done | Approved |
| Narrow windows | Panels lie over the page | Below 900 px | Done | Approved |
| Command palette, quick insert (`/`, `@`) | Find a command by name; insert blocks/diagrams (`/`) or document links (`@`) | `src/modals.rs` (`Ctrl+Shift+P` / `F1`) and `src/quick_insert.rs`, a menu at the line, by keyboard and mouse | Partial: no table size picker, front matter, HTML block or PlantUML in `/` | Approved |
| Preferences window | All settings in one place, own shortcuts | `src/modals.rs` (`Ctrl+,`), 9 categories. New in stage 5: Spelling, Privacy, and the themes of the person in Appearance; in 0.5.1: Updates | Done | Waiting |
| Interface scale | 50% to 150% slider in 5% steps, with live readout and reset | Preferences → General offers a keyboard- and mouse-accessible slider (`50%`–`150%`, step `5%`), live percentage readout, inline `100%` reset button, header reset button, and `Ctrl+Alt+0`. Relative to Windows display scaling; document font settings and exports stay independent. | Done | Approved 2026-12-28, in the [portable build](HOMOLOGATION-0.5.5.md) |
| Several windows | Windows with their own tabs; one program hands files to the other | Two programs can run without harming each other's data. No "New window", no hand-over | Partial, stage 6 | - |
| Languages | 14 | **English, Brazilian Portuguese and Spanish**. The other 11 were dropped by the owner on 2026-12-26 | Done | Approved |

## Modes and appearance

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| Reading | The page without editing | The visual editor, locked | Done | Approved |
| Visual editing | Write on the page | `vendor/zorite-editor`, a changed copy | Partial: see "Markdown" | Approved |
| Source | Raw text with colors, line numbers, wrapping | The code editor of `gpui-component`. Undo/redo history preserved across Editing <-> Source switches | Done | Approved |
| Log Analysis | Levels, filters, search, export | `src/logs.rs`: 10 levels, JSON/pairs/pipe/timestamps, multiline stack traces, combined search, original line numbers, copy and export | Done | Approved |
| Light and dark, follow Windows | - | `src/theme.rs` with WCAG AA (4.5:1) contrast enforcement across all 33 complete themes | Done | Approved |
| Separate themes for interface, document and code | - | 33 themes for interface and document, 35 for code. The theme picker previews choices by mouse or keyboard, with separate settings and explicit inheritance. | Done | Approved |
| Reading presets | Comfortable, Compact, Extended, Technical, Custom | `src/settings.rs` | Done | Approved |
| Font, sizes, line and paragraph spacing, width, margin | - | Panel, applied at once | Done | Approved |
| Line guides, line numbers | - | Guides on the page; numbers in Source | Partial: no numbers in the code blocks of the page | Approved |
| Layouts | Document, Wide, Technical Editor, Focus | Status bar and View menu | Done | Approved |
| Typewriter mode, active line, paragraph focus | - | - | Open, stage 4 | - |
| User themes | CSS files | `src/css.rs` brings the colors of a theme, completes them and tells which rules stayed behind. The 32 official style sheets give the same 1,344 colors as `tools/themes.mjs` | Partial: only colors; no style sheet for the exports | Waiting |

## Markdown

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| CommonMark and GFM editing | Same Markdown for the same keys as Muya | 60 of 67 compared cases are equal ([stage 1](STAGE-01.md)) | Partial, stage 4 | Approved |
| Bold, italic, underline, strike, highlight, code, link, clear | On and off, shown in the panel | `src/format.rs`, editor | Done | Approved |
| Headings, promote, demote | H1 to H6 | Editor, panel, table of contents | Done | Approved |
| Lists, tasks, quotes, alerts, rules | - | Editor | Done | Approved |
| Tables | Edit in place, add and remove rows and columns, formatting in cells, fit the page | `tables.rs` of the editor. Cells wrap; wider tables scroll | Partial: `<br/>` in a cell shows its source; no picker for the size (`/` and the panel insert 3 by 3) | Approved |
| Local images | Show, resize | In the background, 96 MiB for the whole program | Partial, stage 4: no viewer, paste to folder, upload or animated GIF | Approved |
| Remote images | Off unless allowed | `src/net.rs`: asked only when turned on in Preferences, without cookies, up to 20 MiB each | Done | Waiting |
| Formulas | Inline and block | RaTeX | Partial: not compared with KaTeX | Approved |
| Mermaid | All types | `merman` | Partial: not compared type by type | Approved |
| Vega, Vega-Lite, flowchart.js, js-sequence, PlantUML | Drawing | `src/diagrams.rs`: `flowchart.js`, `js-sequence` and an inline subset of Vega-Lite. PlantUML by a server the person turns on and may change (`src/net.rs`), as in 1.3.0 | Partial: no full Vega; PlantUML has no offline renderer | Waiting |
| Raw HTML | A safe subset drawn | `vendor/zorite-editor`: inline `<b>`/`<strong>`, `<i>`/`<em>`, `<s>`/`<del>`, `<code>`, `<kbd>`, `<u>`, `<mark>`, `<span>`, `<sup>`, `<sub>`, `<br>`/`<br/>`, `<details>`, `<summary>`, HTML comments. Arbitrary layouts/collapsible details remain open | Partial | Approved |
| Front matter, superscript, subscript, emoji names | - | `^sup^`/`~sub~` and `<sup>`/`<sub>` styled inline (without vertical glyph shift yet); front matter and emoji names still literal | Partial | Approved |
| Code colors | By language | `syntect` grammars + native zero-dependency tokenizers for PowerShell and Visual Basic; auto language detection (`src/code.rs`) | Done | Approved |
| Colors in logs and reports | Levels, dates, addresses, results | `src/logs.rs` semantic level and timestamp highlighting with WCAG AA contrast | Done | Approved |
| Automatic pairs | Brackets, quotes | `vendor/zorite-editor`: opt-in pairing (`auto_pairs`, on by default), closer skip-over, selection wrap, empty-pair backspace, skips contractions | Done | Approved |

## Finding and moving

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| Find and replace | Count, next, previous, case, whole word, regex | `src/find.rs`: Unicode case-insensitive, whole word and regex in Visual, Source and Log Analysis | Done | Approved |
| Go to line | - | `src/find.rs` | Done | Approved |
| Search in open documents | - | `src/modals.rs` (`Ctrl+Alt+Shift+F`; `Ctrl+Shift+F` now searches the folders, as in 1.3.0) | Done | Waiting |
| Bookmarks, back and forward | - | `src/modals.rs`, `src/session.rs`, `src/workspace.rs` (`Ctrl+Alt+B`, `Ctrl+Shift+B`, `Ctrl+Alt+Left/Right`) | Done | Approved |
| Reading position | A document reopens where it was | `src/session.rs`: character offset + heading and text anchor fallback (`resolve_place_offset`) | Done | Approved |
| Copy or fold a section | - | `src/panels.rs` context menu (copy section Markdown, collapse/expand section) | Done | Approved |
| Folders, search in files | Tree of documents, file operations, search | `src/folders.rs` offers open, rename, reveal, copy path and confirmed deletion through the Recycle Bin when available. Open unsaved text is retained. `src/search.rs` (`Ctrl+Shift+F`) supports case, whole word, regex, `.gitignore` and unsaved text, up to 100 files. | Partial: no copy, cut, paste or drag in the tree, no list of open files | Waiting |

## Documents and safety

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| Encodings, byte order mark, line endings | Kept byte by byte | `src/document.rs`. A file that would not survive is refused | Partial: no UTF-32 | Approved |
| Save As | Select an extension or All files and confirm before replacing a file | The native Windows dialog selects the current extension when available. The chosen filter supplies a missing extension. A typed extension stays as entered. A new filename keeps the document's encoding, BOM and line endings, including an exact copy of an unedited mixed-ending file. Edited mixed endings still require confirmation before normalization. | Done | Approved 2026-12-30, in the [audit build](HOMOLOGATION-0.5.6.md) |
| Session | Tabs, active tab, window | Written whenever the open files change and at the end | Done | Approved |
| Recovery of unsaved text | Returns after a crash | `src/session.rs`, checked by ending the program by force | Done | Approved |
| Changed by another program | Never overwritten; reload or keep | `src/watch.rs`: told by Windows at once. Without unsaved text the new version appears, and undo brings the old one; with it, reload, keep or compare line by line (`src/compare.rs`); a removed file leaves its text as unsaved | Done | Waiting |
| Automatic saving | Optional | `src/workspace.rs` + Preferences -> Saving and Safety (atomic, skips untitled and externally changed files) | Done | Approved |
| Recent files, drag and drop | - | Menu, empty window, drop | Done | Approved |
| Welcome documents and demo | - | Two real documents in each language, Help menu | Done | Approved |
| Welcome Board | First run of a new profile: settings, a tour, a demo; again from Help | `src/guide.rs` has a draggable modal with language, theme, reading preset, automatic saving, the main tools and an unsaved demo. It stays reachable on resize and returns if the program closes before dismissal. | Partial: one page instead of steps; no file associations (stage 6) nor syntax guide, which stays in the welcome document | Waiting |
| News of a version | Once after an update, in the language of the person | `src/guide.rs`, `assets/news.json`: over the session or the document given at the start; English with a notice when a translation is missing | Done | Waiting |
| Import of 1.x data | Copy, never move | - | Open, stage 6 | - |

## Output and Windows

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| Print | - | The PDF pages through the Windows dialog, with paper, margins, header, footer and theme. No real printer tried | Partial: not tried on a real printer | Waiting |
| PDF | Tags, outline, links | Typst. Paper, margins, landscape, header and footer with page numbers, three themes, font, numbered headings, table of contents, front matter | Partial: no style sheet of the person; HTML blocks lose their layout | Waiting |
| HTML | One file with styles, pictures and diagrams | `src/html.rs`: self-contained, no script, no network, HTML rebuilt from an allow-list; three themes | Partial: no style sheet of the person | Waiting |
| Pandoc | Export and import when installed | `src/pandoc.rs`: 9 formats out, and import inside the sandbox of Pandoc | Partial: pictures inside an imported document do not come | Waiting |
| About | Name, version, license | `src/about.rs`: a window with version, description, reference project, person responsible, license and the notices | Done | Waiting |
| Spelling | Marks, suggestions, dictionary | `src/spell.rs`: the checker of Windows, suggestions and own dictionary in the menu. Off by default | Partial: not in Source; the language is chosen, not guessed | Waiting |
| Screen readers | - | NVDA reads and follows the page; links, tasks and table indices are named; the side panel and its trees are in the tree of Windows | Partial: NVDA and Narrator not used by a person since stage 2 | Approved |
| Program icon | - | Own logo, after the "M" of Markdown Core: `assets/brand/`, `tools/icons.py` | Done | Waiting |
| Open file dialog | Native Windows picker defaulting to supported extensions plus All files | `src/open_dialog.rs`: `IFileOpenDialog` filters derived from `document::EXTENSIONS` (`.md`, `.markdown`, `.mdown`, `.mkd`, `.mkdn`, `.txt`, `.text`, `.log`, `.ini`, `.cfg`, `.conf`), per-group filters, and `*.*`. Preserves folder navigation, multi-select, and cancel. | Done | Waiting |
| Icons and association of file types | Register selected types with the document icon | Per-user setup and Preferences → File associations register selected types in batches with the official app and document icons, deep-link to `ms-settings:defaultapps?registeredAppUser=Markdown%20Rust` on Windows 11, and report real `AssocQueryStringW` state (never claiming default until confirmed). Windows owns `UserChoice`. | Partial, stage 6. The installed copy of 0.5.5 is [not homologated](HOMOLOGATION-0.5.5.md) | Approved 2026-12-27, for the scenarios in the 0.5.3 report |
| Installer, portable | Install, remove, choose language, optional desktop shortcut, or run an unpacked copy | Local NSIS x64 payload and portable ZIP. Finish page adds localized unchecked "Create desktop shortcut" option; ownership is checked via `--shortcut-owned` before creating or removing Desktop and Start menu shortcuts, and owned ones are never rewritten. Uninstall refuses while the program is open. Live Setup execution remains pending in an isolated VM. | Partial, stage 6. The installed copy of 0.5.5 is [not homologated](HOMOLOGATION-0.5.5.md) | Approved 2026-12-27, for the scenarios in the 0.5.3 report |
| Own signed updates | Check by hand or by choice once a day, signed manifest, verified download, installer or portable | `src/updates.rs`, `src/update_panel.rs`: all of it, tried with a test key and server. On since 0.5.4, for stable releases only | Partial, stage 6: no stable release nor end-to-end update yet ([UPDATES.md](UPDATES.md#laboratory-verification)) | Waiting |

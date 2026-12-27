# Parity with Markdown Core 1.3.0

One row for each feature of the reference. The state changes in the same commit as the feature.

- **Done**: does what 1.3.0 does. **Partial**: useful today, with the named part missing. **Open**: not there. **Dropped**: removed by a decision of the owner.
- A button, a placeholder or another way of showing something is never **Done**.
- **Owner** is the approval after using the executable: `Approved`, `Waiting` (delivered in the open stage) or `-` (nothing to approve yet).

## Interface

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| Menus | File, Edit, View, Insert, Help with shortcuts | `src/commands.rs`: one list of commands feeds menus, buttons and keys. They fold into "Menu" below 1180 px | Done | Approved |
| Quick actions | New, open, save, print, copy all, mode, theme, "A" | Title bar, `src/chrome.rs` (plus back/forward and preferences) | Done | Approved |
| Tabs | Several documents, icon by type, unsaved mark, close, folder shown for equal names | `src/chrome.rs`, `src/workspace.rs` | Partial: no reordering, renaming or moving to another window | Approved |
| Status bar | Saved or not, mode, encoding, line endings, counts, layout | `render_status` | Done | Approved |
| Path bar | The path of the shown file | `render_path`. Read only | Done | Approved |
| Table of contents | Headings, current one marked, collapse, go to, "+" inserts a heading | `src/panels.rs`, a virtual list with copy/collapse/expand section context menu | Done | Approved |
| Formatting panel | Text, paragraph, insert, appearance; opened by "A"; explains when it is blocked | `src/panels.rs` | Done | Approved |
| Narrow windows | Panels lie over the page | Below 900 px | Done | Approved |
| Command palette, quick insert (`/`, `@`) | Find a command by name | `src/modals.rs` (`Ctrl+Shift+P` / `F1`), searchable with keyboard navigation; quick insert (`/`, `@`) not added yet | Partial, stage 4 | Waiting |
| Preferences window | All settings in one place, own shortcuts | `src/modals.rs` (`Ctrl+,`), 6 working categories (General, Editor, Appearance, Log Analysis, Saving and Safety, Shortcuts read-only) | Done | Waiting |
| Several windows | Windows with their own tabs; one program hands files to the other | Two programs can run without harming each other's data. No "New window", no hand-over | Partial, stage 6 | - |
| Languages | 14 | **English, Brazilian Portuguese and Spanish**. The other 11 were dropped by the owner on 2026-12-26 | Done | Approved |

## Modes and appearance

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| Reading | The page without editing | The visual editor, locked | Done | Approved |
| Visual editing | Write on the page | `vendor/zorite-editor`, a changed copy | Partial: see "Markdown" | Approved |
| Source | Raw text with colors, line numbers, wrapping | The code editor of `gpui-component`. Undo/redo history preserved across Editing <-> Source switches | Done | Waiting |
| Log Analysis | Levels, filters, search, export | `src/logs.rs`: 10 levels, JSON/pairs/pipe/timestamps, multiline stack traces, combined search, original line numbers, copy and export | Done | Waiting |
| Light and dark, follow Windows | - | `src/theme.rs` with WCAG AA (4.5:1) contrast enforcement across all 33 complete themes | Done | Waiting |
| Separate themes for interface, document and code | - | 33 themes for interface and document, 35 for code, converted from the style sheets of 1.3.0 to `assets/themes.json` | Done | Approved |
| Reading presets | Comfortable, Compact, Extended, Technical, Custom | `src/settings.rs` | Done | Approved |
| Font, sizes, line and paragraph spacing, width, margin | - | Panel, applied at once | Done | Waiting |
| Line guides, line numbers | - | Guides on the page; numbers in Source | Partial: no numbers in the code blocks of the page | Waiting |
| Layouts | Document, Wide, Technical Editor, Focus | Status bar and View menu | Done | Waiting |
| Typewriter mode, active line, paragraph focus | - | - | Open, stage 4 | - |
| User themes | CSS files | Impossible: there is no CSS. Import of colors to be evaluated | Open, stage 5 | - |

## Markdown

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| CommonMark and GFM editing | Same Markdown for the same keys as Muya | 60 of 67 compared cases are equal ([stage 1](STAGE-01.md)) | Partial, stage 4 | Waiting |
| Bold, italic, underline, strike, highlight, code, link, clear | On and off, shown in the panel | `src/format.rs`, editor | Done | Waiting |
| Headings, promote, demote | H1 to H6 | Editor, panel, table of contents | Done | Waiting |
| Lists, tasks, quotes, alerts, rules | - | Editor | Done | Waiting |
| Tables | Edit in place, add and remove rows and columns, formatting in cells, fit the page | `tables.rs` of the editor. Cells wrap; wider tables scroll | Partial: `<br/>` in a cell shows its source; no picker for the size | Waiting |
| Local images | Show, resize | In the background, 96 MiB for the whole program | Partial, stage 4: no viewer, paste to folder, upload or animated GIF | Waiting |
| Remote images | Off unless allowed | Never loaded | Open, stage 4 | - |
| Formulas | Inline and block | RaTeX | Partial: not compared with KaTeX | Waiting |
| Mermaid | All types | `merman` | Partial: not compared type by type | Waiting |
| Vega, Vega-Lite, flowchart.js, js-sequence, PlantUML | Drawing | Source is shown | Open, stage 4 | - |
| Raw HTML | A safe subset drawn | Source is shown | Open, stage 4 | - |
| Front matter, superscript, subscript, emoji names | - | Source is shown | Open, stage 4 | - |
| Code colors | By language | `syntect` grammars + native zero-dependency tokenizers for PowerShell and Visual Basic; auto language detection (`src/code.rs`) | Done | Waiting |
| Colors in logs and reports | Levels, dates, addresses, results | `src/logs.rs` semantic level and timestamp highlighting with WCAG AA contrast | Done | Waiting |
| Automatic pairs | Brackets, quotes | - | Open, stage 4 | - |

## Finding and moving

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| Find and replace | Count, next, previous, case, whole word, regex | `src/find.rs`: Unicode case-insensitive, whole word and regex in Visual, Source and Log Analysis | Done | Waiting |
| Go to line | - | `src/find.rs` | Done | Approved |
| Search in open documents | - | `src/modals.rs` (`Ctrl+Shift+F`) | Done | Waiting |
| Bookmarks, back and forward | - | `src/modals.rs`, `src/session.rs`, `src/workspace.rs` (`Ctrl+Alt+B`, `Ctrl+Shift+B`, `Ctrl+Alt+Left/Right`) | Done | Waiting |
| Reading position | A document reopens where it was | `src/session.rs`: character offset + heading and text anchor fallback (`resolve_place_offset`) | Done | Waiting |
| Copy or fold a section | - | `src/panels.rs` context menu (copy section Markdown, collapse/expand section) | Done | Waiting |
| Folders, search in files | - | - | Open, stage 5 | - |

## Documents and safety

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| Encodings, byte order mark, line endings | Kept byte by byte | `src/document.rs`. A file that would not survive is refused | Partial: no UTF-32 | Approved |
| Session | Tabs, active tab, window | Written whenever the open files change and at the end | Done | Approved |
| Recovery of unsaved text | Returns after a crash | `src/session.rs`, checked by ending the program by force | Done | Approved |
| Changed by another program | Never overwritten; reload or keep | Compared at saving and when the window becomes active | Partial, stage 5: no permanent watching or comparison view | Approved |
| Automatic saving | Optional | `src/workspace.rs` + Preferences -> Saving and Safety (atomic, skips untitled and externally changed files) | Done | Waiting |
| Recent files, drag and drop | - | Menu, empty window, drop | Done | Waiting |
| Welcome Board and demo | - | Two real documents in each language, Help menu | Done | Waiting |
| Import of 1.x data | Copy, never move | - | Open, stage 6 | - |

## Output and Windows

| Feature of 1.3.0 | Expected behavior | In Rust | State | Owner |
| --- | --- | --- | --- | --- |
| Print | - | Direct2D through the Windows dialog. No real printer tried | Partial, stage 5: options | Approved, stage 1 |
| PDF | Tags, outline, links | Typst | Partial, stage 5: margins, header, footer, theme, contents | Approved, stage 1 |
| HTML, Pandoc | - | - | Open, stage 5 | - |
| Spelling | - | - | Open, stage 5 | - |
| Screen readers | - | NVDA reads and follows the page | Partial, stage 4: links, tasks, table commands | Approved, stage 1 |
| Program icon | - | The official icon of 1.3.0 | Done | Waiting |
| Icons and association of file types | - | - | Open, stage 6 | - |
| Installer, portable | - | One executable | Open, stage 6 | - |
| Own signed updates | - | - | Open, stage 6 | - |

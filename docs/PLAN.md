# Markdown Rust: Plan

Status: option 1 approved on 2026-12-26. Stage 1 is done and waits for the owner: [results](STAGE-01.md). Markdown Core 1.3.0 is the functional and visual reference and is not modified by this project.

Scope of the first version: **Windows x64 only**. Linux and macOS are possible later, without a date, and take no part in development, tests or the first publication.

- [Proof and measurements](PROOF.md)
- [Evaluation of Rust Anything](../research/rust-anything/README.md)
- Earlier work, in the Markdown Core worktree: `docs/tasks/AUDIT-RUST-TAURI.md` and `docs/tasks/PLAN-2.0-TAURI.md`

## 1. Two different products

|                                | **1. Entirely Rust** (this project)                                   | **2. Rust with Tauri**                                                               |
| ------------------------------ | --------------------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| Files, preferences, updates    | Rust                                                                  | Rust                                                                                 |
| Menus, tabs, settings          | Rust, drawn on the GPU                                                | Vue 3 and TypeScript, drawn by WebView2                                              |
| Markdown editor                | Rust                                                                  | Muya, in TypeScript                                                                  |
| Diagrams and formulas          | Rust                                                                  | JavaScript libraries                                                                 |
| Needs a browser engine         | No                                                                    | Yes: WebView2, installed and updated by Windows                                      |
| Reused from 1.3.0              | Formats, rules, texts, icons, theme colors, tests as specification    | The above **plus** about 38,000 lines of interface and 58,000 of editor              |
| Rewritten                      | Everything that runs                                                  | About 17,000 lines of main process                                                   |
| Same screen as 1.3.0           | Similar at best. Text layout, CSS themes and HTML are not the browser's | Practically the same                                                               |
| Honest description             | "An application written in Rust"                                      | "A web application with a Rust backend". It must **not** be presented as entirely Rust |

The compiled program of option 1 still uses Windows itself (DirectX, DirectWrite, dialogs) and contains small amounts of C and assembly inside third-party libraries. No JavaScript, HTML page or web engine takes part.

## 2. Recommendation

**Continue with option 1 as a new, separate product, one gate at a time, and keep Electron 1.3.x as the supported application until every gate has passed.**

- The proof shows that the core is feasible: visual editing, tables, local images, formulas, Mermaid, a 919 KB document and a 100,000-line log, without a browser. When the audit rejected the native rewrite, this had not been tried.
- It is a rebuild, not a migration. The known gaps in section 4 are real and some have no ready component. **Full parity is not assumed.**
- If the priority is to keep every feature and the same appearance with the least work, option 2 is the right choice. If neither lower memory nor the language matters enough, keeping Electron costs nothing.

### Architecture

| Layer             | Choice                                                                                                                              |
| ----------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| Window, drawing   | GPUI, the framework of the Zed editor, with its DirectX backend on Windows. Apache-2.0                                                |
| Controls          | `gpui-component`: buttons, menus, tabs, tree, dock, settings, virtual lists. Apache-2.0                                              |
| Visual editor     | Own fork of `zorite-editor` in `vendor/`: **the document is the Markdown text itself**; formatting is only a way of drawing it. MIT |
| Source and logs   | The code editor of `gpui-component`: only visible lines are laid out                                                                 |
| Mermaid           | `merman`, default features. MIT or Apache-2.0                                                                                       |
| Formulas          | RaTeX: `ratex-gpui` on the screen, `ratex-svg` in the PDF. MIT |
| PDF               | Markdown to Typst source, then `typst` and `typst-pdf`: tags, outline, links. Apache-2.0 |
| Printing          | The PDF pages drawn by Windows into Direct2D and sent to the print system as vectors |
| Screen readers    | AccessKit, with an own fork of `accesskit_windows` in `vendor/`. MIT or Apache-2.0 |
| 1.x data          | The importer already proven in the Markdown Core worktree, copied with its tests                                                     |

Everything lives in one crate until a second one is needed. Versions are pinned exactly, because the editor and the controls must share one GPUI build.

**Why this editor model.** In a block-tree editor the file is rewritten from the tree at every save. `gpui-kit-markdown-editor`, the main alternative, documents that empty paragraphs disappear on save and list spacing can change. With the text as the model, everything that was not edited stays byte for byte as it was, including syntax the editor does not know.

**The main weakness of this choice** is that `zorite-editor` is young and mostly the work of one person. It is therefore a fork inside this project since stage 1. Its changes are listed in `vendor/zorite-editor/CHANGES.md`.

## 3. Alternatives considered

Versions and dates from crates.io on 2026-12-26.

### Interface

| Toolkit                | License                                    | For this product                                                                                                                              |
| ---------------------- | ------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------- |
| **GPUI 0.3**           | Apache-2.0                                 | Chosen. Built for a text editor, input methods, virtual lists, a complete control library, and three existing Markdown editors to learn from     |
| egui 0.38              | MIT or Apache-2.0                          | Second choice. Simple and mature, but redraws the interface in immediate mode and has weaker text layout. `mdoxide` recreates MarkText on it     |
| Slint 1.19             | GPL-3.0, royalty-free or commercial        | Good interface toolkit with no rich text editor. The license needs a decision                                                                |
| iced 0.14              | MIT                                        | Last release a year ago. No accessibility and no rich text editor found                                                                      |
| Xilem 0.5, Floem, Freya, Blitz, Makepad | Permissive                    | Experimental, or without the needed editor                                                                                                   |
| Windows controls (`windows` crate) | MIT or Apache-2.0              | Best accessibility and printing. RichEdit cannot hold this kind of document, so the editor would start from nothing                           |

### Editor

| Component                                 | Result                                                                                                                                        |
| ----------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| **`zorite-editor` 0.11.17**, MIT          | Chosen. Exact text, tables edited in place, images, formulas, diagrams, folding, right-to-left text, spelling marks                             |
| `gpui-kit-markdown-editor` 0.7, Apache-2.0 | Better structured editing and some accessibility, but normalizes the file on save. No formulas or diagrams                                      |
| Markverse, MIT                            | Splices untouched blocks byte for byte and uses the same toolkit. An application, not a library. Best source of ideas and, with credit, of parts |
| Markion, mdoxide, MIT                     | References for PDF and for MarkText's appearance                                                                                              |
| Own editor on Parley or cosmic-text       | Full control, and the largest amount of work. Only if gate A fails                                                                           |

**Must not be copied:** the Zorite *application* (GPL-3.0-or-later, although its libraries are MIT), Inviscid (GPL-3.0) and Zed's own `editor` and `markdown` crates (GPL). GPUI itself is Apache-2.0.

## 4. Inventory of 1.3.0

**Ready** component exists · **Build** from known parts · **Gap** no equivalent found. "Proof" means it ran here. Effort: S, M, L, XL.

| Feature                                                 | State  | Work and component                                                                                                                                     | Effort | Risk   |
| ------------------------------------------------------- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------ | ------ | ------ |
| Open, edit and save; BOM, LF and CRLF                   | Proof  | Mixed line endings and other encodings remain: `encoding_rs`, `chardetng`, compared with 1.3.0 on a corpus                                              | M      | Medium |
| Visual editing of CommonMark and GFM                    | Proof  | Closing the differences from Muya: emphasis inside table cells, nested structures, paste as Markdown, format panel, quick insert                       | XL     | High   |
| Raw HTML inside Markdown                                | Gap    | Shown as text. A safe subset (`details`, `kbd`, `sub`, `img`, `br`) can be drawn; arbitrary HTML and CSS cannot                                         | L      | High   |
| Reading, Editing and Source modes                       | Build  | Editing and Source run in the proof. Reading is the same view without editing                                                                          | M      | Medium |
| Tables                                                  | Proof  | Drawn and edited in place. Resizing and the 1.3.0 tools remain                                                                                         | M      | Medium |
| Local images                                            | Proof  | Resize, viewer, paste to folder and animated GIF remain                                                                                                | M      | Low    |
| Remote images                                           | Build  | Off by default, as today. Bounded download without cookies                                                                                             | S      | Low    |
| Formulas                                                | Proof  | Compare RaTeX with KaTeX on the project's own test documents                                                                                           | M      | Medium |
| Mermaid                                                 | Proof  | `merman`. Compare all diagram types and themes with Mermaid 12                                                                                          | M      | Medium |
| PlantUML                                                | Build  | Online and optional, as today: encode, download SVG, draw                                                                                              | S      | Low    |
| flowchart.js and js-sequence blocks | Gap | Small languages, no Rust component found. Same rule as Vega: source with a notice for now, drawing stays on the roadmap | M | Medium |
| **Vega and Vega-Lite** | Gap | No Rust renderer found. Until there is one the source is shown with a notice. That is **not** the finished feature: drawing it stays on the roadmap | XL | High |
| Code highlighting, language detection, line numbers     | Build  | Tree-sitter or syntect. Detection must be ported                                                                                                       | M      | Low    |
| Themes: 32 style sheets, linked or independent          | Build  | The colors convert to the new theme format. Rules beyond colors do not                                                                                 | L      | Medium |
| **User CSS themes** | Gap | There is no CSS: existing user themes do not work. Native theme format, see section 13 | M | High |
| Tabs, layouts, focus, reading presets, path and status bars | Build | Controls exist                                                                                                                                       | L      | Low    |
| Outline, search, search in open tabs, bookmarks, history, go to line | Build | Offsets in the text make these direct                                                                                                    | M      | Low    |
| Log Analysis                                            | Build  | Rules ported and compared with 1.3.0 in the research folder, not yet in the program; the 100,000-line view runs in the proof                                                                                                  | M      | Low    |
| Folders, watching, search in files                      | Build  | `notify`, and ripgrep's own libraries                                                                                                                  | M      | Low    |
| Session, recovery, several windows                      | Build  | 3,471 lines of rules in 1.3.0. The most important code for not losing work                                                                              | L      | High   |
| Settings, shortcuts, command palette, welcome           | Build  | Same files as 1.3.0                                                                                                                                    | L      | Low    |
| 14 interface languages                                  | Build  | The same JSON files                                                                                                                                    | S      | Low    |
| HTML and Pandoc export                                  | Build  | `comrak` for HTML, with diagrams and formulas as SVG                                                                                                   | M      | Medium |
| **PDF with outline and tags** | Proof | Works: [stage 1](STAGE-01.md). Page options, headers, footers and themes of 1.3.0 remain | L | Medium |
| **Printing** | Proof | Works through the Windows print system. A real printer was not tried | M | Medium |
| **Screen readers** | Proof | NVDA reads and follows the editor. Links, task state and table navigation remain | L | Medium |
| Spelling                                                | Build  | The Windows spelling service through `os-spellcheck`; languages come from Windows. Personal words imported from 1.x                                     | M      | Medium |
| Clipboard: text, HTML, images                           | Build  | Only tested with substitutes, under the clipboard policy                                                                                               | M      | Medium |
| Installer, associations, portable, signed updates       | Build  | NSIS, the same rules as 1.3.0. Sections 6 and 7                                                                                                         | L      | Medium |

## 5. Data from 1.3.0

Rules: **copy, never move**; never write in the 1.x profile; never share a profile between the two programs.

Markdown Rust gets its own folder, `%APPDATA%\Markdown Rust`. At the first start it offers to import from a closed 1.x installation. The source stays as it is, so going back means opening 1.3.0 again.

| Data                                            | In 1.3.0                                                    | Import                                                                                                              |
| ----------------------------------------------- | ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| Documents                                       | The user's folders                                          | Never touched. Paths are only read                                                                                  |
| Preferences, shortcuts                          | `preferences.json`, `keybindings.json`                      | Known keys. Those without an equivalent are listed for the user, not dropped silently                               |
| Open tabs, windows, layout                      | `state/application-state.json`, schema 1                    | Read and converted                                                                                                  |
| **Unsaved text**                                | `recovery/<window>/<document>.json`                         | Copied and shown as recovered documents. Never saved over the original without the user                            |
| Recent documents                                | `recently-used-documents.json`                              | Read                                                                                                                |
| **Bookmarks and reading positions**             | Chromium's database, `Local Storage/leveldb`                | From a copy of the database. **Already proven** with a profile written by the published 1.3.0                       |
| Personal dictionary                             | Chromium's custom dictionary                                | Read                                                                                                                |
| Uploader tokens                                 | Windows Credential Manager, service `markdown-core`         | Only on request                                                                                                     |
| Images folder, custom CSS themes                | `images/` and theme files                                   | Images stay referenced where they are. CSS themes are not converted                                                 |

Reading positions of 1.3.0 are pixels of its own layout. They will land near the place, not exactly on it. The new format stores a place in the text. (1.3.0 itself reopens too far down when images are above the position; reported in the previous stage.)

## 6. Installation

- Installer: NSIS, per user, no Authenticode, as today. SmartScreen warnings remain.
- Until the owner decides to replace 1.3.0: another program name, application identifier, folder, ProgIDs and shortcut, so both live side by side. The file associations of 1.3.0 are never taken, and `UserChoice` is never written.
- Portable: one executable with its data folder beside it. Nothing else needs to be installed.
- Uninstalling one never removes files or data of the other.

## 7. Updating from 1.3.0

The updater already installed on users' computers cannot be changed. It decides what is possible:

1. It takes the **highest stable version** of `rsehenth/markdown-core`. It has no channels and ignores prereleases.
2. It accepts only a manifest signed with the project's P-256 key, for the product `com.markdowncore.app`, with files named `markdown-core-win-<arch>-<version>-setup.exe`, `-portable.exe` or `.zip`, up to 512 MiB, checked by SHA-256.
3. It starts the installer with `--updated` and does nothing else. It cannot migrate data or check compatibility.
4. It has no version ceiling: after a 2.0.0 exists, a 1.3.x correction is never offered again.
5. It offers a new version to **every** 1.3.0 user. A Windows x64 release would show an error to Linux users and would leave Windows ARM64 users without a file.

Consequences:

- **During development and preview:** a separate repository, or prereleases only. Nothing reaches 1.3.0 users.
- **For a future replacement**, a last Electron version (for example 1.4.0) should come first. It would add an explicit "try the new version" choice and limit the offer to Windows x64. Without that bridge, Linux and ARM64 users are harmed.
- The replacement installer keeps the 1.x profile, installs beside the old program, imports at the first start, and removes the old program only when the user asks.
- The signature check in Rust already accepted the public 1.3.0 manifests and refused altered ones in the audit. The production key is not needed for any of this work and was not accessed.

## 8. Stages

Each stage ends with a working program, its own tests and an owner review. Time is my own working time, including builds. It excludes your reviews and waiting. It extrapolates from this proof and the audit (roughly 500 lines an hour, with builds), so confidence is **low** and it is an order of magnitude, not a commitment.

| Stage                     | Delivers                                                                                                   | My time      |
| ------------------------- | ---------------------------------------------------------------------------------------------------------- | ------------ |
| 0. Proof                  | This delivery                                                                                              | Done         |
| 1. Three risk proofs      | Screen reader on the editor, printing and PDF, editing compared with Muya. **Gate A**                       | Done, waiting for the owner |
| 2. Safe documents         | Encodings, tabs, session, recovery, external changes, import of 1.x data. **Gate B**                        | 12–30 h      |
| 3. Editor parity          | Editing behavior, HTML subset, images, diagrams, highlighting, input methods, format panel                  | 25–70 h      |
| 4. Complete interface     | Settings, themes, layouts, shortcuts, 14 languages, search, bookmarks, folders, Log Analysis                 | 20–45 h      |
| 5. Output                 | Print, PDF, HTML, Pandoc, spelling                                                                         | 12–35 h      |
| 6. Windows package        | Installer, portable, associations, updater. **Gate C**                                                      | 8–18 h       |
| 7. Preview                | Side by side with 1.3.0, corrections. **Gate D**                                                            | 8–25 h       |
| **Total**                 |                                                                                                            | **93–243 h** |

For comparison, the audit estimated **34–91 h** for Tauri on Windows, also with low confidence, keeping the present interface and editor.

| Gate | Question                                                                                                            | If not                                                                                 |
| ---- | ------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| A    | Can Narrator and NVDA read and edit a document? Does a page print correctly? Can the Muya differences be closed?     | Stop, or accept a smaller product in writing, or go to Tauri. Cost so far is one stage   |
| B    | Does no test lose a byte of a document or of unsaved text?                                                          | Stage 3 does not start                                                                 |
| C    | Are all criteria of section 9 met, except those the owner removed in writing?                                       | It stays a preview                                                                     |
| D    | Do upgrade, return to 1.3.0 and uninstall pass on a disposable Windows profile?                                     | Electron stays the main version                                                        |

### Comparing with the original

Pure functions are ported by hand and compared with the TypeScript original on the same inputs. Rust Anything may be used for this, with inputs written for each component: on its own inputs it approved a wrong port. It does not convert the interface or Muya and replaces none of the criteria below.

## 9. Parity criteria for replacing the Electron version

1. **Documents.** Opening and saving without editing leaves every file of the corpus identical. Editing one block changes only that block. Files that cannot be represented are refused with an explanation.
2. **Unsaved work.** The process is ended by force at any moment and the text returns, up to the last checkpoint interval of 1.3.0.
3. **Markdown.** The CommonMark and GFM examples produce the same structure as 1.3.0. Every accepted difference is listed.
4. **Features.** Every row of section 4 is either checked against 1.3.0 or removed by a written owner decision.
5. **Data.** A profile written by the published 1.3.0 is imported with all bookmarks, positions, tabs, unsaved texts and known preferences. The original folder has the same hashes afterwards.
6. **Accessibility.** Everything works with the keyboard only. Narrator and NVDA announce text, headings, tables, menus and dialogs, and follow the caret. Contrast is at least that of 1.3.0. High contrast and 200% scale are usable.
7. **Languages and input.** 14 interface languages. Typing with dead keys, Portuguese, Chinese, Japanese and Korean input methods. Right-to-left text.
8. **Output.** Printed pages and PDF compared page by page on the reference documents, including outline, tags, links and page breaks.
9. **Performance.** In the scenarios of [PROOF.md](PROOF.md), at least 10 alternating pairs, with the complete program: no scenario slower than 1.3.0 beyond the variation, and lower private memory in all of them.
10. **Security.** Opening a document starts no network access and no program. Updates refuse altered manifests and files. Licenses and advisories are checked in every release.

## 10. Licenses

- This project: MIT, keeping the notices of MarkText and Markdown Core because it derives rules and text from them.
- The Windows executable contains 470 third-party crates, all with permissive licenses or MPL-2.0. The four under MPL-2.0 only (`cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext`) are compatible if their notices and source offer are kept and changes to their files are published.
- `merman`'s optional ELK layout is EPL-2.0 and stays off.
- No known vulnerability. Three crates are marked unmaintained: `instant`, `paste`, `ttf-parser`.
- `tools/licenses.mjs` repeats the check and fails on an unknown license. The complete license texts must accompany any published program; that generator is part of stage 6.

## 11. Risks

| Risk                                                        | Response                                                                                                |
| ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| Screen readers are never good enough | Stage 1: the text, headings, lists, tables and caret work with NVDA. The rest needs work in our AccessKit fork |
| `zorite-editor` is abandoned or changes direction | Fork inside the project since stage 1 |
| GPUI changes its interface often                            | One pinned version, updated once per stage. The proof uses 0.3.16 of the `gpui-pre` line, which the editor requires; moving to the official 0.3 line is a stage 1 task |
| The editor redoes work in proportion to the whole document   | Visible in the 919 KB test. Measured in every stage                                                    |
| Known flaws in libraries of the PDF engine | `quick-xml` 0.38.4 has two (denial of service). Only bibliography style files reach it, and the program never makes them. Update when Typst does |
| Graphics drivers, remote desktop, old computers              | Tested on real machines during the preview. No virtual machines                                        |
| Two products to maintain                                    | 1.3.x receives only corrections. The owner decides when it ends                                        |

## 12. Decisions made on 2026-12-26

1. Entirely Rust, in its own project and repository, local for now. No Electron, Tauri or WebView as a base.
2. Windows x64 first. No last Electron version is prepared now.
3. Markdown Rust does not use the update channel of Markdown Core.
4. Native themes instead of CSS. The identity and the official themes of 1.3.0 are the reference.
5. A format shown as source is not a finished format. Vega, Vega-Lite, flowchart.js, js-sequence and raw HTML stay on the roadmap.
6. Rust Anything only checks pure functions, with inputs of our own.

## 13. Themes

A theme is a data file with named colors, fonts, sizes and spacing; it cannot run code or load anything. The colors of the official themes convert to it. A user CSS theme of 1.x does not work, because there are no CSS elements to style. An import tool is evaluated in stage 4: it could read the colors and fonts of a CSS theme and list, by name, every rule it dropped. It is not promised.

## 14. Performance from the start

Each item is built in the stage that needs it, and only after a measurement shows the need. Results so far: [stage 1](STAGE-01.md).

| Subject | State after stage 1 | Next | Stage |
| ------- | ------------------- | ---- | ----- |
| Long documents | The source view lays out only the visible lines. The visual editor keeps shaped lines but visits every line | Lay out only what is near the screen, with estimated heights for the rest | 3 |
| Parsing | Every key scans the whole text again | Scan from the edited block to the first unchanged state | 3 |
| Undo | **Done**: recorded changes, at most 1,000 steps and 32 MiB, no copies of the text | - | - |
| Images, diagrams, formulas | **Done**: rendered outside the interface thread | Cancel what left the screen | 3 |
| Caches | **Done**: 96 MiB for each kind of picture, oldest released first, graphics memory freed when the document closes | One limit for the whole program, when tabs exist | 2 |
| Startup | Nothing is loaded that the first window does not need. PDF fonts are read at export | Keep below 1.3.0 in every stage | all |
| Long operations | PDF export and printing run in the background | Opening and saving too, with progress and cancel | 2 |
| Idle use | No timers of our own | Measure CPU and GPU at rest with several tabs | 2 |

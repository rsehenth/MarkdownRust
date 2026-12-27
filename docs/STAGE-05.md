# Stage 5: Output and folders

Version 0.5.0. Delivered 2026-12-27, **waiting for the owner**. The state of each feature is in the [parity matrix](PARITY.md).

![The folders and the search](images/stage5-search.png)

## Delivered

- **Side panel (`src/panels.rs`).** Three sides behind three icons: Files, Contents and Search. `Ctrl+J` opens and closes the panel; `Ctrl+K` goes to the contents.
- **Folders (`src/folders.rs`).** `Ctrl+Shift+O`, a folder dropped on the window, or a folder given at the start. Several folders, kept between sessions with what was open inside them. Only documents this program opens are listed; hidden items, `node_modules` and links are not. Files sort by date, or by name. Right-click, or `F2` and `Delete` on the focused row: new file, new folder, rename, Recycle Bin, copy path, show in folder. A rename never replaces a file, and the open document, its bookmarks and its position follow the new name.
- **Search in files (`src/search.rs`).** `Ctrl+Shift+F`, as in 1.3.0; search in the open documents moved to `Ctrl+Alt+Shift+F`. Case, whole word and regular expression; respects `.gitignore`; reads the unsaved text of open documents; ends at 100 files or 5,000 results and says so.
- **Files changed by other programs (`src/watch.rs`, `src/compare.rs`).** Windows tells the program at once. Without unsaved text the new version appears in the same place, and undo brings the old one back. With unsaved text nothing is touched: reload, keep, or compare line by line. If the file is removed, its text stays here as unsaved.
- **PDF and print (`src/pdf.rs`, `src/output.rs`).** Seven papers and a custom size, landscape, margins, header and footer in three places with `{page}` and `{pages}`, font and size, three themes, numbered headings, table of contents (also `[TOC]`), front matter.
- **HTML (`src/html.rs`).** One file with everything inside. It has no script and asks nothing from the network; HTML written in the document is rebuilt from a list of allowed elements.
- **Pandoc (`src/pandoc.rs`).** Export to nine formats and import, when Pandoc is installed. It is never downloaded or distributed by this program.
- **Spelling (`src/spell.rs`).** The checker of Windows, on the page. Off until turned on in **Preferences → Spelling**. Suggestions and "Add to dictionary" in the right-click menu; the words stay in this program.
- **Network by choice (`src/net.rs`).** **Preferences → Privacy**: pictures from the web, and PlantUML through a server that can be changed. Both are off.
- **Themes from CSS (`src/css.rs`).** **View → Import theme from CSS**, or **Preferences → Appearance**. Only colors come; the program tells which rules stayed behind.
- **About (`src/about.rs`).** A window instead of the message box:

| Light | Dark |
| --- | --- |
| ![About, light](images/about-light.png) | ![About, dark](images/about-dark.png) |

It names Markdown Core as the reference project and Lucas Sehnem as the person responsible. The complete notices, MarkText included, stay in `LICENSE` and `THIRD_PARTY_NOTICES.md`, which open from the same window.

## Logo and document icon

Drawn with Sculta 0.5.1 after the mark of Markdown Core, whose files stay as they were. The "M" stays, now leaning forward; rust and ember replace white and teal.

| Logo | Document |
| --- | --- |
| <img src="../assets/brand/logo.png" alt="Logo" width="128"> | <img src="../assets/brand/document.png" alt="Document icon" width="128"> |

- Sources, SVG and PNG are in `assets/brand/`. `python tools/icons.py <sculta.mjs>` makes `assets/icon.ico` and `assets/document.ico`, ten sizes from 16 to 256 pixels. The smallest sizes have their own simpler drawing.
- The logo is resource 1 of the executable: file, window and About. The document icon is resource 2; Windows reads both out of the executable at 16, 32, 48 and 256 pixels.
- **Pending, stage 6:** no installer or file association exists, so nothing uses the document icon yet. The association the person chooses points to `MarkdownRust.exe,-2`. Not tested in the Explorer.

## What this stage resolves, and what stays

| Pending before | Now |
| --- | --- |
| Remote images | Resolved: by choice |
| PlantUML | Partly: drawn by a server, by choice. **No offline renderer** |
| PDF and print options, HTML, Pandoc | Resolved, except a style sheet of the person and pictures inside an imported document |
| Watching and comparison | Resolved |
| Folders, search in files | Resolved, except copy, cut, paste and drag in the tree, and its list of open files |
| User CSS themes | Colors only. The other rules have no equivalent |
| Raw HTML | Complete in the HTML export. **On the page only the inline subset**; the PDF gives the text of HTML blocks without their layout |
| Full Vega and Vega-Lite | **Open**: still the inline subset |
| Front matter card, picture viewer, paste to a folder, GIF, emoji names, typewriter mode, paste as Markdown | **Open** |
| NVDA and Narrator used by a person | **Open** |

The open items are in [ROADMAP.md](../ROADMAP.md) as "After 5": no later stage covers them yet, and the owner decides where they go.

## Checks

On the release executable of 2026-12-27, except the unit tests and clippy.

| Check | Result |
| --- | --- |
| `markdown-rust` unit tests | **62 passed, 0 failed**, with Pandoc 3.6.4 for its tests. 3 ignored: two measurements and one that needs a checkout of 1.3.0, which passed when run apart |
| `zorite-editor` unit tests | **107 passed, 0 failed** |
| `cargo clippy --bin markdown-rust -- -D warnings` | **0 warnings** |
| `node tools/flows.mjs` | **47 of 47** |
| `node tools/session.mjs` | **8 runs, all as expected** |
| `node tools/folders.mjs` (new) | **11 of 11**: a file changed, replaced, removed and brought back while open, with and without unsaved text; undo after it; the tree follows the disk; new file; rename; search; a log that grows |
| `node tools/network.mjs` (new) | **4 of 4**: nothing is asked with the options off; each option asks only for its own |
| `node tools/screenreader.mjs` | The document gives the same tree as stage 4; the three sides of the panel are named |
| `node tools/shots.mjs` | About, files, search, spelling, privacy, export and themes, looked at in light, dark, narrow and three languages |
| `node tools/licenses.mjs --write` | 601 crates, none refused |

Pandoc was downloaded from its official releases to the ignored `.tools/`, only for these tests. It was not installed.

## Performance

Compared with the approved stage 4 executable, `node tools/versus.mjs <stage 4> <stage 5> 5`: medians of 5 alternating pairs, lowest and highest in parentheses. The ranges overlap in every column, so no loss was measured. The comparison ran on the build before one last change, the names in the report of the theme import.

| Document | Ready (ms) | Rest (MiB) | Used (MiB) | Key (ms) | Scroll p95 (ms) |
| --- | --- | --- | --- | --- | --- |
| `small.md` | 376 (365-560) → 394 (369-402) | 35.8 (35.7-37.2) → 36.1 (36.0-36.4) | 36.7 (36.6-36.8) → 36.6 (36.6-36.9) | 9.5 (9.3-9.9) → 8.3 (7.5-9.8) | 14.3 (13.9-14.4) → 14.3 (14.1-14.7) |
| `large.md` | 944 (754-1205) → 759 (648-776) | 68.5 (66.2-77.9) → 68.9 (66.8-75.7) | 82.9 (72.5-87.8) → 72.0 (70.7-81.4) | 19.9 (14.3-22.3) → 20.6 (19.7-23.3) | 15.1 (14.1-45.6) → 14.9 (13.8-15.2) |
| `log-10k.log` | 413 (372-427) → 381 (371-483) | 30.4 (30.2-30.6) → 30.8 (30.5-30.9) | 31.0 (30.5-31.9) → 30.7 (30.4-30.8) | 6.7 (6.2-7.8) → 8.3 (6.7-10.4) | 14.1 (13.9-14.3) → 14.0 (13.7-14.2) |
| `log-100k.log` | 472 (428-624) → 478 (431-572) | 50.9 (50.8-51.0) → 51.4 (51.3-51.8) | 51.2 (51.0-52.6) → 52.3 (51.0-52.5) | 8.4 (7.2-10.9) → 9.5 (7.2-10.7) | 14.4 (13.9-14.9) → 14.0 (13.7-14.1) |

Executable: 105,311,232 bytes (stage 4) → 107,623,936 bytes, 0.4 MB of it the icons.

The homologation build with the corrected license notices is 107,624,448 bytes.

## Limits

- A search reads the files in one thread. 5,000 invented documents, 52 MiB, took 0.8 s here.
- When another program changes an open file, the find bar closes, because the text is another.
- While a folder is open here, Windows does not let other programs rename the folders above it.
- Spelling needs the language installed in Windows. This computer has only Portuguese, so only `pt-BR` was tried.
- The PDF is written in the language of Windows, whatever the language of the document.

## Not tested

- **Moving to the Recycle Bin.** It would put test files in the owner's one. Please try it with an invented file.
- **The dialogs of Windows** that choose files and folders: the scripts give the paths directly.
- **A real printer**, a scale other than 100%, several monitors, network folders and removable drives.
- **NVDA and Narrator.** The tree that Windows gives them was checked, not the speech.
- **The public PlantUML server.** A local server took its place; nothing was sent out.

## Manual test

1. **Help → About**, in light and dark, and the Close button.
2. `Ctrl+Shift+O` and choose `homologation/Notes`. Open files; create, rename and remove one; sort by name.
3. `Ctrl+Shift+F`, type `garden`, click results; try the three options.
4. Open `Notes/ideas.md` here and in Notepad. Save a change in Notepad: it appears here. Then write here without saving, save another change in Notepad, and use **Compare**.
5. **File → Export → PDF** and **HTML** of `homologation/stage5.md`, with another theme, a header, page numbers and the table of contents. Then **Print** to "Microsoft Print to PDF".
6. **Preferences → Spelling**: turn it on, write a wrong word and right-click it.
7. **Preferences → Privacy**: `stage5.md` has a picture from the web and a PlantUML diagram; turn each option on and off.
8. **View → Import theme from CSS**: `homologation/Sea.theme.css`. Remove it in **Preferences → Appearance**.

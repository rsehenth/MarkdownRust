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

@CHECKS@

## Performance

@PERF@

## Limits

- A search reads the files in one thread. @SEARCH@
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

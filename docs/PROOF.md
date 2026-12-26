# Technical proof

An executable of 908 lines of own Rust, built on 2026-12-26 for Windows x64. It opens, edits and saves fictitious Markdown with an interface and an editor in Rust. It does not read or write a Markdown Core profile. See the [plan](PLAN.md) for the recommendation.

![The sample document in the visual editor](images/sample.png)

## What works

"Checked" means that the real window ran, on a separate Windows desktop, with typing sent through GPUI's own input path. Pictures were reviewed.

| Item                                                                                 | Evidence                                                                                             |
| ------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------- |
| Open, edit and save                                                                  | Checked: 20 letters typed and saved; **every other byte identical** in 4 documents                    |
| BOM, LF, CRLF, final newline                                                         | Unit test, byte for byte                                                                             |
| A file changed by another program is not overwritten                                 | Unit test                                                                                            |
| Headings, emphasis, links, lists, tasks, alerts, code, tables, footnotes             | Checked in pictures                                                                                  |
| Local images, inline and block formulas, Mermaid flowchart                           | Checked in pictures. Network paths and remote addresses are refused, with a unit test                 |
| Accents, Chinese, Arabic                                                             | Displayed correctly. Typing them was not tested                                                      |
| Light and dark theme, visual and source editor                                       | Checked in pictures                                                                                  |
| Large Markdown: 919 KB, 2,000 headings                                               | Checked: open, type, scroll, jump to the last section, save                                          |
| Large log: 10 MB, 100,000 lines                                                      | Checked: open, type, scroll, save                                                                    |

Written but **not exercised**: the Open dialog, the question about unsaved changes, and the toolbar buttons.

## What is not implemented

- Tabs, sessions, crash recovery, preferences, import from 1.x, recent files, several windows.
- Search, outline, bookmarks, reading positions, Log Analysis, folders, file watching.
- Reading mode, layouts, settings, shortcuts, translation. All texts are English and fixed.
- Printing, PDF, HTML, Pandoc. Spelling. Installer, associations, updates.
- Mixed line endings and encodings other than UTF-8. These files are refused with a message.
- Colors in code blocks. PlantUML, Vega, flowchart.js and js-sequence stay as source.

## Known defects

1. Emphasis inside a table cell is shown as typed (`*late*`).
2. Raw HTML is shown as text.
3. Mermaid keeps its light colors in the dark theme, so its lines are almost invisible.
4. Local SVG images are soft on high-density screens.
5. The visual editor exposes nothing to screen readers.
6. Undo keeps up to 256 copies of the whole text.
7. Diagrams, images and formulas are rendered on the interface thread and never leave memory.

## Measurements

**Preliminary.** The proof has a small part of the functions of 1.3.0. Each missing one will cost memory and time, so these numbers show the starting point, not the future product.

Method: published Markdown Core 1.3.0 and the proof in alternating order, one discarded start each, same files, same probe. The probe reads the private working set of the whole process tree, so shared pages are never counted twice. Typing is measured from the key to the end of the drawing of the frame, scrolling per display frame at 74 Hz. The computer was in normal use, which widened several ranges. Median (lowest-highest).

| Document                  | Pairs | Version | Ready, ms              | Memory at rest, MiB | After use, MiB    | One key, ms         | Scroll p95, ms   |
| ------------------------- | ----- | ------- | ---------------------- | ------------------- | ----------------- | ------------------- | ---------------- |
| Small                     | 6     | 1.3.0   | see below              | 194 (193-200)       | 215 (208-219)     | 23.3 (15.7-28.5)    | 13.5 (13.4-14.0) |
|                           |       | Proof   |                        | **17** (17-18)      | **18** (18-18)    | **8.0** (6.1-11.6)  | 15.3 (14.8-17.6) |
| Markdown, 919 KB          | 6     | 1.3.0   | 4660 (3544-6200)       | 659 (656-661)       | 699 (692-702)     | 147.1 (91.7-201.1)  | 66.8 (40.1-93.3) |
|                           |       | Proof   | **1129** (727-1545)    | **43** (43-44)      | **57** (45-60)    | **28.1** (20.4-30.9)| 27.5 (15.0-48.8) |
| Log, 10,000 lines         | 5     | 1.3.0   | 1048 (887-3822)        | 250 (248-256)       | 275 (274-314)     | 9.5 (9.0-16.9)      | 13.4 (13.4-13.5) |
|                           |       | Proof   | 427 (389-1699)         | **24** (24-25)      | **25** (24-25)    | 7.6 (6.8-9.3)       | 14.3 (14.2-15.1) |
| Log, 100,000 lines, 10 MB | 5     | 1.3.0   | 2291 (1397-2839)       | 572 (500-613)       | 518 (512-557)     | 106.5 (93.0-112.2)  | 13.5 (13.4-13.6) |
|                           |       | Proof   | **563** (443-669)      | **45** (45-46)      | **45** (45-46)    | **8.3** (6.6-9.9)   | 15.9 (15.8-16.2) |

Bold: better, and the ranges do not overlap.

Startup with the small document, 12 pairs: 1.3.0 **1329 ms** (878-11904), proof **462 ms** (377-1005). The ranges overlap because of the other programs in use.

- **Committed private memory**, which includes pages not in use, tells the same story with a smaller distance: about 320 against 73 MiB for the small document and 785 against 100 MiB for the large one.
- **Scrolling is not better everywhere.** Both keep the display's rate. In small documents and logs, the proof's slowest frames are 1 to 2.5 ms slower than those of 1.3.0. Its gain in the large document is not conclusive.
- Graphics memory is not included for either program.
- Size: one executable of 61.5 MiB, 23 MiB compressed. 1.3.0 installs 485 MiB and its installer has 147 MiB. Fonts, translations and the missing functions are not in the proof.

### Discarded measurements

The first round was discarded and kept in `results/discarded`. It copied an old time stamp into each profile, which gave impossible negative times, and moved the proof's scroll with a timer instead of the display's frame. Both errors were corrected before the round above.

## Not verified

Windows 10, other graphics cards, remote desktop, scale other than 100%, several monitors, input methods, screen readers, long sessions, and use by hand on the visible desktop. The clipboard was never used: copy and paste come from the components and are untested here.

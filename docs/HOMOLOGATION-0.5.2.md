# Markdown Rust 0.5.2 homologation

Stage 5 remains open for owner approval. The prior homologation executable, `homologation/MarkdownRust.exe`, reports version 0.5.1 and matches the saved 0.5.1 build associated with commit `b55a1346454903c8837f17a0e4c12ab96ae79091`. Its SHA-256 is `92d70bf54061bf809615bd2f23c4c6b7711f00e3f92e8f5493e915934757f062`. The 0.5.2 work started from that commit on `rsehenth/revi` and kept the existing changes in that worktree.

## Reproduction and fixes

| Area | Reproduction, cause and correction |
| --- | --- |
| Welcome Board | On 0.5.1 the guide covered the workspace and its heading did not drag. The 0.5.2 heading records the mouse-down position and starts the drag after pointer movement. The card keeps its width in view and makes its body scroll when the drag or a resize reduces the available height. Modal keyboard focus and the footer controls remain active. |
| Live themes | The 0.5.1 pickers committed on selection and had no hover or keyboard preview. In 0.5.2 the palette and the theme pickers in Preferences and the formatting panel show a temporary theme. Arrow keys move through themes, Enter or a click commits, and leaving or pressing Escape restores the saved choice. Explicit document and code themes remain independent. A theme set to inherit follows its parent. An 80 ms preview delay and reuse of unaffected image, formula and syntax providers avoid work as the pointer crosses the list. |
| View modes | In 0.5.1, clicks with a held mouse button left the Markdown fixture in Editing with the guide closed. With the guide open, the modal also blocks workspace actions by design. The 0.5.2 title bar keeps button presses inside the application and highlights the active mode. Plain text and logs can open in Source, Reading and Log Analysis. Their Editing button explains why the visual editor is unavailable. |
| Formatting panel | On 0.5.1 the same held press left the A button and gear inactive with the guide closed. The title-bar fix keeps both controls clickable. The A button shows when the panel is open. The panel docks on the right or overlays the page on narrow windows. Text-editing actions explain when the current view blocks them. Mode changes carry the selection and keep the undo history where the two editors can represent the same text. |
| Context actions | File rows offer Open, Rename, Reveal in Folder and Move to Recycle Bin. The inline name field gets focus after the menu dismisses, and editing shortcuts such as Ctrl+A apply to that field. File deletion shows the expected destination and the effect on open clean or dirty tabs before it runs. Windows supplies the permanent-deletion warning when recycling is unavailable. Heading rows offer navigation, copy, fold when applicable, and confirmed removal from the document. Section removal supports undo and leaves the file on disk until it is saved. |
| Interface scale | Preferences → General stores a value from the nine requested choices. The rest of the application draws at the same scale. The reset button stays in the Preferences header, and Ctrl+Alt+0 also restores 100%. At very small logical widths the mode controls remain available from View and the keyboard. Document font settings and exports are independent. System dialogs use Windows scaling. |

The 0.5.2 version notes are embedded in English, Brazilian Portuguese and Spanish. An unavailable translation falls back to English with a notice. The existing guide version record governs repeat display and same-version reinstalls.

## Verification

Graphical checks used the installed Windows runtime on a separate desktop. The probe sent window mouse messages and GPUI keyboard events to disposable documents and profiles. The Recycle Bin confirmation was canceled. Windows Explorer, confirmed file disposal, removable or network volumes, multiple monitors and Windows DPI transitions were outside these runs.

| Check | Result |
| --- | --- |
| `tools/homologation.mjs` | 17/17. Drag and resize, four modes, narrow and docked panel, three theme pickers with commit and cancel, file and heading menus, scale endpoints and persistence. One earlier run during compilation failed to create the guide window. The repeat without compilation passed. |
| `tools/buttons.mjs` | 16/16 on 0.5.2. The earlier 0.5.1 binary failed 10 held-mouse cases. |
| `tools/folders.mjs` | 11/11, including rename of an open file, externally changed documents, and folder search. |
| `tools/guide.mjs` | 11/11, including fresh profiles, the real 0.5.0 profile update, interrupted starts, language settings and the simulated reinstall marker. |
| Direct opening after 0.5.1 | Passed using a profile written by 0.5.1. Forced termination left its news unseen. On restart the news returned, Escape dismissed it, and the keyboard selected Reading, Source and Log Analysis. The fixture kept its original bytes. |
| Formatting cases in `tools/flows.mjs` | 11/11, including caret, selection, multiple paragraphs, undo, headings and tables. |
| `tools/session.mjs` | 8/8, including forced termination, recovery, saved encodings and reading position. |
| `tools/shots.mjs` | Light, dark, narrow and overlay views, Portuguese and Spanish, welcome and 0.5.2 news. PNGs are in the working copy at `homologation/0.5.2/screenshots`. |

At 150%, Windows expanded the requested 480 × 480 px window to a 720 × 540 px client area to satisfy the application's minimum size. Preferences opened through the gear at that size and reset to 100% without another resize. The 760 × 560 px and 1366 × 720 px client areas also kept the reset control visible.

## Performance

`node tools/versus.mjs homologation/MarkdownRust.exe homologation/0.5.2/MarkdownRust.exe 3` alternated three measured pairs after a warm-up. The table shows medians. The log fixtures run in Source mode. The comparison measures the two delivered binaries. The different build profiles prevent attributing differences to individual code changes.

| Fixture | Build | Ready (ms) | Rest (MiB) | After use (MiB) | Key (ms) | Frame p95 (ms) |
| --- | --- | --- | --- | --- | --- | --- |
| Small Markdown | 0.5.1 | 429 | 36.1 | 36.6 | 8.9 | 15.0 |
| Small Markdown | 0.5.2 | 463 | 36.3 | 37.3 | 10.4 | 14.6 |
| Large Markdown | 0.5.1 | 672 | 68.4 | 72.3 | 20.7 | 13.7 |
| Large Markdown | 0.5.2 | 671 | 68.4 | 73.2 | 20.3 | 13.6 |
| 10,000-line log | 0.5.1 | 363 | 30.7 | 30.7 | 9.9 | 13.7 |
| 10,000-line log | 0.5.2 | 373 | 30.8 | 32.7 | 9.9 | 13.7 |
| 100,000-line log | 0.5.1 | 422 | 51.5 | 51.1 | 9.5 | 13.6 |
| 100,000-line log | 0.5.2 | 424 | 51.7 | 51.3 | 9.6 | 13.6 |

Frame p95 was steady across the fixtures. Small Markdown showed a higher median for the ready and keystroke measurements. Its ready ranges were 357–453 ms for 0.5.1 and 360–673 ms for 0.5.2. Its key ranges were 7.9–9.7 ms and 8.2–11.4 ms.

## Local Windows x64 build

The local candidate was built with `./cargo.sh build --profile fast --locked` and is available in `homologation/0.5.2` in the working copy. It is 122,317,824 bytes, with SHA-256 `eea10b30cb2dbaded07ae09bad10ee1d0d296bad1b271366f25e2419cfa2ff3b`. This is the optimized `fast` profile, with incremental compilation and without link-time optimization.

From the root of the working copy in PowerShell, open the sample in a new disposable profile.

```powershell
$testProfile = Join-Path $PWD ('homologation\0.5.2\profile-' + [guid]::NewGuid().ToString('N'))
& '.\homologation\0.5.2\MarkdownRust.exe' --profile $testProfile '.\homologation\0.5.2\sample.md'
```

Close the Welcome Board to try the title bar. Open Preferences → General to set the scale, then use the reset button in its header or press Ctrl+Alt+0. Open Help → Welcome Guide to test dragging again.


# Version 0.5.1: buttons, Welcome Board, news and updates

Delivered 2026-12-27, **waiting for the owner**. Built on stage 5 (0.5.0), which is also waiting. The state of each feature is in the [parity matrix](PARITY.md).

![The Welcome Board](images/board.png)

## The buttons of the title bar

**Cause.** The gear, the A and the other buttons send their command to whatever has the keyboard focus, and the window answers it on the way up. When nothing drawn had the focus, the command started at the root, above the part that answers, and was lost. It happened with no document open, and after a search in the side panel was hidden with the focus in its field. With a document in focus the buttons worked, in every theme and width tried.

**Correction.** A command that nobody answers now goes to the window (`src/main.rs`), whatever button, menu or key sent it, and an empty window takes the focus when it opens. Two related defects were found and corrected:

- Preferences and Bookmarks did not take the focus, so keys typed over them changed the document behind. Open windows now keep the keyboard, `Tab` stays inside them, and shortcuts that change the document wait until they close.
- With one of these windows open, the buttons of Windows in the title bar did not answer. They do now, and the window can be moved.

The rules about formatting did not change: where a format does not apply, its button is disabled and the panel says why.

## Welcome Board

Shown at the first start of a new profile, and again from **Help → Welcome Guide**. Language, theme, reading preset and automatic saving apply at once. Beside them, the way to Preferences, the formatting panel, the three views, the side panel and the command palette, with their shortcuts. The demo opens as a new, unsaved document and writes over nothing. It ends with **Start**, **Skip** or `Esc`; a click outside does not close it.

| Dark, Portuguese | Narrow |
| --- | --- |
| ![Welcome Board, dark](images/board-dark.png) | ![Welcome Board, narrow](images/board-narrow.png) |

## News of the version

Shown instead of the Welcome Board when an existing profile meets a newer version, once, after the documents are open. No key or click reaches them until it ends. If the program closes before that, the news return. How the first run, a normal start, an update and a reinstallation are told apart is in [UPDATES.md](UPDATES.md#first-run-update-and-reinstallation).

![News of the version](images/news.png)

## Updates

**Preferences → Updates** and **Help → Check for Updates**. The rules, the format of a release and the decisions left to the owner are in [UPDATES.md](UPDATES.md).

**In this version it is off**, because Markdown Rust has no signing key. The page says so and the program asks GitHub nothing. The next pictures come from a test, with an invented release, a key made for the run and a server on this computer.

| What the owner sees today | A version found (test) |
| --- | --- |
| ![Updates, off](images/updates-off.png) | ![Updates, found](images/updates-found.png) |

| The notice (test) | Before installing (test) |
| --- | --- |
| ![Notice](images/updates-notice.png) | ![Confirmation](images/updates-confirm.png) |

## What works, what was simulated, what is pending

| | |
| --- | --- |
| **Works, tried in the real window** | The buttons; the Welcome Board; the news, starting from a profile written by the real 0.5.0; check, download, cancel and refusals; the portable flow up to showing the file; the questions about unsaved text and the second check before installing |
| **Simulated** | The release, its key and the server. The installed program: the file an installer will leave was written by the test. The installer: a small program that only leaves a mark. Opening the folder of the portable file: the test reads the path instead, so nothing opens on the owner's desktop |
| **Pending** | The production key, the installer, the portable package and the first release (stage 6). **No real installation or update was made** |

## Checks

On the release executable, except the unit tests and clippy.

| Check | Result |
| --- | --- |
| `tools/buttons.mjs`: every button by mouse and by keyboard, light, dark and narrow; formats at the caret and on a selection; document and undo kept | 16 of 16 |
| `tools/guide.mjs`: first run, skip, demo, update from a real 0.5.0 profile, end by force, reinstallation, damaged file, languages, document opened directly | 11 of 11 |
| `tools/updates.mjs`: check, download, cancel, no network, server errors, changed manifest and files, another key, unsaved text, two windows | 21 of 21 |
| `tools/session.mjs`: ends the program by force, compares every byte | 8 runs, all as expected |
| `tools/flows.mjs`, `tools/folders.mjs`, `tools/network.mjs` | 47 of 47, 11 of 11, 4 of 4 |
| Unit tests | 73 passed, 3 ignored |
| `clippy -D warnings` | Clean. With `--tests`, which is not part of the check, it reports 3 older errors in the tests of `search.rs` and `find.rs` |

While the tests were compiling at the same time, one start of `session.mjs`, two cases of `guide.mjs` and one of `updates.mjs` failed; without that load all passed. The first limit below explains the likely cause.

After these checks only the measurement of typing in `src/drive.rs` changed, and `buttons`, `guide`, `updates`, `session`, `flows` and the unit tests were repeated on the final code.

## Performance

`node tools/versus.mjs <0.5.0> <0.5.1> 3`: medians of 3 alternating pairs, lowest and highest in parentheses.

| Document | Version | Ready (ms) | Memory at rest (MiB) | Memory after use (MiB) | Key (ms) | Frame p95 (ms) |
| --- | --- | --- | --- | --- | --- | --- |
| small.md | 0.5.0 | 414 (378-415) | 36.1 (36.0-37.2) | 36.7 (36.6-37.0) | 8.1 (7.9-8.7) | 14.2 (14.2-14.7) |
| small.md | 0.5.1 | 410 (373-427) | 36.0 (35.8-37.1) | 36.7 (36.5-36.9) | 8.5 (7.3-9.1) | 14.1 (13.8-14.2) |
| large.md | 0.5.0 | 742 (735-747) | 68.7 (68.0-75.7) | 71.9 (70.4-83.8) | 19.1 (18.6-19.4) | 14.5 (14.1-14.7) |
| large.md | 0.5.1 | 736 (711-757) | 68.6 (66.6-68.7) | 81.2 (71.8-83.7) | 19.7 (19.4-20.7) | 14.9 (14.5-15.1) |
| log-10k.log | 0.5.0 | 383 (376-393) | 30.8 (30.5-31.1) | 30.8 (30.3-30.9) | 10.6 (9.1-11.3) | 13.7 (13.7-13.7) |
| log-10k.log | 0.5.1 | 393 (380-431) | 30.7 (30.6-30.7) | 30.8 (30.7-32.4) | 7.9 (7.6-9.2) | 13.6 (13.6-13.7) |
| log-100k.log | 0.5.0 | 894 (423-980) | 51.1 (50.9-51.6) | 52.0 (51.3-52.4) | 9.6 (6.8-10.0) | 13.8 (13.7-13.8) |
| log-100k.log | 0.5.1 | 441 (430-444) | 51.7 (51.4-51.7) | 51.9 (51.2-52.7) | 8.9 (6.9-11.0) | 14.7 (13.8-15.8) |

No difference beyond the variation between runs. The memory after use of large.md varies from 70 to 84 MiB in both versions. A file search ran on the computer during part of this measurement; an earlier full run gave the same start, memory and frames.

Executable: 107,624,448 bytes (0.5.0) → 108,366,336 bytes.

## Limits

- With every core of the computer busy, the process can take more than 15 seconds to end after its window closes. Seen in the tests with 0.5.0 too; it ends when the processor is free, and the documents are already saved. A program opened in that interval does not restore the session.
- The Spanish of 1.3.0 had the texts of the welcome and of the updates in English. They were translated in `assets/locales/es-own.json`; its original file stays as it was.

## Not tested

- GitHub itself, a proxy or a slow real network.
- NVDA and Narrator in the new windows; only their names and roles were given to Windows.
- A scale other than 100% and several monitors.

## Manual test

1. Open the program with a new profile: `homologation\MarkdownRust.exe --profile homologation\perfil-novo`. Change the language and theme, then **Start**. Open it again: nothing appears.
2. Without a document, use the gear and the **A**. Then with one, by mouse and with `Ctrl+,` and `Ctrl+Alt+A`.
3. **Help → Welcome Guide**, and **Open a demo document**.
4. The news: `homologation\MarkdownRust.exe --profile homologation\perfil-0.5.0 homologation\sample.md`. That profile was written by 0.5.0.
5. **Preferences → Updates**: the explanation, with the controls disabled.

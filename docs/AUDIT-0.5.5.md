# Markdown Rust 0.5.5 audit

Audit date: 2026-12-30. The [published Windows x64 portable prerelease](https://github.com/rsehenth/MarkdownRust/releases/tag/v0.5.5) is the baseline. Its SHA-256 is `0271f9e8bf33df0970af6263ba4613c452e0ba5e240cbc6da48700da3a6aeff4`, matching the release checksum. The remote advertised only `main`, at `08fe0cac95ced9921a1df84deae05630ead12113`, also the peeled `v0.5.5` tag and the base of `rsehenth/auditoria-completa`. Local `main` was at `37b5da7`. The separate project worktree on `feat/install-and-ui-improvements` was at `08fe0ca`. The worktree inventory included 12 entries, four marked prunable. All audit changes were made in `auditoria-completa`.

## Local homologation build

The unsigned Windows x64 portable build is in `results/audit-homologation/MarkdownRust-0.5.5-audit-win-x64-release.zip`. It includes `MarkdownRust.exe`, the license inventory and archive, source commit and checksums. All six listed archive members matched their checksums after extraction. The executable SHA-256 is `68d9dd3a07dd4dc275805019b367a7cd394626fa392568d2153108f0e217aef1`. The ZIP SHA-256 is `84ef20cff1f2e9ff9881276920c9fe15df81cb7a053740a4827ed63923aaf139`.

The application source is at `b3fcf24` (derived Save As conflict protection), based on `849bb9f` (audit fixes). It was compiled with Rust 1.100.0 using the Cargo `release` profile and the local dependency cache. The published baseline records the same profile; the local command used the project Cargo wrapper without the separate distribution script's compiler flags.

## Confirmed defects

Severity reflects the impact in this application and the conditions needed to trigger it.

| Severity | Reproduction on 0.5.5 and cause | Correction and check |
| --- | --- | --- |
| High | In a table with `abc` above `ação`, place the caret after two ASCII letters, move down and type. The editor aborts because the same byte column lands inside `ç`. Enter uses the same row movement. | Clamp the target to a UTF-8 character boundary. Regression covers the real editor and checks the resulting text. |
| High | Edit a Markdown file in Source mode while Find is open on `ação`. In the reproduced case, typing `XYZ` at the end appends `X` and replaces the earlier match with `YZ`. Recomputing matches moves the selection during editing. Typing the query also advances past the first occurrence. | Keep the editing selection during refresh and search from a stable anchor while entering the query. Two document cases check text and selection. |
| High | Enable automatic saving, edit a file with mixed LF/CRLF and wait. The saved file changes line endings and the tab loses its dirty state without a question. A character outside the existing encoding leaves the file intact but the application gives no feedback. | Keep both cases dirty with a localized message and use the existing explicit-save prompts for the decision. The tests check bytes and feedback. |
| Medium | Start Save As on a mixed-ending file, choose a new path, then cancel the line-ending prompt. The tab takes the new name before any write. Saving a Markdown draft to an extensionless name also turns it into plain text. During review, a derived destination with the same original bytes also reproduced an unconfirmed overwrite in the first audit build. | Apply the new path after a successful write and supply `.md` for a new extensionless Markdown target. Place that derived file with a Windows move that refuses to replace an existing target until the user confirms. Verify cancellation, identical-byte collisions and read-only behavior. [Windows file move](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw) |
| Medium | Save an NTFS file with an alternate stream, hidden attribute and timestamp. Replacing the directory entry by rename drops the stream, attribute and creation time. | Use Windows replacement for existing files, with rename as a fallback where replacement fails. A unit test and a private-desktop save check the NTFS metadata. The fallback can lose metadata. |
| Medium | Open a plain text file, let a second process rewrite it while the tab is clean, then Undo. The old text is gone because the application rebuilt the source editor. | Apply the changed span to the existing source editor when its mode permits. Reading and comparing the updated file still scans its text. A fallback rebuild remains for incompatible editor changes or when source input transformations prevent an exact match. Check both source and visual editors. |
| Medium | Start the application with only a folder and a saved session. The restored active tab remains unloaded. Open the same NTFS document with two filename casings and two tabs appear. | Treat a folder-only launch as a session restore. Use the workspace's Windows path comparison when locating the document. Check both launch paths. |
| Medium | Put a JSON array or number in the profile's theme directory and launch. Theme loading assumes the root is an object. | Ignore non-object theme entries. The parser test and disposable-profile launches cover both malformed roots. |
| Medium | In Log Analysis, enter a distant line number with Go to Line. The source caret moves and the visible log rows stay where they are. A growing log also loses its view state when analysis is rebuilt. | Scroll the log list to the requested row or the next visible row. Keep the filter and view when refreshing analysis. The growing-log probe added lines to a disposable 100,000-line file and checked the counters and the row near 50,000. |
| Low | Enter an invalid regular expression. The error shows the literal placeholder `{pattern}`. The plus and minus controls in Preferences and export also carry unresolved or incorrect accessible names. | Format the substitutions in all three supported languages and give the plus control its own label. The translation test checks both directions and the pattern. |

## Risks and pending verification

- **Session recovery transient.** The first concurrent run returned an empty fourth session snapshot. The saved profile still listed its open documents. A serial repeat passed all eight launches, including forced termination, exact recovery and preservation of an externally changed file. The empty snapshot's cause remains unresolved.
- **File identities and replacement.** Ordinary case-insensitive NTFS paths, conflicting content, canceled saves and read-only files were covered. Case-sensitive NTFS directories, hard links, network shares, concurrent writes during replacement and a filesystem failure during the Windows replacement operation remain unverified. The test account lacked permission to create the disposable file symlink.
- **Windows packaging.** The NSIS suite compiled and ran its shortcut and removal simulation. Real setup, reinstall, upgrade, uninstall, Start and Desktop shortcuts, and installed file associations remain pending in an isolated Windows environment. No suitable VM or Windows Sandbox was available. The existing Windows 11 association status issue with `Applications\MarkdownRust.exe` remains open in the [install audit](INSTALL-AND-UI-IMPROVEMENTS.md).
- **Updates.** The local-server suite covers version discovery, stable-only selection, verification using test keys, integrity failures, cancellation and dirty-document handling with a stub installer. A live install-to-install GitHub update still awaits an isolated Windows environment and an appropriate published stable release.
- **Accessibility and parity.** Light, dark, narrow and Portuguese views were captured on a separate desktop. NVDA and Narrator walkthroughs, Windows 10 and physical printing remain pending. Existing placeholders and feature gaps retain their status in [the parity matrix](PARITY.md).
- **Unimplemented parity.** Full Vega/Vega-Lite, offline PlantUML, arbitrary raw HTML layout, and the remaining folder and spelling features still follow the [roadmap](../ROADMAP.md#not-finished-although-something-is-shown).

## Dependencies and distributed notices

The OSV batch checked 985 sourced lockfile entries. The Windows x64 normal dependency tree contains `quick-xml 0.38.4` through `citationberg 0.7.0 → hayagriva → typst-library`. The two upstream advisories concern resource exhaustion when parsing untrusted XML. Markdown Rust generates the Typst source for PDF and does not expose CSL authoring or a general Typst input. Static review did not establish a path from an ordinary document to the affected citation-style parser. The crate remains in the Windows executable dependency tree and should be tracked through the upstream dependency chain. [RUSTSEC-2026-0194](https://rustsec.org/advisories/RUSTSEC-2026-0194.html) · [RUSTSEC-2026-0195](https://rustsec.org/advisories/RUSTSEC-2026-0195.html)

OSV also reported maintenance advisories for `bincode`, `instant`, `unsafe-libyaml`, `yaml-rust`, `ttf-parser`, `rustybuzz`, `paste` and `rustls-pemfile` in the lockfile. The `zbus` and `zvariant` findings concern target dependencies outside the Windows x64 normal tree. [OSV](https://osv.dev/)

The Windows license inventory enumerated 601 crates. The packaging collector found a license text for each, including the vendored sources. The published archive matched its GitHub SHA-256 digest, and its index matched all 601 generated entries. The repository's notices identify the origin and license of reused components and track the editor change in its vendored change log. This check covers the inventory and text presence.

## Performance

The targeted changes cap the display text of each log row and stop a folder search collecting matches beyond its result limit. The log filter and export still process the full log. The search still reports when it reaches the result limit.

Tests used Windows 11 Pro build 26300 on a Core i7-12700KF with 32 GiB RAM. Each workload alternated the published executable and the audit `release` candidate, with one discarded warm-up per build and three measured launches per build. The probe used independent profiles and copies of identical fixtures. Values are medians with the observed minimum and maximum in parentheses.

### Log analysis and filtering

| Log | Action | Published 0.5.5, ms | Audit release, ms |
| --- | --- | ---: | ---: |
| 10,000 lines | Enter Log Analysis | 683.6 (669.3–694.6) | 676.3 (675.9–692.1) |
| 10,000 lines | Filter for `service-1` | 776.6 (768.1–807.7) | 767.9 (764.2–800.9) |
| 100,000 lines | Enter Log Analysis | 731.5 (715.8–752.3) | 706.9 (689.1–746.4) |
| 100,000 lines | Filter for `service-1` | 915.9 (909.5–921.0) | 907.7 (893.5–932.5) |

These are time-to-checkpoint measurements of the interaction. Each includes the harness's 500 ms dwell, key scheduling, state serialization and polling. The filter returned identical counts in both builds, 1,076 and 10,743 respectively. The timing ranges overlap.

### Memory on the high-allocation workloads

| Private working set, MiB | Published 0.5.5 | Audit release |
| --- | ---: | ---: |
| After opening one approximately 3 MB log row | 139.2 (130.6–139.6) | 34.4 (34.3–37.0) |
| Before searching a folder for `e` in a 100,000-line log | 19.2 (19.1–19.3) | 19.3 (19.2–19.6) |
| Sampled peak during that folder search | 155.2 (154.6–155.5) | 23.5 (23.3–23.5) |
| At the end of that folder search | 78.9 (78.8–79.4) | 22.7 (22.4–22.7) |

The observed medians fell by 75% for the single row and 85% for the sampled search peak. The search peak was sampled every 50 ms after the action checkpoint. The earlier comparison against the optimized `fast` build independently showed the same direction, 130.8 to 34.8 MiB and 155.8 to 23.5 MiB respectively.

### Launch, editing and scrolling

`Ready` measures process launch to the first painted frame with the requested document. `Rest` and `Used` are private working set before input and after the typing and scroll sequence. `Key` is the per-run median time from a keystroke to its rendered frame. `Scroll p95` is the per-run 95th-percentile frame interval. For an empty or short file the frame interval is mostly a baseline for the rendering loop, since there is little or no content to scroll. Logs in this table were opened in Source mode.

| Fixture | Build | Ready, ms | Rest, MiB | Used, MiB | Key, ms | Scroll p95, ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Empty Markdown | Published | 268 (247–270) | 19.5 (19.3–19.5) | 20.2 (20.1–20.2) | 9.2 (8.5–9.7) | 16.9 (16.8–17.1) |
| Empty Markdown | Audit | 255 (244–262) | 19.4 (19.4–19.5) | 20.1 (20.1–20.2) | 10.4 (8.4–11.2) | 16.9 (16.9–17.0) |
| Small Markdown, 154 B | Published | 257 (256–281) | 33.6 (33.6–33.8) | 34.4 (34.4–34.4) | 12.2 (9.6–12.3) | 17.7 (17.1–18.0) |
| Small Markdown | Audit | 260 (256–262) | 33.7 (33.6–33.7) | 34.4 (34.2–34.6) | 9.6 (9.3–11.3) | 17.4 (17.1–17.4) |
| Large Markdown, 919,008 B | Published | 549 (547–569) | 65.4 (64.6–66.3) | 69.7 (68.1–84.5) | 18.0 (17.8–21.8) | 16.9 (16.8–16.9) |
| Large Markdown | Audit | 562 (548–564) | 64.7 (64.5–66.4) | 68.0 (67.2–69.8) | 19.0 (17.7–20.9) | 16.9 (16.9–16.9) |
| Log, 10,000 lines | Published | 271 (264–273) | 28.5 (28.4–28.6) | 30.4 (29.6–30.5) | 11.6 (9.9–13.2) | 17.2 (17.1–17.2) |
| Log, 10,000 lines | Audit | 275 (269–276) | 28.5 (28.2–28.7) | 29.3 (29.1–30.6) | 10.3 (10.3–11.9) | 17.0 (16.9–17.1) |
| Log, 100,000 lines | Published | 312 (311–317) | 49.3 (49.3–49.3) | 48.9 (48.9–48.9) | 9.8 (8.8–11.7) | 17.0 (16.9–17.1) |
| Log, 100,000 lines | Audit | 309 (298–316) | 49.5 (49.4–49.7) | 49.1 (49.0–50.1) | 12.7 (8.6–13.4) | 17.2 (17.1–17.4) |

Launch medians for the ordinary files moved by at most 13 ms. Editing had mixed results; the median for a 100,000-line log was 2.9 ms higher, with overlapping ranges. Scroll frame intervals stayed close to 17 ms. These samples show no broad speedup or sustained frame-time regression.

### Idle CPU and memory after closing documents

The app opened the small Markdown file, large Markdown file and 100,000-line log. It then loaded the large Markdown tab while keeping the log open, measured idle CPU on the inactive test desktop, closed the two large tabs, and left the small document open. Each working-set sample followed a 2.5-second settle.

| Metric | Published 0.5.5 | Audit release |
| --- | ---: | ---: |
| Log displayed, before the large Markdown tab was loaded, MiB | 51.6 (51.5–51.8) | 51.8 (51.3–52.0) |
| Both large tabs loaded, MiB | 95.8 (95.7–95.9) | 94.3 (93.7–96.1) |
| One large tab closed, MiB | 74.5 (73.1–74.8) | 73.3 (72.7–75.0) |
| Both large tabs closed, MiB | 48.1 (47.2–48.8) | 47.8 (47.4–49.4) |
| Process CPU time over a six-second idle interval, ms | 46.9 (31.3–156.3) | 125.0 (78.1–125.0) |

Both builds released about half of the resident private memory after closing the two tabs. The remaining working set includes the open small document, application state and allocator effects. The candidate's idle CPU median was higher, with overlapping ranges and a 78.1 ms median difference over six seconds. This sample leaves idle CPU regression unresolved. It covers an untouched window on the inactive desktop; minimized and system-suspend behavior remain unmeasured.

## Verification

| Check | Evidence |
| --- | --- |
| Document edge cases | On the published executable, 11 of the first 15 cases failed and the table case logged a UTF-8 panic. Both final audit profiles passed the 16-case harness, including the identical-byte Save As regression. The account could not create a symlink, so the symlink action was skipped in both profiles. |
| Application and editor unit tests | The audit run reported 87 passed and four ignored. All five targeted document unit tests also passed on the final source. The vendored editor exercised seeded editing, selection boundaries, and full undo/redo. |
| Session and folders | The final `fast` and `release` builds each passed eight serial session launches, including exact bytes after forced termination, restored reading position, and protection of a file changed by a second writer. The folder suite passed 11 checks. |
| Formatting and UI | The format suite initially passed 43 of 47 cases. The other four showed access errors in the test directories, then passed on repeat. The homologation suite passed 21 of 21, including theme previews, modes, scale, and the native Open dialog. Eight visual captures cover light, dark, narrow, Portuguese, and Source Find. The Windows UI Automation probe retrieved the document tree and text from a Stage 4 fixture. The PDF smoke check emitted a 55,471-byte export. |
| Installer and updates | The 15 installer simulation checks passed; 31 of 31 local-server update checks passed. |

## Reproduction

The test harness uses invented files, disposable profiles and a private Windows desktop. `MR_EXE` selects the executable for functional checks. The benchmark scripts accept the published portable path followed by the candidate path. `tools/fixtures.mjs` generates the deterministic fixtures.

```text
node tools/documents.mjs
node tools/session.mjs
node tools/flows.mjs
node tools/folders.mjs
node tools/homologation.mjs
node tools/updates.mjs
node tools/versus.mjs <published.exe> <candidate.exe> 3
node tools/audit-perf.mjs <published.exe> <candidate.exe> 3
node tools/usage.mjs <published.exe> <candidate.exe> 3
```

## Qualification of the 0.5.6 Preview

On 2026-12-30 the owner approved the fixes above and the native Save As dialog, including the local build of `c3f9537`, which was added after the sections above were written. The release is built from that source with version 0.5.6: between them, the compiled inputs that change are `Cargo.toml`, `Cargo.lock`, `assets/app.rc` and `assets/news.json`. The checks below ran on the distribution build (`release` profile, `--locked`, fresh package cache, remapped paths, static C runtime).

| Check | Result |
| --- | --- |
| Unit tests | 87 passed and 4 ignored in the application, 108 passed in the vendored editor. |
| Documents | 20 of 20, with Save As, overwrite confirmation, cancellation, mixed endings, accented tables and Find in Source. The account cannot create symbolic links, so that action was not tried. |
| Session and recovery | 18 runs of 8 launches, 6 one at a time and 12 three at a time: all as expected. |
| Updater and signature | 31 of 31 against a local server, with a test key and a stub installer. |
| Interface, formatting, folders | Homologation 21 of 21, formatting 47 of 47, folders 11 of 11. |
| Setup | Language seeding 4 of 4; shortcut and removal simulation 15 of 15, after `tools/installer.mjs` was corrected to run from a path with accents. |
| Upgrade of a profile | A profile made by the published 0.5.5 showed the 0.5.6 news once and kept its session, settings and document bytes. |
| Welcome and news | 10 of 11. The `update` case needs a 0.5.0 executable that this checkout does not have, and was not run. |
| News window | Read in the packaged EXE in English, Brazilian Portuguese and Spanish, at 1280×840 and 480×640, light in all three and dark in English and Portuguese: no text cut off. |

**Still open.** The empty session snapshot did not recur, and its cause is still unknown. `quick-xml 0.38.4` is still in the Windows tree through `citationberg`, with RUSTSEC-2026-0194 and RUSTSEC-2026-0195, both fixed upstream in 0.41.0. Where `ReplaceFileW` fails, saving still falls back to a rename, which can lose NTFS metadata. No isolated Windows system was available, so the real Setup, associations and an update of an installed copy were not tried.

**Performance against the published 0.5.5.** The private working set after opening the single long line was 34.6 MiB against 130.6, and the sampled peak of the folder search 23.4 MiB against 155.7. Memory, typing and scrolling on the other fixtures were close. One pass opened the 100,000-line log in 372 ms against 341; two passes of 11 pairs on that file alone ranged from 325 to 804 ms in both builds, with medians of 627 against 590 and 588 against 396 (published against new), so the first difference did not reproduce. Idle CPU was not measured again and stays unresolved.

# Evaluation of Rust Anything 6.4.0

[Rust Anything](https://github.com/erkamyaman/rust-anything), evaluated on 2026-12-26 as support for moving Markdown Core to Rust. Source read at commit `bc34a1c6`, executable from release v6.4.0.

## Recommendation

**Use it as an optional checker for small, pure functions, always with our own inputs. Do not adopt it as the migration tool, do not connect it to the agent, and do not treat "Gate passed" as approval.**

It does not convert code. It records what the original returns, generates an empty Rust function (`unimplemented!`), and compares the version we write. The comparison is good. The inputs it invents are not enough for our kind of text: **it approved a wrong port** (see below).

## The tool

| Topic         | Finding                                                                                                                                                                    |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| License       | MIT. The recorded files and our port are ours. An optional paid service exists and was not used                                                                             |
| Age           | First published on 2026-11-16; six major versions in five weeks. Expect changes                                                                                             |
| Windows       | Official x64 executable. Its SHA-256 matches the published list. No Authenticode signature                                                                                  |
| Requirements  | Rust with rustfmt and Clippy, Node 22.6 or later, MSVC. All present. Tested with Rust 1.101 and Node 26.15, **not** with the project's Node 24.24                           |
| Privacy       | Its documentation declares no telemetry. Building downloads crates. Recordings contain the inputs in plain text, so only fictitious data may be used                        |
| Clipboard     | No use found in its source                                                                                                                                                 |
| `setup`       | Changes the configuration of Claude Code and other agents. **Not run**                                                                                                      |
| Trust         | It runs the original and the port with the user's rights. It is not a sandbox, and `--sandbox` exists only for macOS and Linux                                              |

## The test

Component: Log Analysis (`logAnalysis.ts` and the part of Muya's `semanticStatus.ts` it uses), 347 lines with a small facade. It is pure and hides several JavaScript details: UTF-16 positions, its own definition of white space, regular expressions with lookbehind, and `JSON.parse`.

Everything ran on a copy in `unit/`, whose only change is one import path, with home and cache folders inside this directory. Inputs come from the component's own tests plus generated fictitious lines.

| Step                                                                 | Result                                                                                                                             |
| -------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `analyze`                                                            | Pointed to the right risks: text offsets, unsupported regular expressions, key order, JSON                                          |
| `record`                                                             | 3,404 calls. Showed that no input reached the invalid-JSON branch; inputs were added                                                |
| First `diff`                                                         | 28 differences from **2 real mistakes in the port**: half a surrogate pair in a JSON key, and an odd number converted in the facade |
| After the corrections                                                | 3,442 of 3,442, plus 536 new inputs. Gate passed                                                                                   |
| Independent check, `fuzz.mjs`, 300,000 log-like lines                 | No difference                                                                                                                      |

The Rust version is `unit/rust/facade-rs/src/log_analysis.rs`. It has no dependency on the tool and can be used in Markdown Rust.

### Would it notice a wrong port?

Seven mistakes were planted, one at a time, in copies of the port.

| Planted mistake                       | Inputs invented by the tool | With our inputs                     |
| ------------------------------------- | --------------------------- | ----------------------------------- |
| Positions in bytes instead of UTF-16  | **Not noticed**, 868/868    | Noticed                             |
| Rust's definition of white space      | **Not noticed**             | Noticed                             |
| Lowercase word accepted as a level    | **Not noticed**             | Noticed                             |
| `Failed: 0` counted as a failure      | **Not noticed**             | Noticed                             |
| One field too many between pipes      | **Not noticed**             | Not noticed; noticed after a new input |
| Blank line joined to a record         | **Not noticed**             | Noticed                             |
| First repeated JSON key wins          | **Not noticed**             | Noticed                             |

With its own inputs only, the complete gate was run on two of them. The white-space mistake received **"Gate passed"**. The `Failed: 0` mistake failed for formatting and an unused function, not for its behavior.

### Speed

Same results on both sides, 10 alternating rounds, milliseconds, median (lowest-highest).

| Work                                              | 10,000 lines     | 100,000 lines       |
| ------------------------------------------------- | ---------------- | ------------------- |
| Original as the application runs it, with pauses  | 16.4 (10.9-24.5) | 268.6 (251.8-280.1) |
| Original without pauses                           | 10.4 (9.6-11.8)  | 114.2 (99.6-148.5)  |
| Rust called from Node                             | 10.0 (9.7-11.8)  | 113.7 (103.8-134.2) |
| Rust alone                                        | 11.7 (11.4-13.0) | 98.8 (91.8-107.1)   |
| Filter: original                                  | 1.7 (1.4-2.0)    | 16.6 (14.6-17.2)    |
| Filter: Rust alone                                | 0.6 (0.5-0.6)    | 5.8 (5.4-6.3)       |

- **The analysis itself is not faster in Rust.** The port was written for equal results and was not optimized.
- The larger difference from the application comes from its pauses, which keep the Electron interface responsive. A Rust application can run the analysis on another thread instead.
- For small calls from Node, the tool's own benchmark reports Rust as **slower**, 1.1 to 8.3 times, because crossing between the languages costs more than the work. This is another reason not to put Rust pieces inside Electron.

## What it can and cannot do for us

| Part of Markdown Core                                                                 | Use                                                                                              |
| ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| Pure text functions: log analysis, semantic words, encodings, search, link and path rules, update manifest rules | Yes, with our own inputs. The port is written by hand                     |
| Session and recovery rules                                                            | Only the pure parts. Files, timing and process end need our own tests                            |
| Markdown to structure                                                                 | Possible comparison of results, but needs a facade over Muya. Not tried                          |
| **Muya editing, Vue interface, menus, themes, windows**                               | No. They depend on a browser page and on events                                                  |
| Electron main process, IPC, installer, printing, accessibility                        | No                                                                                               |

## Limits found on Windows

- `record` could not watch which conditions of the original were reached. This also happens in a five-line example without spaces in the path. Whether the cause is Windows or Node 26 was not determined. Line coverage works.
- C components cannot be recorded natively on Windows, according to its documentation. Not relevant here.
- It worked with a folder name containing a space.
- Its crate builds take about 20 to 30 seconds each.

## Not tested

Whole-application recording, HTTP, `go`, `setup`, the agent plugin, the paid service, WebAssembly, and Node 24.24.

## Repeat

The executable is not stored here. Put the verified v6.4.0 file in `bin/`.

```sh
node make-inputs.mjs <markdown-core>/packages/desktop/test/unit/specs/log-analysis.spec.ts > inputs.jsonl
sh ra.sh build unit/rust/facade-rs
sh ra.sh record unit/rust/facade-rs --inputs inputs.jsonl
sh ra.sh gate unit/rust/facade-rs
node fuzz.mjs 100000 1
node mutants.mjs 0        # 0 to 6
node perf.mjs <log file> 10
```

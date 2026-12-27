<img src="assets/brand/logo.png" alt="Markdown Rust logo" width="96">

# Markdown Rust

A native Markdown editor for Windows x64, written entirely in Rust, interface and editor included. Markdown Core 1.3.0 is its reference. It is **in development** and does not replace Markdown Core yet.

![The window in the light theme](docs/images/light.png)

- [Roadmap](ROADMAP.md) and [parity with 1.3.0](docs/PARITY.md)
- [Version 0.5.1: buttons, Welcome Board, news and updates](docs/UPDATE-0.5.1.md); [how updates work](docs/UPDATES.md)
- [Stage 5: results and manual test](docs/STAGE-05.md); [4](docs/STAGE-04.md), [3](docs/STAGE-03.md), [2](docs/STAGE-02.md), [1](docs/STAGE-01.md)
- [Plan, gates and risks](docs/PLAN.md), [first measurements](docs/PROOF.md)
- [License](LICENSE) (MIT) and [third-party notices](THIRD_PARTY_NOTICES.md)

## Build and run

Needs Rust 1.100 or later and the Visual Studio C++ tools.

```sh
sh cargo.sh build --release
target/release/markdown-rust.exe fixtures/sample.md
```

`cargo.sh` keeps the downloaded crates inside `.tools/`. It uses the toolchain given in `MR_RUSTUP_HOME`, or the `cargo` of your computer. Plain `cargo` also works.

Shortcuts are those of 1.3.0 and appear in the menus. Settings, session and unsaved text are kept in `%APPDATA%\Markdown Rust`; `--profile <folder>` uses another folder.

## Check

```sh
sh cargo.sh test --profile fast            # the program; add "-p zorite-editor" for the editor
sh cargo.sh build --release --manifest-path tools/probe/Cargo.toml --target-dir target/probe
node tools/look.mjs fixtures/sample.md     # opens a copy, types, saves, compares every byte
node tools/session.mjs                     # forced ends, recovery, encodings, reading position
node tools/flows.mjs                       # editing by keyboard and mouse, saved and opened again
node tools/folders.mjs                     # folders, search, files changed by other programs
node tools/network.mjs                     # nothing is asked from the network unless turned on
node tools/buttons.mjs                     # the gear and the A of the title bar; windows keep the keys
node tools/guide.mjs                       # Welcome Board and news: first run, update, reinstallation
node tools/updates.mjs                     # updates with a test key and a server on this computer
node tools/shots.mjs                       # pictures of the interface in results/shots
node tools/versus.mjs old.exe new.exe      # speed and memory of two builds, alternating
node tools/editing/compare.mjs             # editing cases against 1.3.0
python tools/pdfcheck.py file.pdf          # reads an exported PDF with MuPDF
node tools/licenses.mjs                    # licenses of all crates in the program
node tools/bench.mjs small.md 6            # against 1.3.0; needs the files of the audit
```

The window tests run on a separate Windows desktop. They do not take the focus, the keyboard or the clipboard. `MR_EXE=target/fast/markdown-rust.exe` tests the quick build.

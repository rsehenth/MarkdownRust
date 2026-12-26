# Markdown Rust

A study of Markdown Core as a native Windows x64 application written entirely in Rust, interface and editor included. This is a **technical proof**, not a replacement for Markdown Core.

- [Plan and recommendation](docs/PLAN.md)
- [Stage 1: results and manual test](docs/STAGE-01.md), [roadmap](ROADMAP.md)
- [What the proof does, does not do, and the measurements](docs/PROOF.md)
- [License](LICENSE) (MIT) and [third-party notices](THIRD_PARTY_NOTICES.md)

## Build and run

Needs Rust 1.100 or later and the Visual Studio C++ tools.

```sh
sh cargo.sh build --release
target/release/markdown-rust.exe fixtures/sample.md
```

`cargo.sh` keeps the downloaded crates inside `.tools/`. It uses the toolchain given in `MR_RUSTUP_HOME`. Plain `cargo` also works.

| Key              | Action                     |
| ---------------- | -------------------------- |
| `Ctrl+O`         | Open                       |
| `Ctrl+S`         | Save                       |
| `Ctrl+P`         | Print                      |
| `Ctrl+E`         | Visual editor or source    |
| `Ctrl+Shift+T`   | Light or dark theme        |

## Check

```sh
sh cargo.sh test --release                 # files, image paths, diagrams, formulas
sh cargo.sh build --release --manifest-path tools/probe/Cargo.toml --target-dir target/probe
node tools/look.mjs fixtures/sample.md     # opens a copy, types, saves, compares every byte
node tools/editing/compare.mjs             # editing cases against 1.3.0
python tools/pdfcheck.py file.pdf          # reads an exported PDF with MuPDF
node tools/licenses.mjs                    # licenses of all crates in the program
node tools/bench.mjs small.md 6            # against 1.3.0; needs the files of the audit
```

The window tests run on a separate Windows desktop. They do not take the focus, the keyboard or the clipboard.

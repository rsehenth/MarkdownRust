<h1 align="center"><img src="assets/brand/logo.png" width="112" alt=""><br>Markdown Rust</h1>

<p align="center"><strong>A native Markdown editor for Windows x64, written in Rust.</strong><br>
Write in visual and source views, read formatted documents, and inspect logs in one workspace.</p>

<p align="center">
  <a href="https://github.com/rsehenth/MarkdownRust/releases">Releases</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="ROADMAP.md">Roadmap</a> ·
  <a href="docs/PARITY.md">Feature parity</a> ·
  <a href="docs/UPDATES.md">Updates and verification</a> ·
  <a href="LICENSE">MIT license</a>
</p>

![Visual editing with the document outline and formatting panel](docs/images/light.png)

## Overview

Markdown Rust is an independent application with its own Windows profile and update channel. Markdown Core 1.3.0 is its functional and visual reference. The first Windows x64 Preview is 0.5.3.

| Area | What you can do |
| --- | --- |
| Editor | Work in tabs with visual editing, Reading or Source. Use the formatting panel, outline, find and replace, bookmarks and the command palette. |
| Files and recovery | Open a folder, search its documents and compare external edits. Restore tabs and unsaved text after a crash. Auto-save is optional. |
| Appearance | Use English, Brazilian Portuguese or Spanish. Choose separate interface, document and code themes, and preview them before committing. |
| Logs | Filter by level, search within the result and export the filtered lines. |
| Output | Export PDF or HTML and use the Windows print dialog. Additional formats require Pandoc. |

## Screenshots

These screenshots show the 0.5.3 candidate in Brazilian Portuguese using fictional documents.

![Visual editor with tabs, outline and formatting panel](docs/images/preview-edicao.png)

![Reading mode with a bar chart rendered from inline Vega-Lite data](docs/images/preview-leitura.png)

![Log Analysis showing warning and error lines with stack traces](docs/images/preview-logs.png)

## Download and install

**0.5.3 Preview** is a manual download for Windows x64. The rebuilt Setup, portable EXE and portable ZIP were tested on Windows 11. Windows 10 compatibility is still unverified. See the [release notes](docs/RELEASE-NOTES.md) and [earlier Windows 11 test report](docs/HOMOLOGATION-0.5.3.md).

| Package | Use |
| --- | --- |
| Setup EXE | Install for your Windows account. Setup creates a Start menu shortcut, offers a language for a new profile and can register selected file types. Choose defaults in Windows Settings. |
| Portable ZIP | Extract it to a writable folder and open `MarkdownRust.exe`. The ZIP includes the third-party notices and license archive. |
| Portable EXE | Run the same executable directly. Download the separate license archive or find the notices in this repository. |

Compare each download's SHA-256 with `SHA256SUMS.txt` from the release. The Windows executables lack Authenticode signatures, so SmartScreen may show an unknown publisher warning. The production updater is disabled in this Preview. Download future versions manually. See the [Windows package guide](docs/WINDOWS-PACKAGE.md) and [update verification](docs/UPDATES.md).

## Limits

- UTF-32 is unsupported. The editor preserves the encoding, BOM and uniform LF or CRLF in supported files when it can write them safely. A file with mixed endings is normalized on save. See the [parity matrix](docs/PARITY.md) for document handling.
- On the page, raw HTML and Vega-Lite are supported in subsets. PlantUML requires an optional server. Remote images are off by default.
- The CSS importer converts colors to native themes. CSS layouts, fonts and spacing do not carry over.
- Live screen reader checks, complete parity and a real update between two versions are pending. See the [roadmap](ROADMAP.md) for their current status.

## Build and check

Use Rust 1.100 or later, the Visual Studio C++ tools and a Windows SDK.

```sh
sh cargo.sh build --release --locked
sh cargo.sh build --release --manifest-path tools/probe/Cargo.toml --target-dir target/probe
node tools/session.mjs
node tools/install-language.mjs
```

The graphical checks use a separate Windows desktop and disposable documents and profiles. The [Windows package guide](docs/WINDOWS-PACKAGE.md) describes how to build the local packages and verify them in an isolated Windows VM.

The source is available under the [MIT license](LICENSE). The [third-party notices](THIRD_PARTY_NOTICES.md) and [crate inventory](THIRD_PARTY_CRATES.txt) cover the included components.

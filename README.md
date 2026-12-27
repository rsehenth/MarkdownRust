<h1 align="center"><img src="assets/brand/logo.png" width="112" alt=""><br>Markdown Rust</h1>

<p align="center"><strong>A native Markdown editor for Windows x64, written in Rust.</strong><br>
Write in visual and source views, read formatted documents, and inspect logs in one workspace.</p>

<p align="center">
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="ROADMAP.md">Roadmap</a> ·
  <a href="docs/PARITY.md">Feature parity</a> ·
  <a href="docs/UPDATES.md">Updates and verification</a> ·
  <a href="LICENSE">MIT license</a>
</p>

![Visual editing with the document outline and formatting panel](docs/images/light.png)

## Overview

Markdown Rust is an independent application with its own Windows profile and update channel. Markdown Core 1.3.0 is its functional and visual reference. The project is preparing its first Windows preview.

| Area | What you can do |
| --- | --- |
| Editor | Work in tabs with visual editing, Reading or Source. Use the formatting panel, outline, find and replace, bookmarks and the command palette. |
| Files and recovery | Open a folder, search its documents and compare external edits. Restore tabs and unsaved text after a crash. Auto-save is optional. |
| Appearance | Use English, Brazilian Portuguese or Spanish. Choose separate interface, document and code themes, and preview them before committing. |
| Logs | Filter by level, search within the result and export the filtered lines. |
| Output | Export PDF or HTML and use the Windows print dialog. Additional formats require Pandoc. |

## Windows distribution

See the [Windows package guide](docs/WINDOWS-PACKAGE.md) for the candidate installer, portable ZIP, profile location and file associations. The installer asks for a language for new profiles. Choose default apps in Windows after registering the desired extensions. The production updater is disabled in the preview candidate.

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

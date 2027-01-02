<h1 align="center"><img src="assets/brand/logo.png" width="112" alt=""><br>Markdown Rust</h1>

<p align="center"><strong>A native Markdown editor and reader for Windows x64.</strong><br>
Edit technical documentation, read reports and filter logs in one app.</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#download">Download</a> ·
  <a href="#building-from-source">Building from source</a>
</p>

Markdown Rust is an open-source project written in Rust. It uses Markdown Core 1.3.0 as its functional and visual reference, and has its own profile and update channel.

**Version 0.5.6** is available. It is an early release, and parity with Markdown Core 1.3.0 is still in progress. [Release notes](https://github.com/rsehenth/MarkdownRust/releases/tag/v0.5.6) · [Changelog](CHANGELOG.md)

## Features

| Area | What you can do |
| --- | --- |
| Editing and reading | Switch between visual editing, source and Reading mode. Navigate with the outline or bookmarks. Use the formatting panel, the command palette and quick insertion of blocks and links. |
| Files and recovery | Work in tabs, open folders, search in files and compare changes made by another program. Recover tabs and unsaved text after an interruption. Manage files in the folder tree (new, rename, sort, Recycle Bin). Autosave is optional. Save As keeps the encoding and line endings of the document. Saving a file with mixed line endings asks before normalizing them. UTF-32 files are not supported. |
| Log analysis | Filter by level, search the lines and export the result. Lines keep their original numbers, and stack traces stay with their message. |
| Appearance | Use the interface in English, Brazilian Portuguese or Spanish. Adjust the scale, choose themes for the interface, document and code, and preview changes. Check spelling on the page with the Windows checker. Themes use a native format: importing a CSS theme takes its colors only and lists the ignored rules. |
| Documents and output | Read tables, task lists, formulas and diagrams (Mermaid, flowchart.js, js-sequence and a subset of Vega-Lite with local data). PlantUML uses an optional server, off by default. A safe subset of inline HTML is displayed. Print or export to PDF and HTML. With Pandoc installed, import documents (embedded images are not imported) and export to other formats. |

## Screenshots

Captured from version 0.5.6 with fictional documents and disposable profiles.

### Visual editing

Tabs, outline and formatting panel while editing a task list and a table.

![Light-theme editor with three tabs, an outline on the left and the formatting panel on the right](docs/images/preview-editing.png)

### Reading mode

Dark theme with a bar chart rendered from data embedded in Vega-Lite.

![Document in Reading mode showing a bar chart of tests per day](docs/images/preview-reading.png)

### Log analysis

`ERROR` and `WARN` filters active, with line numbers and error stack traces in view.

![Log analysis showing only errors and warnings, with the file's original line numbers](docs/images/preview-logs.png)

## Download

Get the Windows x64 packages from the [0.5.6 release page](https://github.com/rsehenth/MarkdownRust/releases/tag/v0.5.6).

| Package | Use |
| --- | --- |
| `markdown-rust-win-x64-0.5.6-setup.exe` | Installs for your Windows account and offers a desktop shortcut and file type registration. You choose the default app in Windows Settings. |
| `markdown-rust-win-x64-0.5.6-portable.zip` | Extract to a folder and open `MarkdownRust.exe`. The ZIP includes third-party notices and licenses. |
| `markdown-rust-win-x64-0.5.6-portable.exe` | Run it directly. Dependency licenses are in the separate `THIRD_PARTY_LICENSES.zip`. |

### Before you install

- **Platform:** Windows x64. The packages were tested on Windows 11. Windows 10 compatibility has not been verified.
- **Signature:** the executables have no Authenticode signature, so SmartScreen may warn about an unknown publisher. Check each file's SHA-256 against `SHA256SUMS.txt`.
- **Updates:** since 0.5.4, Preferences → Updates offers newer releases marked as stable that have a valid signature. Automatic checks are off by default. Pre-releases are not offered: download and install them yourself. From 0.5.3 Preview, every new version is installed by hand.

### Portable profile

The portable edition also uses `%APPDATA%\Markdown Rust` by default. To try it with a separate profile, start it from PowerShell with `--profile`:

```powershell
$testProfile = Join-Path $env:TEMP ('markdown-rust-test-' + [guid]::NewGuid().ToString('N'))
.\markdown-rust-win-x64-0.5.6-portable.exe --profile $testProfile
```

More: [Windows package guide](docs/WINDOWS-PACKAGE.md) · [Update verification](docs/UPDATES.md)

## Project status

The [roadmap](ROADMAP.md) and the [parity matrix against Markdown Core 1.3.0](docs/PARITY.md) show what is done and what is still open. Manual validation with NVDA and Narrator has not been done yet. The [0.5.6 homologation record](docs/HOMOLOGATION-0.5.6.md) lists what was tested and what is still open.

### Known limits

- Vega and Vega-Lite: only a subset with inline data is drawn; there are no transforms, layers or facets.
- PlantUML needs a server that you choose. Without one, the source is shown.
- Raw HTML: only a safe subset is displayed.
- Spelling works on the page in one language at a time, not in Source mode.
- Printing has not been tried on a real printer.

## Building from source

You need Git for Windows with Git Bash, Rust 1.100 or later for `x86_64-pc-windows-msvc`, the Visual Studio C++ tools and a Windows SDK. Node.js runs the repository checks. Packaging the installer uses NSIS 3.11.

```powershell
.\tools\build-windows.ps1
```

The executable is written to `target/x86_64-pc-windows-msvc/release/markdown-rust.exe`. The script calls `cargo.sh`, which uses the project cache in `.tools/cargo-home`. Set `MR_RUSTUP_HOME` if your Rust toolchain lives in a dedicated local folder. Packaging steps and isolated tests are in the [package guide](docs/WINDOWS-PACKAGE.md).

## License

Markdown Rust is released under the [MIT License](LICENSE). Reused components and their licenses are listed in the [third-party notices](THIRD_PARTY_NOTICES.md).

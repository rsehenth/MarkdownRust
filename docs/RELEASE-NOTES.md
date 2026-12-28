# Markdown Rust 0.5.3 Preview

This is the first public Windows x64 Preview of Markdown Rust, a native Markdown editor written in Rust. It includes visual and source editing, Reading mode, tabs, document recovery, log analysis, and PDF and HTML export.

## What changed

- Per-user Setup now offers English, Brazilian Portuguese and Spanish. New profiles use the selected language on the Welcome Board.
- Setup can register individual file types for Markdown Rust. Preferences shows the registration status and follows the app's interface language. Windows Default apps controls which application opens each file type.
- Setup and Uninstall use the Markdown Rust icon. The Welcome Board can be moved by its header, and themes can be previewed before saving. View and formatting buttons respond to ordinary mouse clicks.
- The portable ZIP packages the Windows x64 executable with third-party notices and licenses. A standalone EXE is also available.

## Windows x64 downloads

| File | Use |
| --- | --- |
| `markdown-rust-win-x64-0.5.3-setup.exe` | Install for your Windows account under `%LOCALAPPDATA%\Programs\Markdown Rust`. Setup creates a Start menu shortcut. |
| `markdown-rust-win-x64-0.5.3-portable.zip` | Extract the ZIP and run `MarkdownRust.exe`. |
| `markdown-rust-win-x64-0.5.3-portable.exe` | Run the standalone executable. The separate license archive contains dependency licenses. |
| `THIRD_PARTY_LICENSES.zip` | Third-party licenses and attribution. |
| `SHA256SUMS.txt` | Check SHA-256 for the four downloadable files above. |

The executables are unsigned. Windows SmartScreen may show an unknown publisher warning. The production updater is disabled for this Preview. Download and install future versions manually.

The packages were tested on Windows 11. Windows 10 compatibility is unverified. Raw HTML and Vega-Lite support cover subsets, and PlantUML uses an optional server. The editor supports uniform LF and CRLF line endings and normalizes mixed endings on save. UTF-32 is unsupported.

[Windows package guide](https://github.com/rsehenth/MarkdownRust/blob/v0.5.3/docs/WINDOWS-PACKAGE.md) · [Feature parity](https://github.com/rsehenth/MarkdownRust/blob/v0.5.3/docs/PARITY.md)

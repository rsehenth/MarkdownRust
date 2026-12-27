# Markdown Rust 0.5.3 Preview

Markdown Rust is a native Markdown editor for Windows x64. This candidate brings visual and source editing, reading, tabs, document recovery and log analysis to the first Windows package.

### What's New

- Choose English, Brazilian Portuguese or Spanish in Setup. New profiles use that language on the Welcome Board. An existing profile keeps its own choice.
- Register the file types you want in Setup or Preferences. Choose which app opens each type in Windows Default apps. Setup offers Markdown Rust as an option.
- The portable ZIP includes the x64 executable and its license notices.

### Improvements

- Move the Welcome Board by its header, preview themes before saving, and adjust the interface scale in Preferences.
- File association labels follow the app's three interface languages.

### Bug Fixes

- View and formatting controls respond to mouse presses in the title bar.
- Keyboard navigation reaches the update controls after the File associations page.

### Windows x64 downloads

| File | Use |
| --- | --- |
| `markdown-rust-win-x64-0.5.3-setup.exe` | Install for your Windows account. |
| `markdown-rust-win-x64-0.5.3-portable.zip` | Extract and run `MarkdownRust.exe`; includes notices and licenses. |
| `markdown-rust-win-x64-0.5.3-portable.exe` | Run the standalone executable. Download the accompanying `THIRD_PARTY_LICENSES.zip` for the dependency licenses. |

Compare the SHA-256 of each download with `SHA256SUMS.txt`. The executables lack Authenticode signatures, so Windows SmartScreen may display an unknown publisher warning.

### Preview limits

- This Preview is a manual download. The updater skips GitHub prereleases.
- Windows 11 has been tested. Windows 10 compatibility is unverified.
- UTF-32 is unsupported. Files with mixed line endings are normalized when saved.
- Raw HTML and Vega-Lite are supported in subsets. PlantUML requires an optional server.

See [the Windows package guide](https://github.com/rsehenth/MarkdownRust/blob/v0.5.3/docs/WINDOWS-PACKAGE.md) and [the feature parity matrix](https://github.com/rsehenth/MarkdownRust/blob/v0.5.3/docs/PARITY.md).

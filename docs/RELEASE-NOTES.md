# Markdown Rust 0.5.3 · Windows preview candidate

Markdown Rust is a native Markdown editor for Windows x64. This candidate brings visual and source editing, reading, tabs, document recovery and log analysis to the first Windows package.

### What's New

- Choose English, Brazilian Portuguese or Spanish in Setup. New profiles use that language on the Welcome Board. An existing profile keeps its own choice.
- Register the file types you want in Setup or Preferences. Choose which app opens each type in Windows Default apps. Setup offers Markdown Rust as an option.
- The portable ZIP includes the x64 executable and its license notices.

### Improvements and Bug Fixes

- The Welcome Board can be moved, themes can be previewed before saving, and the interface scale can be adjusted in Preferences.
- The view and formatting controls respond to mouse presses in the title bar.

### Preview limits

- The updater remains disabled in this build. A later version must be installed by hand.
- UTF-32 is unsupported. Files with mixed line endings are normalized when saved.
- Raw HTML and Vega-Lite are supported in subsets. PlantUML requires an optional server.

See [the Windows package guide](https://github.com/rsehenth/MarkdownRust/blob/v0.5.3/docs/WINDOWS-PACKAGE.md) and [the feature parity matrix](https://github.com/rsehenth/MarkdownRust/blob/v0.5.3/docs/PARITY.md).

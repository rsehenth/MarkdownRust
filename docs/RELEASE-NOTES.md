# Markdown Rust 0.5.6

## What's New

- Save As has a file type list with the supported extensions and All files. It starts at the extension of the current file.

## Improvements

- Save As adds the extension of the chosen type to a name typed without one, keeps an extension you typed, and asks before replacing the final file.
- Save As keeps the encoding, byte order mark and line endings of the document. An unedited file with mixed line endings is copied as it is; an edited one asks before they are normalized.
- Saving to an existing file now uses Windows file replacement. In tests on a local NTFS drive, the creation date, the hidden attribute and an alternate data stream survived. Permissions, other attributes, network drives and hard links were not tested.
- Less memory in two cases, measured against 0.5.5 on the same computer. After opening a log made of a single line of about 3 MB, private memory went from about 131 MiB to 35 MiB. During a folder search for one letter in a 100,000-line log, its sampled peak went from about 156 MiB to 23 MiB. The other documents and logs measured used about the same memory as before.
- Log Analysis draws the first 8 KiB of a very long line. Search, filters and export still use the whole line.

## Bug Fixes

- Moving down or pressing Enter in a table with accented or other non-ASCII text no longer closes the program.
- In Source mode, typing with Find open no longer replaces an earlier match, and typing a search no longer skips the first one.
- Autosave no longer changes mixed line endings. A file that needs your decision, including one whose encoding cannot hold a new character, stays unsaved and a message says why.
- Canceling Save As at the line ending question leaves the tab with its old name. A draft saved without an extension stays Markdown.
- After another program changes an open file that had no unsaved edits, Undo brought back the earlier text in the cases tested. When the change cannot be applied in place, the editor is still rebuilt and that history is lost.
- Opening a folder from the command line restores the active tab of the session. The same file written with another letter case no longer opens twice.
- A theme file in the profile that is not a JSON object no longer stops the program from starting.
- In Log Analysis, Go to Line scrolls to the line, and a log that grows keeps the current view.
- The invalid regular expression message shows the pattern, and the plus and minus buttons have correct screen reader names.

## Downloads

| File | Use |
| --- | --- |
| `markdown-rust-win-x64-0.5.6-setup.exe` | Install for your Windows account. Setup creates a Start menu shortcut and offers a desktop shortcut and file type registration. |
| `markdown-rust-win-x64-0.5.6-portable.zip` | Extract to a writable folder and run `MarkdownRust.exe`. Third-party notices and licenses are included. |
| `markdown-rust-win-x64-0.5.6-portable.exe` | Run the standalone executable directly. |
| `THIRD_PARTY_LICENSES.zip` | Third-party licenses and attribution for the standalone download. |
| `BUILD.txt` | Source commit and Cargo build profile. |
| `markdown-rust-update.json` | Update metadata for Setup and the standalone EXE. A detached signature is required for authenticated delivery. |
| `markdown-rust-update.json.sig` | Detached signature used to verify the update manifest. |
| `SHA256SUMS.txt` | SHA-256 checksums for the listed files. |

## Before you install

- Windows x64. Tested on Windows 11. Windows 10 compatibility is unverified.
- **Preferences → Updates in 0.5.4 and 0.5.5 offers this version.** 0.5.3 and earlier need a manual download. Parity with Markdown Core 1.3.0 is still in progress.
- The executables have no Authenticode signature. Windows SmartScreen may warn about an unknown publisher. Compare each download with `SHA256SUMS.txt`.
- For this version, installing, reinstalling, uninstalling, file associations and updating an installed copy have not been tried on a separate Windows system, and no complete update through GitHub had been tried when it was released. Before installing or updating, copy your important documents and `%APPDATA%\Markdown Rust` to another place. In one test with the portable EXE, a profile made by 0.5.5 kept its session and settings in 0.5.6.
- When Windows file replacement fails during a save, the new file is renamed over the old one. This path was not tested and can lose the creation date, attributes, permissions and alternate data streams.
- Setup installs under `%LOCALAPPDATA%\Programs\Markdown Rust`. Choose the default app for registered file types in Windows Settings.

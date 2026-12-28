# Markdown Rust 0.5.5

## What's New

- Setup can create a desktop shortcut. The option on its last page starts unchecked.
- The Open dialog starts with the supported files and has filters for Markdown, plain text, logs, configuration files and all files.

## Improvements

- Preferences → General sets the interface scale with a slider, from 50% to 150% in steps of 5%, in place of a short list. It works with the mouse and the keyboard.
- Select several types in Preferences → File associations and apply them together. Windows Settings opens at the page where you confirm the default app, and Preferences shows the state that Windows reports.
- Reinstalling and updating keep the hotkey, icon and options you gave to a Markdown Rust shortcut.

## Bug Fixes

- Setup and Uninstall no longer replace or delete a Start menu shortcut named Markdown Rust that opens another program.

## Downloads

| File | Use |
| --- | --- |
| `markdown-rust-win-x64-0.5.5-setup.exe` | Install for your Windows account. Setup creates a Start menu shortcut and offers a desktop shortcut and file type registration. |
| `markdown-rust-win-x64-0.5.5-portable.zip` | Extract to a writable folder and run `MarkdownRust.exe`. Third-party notices and licenses are included. |
| `markdown-rust-win-x64-0.5.5-portable.exe` | Run the standalone executable directly. |
| `THIRD_PARTY_LICENSES.zip` | Third-party licenses and attribution for the standalone download. |
| `BUILD.txt` | Source commit and Cargo build profile. |
| `markdown-rust-update.json` | Update metadata for Setup and the standalone EXE. A detached signature is required for authenticated delivery. |
| `markdown-rust-update.json.sig` | Detached signature used to verify the update manifest. |
| `SHA256SUMS.txt` | SHA-256 checksums for the listed files. |

## Before you install

- Windows x64. Tested on Windows 11. Windows 10 compatibility is unverified.
- The executables have no Authenticode signature. Windows SmartScreen may warn about an unknown publisher. Compare each download with `SHA256SUMS.txt`.
- From 0.5.3 Preview, install this version manually. From 0.5.4, Preferences → Updates offers only releases marked as stable on GitHub that have a valid manifest signature. If it does not offer this version, install it manually.
- The hand-over from the updater to Setup was tested with a simulated installer. If an update does not finish, run Setup from this page. Your profile and documents are kept.
- Setup installs under `%LOCALAPPDATA%\Programs\Markdown Rust`. Choose the default app for registered file types in Windows Settings.

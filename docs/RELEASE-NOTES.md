# Markdown Rust 0.5.4 Preview

## Security

- Markdown Rust now verifies manifests for future stable updates using its own public key. The updater checks the detached manifest signature before trusting its metadata, then checks the downloaded package's size and SHA-256. Automatic update checks remain opt-in.

## Downloads

| File | Use |
| --- | --- |
| `markdown-rust-win-x64-0.5.4-setup.exe` | Install for your Windows account. Setup creates a Start menu shortcut and offers optional file type registration. |
| `markdown-rust-win-x64-0.5.4-portable.zip` | Extract to a writable folder and run `MarkdownRust.exe`. Third-party notices and licenses are included. |
| `markdown-rust-win-x64-0.5.4-portable.exe` | Run the standalone executable directly. |
| `THIRD_PARTY_LICENSES.zip` | Third-party licenses and attribution for the standalone download. |
| `BUILD.txt` | Source commit and Cargo build profile. |
| `markdown-rust-update.json` | Update metadata for Setup and the standalone EXE. A detached signature is required for authenticated delivery. |
| `markdown-rust-update.json.sig` | Detached signature used to verify the update manifest. |
| `SHA256SUMS.txt` | SHA-256 checksums for the listed files. |

## Before you install

- Windows x64. The updater was tested on Windows 11. Windows 10 compatibility is unverified.
- If you use 0.5.3 Preview, you must install 0.5.4 Preview manually. When automatic checks are enabled, 0.5.4 will only offer newer releases published as stable on GitHub with a valid manifest signature.
- The executables have no Authenticode signature. Windows SmartScreen may warn about an unknown publisher. Compare each download with `SHA256SUMS.txt`.
- Setup installs under `%LOCALAPPDATA%\Programs\Markdown Rust`. Choose the default app for registered file types in Windows Settings.

# Windows x64 package

The 0.5.3 candidate includes a per-user NSIS installer, an x64 portable EXE, and a ZIP with that same executable and its notices. NSIS uses a 32-bit bootstrapper to deliver the x64 payload. Setup installs under `%LOCALAPPDATA%\Programs\Markdown Rust` and adds a Start menu shortcut. The program's data lives in `%APPDATA%\Markdown Rust`. Use `--profile <folder>` for a separate profile. Uninstall removes the program, shortcuts and its registrations. It keeps the profile and documents.

## Language and file types

Setup starts with a language choice in English, Brazilian Portuguese and Spanish. The chosen code is written beside the executable on a new installation. The app reads that code before initializing the Welcome Board for a new profile and stores the language in Preferences. Profiles with settings, a session or a Welcome Board record keep their language behavior. A manual reinstall can use a different language in Setup. It preserves the existing language seed and the user's current app setting. An updater handoff uses the stored Setup language.

The first interactive setup checks `.md`. The other options are `.markdown`, `.mdown`, `.mkd`, `.mkdn`, `.txt`, `.text`, `.log`, `.ini`, `.cfg` and `.conf`. Clearing every box installs with no new registration. Manual reinstall starts the checkboxes clear and can add more types. Existing registrations are kept. Silent setup and updater handoff add no file types.

Setup and Preferences register Markdown Rust as a candidate for selected types and point Windows to the embedded document icon. In **Settings → Apps → Default apps**, choose Markdown Rust for each desired extension. **Preferences → File associations** reports whether each type is registered and detects the effective Windows default. It refreshes on returning to the window. The portable build can open files without registration.

## Build

Use a clean checkout on Windows with Git for Windows, Rust 1.100 or later, the Visual Studio C++ tools, a Windows SDK, Node.js and NSIS 3.11. Verify the toolchain with `./cargo.sh -Vv` from Git Bash. Build for x64 with remapped source paths and a static C runtime, then package the matching PE from that checkout.

```powershell
.\tools\build-windows.ps1
.\tools\package-windows.ps1 -App .\target\x86_64-pc-windows-msvc\release\markdown-rust.exe -MakeNsis 'C:\Tools\nsis-3.11\makensis.exe' -Output .\results\windows-package
```

The output includes a build record, SHA-256 checksums and an unsigned canonical manifest. Compare the hash of any downloaded asset with its entry in `SHA256SUMS.txt` using `Get-FileHash -Algorithm SHA256 -LiteralPath <file>`. The updater contract names the raw portable EXE and installer. The ZIP is for manual use. See [update signing](UPDATES.md#owner-custody-and-production-signing) for owner custody.

## Isolated verification

The owner confirmed part of this list on another computer: see the [0.5.3 homologation](HOMOLOGATION-0.5.3.md).

Run setup in a disposable x64 Windows VM or Windows Sandbox with a read-only package mapping. Use a fresh snapshot for each scenario.

1. Choose each Setup language and confirm that Setup and the first Welcome Board match. Change the app's language in Preferences. Reinstall with a different Setup language and confirm that Preferences keeps its choice.
2. Check the default selection on a fresh install. Clear `.md` and install with every box empty. Confirm Preferences shows no types registered and the previous default apps still open the test documents.
3. Select individual types such as `.mdown`, `.txt` and `.conf`. Check that only those types are registered. Before confirming in Windows, verify that the previous defaults remain. Confirm one type in Windows, then check Explorer, the document icon, file opening and the reported state in Preferences. Add another extension in Preferences and confirm it separately.
4. Run the installer with `--updated` while the app is closing. Verify that the app and installation marker change and the language, registration and profile stay. Uninstall and confirm that other apps' registrations, the profile and the invented documents remain.

The app's profile handling and simulated setup state can be tested through `tools/install-language.mjs` and `tools/guide.mjs`. The separate desktop used by the graphical probe protects focus and input. It does not isolate Windows installation or registry state.

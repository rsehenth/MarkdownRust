# Changelog

## 0.5.3 · Windows preview candidate

### What's New

- Per-user Windows x64 setup and a portable package with license files.
- Setup offers English, Brazilian Portuguese and Spanish. A new profile uses that choice on the Welcome Board. Existing profiles keep their language.
- Setup can register individual file types. In Preferences → File associations, add more types and see whether Markdown Rust is the current default. Choose defaults in Windows Settings.

### Improvements

- In-app file association labels follow the language set in Preferences.
- The installer and portable ZIP include the dependency license archive. The Windows executable links the C runtime statically.

### Bug Fixes

- The Updates page stays reachable by keyboard after adding the File associations page.

### Release status

- The owner tested installation, removal, the portable copies and file associations on Windows 11 using an earlier 0.5.3 build. See the [0.5.3 test report](docs/HOMOLOGATION-0.5.3.md).
- Production updates remain disabled until the Markdown Rust signing identity is approved.

## 0.5.2 · Internal homologation

### Improvements

- Move the Welcome Board by dragging its header. Preview themes with the mouse or keyboard before saving a choice.
- Set the interface scale in Preferences. Use the reset button or Ctrl+Alt+0 to return to 100%.
- Use the context menu on a file or heading. File removal and section deletion ask for confirmation.

### Bug Fixes

- View controls and the formatting panel respond to ordinary mouse presses. Mode changes preserve selection and compatible undo history.

See the [0.5.2 test report](docs/HOMOLOGATION-0.5.2.md).

## 0.5.1 · Internal homologation

### What's New

- Welcome Board for new profiles and version news for existing profiles.
- Update checks, verification and download tested against simulated releases. The production channel is disabled.

### Bug Fixes

- Title bar buttons answer when no document has focus. Preferences and other overlays keep keyboard input out of the open document.

See the [0.5.1 test report](docs/UPDATE-0.5.1.md).

## 0.5.0 · Internal homologation

- Folder browser, search in files, watched documents and external change comparison.
- PDF and HTML export options, optional Pandoc and Windows spell checking, and color import from Markdown Core themes.

See the [stage 5 report](docs/STAGE-05.md) and the [roadmap](ROADMAP.md) for earlier development milestones.

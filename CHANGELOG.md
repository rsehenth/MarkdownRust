# Changelog

## 0.5.6 - Preview

### What's New

- Save As has a file type list with the supported extensions and All files. It starts at the extension of the current file.

### Improvements

- Save As adds the extension of the chosen type to a name typed without one, keeps an extension you typed, and asks before replacing the final file.
- Save As keeps the encoding, byte order mark and line endings of the document. An unedited file with mixed line endings is copied as it is; an edited one asks before they are normalized.
- Saving to an existing file now uses Windows file replacement. In tests on a local NTFS drive, the creation date, the hidden attribute and an alternate data stream survived. Permissions, other attributes, network drives and hard links were not tested.
- Less memory in two cases, measured against 0.5.5 on the same computer. After opening a log made of a single line of about 3 MB, private memory went from about 131 MiB to 35 MiB. During a folder search for one letter in a 100,000-line log, its sampled peak went from about 156 MiB to 23 MiB. The other documents and logs measured used about the same memory as before.
- Log Analysis draws the first 8 KiB of a very long line. Search, filters and export still use the whole line.

### Bug Fixes

- Moving down or pressing Enter in a table with accented or other non-ASCII text no longer closes the program.
- In Source mode, typing with Find open no longer replaces an earlier match, and typing a search no longer skips the first one.
- Autosave no longer changes mixed line endings. A file that needs your decision, including one whose encoding cannot hold a new character, stays unsaved and a message says why.
- Canceling Save As at the line ending question leaves the tab with its old name. A draft saved without an extension stays Markdown.
- After another program changes an open file that had no unsaved edits, Undo brought back the earlier text in the cases tested. When the change cannot be applied in place, the editor is still rebuilt and that history is lost.
- Opening a folder from the command line restores the active tab of the session. The same file written with another letter case no longer opens twice.
- A theme file in the profile that is not a JSON object no longer stops the program from starting.
- In Log Analysis, Go to Line scrolls to the line, and a log that grows keeps the current view.
- The invalid regular expression message shows the pattern, and the plus and minus buttons have correct screen reader names.

## 0.5.5

### What's New

- Setup can create a desktop shortcut. The option on its last page starts unchecked.
- The Open dialog starts with the supported files and has filters for Markdown, plain text, logs, configuration files and all files.

### Improvements

- Preferences → General sets the interface scale with a slider, from 50% to 150% in steps of 5%, in place of a short list. It works with the mouse and the keyboard.
- Select several types in Preferences → File associations and apply them together. Windows Settings opens at the page where you confirm the default app, and Preferences shows the state that Windows reports.
- Reinstalling and updating keep the hotkey, icon and options you gave to a Markdown Rust shortcut.

### Bug Fixes

- Setup and Uninstall no longer replace or delete a Start menu shortcut named Markdown Rust that opens another program.

## 0.5.4

### Security

- Markdown Rust verifies manifests for future stable updates using its own public key, then checks the package size and SHA-256. Install 0.5.4 manually when upgrading from 0.5.3 Preview.

## 0.5.3 - Preview

### What's New

- Per-user Windows x64 Setup and portable packages with license files.
- Setup offers English, Brazilian Portuguese and Spanish. A new profile uses that choice on the Welcome Board. Existing profiles keep their language.
- Setup can register individual file types. In Preferences → File associations, add more types and see whether Markdown Rust is the current default. Choose defaults in Windows Settings.

### Improvements

- In-app file association labels follow the language set in Preferences.
- Setup and Uninstall use the Markdown Rust icon.
- The installer and portable ZIP include the dependency license archive. The Windows executable links the C runtime statically.

### Security

- The executables have no Authenticode signature, and the production updater is disabled. See the [release page](https://github.com/rsehenth/MarkdownRust/releases/tag/v0.5.3).

## 0.5.2 - Internal homologation

### Improvements

- Move the Welcome Board by dragging its header. Preview themes with the mouse or keyboard before saving a choice.
- Set the interface scale in Preferences. Use the reset button or Ctrl+Alt+0 to return to 100%.
- Use the context menu on a file or heading. File removal and section deletion ask for confirmation.

### Bug Fixes

- View controls and the formatting panel respond to ordinary mouse presses. Mode changes preserve selection and compatible undo history.

See the [0.5.2 test report](docs/HOMOLOGATION-0.5.2.md).

## 0.5.1 - Internal homologation

### What's New

- Welcome Board for new profiles and version news for existing profiles.
- Update checks, verification and download tested against simulated releases. The production channel is disabled.

### Bug Fixes

- Title bar buttons answer when no document has focus. Preferences and other overlays keep keyboard input out of the open document.

See the [0.5.1 test report](docs/UPDATE-0.5.1.md).

## 0.5.0 - Internal homologation

### What's New

- Folder browser, search in files, watched documents and external change comparison.
- PDF and HTML export options, optional Pandoc and Windows spell checking, and color import from Markdown Core themes.

See the [stage 5 report](docs/STAGE-05.md) and the [roadmap](ROADMAP.md) for earlier development milestones.

# Install and UI improvements report

Branch: `feat/install-and-ui-improvements` (branched from `origin/main` at `6cf44dd`). Local branch `main` (`37b5da7`), all other branches, worktrees, and untracked files (`.claude/`) were preserved untouched.

Reference Windows environment: Windows 11 Pro 26H2 (`CurrentBuild = 26300`, `UBR = 10253`). Note: `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProductName` still reports `"Windows 10 Pro"` on Windows 11.

## Summary of changes

### 1. Installer desktop shortcut (`installer/setup.nsi`, `src/associations.rs`, `src/main.rs`)

- Added an **unchecked** `"Create desktop shortcut"` checkbox on the NSIS Finish page (`MUI_FINISHPAGE_RUN` + `MUI_FINISHPAGE_RUN_NOTCHECKED`), localized in English, Brazilian Portuguese (`"Criar atalho na área de trabalho"`), and Spanish (`"Crear acceso directo en el escritorio"`).
- Uses the official name (`Markdown Rust.lnk`) and official executable icon (`MarkdownRust.exe,0`).
- Added `MarkdownRust.exe --shortcut-owned <lnk_path> <exe_path>` backed by COM `IShellLinkW` + `IPersistFile` (`src/associations.rs`), returning:
  - `0`: shortcut exists and points to the expected executable (owned).
  - `1`: shortcut does not exist (missing).
  - `2`: shortcut exists and points elsewhere, or could not be verified (foreign — fail-safe).
- Lifecycle behavior:
  - **Fresh install / reinstall:** Creates `$DESKTOP\Markdown Rust.lnk` only when the user checks the box and there is none (`1`). An owned shortcut (`0`) already points to the program and stays as the person left it, with its hotkey, icon and options. For a foreign shortcut (`2`), or any answer other than `0` and `1`, Setup leaves the file untouched and displays a localized warning (`DesktopConflict`). The same ownership check guards `$SMPROGRAMS\Markdown Rust.lnk` (`StartMenuConflict`).
  - **Upgrade (`--updated`):** Hides the Finish page desktop-shortcut checkbox and does not write the Desktop shortcut.
  - **Uninstall:** Checks ownership of both shortcuts, then deletes `MarkdownRust.exe`, trying for about two seconds. If the program is still there, it is open: Uninstall says so and removes nothing. Only then it deletes the **owned** shortcuts (`0`). If `MarkdownRust.exe` is already absent (partial install), uninstall still removes registry entries and files without touching unverified shortcuts.

### 2. File associations (`src/associations.rs`, `src/modals.rs`, `src/workspace.rs`, `src/commands.rs`, `installer/setup.nsi`, `assets/locales/app.json`)

Official Windows 11 Build 26300 investigation:

| Capability | Status | Mechanism |
| --- | --- | --- |
| Register per-user ProgID, official app icon, official document icon (`-2`), `OpenWithProgids`, `Capabilities`, `RegisteredApplications`, `SHChangeNotify` | Automated | `HKCU\Software\Classes\MarkdownRust.Document`, `HKCU\Software\MarkdownRust\Capabilities`, `HKCU\Software\RegisteredApplications` (selected extensions only) |
| Query real effective default app | Automated | `AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_PROGID, ...)` |
| Deep-link straight to Markdown Rust's page in Windows Settings | Automated | `ms-settings:defaultapps?registeredAppUser=Markdown%20Rust` (official Windows 11 21H2/22H2 Apr 2023+ URI; falls back to `ms-settings:defaultapps` when unregistered) |
| Change protected `UserChoice` / `UserChoiceLatest` silently | Blocked by Windows | `IApplicationAssociationRegistration::SetAppAsDefault` returns `E_ACCESSDENIED`; `SHOpenWithDialog` registration flags are ignored; `IApplicationAssociationRegistrationUI::LaunchAdvancedAssociationUI` redirects to Settings. None of these protections are bypassed. |

Improvements made:

- Added `Capabilities\ApplicationIcon = "<exe>",0` alongside the existing embedded document icon (`DefaultIcon = "<exe>",-2`).
- Replaced per-row immediate registration buttons in **Preferences → File associations** with checkbox selection for unregistered extensions + an explicit **Apply selected** confirm button (`Command::ApplyFileTypes`) + **Open Windows default apps** (`Command::OpenDefaultApps`) + **Refresh status** (`Command::RefreshFileTypes`).
- When the user confirms selected extensions in Preferences and Windows requires confirmation (`State::Listed`), Markdown Rust displays a clear inline notice and opens Windows 11's per-app Default apps page (`ms-settings:defaultapps?registeredAppUser=Markdown%20Rust`).
- Never claims an extension is the default until `AssocQueryStringW` confirms it (`State::Default`).
- In the portable build (`State::Unavailable`), hides the empty checkbox gutter and disables **Apply selected**.
- Installer keeps `.md` checked initially on fresh install (all boxes can be unchecked) and leaves checkboxes clear on reinstall without disturbing existing registrations. Its Finish page button now deep-links to `ms-settings:defaultapps?registeredAppUser=Markdown%20Rust`.

### 3. UI scale slider (`src/scale.rs`, `src/modals.rs`, `src/workspace.rs`, `assets/locales/app.json`)

- Replaced the 9-value dropdown with a `gpui_component::slider::Slider` spanning **50% to 150%** in **5% steps** (`MIN_SCALE = 50`, `MAX_SCALE = 150`, `SCALE_STEP = 5`, `normalize_scale`).
- Supports mouse drag/click and keyboard navigation (arrow keys, Page Up/Down, Home/End, `Role::Slider`).
- Shows the live percentage readout while dragging (`scale_preview`) and commits/persists `settings.scale` on release/key change.
- Preserves existing `Ctrl+Alt+0` shortcut (`Command::ResetScale`) and Preferences header reset button, and adds an inline `100%` reset button beside the readout.
- Stacked the slider row vertically in **Preferences → General** and added `.max_h_full()` on the Preferences container so the label, description, slider, readout, header reset button, and inline `100%` button remain reachable across tested scales and narrow windows.
- Updated `app.prefs.scaleDesc` (`en`, `pt`, `es`) to clearly distinguish UI scale (multiplies Windows display scaling) from document font settings and PDF/HTML exports.

### 4. Native "Open file" dialog filter (`src/open_dialog.rs`, `src/workspace.rs`, `Cargo.toml`, `assets/locales/app.json`)

- Added `src/open_dialog.rs` using Win32 `IFileOpenDialog` + `COMDLG_FILTERSPEC` on an STA thread with the active window `HWND` as owner, the default options of Windows plus `FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM`, and `CoTaskMemFree` cleanup.
- Enabled `Win32_UI_Shell_Common` in `Cargo.toml` (existing `windows = "0.62.2"` crate, zero new dependencies).
- Filters are generated directly from `document::EXTENSIONS` (single source of truth):
  1. **Supported files** (selected by default via `SetFileTypeIndex(1)`): `*.md;*.markdown;*.mdown;*.mkd;*.mkdn;*.txt;*.text;*.log;*.ini;*.cfg;*.conf`
  2. **Markdown files**: `*.md;*.markdown;*.mdown;*.mkd;*.mkdn`
  3. **Plain text files**: `*.txt;*.text`
  4. **Log files**: `*.log`
  5. **Configuration files**: `*.ini;*.cfg;*.conf`
  6. **All files**: `*.*`
- Preserves folder navigation, multi-select, and cancel behavior (`ERROR_CANCELLED` returns `Ok(None)`). Only one dialog opens at a time, also while `Ctrl+O` is held.

## Audit of 2026-12-28

A review of `9bc0fe5` and `40ca258` found these defects. All are fixed in `6f99fb2`.

| Defect | Effect | Fix |
| --- | --- | --- |
| Uninstall renamed the program to learn whether it was open. Windows allows renaming a running program and refuses only its deletion | Uninstall went on with the program open, removed shortcuts, registry entries and files, and left `MarkdownRust.removing.exe` behind | The program is deleted first; if that fails, nothing else is removed |
| Only the exact answer `2` protected a shortcut | If the check crashed or ended with another code, Setup could overwrite a shortcut of another program | Any answer other than `0` or `1` counts as foreign |
| A file that could not be read counted as missing | Same risk | Only a certain "not found" counts as missing |
| Reinstalling or updating wrote owned shortcuts again | The hotkey, options and icon chosen by the person were lost | Owned shortcuts are left alone |
| Repeated `Ctrl+O` opened several Open dialogs, one over another | Confusing focus and repeated files | One dialog at a time |
| The Open dialog replaced the default options of Windows | The program could keep the opened folder in use | The default options are kept |
| "Registered — waiting…" used the primary color as text | Contrast below 4.5:1 in 15 of 33 themes, 2.02:1 at worst | The text color of the page |
| The error of a failed registration stayed after Refresh; the slider thumb touched "150%"; Setup wrote a `DesktopShortcut` value that nothing read | Minor | Fixed |

Known and not changed:

- When the person picks the program through **Open with → Choose an app on your PC**, Windows records `Applications\MarkdownRust.exe`. Preferences then keeps saying that the type waits for confirmation, although files open in Markdown Rust.
- Secondary text and links on the Preferences surface are below 4.5:1 in some themes (muted text in 15 of 33, 3.96:1 at worst; links in 14 of 33, 3.21:1 at worst). This predates these improvements and concerns the whole window.

## Verification

Everything ran with invented documents and disposable profiles, on the separate desktop of the probe. The clipboard, the installation, the shortcuts and the associations of the owner were not used.

| Check | Result |
| --- | --- |
| Unit tests (`cargo test --bin markdown-rust`) | 84 passed, 4 ignored by default (one of them runs in the next line) |
| `only_the_chosen_types_are_registered_and_the_others_stay`, alone, in a **private registry** loaded from a temporary file | Passed: only the chosen extensions are registered, `UserChoice` and the defaults of the other programs stay, and the link to Windows Settings changes only after registration |
| `node tools/homologation.mjs` | 21 of 21 |
| &nbsp;&nbsp;`scale-choose` | Uses the slider instead of the removed list and keeps every earlier check |
| &nbsp;&nbsp;`scale-drag`, `scale-keys`, `scale-keys-narrow`, `scale-maximized` | Mouse and keyboard, 50%, 150%, back to 100%, at 1280×840 and 640×720 |
| &nbsp;&nbsp;`open-dialog` | The **real Windows dialog**: supported files at first, All files, several files, cancel, one dialog at a time |
| `node tools/installer.mjs <makensis.exe>` | 15 of 15. **A simulation**: it compiles only the shortcut and removal lines of `setup.nsi`, with test folders in place of the Desktop, the Start menu and the installation. It is not an installation |
| `node tools/session.mjs` | 8 runs as expected |
| `node tools/updates.mjs` | 31 of 31, see [Updates](UPDATES.md#laboratory-verification) |
| `node tools/shots.mjs`: `prefs-dark`, `prefs-50`, `prefs-150`, `prefs-pt`, `associations-dark`, `associations-narrow`, `prefs-updates` | Taken from the fixed build; the scale and narrow association pages were inspected |
| The three suites above (homologation, session, updates) again on the `release` executable of `339eaad` | Same results |
| `node tools/versus.mjs` | No regression, see [Performance](#performance) |

### Performance

Published 0.5.4 → `release` build of `339eaad`. Medians of three alternating pairs, lowest and highest in parentheses. All differences are inside the variation between runs or below 2 MiB.

| Document | Ready (ms) | Memory at rest (MiB) | Memory in use (MiB) | Key (ms) | p95 (ms) |
| --- | --- | --- | --- | --- | --- |
| `small.md` | 292 (289-321) → 304 (286-351) | 34.2 → 33.9 | 34.6 → 34.0 | 3.8 (3.6-6.4) → 4.3 (3.4-11.5) | 16.9 → 17.0 |
| `large.md` | 570 (566-577) → 554 (547-592) | 64.6 → 66.3 | 68.5 → 69.7 | 22.2 (19.8-24.8) → 22.8 (13.4-23.8) | 16.9 → 17.0 |
| `log-10k.log` | 287 (282-292) → 278 (277-278) | 28.6 → 28.6 | 29.5 → 29.2 | 11.7 (11.1-11.7) → 10.7 (9.4-13.1) | 17.3 → 17.4 |
| `log-100k.log` | 331 (313-334) → 323 (323-323) | 49.4 → 49.3 | 48.8 → 48.8 | 14.3 (13.6-17.2) → 12.2 (8.9-13.1) | 17.2 → 17.4 |

## Not tested / limitations

This computer has no isolated Windows: Windows Sandbox and Hyper-V are not available and Docker is set to Linux containers. These remain open and need a disposable Windows:

- **Setup was not executed.** Installation, reinstallation, `--updated`, uninstallation, the shortcuts on a real Desktop, the Recycle Bin and SmartScreen.
- **Preferences → File associations of an installed copy:** Apply selected, the page of Windows Settings that opens, the confirmation of one type, the reported state afterwards and the document icon in Explorer. Only the portable state of this page was seen in the window.
- A screen reader was not used on the slider. Its role, keys and focus were tested.
- `cargo clippy` is not installed in the local toolchain.

Options: turn on Windows Sandbox (Windows 11 Pro has it, needs administrator rights and a restart), use a virtual machine with a snapshot, or another computer. The steps are in the [Windows package guide](WINDOWS-PACKAGE.md#isolated-verification).

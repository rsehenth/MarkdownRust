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
  - **Fresh install / reinstall:** Creates/refreshes `$DESKTOP\Markdown Rust.lnk` only when the user checks the box and the shortcut is missing or owned (`0`/`1`). If a foreign shortcut exists (`2`), leaves it untouched and displays a localized warning (`DesktopConflict`). The same ownership check guards `$SMPROGRAMS\Markdown Rust.lnk` (`StartMenuConflict`).
  - **Upgrade (`--updated`):** Hides the Finish page desktop-shortcut checkbox and silently refreshes `$DESKTOP\Markdown Rust.lnk` only if it already exists and is owned (`0`).
  - **Uninstall:** Atomically renames `MarkdownRust.exe` to `MarkdownRust.removing.exe` to verify the app is not running, checks ownership of both `$DESKTOP\Markdown Rust.lnk` and `$SMPROGRAMS\Markdown Rust.lnk`, deletes **only** owned shortcuts (`0`), and cleans up `MarkdownRust.removing.exe`. If `MarkdownRust.exe` is already absent (partial install), uninstall still removes registry entries and files without touching unverified shortcuts.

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

- Added `src/open_dialog.rs` using Win32 `IFileOpenDialog` + `COMDLG_FILTERSPEC` on an STA thread with the active window `HWND` as owner, `FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM`, and `CoTaskMemFree` cleanup.
- Enabled `Win32_UI_Shell_Common` in `Cargo.toml` (existing `windows = "0.62.2"` crate, zero new dependencies).
- Filters are generated directly from `document::EXTENSIONS` (single source of truth):
  1. **Supported files** (selected by default via `SetFileTypeIndex(1)`): `*.md;*.markdown;*.mdown;*.mkd;*.mkdn;*.txt;*.text;*.log;*.ini;*.cfg;*.conf`
  2. **Markdown files**: `*.md;*.markdown;*.mdown;*.mkd;*.mkdn`
  3. **Plain text files**: `*.txt;*.text`
  4. **Log files**: `*.log`
  5. **Configuration files**: `*.ini;*.cfg;*.conf`
  6. **All files**: `*.*`
- Preserves folder navigation, multi-select, and cancel behavior (`ERROR_CANCELLED` returns `Ok(None)`).

## Verification

| Check | Result |
| --- | --- |
| `cargo test --bin markdown-rust -- associations::tests open_dialog::tests scale::tests settings::tests i18n::tests` | **11 passed, 0 failed** (including `every_text_is_translated` for `en`, `pt`, `es`) |
| `cargo build --profile fast --bin markdown-rust --locked` | Passed (0 warnings, 0 errors) |
| `makensis.exe /WX /V3 installer/setup.nsi` (NSIS 3.11, compiled to scratch path, **never executed**) | Passed (0 warnings, 0 errors) |
| `MarkdownRust.exe --shortcut-owned` against real disposable `.lnk` files in scratch folder | Passed (`owned=0`, `missing=1`, `foreign=2`, `corrupt=2`) |
| `node tools/shots.mjs` on private desktop with disposable profiles | Captured and visually inspected `prefs`, `prefs-dark`, `prefs-50`, `prefs-150`, `prefs-pt`, `associations`, `associations-dark`, `associations-narrow`. Caught and fixed narrow-width slider label wrapping and portable-mode gutter alignment. |

## Not tested / limitations

- **Setup was not executed** on the owner's account to avoid modifying the real installation, registry, Start menu, Desktop, or default apps. End-to-end install, reinstall, `--updated` upgrade, uninstall, desktop shortcut conflict warning, and Windows Settings confirmation must be tested in an isolated Windows VM or Windows Sandbox.
- **Installed-mode Preferences → File associations** (checking boxes, clicking **Apply selected**, verifying `ms-settings:defaultapps?registeredAppUser=Markdown%20Rust` deep-link, confirming one type in Windows Settings, and verifying document icon in Explorer) was not run on the live host for the same safety reason.
- **Interactive native "Open file" dialog** (visual check of filter dropdown, folder navigation, and Cancel button) was not driven by the automated probe, which cannot drive native Windows file dialogs.
- **`cargo clippy`** is not installed in the local toolchain (`error: no such command: clippy`).
- **Full `tools/homologation.mjs`** was not re-run (its old `scale-choose` click coordinates target the removed dropdown).
- **Performance comparison (`tools/versus.mjs`)** against the previous approved release binary was not run; no new dependencies were added and `scale_slider` is allocated lazily only while Preferences → General is open.
- **No push, tag, signing, or release publish** was performed.
- **Minor visual note:** At `150%` scale in `760×560`, the right edge of the slider thumb touches the `150%` endpoint label; all text and controls remain legible and reachable.

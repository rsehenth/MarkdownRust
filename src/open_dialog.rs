//! Native Windows file dialogs with filters derived from `document::EXTENSIONS`.
use crate::document::{EXTENSIONS, Kind};
use crate::i18n::t;
use futures::channel::oneshot;
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    FOS_OVERWRITEPROMPT, FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog,
    IFileSaveDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::core::{HRESULT, HSTRING, PCWSTR};

/// One filter entry: human-readable label and semicolon-separated wildcard pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterSpec {
    pub name: String,
    pub pattern: String,
}

fn join_patterns(exts: &[&str]) -> String {
    exts.iter()
        .map(|ext| format!("*.{ext}"))
        .collect::<Vec<_>>()
        .join(";")
}

fn kind_label(kind: Kind) -> String {
    t(match kind {
        Kind::Markdown => "app.openDialog.markdown",
        Kind::Text => "app.openDialog.text",
        Kind::Log => "app.openDialog.log",
        Kind::Configuration => "app.openDialog.config",
    })
    .to_string()
}

fn all_files() -> FilterSpec {
    FilterSpec {
        name: t("app.openDialog.all").to_string(),
        pattern: "*.*".to_owned(),
    }
}

/// Builds the filter list from the extensions Markdown Rust actually recognizes.
/// Index 0 (default in `IFileOpenDialog::SetFileTypeIndex(1)`) is all supported types,
/// and the last entry is always `*.*`.
pub fn file_filters() -> Vec<FilterSpec> {
    let all_supported: Vec<&str> = EXTENSIONS
        .iter()
        .flat_map(|(_, exts)| exts.iter().copied())
        .collect();
    let mut filters = Vec::with_capacity(EXTENSIONS.len() + 2);
    filters.push(FilterSpec {
        name: t("app.openDialog.supported").to_string(),
        pattern: join_patterns(&all_supported),
    });
    for (kind, exts) in EXTENSIONS {
        filters.push(FilterSpec {
            name: kind_label(kind),
            pattern: join_patterns(exts),
        });
    }
    filters.push(all_files());
    filters
}

/// Each save option has one suffix, so the label says exactly what will be added.
fn save_filters(path: Option<&Path>) -> (Vec<FilterSpec>, u32) {
    let mut filters = Vec::new();
    let current = path.and_then(Path::extension);
    let mut selected = None;
    for (kind, extensions) in EXTENSIONS {
        let label = kind_label(kind);
        for extension in extensions {
            let pattern = format!("*.{extension}");
            filters.push(FilterSpec {
                name: format!("{label} ({pattern})"),
                pattern,
            });
            if current.is_some_and(|current| current.eq_ignore_ascii_case(extension)) {
                selected = Some(filters.len() as u32);
            }
        }
    }
    filters.push(all_files());
    let selected = selected.unwrap_or(if path.is_none() {
        1
    } else {
        filters.len() as u32
    });
    (filters, selected)
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

fn owner_hwnd(window: &Window) -> Option<isize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

fn set_filters(
    dialog: &IFileDialog,
    filters: &[FilterSpec],
    selected: u32,
) -> windows::core::Result<()> {
    let owned_strings: Vec<(Vec<u16>, Vec<u16>)> = filters
        .iter()
        .map(|spec| (wide(&spec.name), wide(&spec.pattern)))
        .collect();
    let specs: Vec<COMDLG_FILTERSPEC> = owned_strings
        .iter()
        .map(|(name, pattern)| COMDLG_FILTERSPEC {
            pszName: PCWSTR(name.as_ptr()),
            pszSpec: PCWSTR(pattern.as_ptr()),
        })
        .collect();
    unsafe {
        dialog.SetFileTypes(&specs)?;
        dialog.SetFileTypeIndex(selected)
    }
}

fn show(dialog: &IFileDialog, owner: Option<HWND>) -> windows::core::Result<bool> {
    match unsafe { dialog.Show(owner) } {
        Ok(()) => Ok(true),
        Err(error) if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Ok(false),
        Err(error) => Err(error),
    }
}

fn item_path(item: &IShellItem) -> windows::core::Result<PathBuf> {
    unsafe {
        let name = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(OsString::from_wide(name.as_wide()));
        CoTaskMemFree(Some(name.0.cast()));
        Ok(path)
    }
}

fn show_open_dialog(
    owner: Option<HWND>,
    filters: Vec<FilterSpec>,
) -> windows::core::Result<Option<Vec<PathBuf>>> {
    let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)? };
    unsafe {
        // Added to those of Windows, which keep the program out of the folder that was opened.
        let options =
            dialog.GetOptions()? | FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM;
        dialog.SetOptions(options)?;
        set_filters(&dialog, &filters, 1)?;
        if !show(&dialog, owner)? {
            return Ok(None);
        }
        let results = dialog.GetResults()?;
        let count = results.GetCount()?;
        if count == 0 {
            return Ok(None);
        }
        let mut paths = Vec::with_capacity(count as usize);
        for index in 0..count {
            paths.push(item_path(&results.GetItemAt(index)?)?);
        }
        Ok(Some(paths))
    }
}

fn show_save_dialog(
    owner: Option<HWND>,
    filters: Vec<FilterSpec>,
    selected: u32,
    folder: Option<PathBuf>,
    name: String,
) -> windows::core::Result<Option<PathBuf>> {
    let dialog: IFileSaveDialog = unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL)? };
    unsafe {
        // The document writer checks for collisions after the final suffix has been chosen.
        let options = (dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT)
            & !FOS_OVERWRITEPROMPT;
        dialog.SetOptions(options)?;
        set_filters(&dialog, &filters, selected)?;
        if let Some(folder) = folder
            && let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                &HSTRING::from(folder.as_path()),
                None,
            )
        {
            dialog.SetFolder(&folder)?;
        }
        dialog.SetFileName(&HSTRING::from(name))?;
        if !show(&dialog, owner)? {
            return Ok(None);
        }
        let mut path = item_path(&dialog.GetResult()?)?;
        let index = dialog.GetFileTypeIndex()? as usize;
        if path.extension().is_none()
            && let Some(extension) = filters
                .get(index.saturating_sub(1))
                .and_then(|filter| filter.pattern.strip_prefix("*."))
                .filter(|extension| *extension != "*")
        {
            path.set_extension(extension);
        }
        Ok(Some(path))
    }
}

/// Opens Save As for a document. Exports use their own format-specific commands.
pub fn choose_save_path(
    window: &Window,
    path: Option<&Path>,
    name: String,
) -> oneshot::Receiver<windows::core::Result<Option<PathBuf>>> {
    let (filters, selected) = save_filters(path);
    let folder = path.and_then(Path::parent).map(Path::to_owned);
    file_dialog_thread(window, "save-file-dialog", move |owner| {
        show_save_dialog(owner, filters, selected, folder, name)
    })
}

/// Opens the native Windows file picker on an STA thread with supported extensions selected.
pub fn choose_files(
    window: &Window,
) -> oneshot::Receiver<windows::core::Result<Option<Vec<PathBuf>>>> {
    let filters = file_filters();
    file_dialog_thread(window, "open-file-dialog", move |owner| {
        show_open_dialog(owner, filters)
    })
}

fn file_dialog_thread<T: Send + 'static>(
    window: &Window,
    name: &str,
    run: impl FnOnce(Option<HWND>) -> windows::core::Result<T> + Send + 'static,
) -> oneshot::Receiver<windows::core::Result<T>> {
    let owner = owner_hwnd(window);
    let (tx, rx) = oneshot::channel();
    let _ = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let result =
                unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() }.and_then(|()| {
                    let result = run(owner.map(|raw| HWND(raw as _)));
                    unsafe { CoUninitialize() };
                    result
                });
            let _ = tx.send(result);
        });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_filter_lists_every_supported_extension_and_all_files_is_offered() {
        let filters = file_filters();
        assert!(filters.len() >= 2);
        let default = &filters[0];
        for (_, exts) in EXTENSIONS {
            for ext in exts {
                assert!(
                    default.pattern.split(';').any(|p| p == format!("*.{ext}")),
                    "missing *.{ext} in default filter {}",
                    default.pattern
                );
            }
        }
        assert_eq!(
            default.pattern.split(';').count(),
            EXTENSIONS.iter().map(|(_, exts)| exts.len()).sum::<usize>()
        );
        assert_eq!(filters.last().unwrap().pattern, "*.*");
    }
}

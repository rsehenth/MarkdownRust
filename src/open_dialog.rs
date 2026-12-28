//! Native Windows "Open file" dialog with filters derived from `document::EXTENSIONS`.
use crate::document::{EXTENSIONS, Kind};
use crate::i18n::t;
use futures::channel::oneshot;
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::path::PathBuf;
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog,
    SIGDN_FILESYSPATH,
};
use windows::core::{HRESULT, PCWSTR};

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
        let label = match kind {
            Kind::Markdown => t("app.openDialog.markdown"),
            Kind::Text => t("app.openDialog.text"),
            Kind::Log => t("app.openDialog.log"),
            Kind::Configuration => t("app.openDialog.config"),
        };
        filters.push(FilterSpec {
            name: label.to_string(),
            pattern: join_patterns(exts),
        });
    }
    filters.push(FilterSpec {
        name: t("app.openDialog.all").to_string(),
        pattern: "*.*".to_owned(),
    });
    filters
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

fn show_open_dialog(
    owner: Option<HWND>,
    filters: Vec<FilterSpec>,
) -> windows::core::Result<Option<Vec<PathBuf>>> {
    let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)? };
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
        // Added to those of Windows, which keep the program out of the folder that was opened.
        let options = dialog.GetOptions()? | FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM;
        dialog.SetOptions(options)?;
        dialog.SetFileTypes(&specs)?;
        dialog.SetFileTypeIndex(1)?;
        if let Err(error) = dialog.Show(owner) {
            if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                return Ok(None);
            }
            return Err(error);
        }
        let results = dialog.GetResults()?;
        let count = results.GetCount()?;
        if count == 0 {
            return Ok(None);
        }
        let mut paths = Vec::with_capacity(count as usize);
        for index in 0..count {
            let item = results.GetItemAt(index)?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH)?;
            let text = name.to_string();
            CoTaskMemFree(Some(name.0.cast()));
            paths.push(PathBuf::from(text?));
        }
        Ok(Some(paths))
    }
}

/// Opens the native Windows file picker on an STA thread with supported extensions selected.
pub fn choose_files(window: &Window) -> oneshot::Receiver<Option<Vec<PathBuf>>> {
    let owner = owner_hwnd(window);
    let filters = file_filters();
    let (tx, rx) = oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("open-file-dialog".into())
        .spawn(move || {
            let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
            let hwnd = owner.map(|raw| HWND(raw as _));
            let result = show_open_dialog(hwnd, filters).ok().flatten();
            if started {
                unsafe { CoUninitialize() };
            }
            let _ = tx.send(result);
        });
    if spawned.is_err() {
        let (done_tx, done_rx) = oneshot::channel();
        let _ = done_tx.send(None);
        return done_rx;
    }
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

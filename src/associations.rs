//! Per-user registration. Windows owns the effective default for each extension.
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::Win32::{
    System::Registry::{
        HKEY_CURRENT_USER, REG_NONE, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW,
    },
    UI::Shell::{
        ASSOCF_NONE, ASSOCSTR_PROGID, AssocQueryStringW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
        SHChangeNotify,
    },
};
use windows::core::{PCWSTR, PWSTR, Result};

pub const EXTENSIONS: [&str; 11] = [
    ".md",
    ".markdown",
    ".mdown",
    ".mkd",
    ".mkdn",
    ".txt",
    ".text",
    ".log",
    ".ini",
    ".cfg",
    ".conf",
];
const PRODUCT: &str = "Markdown Rust";
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\MarkdownRust";
const CAPABILITIES: &str = r"Software\MarkdownRust\Capabilities";
const FILE_TYPES: &str = r"Software\MarkdownRust\Capabilities\FileAssociations";
const PROG_ID: &str = "MarkdownRust.Document";
const CLASS: &str = r"Software\Classes\MarkdownRust.Document";
pub const DEFAULT_APPS: &str = "ms-settings:defaultapps";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Unavailable,
    NotRegistered,
    Listed,
    Default,
}

fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain([0]).collect()
}

fn value(key: &str, name: &str) -> Option<String> {
    let mut data = [0u16; 32768];
    let mut len = size_of_val(&data) as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(wide(key).as_ptr()),
            PCWSTR(wide(name).as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut len),
        )
        .ok()
        .ok()?;
    }
    String::from_utf16(&data[..(len as usize / 2).saturating_sub(1)]).ok()
}

fn installed() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let home = value(UNINSTALL, "InstallLocation")?;
    (exe.file_name()? == "MarkdownRust.exe"
        && exe.parent()? == Path::new(&home)
        && exe.with_file_name("markdown-rust-installed").is_file())
    .then_some(exe)
}

fn set(key: &str, name: &str, value: Option<&str>) -> Result<()> {
    let data = value.map(wide);
    let (kind, ptr, len) = data.as_ref().map_or((REG_NONE, None, 0), |value| {
        (
            REG_SZ,
            Some(value.as_ptr().cast()),
            (value.len() * 2) as u32,
        )
    });
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(wide(key).as_ptr()),
            PCWSTR(wide(name).as_ptr()),
            kind.0,
            ptr,
            len,
        )
        .ok()
    }
}

fn register(exe: &Path, extensions: impl Iterator<Item = &'static str>) -> Result<()> {
    let mut extensions = extensions.peekable();
    if extensions.peek().is_none() {
        return Ok(());
    }
    let exe = exe.to_string_lossy();
    set(CLASS, "", Some("Markdown Rust document"))?;
    set(
        &format!(r"{CLASS}\DefaultIcon"),
        "",
        Some(&format!(r#""{exe}",-2"#)),
    )?;
    set(
        &format!(r"{CLASS}\shell\open\command"),
        "",
        Some(&format!(r#""{exe}" "%1""#)),
    )?;
    set(CAPABILITIES, "ApplicationName", Some(PRODUCT))?;
    set(
        CAPABILITIES,
        "ApplicationDescription",
        Some("Markdown Rust"),
    )?;
    for ext in extensions {
        set(
            &format!(r"Software\Classes\{ext}\OpenWithProgids"),
            PROG_ID,
            None,
        )?;
        set(FILE_TYPES, ext, Some(PROG_ID))?;
    }
    set(
        r"Software\RegisteredApplications",
        PRODUCT,
        Some(CAPABILITIES),
    )?;
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    Ok(())
}

fn selected(mask: u32) -> Option<impl Iterator<Item = &'static str>> {
    (mask < (1 << EXTENSIONS.len())).then(|| {
        EXTENSIONS
            .into_iter()
            .enumerate()
            .filter_map(move |(index, ext)| (mask & (1 << index) != 0).then_some(ext))
    })
}

pub fn setup_register(mask: &str) -> bool {
    let Some(extensions) = mask.parse().ok().and_then(selected) else {
        return false;
    };
    installed().is_some_and(|exe| register(&exe, extensions).is_ok())
}

pub fn add(index: usize) -> bool {
    EXTENSIONS.get(index).is_some_and(|&ext| {
        installed().is_some_and(|exe| register(&exe, std::iter::once(ext)).is_ok())
    })
}

fn effective_default(ext: &str) -> bool {
    let mut out = [0u16; 256];
    let mut len = out.len() as u32;
    let status = unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_PROGID,
            PCWSTR(wide(ext).as_ptr()),
            PCWSTR::null(),
            Some(PWSTR(out.as_mut_ptr())),
            &mut len,
        )
    };
    status.0 == 0
        && out
            .split(|&c| c == 0)
            .next()
            .is_some_and(|id| PROG_ID.encode_utf16().eq(id.iter().copied()))
}

pub fn states() -> [State; EXTENSIONS.len()] {
    if installed().is_none() {
        return [State::Unavailable; EXTENSIONS.len()];
    }
    EXTENSIONS.map(|ext| {
        if effective_default(ext) {
            State::Default
        } else if value(FILE_TYPES, ext).as_deref() == Some(PROG_ID) {
            State::Listed
        } else {
            State::NotRegistered
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_installer_bit_selects_only_its_extension() {
        assert_eq!(selected(0).unwrap().count(), 0);
        assert_eq!(selected(1).unwrap().collect::<Vec<_>>(), [".md"]);
        for (index, ext) in EXTENSIONS.into_iter().enumerate() {
            assert_eq!(selected(1 << index).unwrap().collect::<Vec<_>>(), [ext]);
        }
        assert_eq!(
            selected(0b10000100010).unwrap().collect::<Vec<_>>(),
            [".markdown", ".txt", ".conf"]
        );
        assert!(selected(1 << EXTENSIONS.len()).is_none());
    }
}

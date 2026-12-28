//! Per-user registration. Windows owns the effective default for each extension.
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::Win32::{
    System::{
        Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, IPersistFile, STGM_READ,
        },
        Registry::{
            HKEY_CURRENT_USER, REG_NONE, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW,
        },
    },
    UI::Shell::{
        ASSOCF_NONE, ASSOCSTR_PROGID, AssocQueryStringW, IShellLinkW, SHCNE_ASSOCCHANGED,
        SHCNF_IDLIST, SHChangeNotify, ShellLink,
    },
};
use windows::core::{Interface, PCWSTR, PWSTR, Result};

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
/// Windows 11 (21H2/22H2 Apr 2023+ and later) supports deep-linking directly to the app's
/// registered page under Settings → Apps → Default apps.
pub const DEFAULT_APPS_APP: &str = "ms-settings:defaultapps?registeredAppUser=Markdown%20Rust";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Unavailable,
    NotRegistered,
    Listed,
    Default,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutStatus {
    /// Shortcut exists and points to the expected Markdown Rust executable.
    Owned = 0,
    /// Shortcut does not exist.
    Missing = 1,
    /// Shortcut exists and points somewhere else (or could not be verified as ours).
    Foreign = 2,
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
    set(
        CAPABILITIES,
        "ApplicationIcon",
        Some(&format!(r#""{exe}",0"#)),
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

/// URI to open Windows Default apps: deep-links to Markdown Rust's own page when registered.
pub fn default_apps_url_for(has_registered: bool) -> &'static str {
    if has_registered {
        DEFAULT_APPS_APP
    } else {
        DEFAULT_APPS
    }
}

pub fn default_apps_url() -> &'static str {
    let has_registered = value(r"Software\RegisteredApplications", PRODUCT)
        .is_some_and(|registered| registered.eq_ignore_ascii_case(CAPABILITIES));
    default_apps_url_for(has_registered)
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

pub fn add_many(indices: &[usize]) -> bool {
    let chosen: Vec<&'static str> = indices
        .iter()
        .filter_map(|&index| EXTENSIONS.get(index).copied())
        .collect();
    if chosen.is_empty() {
        return true;
    }
    installed().is_some_and(|exe| register(&exe, chosen.into_iter()).is_ok())
}

fn normalize_path(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = resolved.to_string_lossy().replace('/', "\\");
    text.strip_prefix(r"\\?\")
        .unwrap_or(&text)
        .trim_end_matches('\\')
        .to_lowercase()
}

fn paths_match(actual: &Path, expected: &Path) -> bool {
    normalize_path(actual) == normalize_path(expected)
}

/// Checks whether a `.lnk` file belongs to `expected_exe` without modifying anything.
pub fn shortcut_owned(shortcut: &Path, expected_exe: &Path) -> ShortcutStatus {
    // Only a certain "not found" lets Setup write here: a file that cannot be looked at may be anyone's.
    match std::fs::symlink_metadata(shortcut) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return ShortcutStatus::Missing,
        Err(_) => return ShortcutStatus::Foreign,
        Ok(_) => {}
    }
    let Some(target) = read_shortcut_target(shortcut) else {
        return ShortcutStatus::Foreign;
    };
    if paths_match(&target, expected_exe) {
        ShortcutStatus::Owned
    } else {
        ShortcutStatus::Foreign
    }
}

fn read_shortcut_target(shortcut: &Path) -> Option<PathBuf> {
    let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
    let target = (|| {
        let link: IShellLinkW =
            unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()? };
        let file: IPersistFile = link.cast().ok()?;
        unsafe { file.Load(PCWSTR(wide(shortcut).as_ptr()), STGM_READ).ok()? };
        let mut buf = [0u16; 32768];
        unsafe { link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()? };
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        (len > 0).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    })();
    if started {
        unsafe { CoUninitialize() };
    }
    target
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

    /// Runs alone, in a private registry in a temporary file: `cargo test only_the_chosen_types -- --ignored`.
    #[test]
    #[ignore = "replaces HKEY_CURRENT_USER for the whole process"]
    fn only_the_chosen_types_are_registered_and_the_others_stay() {
        use windows::Win32::System::Registry::{HKEY, KEY_ALL_ACCESS, RegLoadAppKeyW, RegOverridePredefKey};
        let file = std::env::temp_dir().join(format!("mr-registry-{}", std::process::id()));
        let mut own = HKEY::default();
        unsafe {
            RegLoadAppKeyW(PCWSTR(wide(&file).as_ptr()), &mut own, KEY_ALL_ACCESS.0, 0, None).ok().unwrap();
            RegOverridePredefKey(HKEY_CURRENT_USER, Some(own)).ok().unwrap();
        }
        assert_eq!(value(UNINSTALL, "InstallLocation"), None, "the registry of the person is out of reach");
        assert_eq!(default_apps_url(), DEFAULT_APPS);
        const CHOICE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.md\UserChoice";
        set(CHOICE, "ProgId", Some("Other.Document")).unwrap();
        set(r"Software\Classes\.md", "", Some("Other.Document")).unwrap();
        let exe = Path::new(r"C:\Test\MarkdownRust.exe");
        register(exe, [".log"].into_iter()).unwrap();
        register(exe, std::iter::empty()).unwrap();
        register(exe, [".md", ".conf"].into_iter()).unwrap();
        for ext in EXTENSIONS {
            let chosen = [".log", ".md", ".conf"].contains(&ext);
            assert_eq!(value(FILE_TYPES, ext).is_some(), chosen, "{ext}");
        }
        // Windows keeps the choice of the person: this program is only one of the candidates.
        assert_eq!(value(CHOICE, "ProgId").as_deref(), Some("Other.Document"));
        assert_eq!(value(r"Software\Classes\.md", "").as_deref(), Some("Other.Document"));
        assert_eq!(value(&format!(r"{CLASS}\shell\open\command"), "").as_deref(), Some(r#""C:\Test\MarkdownRust.exe" "%1""#));
        assert_eq!(default_apps_url(), DEFAULT_APPS_APP);
    }

    #[test]
    fn default_apps_url_deep_links_when_registered() {
        assert_eq!(default_apps_url_for(false), DEFAULT_APPS);
        assert_eq!(default_apps_url_for(true), DEFAULT_APPS_APP);
        assert!(DEFAULT_APPS_APP.contains("registeredAppUser=Markdown%20Rust"));
    }

    #[test]
    fn path_comparison_ignores_case_slashes_and_verbatim_prefix() {
        assert!(paths_match(
            Path::new(r"\\?\C:\Users\Test\AppData\Local\Programs\Markdown Rust\MarkdownRust.exe"),
            Path::new(r"c:/users/test/appdata/local/programs/markdown rust/markdownrust.exe")
        ));
        assert!(!paths_match(
            Path::new(r"C:\Other\MarkdownRust.exe"),
            Path::new(r"C:\Users\Test\AppData\Local\Programs\Markdown Rust\MarkdownRust.exe")
        ));
    }

    #[test]
    fn shortcut_ownership_fails_safe_for_missing_and_invalid_files() {
        let dir = std::env::temp_dir().join(format!("mr-shortcut-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("MarkdownRust.exe");
        let missing = dir.join("missing.lnk");
        assert_eq!(shortcut_owned(&missing, &target), ShortcutStatus::Missing);

        let foreign = dir.join("foreign.lnk");
        std::fs::write(&foreign, b"not a valid shell link").unwrap();
        assert_eq!(shortcut_owned(&foreign, &target), ShortcutStatus::Foreign);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

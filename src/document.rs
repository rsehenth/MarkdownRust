//! Text files with a byte-exact round trip of encoding, BOM, line endings and final newline.
//! Derived from the Markdown Core proof (`packages/tauri/core/src/document.rs`, MIT).
use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS};
use windows::Win32::Storage::FileSystem::{
    MOVE_FILE_FLAGS, MoveFileExW, REPLACEFILE_IGNORE_ACL_ERRORS, REPLACEFILE_IGNORE_MERGE_ERRORS,
    ReplaceFileW,
};
use windows::core::{HRESULT, HSTRING, PCWSTR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Markdown,
    Text,
    Log,
    Configuration,
}

/// The file types Markdown Core 1.3.0 opens. Anything else is treated as plain text.
pub const EXTENSIONS: [(Kind, &[&str]); 4] = [
    (Kind::Markdown, &["md", "markdown", "mdown", "mkd", "mkdn"]),
    (Kind::Text, &["txt", "text"]),
    (Kind::Log, &["log"]),
    (Kind::Configuration, &["ini", "cfg", "conf"]),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    /// `None` until the first save.
    pub path: Option<PathBuf>,
    /// The name of a document without a file.
    untitled: String,
    encoding: String,
    bom: bool,
    pub crlf: bool,
    /// The file had more than one kind of line ending; saving will make them equal.
    pub mixed: bool,
    on_disk: Option<[u8; 32]>,
    #[serde(skip)]
    seen: Option<(SystemTime, u64)>,
}

#[derive(Debug)]
pub enum SaveError {
    /// The current file changed on disk or the Save As destination already exists.
    Changed,
    /// A byte-exact copy is unavailable and the caller must ask before normalizing.
    MixedLineEndings,
    /// The encoding of the file has no such character.
    Character(char),
    Other(String),
}

#[derive(Debug)]
pub enum OpenError {
    Binary,
    /// Decoding would lose something, so saving would damage the file.
    Encoding,
    Other(String),
}

impl From<std::io::Error> for OpenError {
    fn from(error: std::io::Error) -> Self {
        Self::Other(error.to_string())
    }
}

fn known_kind(path: &Path) -> Option<Kind> {
    let extension = path.extension()?.to_string_lossy().to_lowercase();
    let own = EXTENSIONS.iter().find(|(_, own)| own.contains(&extension.as_str()));
    own.map(|(kind, _)| *kind)
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn encode(text: &str, encoding: &'static Encoding, bom: bool) -> Result<Vec<u8>, char> {
    let mut bytes = Vec::with_capacity(text.len() + 3);
    if encoding == UTF_16LE || encoding == UTF_16BE {
        let to_bytes = if encoding == UTF_16LE {
            u16::to_le_bytes
        } else {
            u16::to_be_bytes
        };
        let mark = bom.then_some(0xFEFF);
        bytes.extend(
            mark.into_iter()
                .chain(text.encode_utf16())
                .flat_map(to_bytes),
        );
        return Ok(bytes);
    }
    if bom {
        bytes.extend([0xEF, 0xBB, 0xBF]);
    }
    let (encoded, _, lost) = encoding.encode(text);
    if lost {
        let no_place = |c: &char| encoding.encode(c.encode_utf8(&mut [0; 4])).2;
        return Err(text.chars().find(no_place).unwrap_or('?'));
    }
    bytes.extend(&*encoded);
    Ok(bytes)
}

fn seen(path: &Path) -> Option<(SystemTime, u64)> {
    let file = fs::metadata(path).ok()?;
    Some((file.modified().ok()?, file.len()))
}

impl Document {
    pub fn untitled(name: String) -> Self {
        Self {
            path: None,
            untitled: name,
            encoding: UTF_8.name().into(),
            bom: false,
            crlf: false,
            mixed: false,
            on_disk: None,
            seen: None,
        }
    }

    /// Returns the document and its text, which always uses `\n`.
    pub fn open(path: &Path) -> Result<(Self, String), OpenError> {
        let path = std::path::absolute(path)?;
        let seen = seen(&path);
        let bytes = fs::read(&path)?;
        let (encoding, mark) = Encoding::for_bom(&bytes).unwrap_or((UTF_8, 0));
        // UTF-32 starts with the UTF-16 mark; its zero characters are refused below.
        if mark == 0 && bytes.contains(&0) {
            return Err(OpenError::Binary);
        }
        let body = &bytes[mark..];
        let encoding = if mark == 0 && std::str::from_utf8(body).is_err() {
            let mut detector = chardetng::EncodingDetector::new();
            detector.feed(body, true);
            detector.guess(None, false)
        } else {
            encoding
        };
        let (text, damaged) = encoding.decode_without_bom_handling(body);
        if text.contains('\0') {
            return Err(OpenError::Binary);
        }
        if damaged || encode(&text, encoding, mark > 0).ok().as_deref() != Some(&bytes[..]) {
            return Err(OpenError::Encoding);
        }
        let crlf = text.matches("\r\n").count();
        let lone_cr = text.matches('\r').count() - crlf;
        let lf = text.matches('\n').count() - crlf;
        let document = Self {
            path: Some(path),
            untitled: String::new(),
            encoding: encoding.name().into(),
            bom: mark > 0,
            crlf: crlf > lf + lone_cr || (crlf > 0 && crlf == lf + lone_cr),
            mixed: lone_cr > 0 || (crlf > 0 && lf > 0),
            on_disk: Some(digest(&bytes)),
            seen,
        };
        let text = if text.contains('\r') {
            text.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            text.into_owned()
        };
        Ok((document, text))
    }

    pub fn name(&self) -> String {
        let name = self.path.as_ref().and_then(|path| path.file_name());
        name.map_or(self.untitled.clone(), |name| name.to_string_lossy().into())
    }

    pub fn kind(&self) -> Kind {
        self.path.as_deref().map_or(Kind::Markdown, Self::kind_of)
    }

    /// Names of other kinds are read as plain text.
    pub fn kind_of(path: &Path) -> Kind {
        known_kind(path).unwrap_or(Kind::Text)
    }

    /// "UTF-8", "UTF-8 BOM", "windows-1252"...
    pub fn encoding(&self) -> String {
        format!("{}{}", self.encoding, if self.bom { " BOM" } else { "" })
    }

    /// Whether the file is not the one last read or written. Only reads it when its date or size
    /// changed.
    pub fn changed_on_disk(&mut self) -> bool {
        let (Some(path), Some(known)) = (&self.path, self.on_disk) else {
            return false; // never saved, or removed with the person's knowledge
        };
        let now = seen(path);
        if now.is_some() && now == self.seen {
            return false;
        }
        let same = fs::read(path).is_ok_and(|bytes| digest(&bytes) == known);
        if same {
            self.seen = now;
        }
        !same
    }

    /// Writes beside the file, flushes, then renames. Unless `overwrite`, refuses a file that
    /// another program changed.
    pub fn save(&mut self, text: &str, overwrite: bool) -> Result<(), SaveError> {
        let Some(path) = self.path.clone() else {
            return Err(SaveError::Other("no file name".into()));
        };
        if !overwrite {
            let current = fs::read(&path).ok().map(|bytes| digest(&bytes));
            if current != self.on_disk {
                return Err(SaveError::Changed);
            }
        }
        self.store(&path, text, false)
    }

    pub fn save_as(
        &mut self,
        path: &Path,
        text: &str,
        overwrite: bool,
        normalize_mixed: bool,
    ) -> Result<(), SaveError> {
        if self.mixed && !normalize_mixed {
            let bytes = self.unchanged_mixed_bytes(text).ok_or(SaveError::MixedLineEndings)?;
            self.write_bytes(path, &bytes, !overwrite)?;
        } else {
            self.store(path, text, !overwrite)?;
        }
        self.path = Some(path.to_owned());
        Ok(())
    }

    fn unchanged_mixed_bytes(&self, text: &str) -> Option<Vec<u8>> {
        let bytes = fs::read(self.path.as_deref()?).ok()?;
        if Some(digest(&bytes)) != self.on_disk {
            return None;
        }
        let mark = Encoding::for_bom(&bytes).map_or(0, |(_, mark)| mark);
        let encoding = Encoding::for_label(self.encoding.as_bytes())?;
        let (original, damaged) = encoding.decode_without_bom_handling(&bytes[mark..]);
        (!damaged && original.replace("\r\n", "\n").replace('\r', "\n") == text).then_some(bytes)
    }

    fn store(&mut self, path: &Path, text: &str, new_file: bool) -> Result<(), SaveError> {
        // Pasted text can carry `\r\n`; without this a CRLF file would get `\r\r\n`.
        let mut text = text.replace("\r\n", "\n");
        if self.crlf {
            text = text.replace('\n', "\r\n");
        }
        let encoding = Encoding::for_label(self.encoding.as_bytes()).unwrap_or(UTF_8);
        let bytes = encode(&text, encoding, self.bom).map_err(SaveError::Character)?;
        self.write_bytes(path, &bytes, new_file)?;
        self.mixed = false;
        Ok(())
    }

    fn write_bytes(&mut self, path: &Path, bytes: &[u8], new_file: bool) -> Result<(), SaveError> {
        let saved = if new_file {
            write_beside(path, bytes, |temporary| {
                let (from, to) = (HSTRING::from(temporary), HSTRING::from(path));
                // SAFETY: both paths live through the call. Zero flags refuse to replace a file.
                unsafe { MoveFileExW(&from, &to, MOVE_FILE_FLAGS(0)) }.map_err(|error| {
                    let collision = [ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS]
                        .iter()
                        .any(|code| error.code() == HRESULT::from_win32(code.0));
                    if collision {
                        std::io::ErrorKind::AlreadyExists.into()
                    } else {
                        error.into()
                    }
                })
            })
        } else {
            rewrite(path, bytes)
        };
        saved.map_err(|error| {
            if new_file && error.kind() == std::io::ErrorKind::AlreadyExists {
                SaveError::Changed
            } else {
                SaveError::Other(error.to_string())
            }
        })?;
        self.on_disk = Some(digest(bytes));
        self.seen = seen(path);
        Ok(())
    }

    /// The same file with the same known content.
    pub fn same_file(&self, other: &Self) -> bool {
        self.path == other.path && self.on_disk == other.on_disk
    }

    /// Whether the program opens files with this extension by itself.
    pub fn is_known(path: &Path) -> bool {
        known_kind(path).is_some()
    }

    /// The person chose to write over what is on the disk now, whatever it is.
    pub fn accept_disk(&mut self) {
        let path = self.path.as_deref();
        self.on_disk = path
            .and_then(|path| fs::read(path).ok())
            .map(|bytes| digest(&bytes));
        self.seen = path.and_then(seen);
    }

    /// For text the encoding of the file cannot hold.
    pub fn use_utf8(&mut self) {
        self.encoding = UTF_8.name().into();
        self.bom = false;
    }
}

/// Replaces a file as a whole: a crash or a full disk leaves the old one.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_beside(path, bytes, |temporary| fs::rename(temporary, path))
}

/// The same for a file of the person, which keeps its date of creation, attributes, permissions and other streams.
/// A link stays a link: what it points to is written.
fn rewrite(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let Ok(real) = fs::canonicalize(path) else {
        return write(path, bytes); // nothing there yet
    };
    write_beside(&real, bytes, |temporary| {
        let flags = REPLACEFILE_IGNORE_MERGE_ERRORS | REPLACEFILE_IGNORE_ACL_ERRORS;
        let (old, new) = (HSTRING::from(real.as_path()), HSTRING::from(temporary));
        // SAFETY: both are texts that live through the call.
        let done = unsafe { ReplaceFileW(&old, &new, PCWSTR::null(), flags, None, None) };
        // Not every file system can do it; there the file is replaced without the rest.
        done.or_else(|_| fs::rename(temporary, &real))
    })
}

fn write_beside(path: &Path, bytes: &[u8], place: impl FnOnce(&Path) -> std::io::Result<()>) -> std::io::Result<()> {
    let mut temporary = path.to_owned().into_os_string();
    temporary.push(format!(".{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temporary)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = written {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    let result = place(Path::new(&temporary));
    // Windows can fail after taking the old file away. Then this is the only copy.
    if result.is_err() && path.exists() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("mr-{}-{name}.md", std::process::id()));
        fs::write(&path, bytes).unwrap();
        path
    }

    fn utf16(text: &str, to_bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
        text.encode_utf16().flat_map(to_bytes).collect()
    }

    #[test]
    fn round_trip_is_byte_exact() {
        let latin = b"Relat\xf3rio de manuten\xe7\xe3o\r\nConclu\xedda n\xe3o\r\n".to_vec();
        let (japanese, ..) =
            encoding_rs::SHIFT_JIS.encode("これは日本語の文章です。設定を確認してください。\n");
        for (bytes, encoding) in [
            (b"".to_vec(), "UTF-8"),
            (b"a\n\n".to_vec(), "UTF-8"),
            (b"a\r\nb\r\n".to_vec(), "UTF-8"),
            ("\u{feff}a\r\nb".into(), "UTF-8 BOM"),
            ("é ✓ 漢\n".into(), "UTF-8"),
            (
                utf16("\u{feff}a\r\né 漢 😀", u16::to_le_bytes),
                "UTF-16LE BOM",
            ),
            (utf16("\u{feff}a\né", u16::to_be_bytes), "UTF-16BE BOM"),
            (latin, "windows-1252"),
            (japanese.into_owned(), "Shift_JIS"),
        ] {
            let path = file("round", &bytes);
            let (mut document, body) = Document::open(&path).unwrap();
            assert_eq!(document.encoding(), encoding);
            assert!(!body.contains('\r') && !body.contains('\u{feff}'));
            document.save(&body, false).unwrap();
            assert_eq!(fs::read(&path).unwrap(), bytes, "{encoding}");
            document.save(&format!("{body}\r\nz"), false).unwrap();
            assert!(!Document::open(&path).unwrap().0.mixed);
            fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn saving_keeps_what_windows_holds_beside_the_text() {
        let path = file("beside", b"one\n");
        let stream = PathBuf::from(format!("{}:note", path.display()));
        fs::write(&stream, "kept").unwrap();
        let born = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        let times = fs::FileTimes::new();
        let times = std::os::windows::fs::FileTimesExt::set_created(times, born);
        fs::File::options().write(true).open(&path).unwrap().set_times(times).unwrap();
        let (mut document, _) = Document::open(&path).unwrap();
        document.save("two\n", false).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two\n");
        assert_eq!(fs::read(&stream).unwrap(), b"kept");
        assert_eq!(fs::metadata(&path).unwrap().created().unwrap(), born);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn mixed_line_endings_become_the_most_used_one() {
        for (bytes, saved) in [
            (&b"a\r\nb\r\nc\n"[..], &b"a\r\nb\r\nc\r\n"[..]),
            (b"a\nb\nc\r\n", b"a\nb\nc\n"),
            (b"a\rb", b"a\nb"),
        ] {
            let path = file("mixed", bytes);
            let (mut document, body) = Document::open(&path).unwrap();
            assert!(document.mixed);
            document.save(&body, false).unwrap();
            assert_eq!(fs::read(&path).unwrap(), saved);
            assert!(!document.mixed);
            fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn what_cannot_be_kept_is_refused() {
        let utf32 = [0xff, 0xfe, 0, 0, 0x41, 0, 0, 0];
        for bytes in [&b"PNG\0\x01"[..], &utf32, &[0xff, 0xfe, 0x00, 0xd8]] {
            let path = file("refused", bytes);
            assert!(Document::open(&path).is_err(), "{bytes:?}");
            fs::remove_file(path).unwrap();
        }
        let path = file("character", b"caf\xe9 na manh\xe3\n");
        let (mut document, _) = Document::open(&path).unwrap();
        let result = document.save("漢", false);
        assert!(matches!(result, Err(SaveError::Character('漢'))));
        assert_eq!(fs::read(&path).unwrap(), b"caf\xe9 na manh\xe3\n");
        document.use_utf8();
        document.save("漢", false).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "漢");
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_file_changed_on_disk_is_noticed_and_kept() {
        let path = file("changed", b"one\n");
        let (mut document, _) = Document::open(&path).unwrap();
        assert!(!document.changed_on_disk());
        fs::write(&path, "external\n").unwrap();
        assert!(document.changed_on_disk());
        assert!(matches!(
            document.save("two\n", false),
            Err(SaveError::Changed)
        ));
        assert_eq!(fs::read(&path).unwrap(), b"external\n");
        document.save("two\n", true).unwrap();
        assert!(!document.changed_on_disk());
        fs::remove_file(&path).unwrap();
        assert!(document.changed_on_disk());
        assert!(matches!(
            document.save("two\n", false),
            Err(SaveError::Changed)
        ));
    }
}

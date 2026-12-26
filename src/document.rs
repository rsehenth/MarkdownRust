//! Text files with a byte-exact round trip of BOM, line endings and final newline.
//! Derived from the Markdown Core proof (`packages/tauri/core/src/document.rs`, MIT).
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const BOM: &[u8] = b"\xEF\xBB\xBF";

pub struct Document {
    pub path: PathBuf,
    bom: bool,
    crlf: bool,
    on_disk: [u8; 32],
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

impl Document {
    /// Returns the document and its text, which always uses `\n`.
    pub fn open(path: &Path) -> Result<(Self, String), String> {
        let describe = |error: String| format!("{}: {error}", path.display());
        let bytes = fs::read(path).map_err(|e| describe(e.to_string()))?;
        let body = bytes.strip_prefix(BOM).unwrap_or(&bytes);
        // shortcut: UTF-8 with uniform line endings only; Stage 2 adds the encodings of 1.3.0.
        let text = std::str::from_utf8(body)
            .map_err(|_| describe("only UTF-8 files are supported".into()))?;
        let crlf = text.matches("\r\n").count();
        if text.matches('\r').count() != crlf || (crlf > 0 && crlf != text.matches('\n').count()) {
            return Err(describe("mixed line endings are not supported".into()));
        }
        let document = Self {
            path: std::path::absolute(path).map_err(|e| describe(e.to_string()))?,
            bom: body.len() != bytes.len(),
            crlf: crlf > 0,
            on_disk: digest(&bytes),
        };
        Ok((document, text.replace("\r\n", "\n")))
    }

    /// Refuses to overwrite a file that another program changed. Writes, flushes, then renames.
    pub fn save(&mut self, text: &str) -> Result<(), String> {
        let mut bytes = if self.bom { BOM.to_vec() } else { Vec::new() };
        // Pasted text can carry `\r\n`; without this a CRLF file would get `\r\r\n`.
        let text = text.replace("\r\n", "\n");
        if self.crlf {
            bytes.extend(text.replace('\n', "\r\n").as_bytes());
        } else {
            bytes.extend(text.as_bytes());
        }
        let current = fs::read(&self.path).map_err(|e| e.to_string())?;
        if digest(&current) != self.on_disk {
            return Err("the file changed on disk, so it was not overwritten".into());
        }
        let mut temporary = self.path.clone().into_os_string();
        temporary.push(format!(".{}.tmp", std::process::id()));
        let result = fs::File::create_new(&temporary)
            .and_then(|mut file| file.write_all(&bytes).and_then(|()| file.sync_all()))
            .and_then(|()| fs::rename(&temporary, &self.path));
        if let Err(error) = result {
            let _ = fs::remove_file(&temporary);
            return Err(error.to_string());
        }
        self.on_disk = digest(&bytes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("mr-{}-{name}.md", std::process::id()));
        fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn round_trip_is_byte_exact() {
        for text in [
            "",
            "a",
            "a\n\n",
            "a\r\nb\r\n",
            "\u{feff}a\nb",
            "\u{feff}a\r\nb\r\n",
            "é ✓ 漢\n",
        ] {
            let path = file("round", text.as_bytes());
            let (mut document, body) = Document::open(&path).unwrap();
            assert!(!body.contains('\r') && !body.contains('\u{feff}'));
            document.save(&body).unwrap();
            assert_eq!(fs::read(&path).unwrap(), text.as_bytes());
            document.save(&format!("{body}\r\nz")).unwrap();
            assert!(!fs::read_to_string(&path).unwrap().contains("\r\r"));
            fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn unsupported_files_are_refused() {
        for bytes in [&b"a\r\nb\n"[..], b"a\rb", &[0xff, 0xfe, 0x41, 0x00]] {
            let path = file("refused", bytes);
            assert!(Document::open(&path).is_err());
            fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn save_refuses_a_file_changed_on_disk() {
        let path = file("changed", b"one\n");
        let (mut document, _) = Document::open(&path).unwrap();
        fs::write(&path, "external\n").unwrap();
        assert!(document.save("two\n").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"external\n");
        fs::remove_file(path).unwrap();
    }
}

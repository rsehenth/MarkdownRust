//! The profile folder: settings, the open documents, and copies of unsaved text.
//!
//! Several windows of the application can run at once. The first holds `session.lock` and is the
//! only one that restores and writes the session. Each keeps its unsaved text in a folder of its
//! own, held by a lock that Windows releases even when the process is killed; the next start
//! takes over the folders nobody holds.
use crate::document::{self, Document};
use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Reading,
    #[default]
    Editing,
    Source,
    LogAnalysis,
}

/// Where the person was in a document, as places in its text plus content anchors.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub path: PathBuf,
    pub mode: Mode,
    pub caret: usize,
    /// The first text on the screen.
    pub top: usize,
    /// Nearest heading text above `top`, for resilient restoration after external edits.
    pub heading: Option<String>,
    /// Short text snippet starting near `top`, used to re-anchor if bytes shifted.
    pub anchor: Option<String>,
}

/// A saved location in a document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub path: PathBuf,
    /// 1-based line number at the time the bookmark was created.
    pub line: usize,
    /// Byte offset inside the document.
    pub offset: usize,
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    /// Left, top, width and height of the window.
    pub bounds: Option<[f32; 4]>,
    pub maximized: bool,
    pub open: Vec<PathBuf>,
    pub active: usize,
    /// Most recent first. Holds the open documents and the last closed ones.
    pub places: Vec<Place>,
    pub bookmarks: Vec<Bookmark>,
    /// The folders of the side panel, and those open inside them.
    pub folders: Vec<PathBuf>,
    pub unfolded: std::collections::BTreeSet<PathBuf>,
}

const PLACES: usize = 100;
const BOOKMARKS: usize = 200;

impl Session {
    pub fn keep_place(&mut self, place: Place) {
        self.places.retain(|old| old.path != place.path);
        self.places.insert(0, place);
        self.places.truncate(PLACES);
    }

    pub fn place(&self, path: &Path) -> Option<&Place> {
        self.places.iter().find(|place| place.path == path)
    }

    pub fn toggle_bookmark(&mut self, bookmark: Bookmark) -> bool {
        if let Some(pos) = self
            .bookmarks
            .iter()
            .position(|b| b.path == bookmark.path && b.line == bookmark.line)
        {
            self.bookmarks.remove(pos);
            false
        } else {
            self.bookmarks.insert(0, bookmark);
            self.bookmarks.truncate(BOOKMARKS);
            true
        }
    }

    pub fn remove_bookmark(&mut self, index: usize) {
        if index < self.bookmarks.len() {
            self.bookmarks.remove(index);
        }
    }
}

/// Resolves a saved reading position inside `text`, preferring an exact anchor match
/// near the old offset if the document changed externally.
pub fn resolve_place_offset(text: &str, place: &Place) -> usize {
    let clamped = text.floor_char_boundary(place.top.min(text.len()));
    if let Some(anchor) = place.anchor.as_deref().filter(|s| s.len() >= 6) {
        if text[clamped..].starts_with(anchor) {
            return clamped;
        }
        // Pick the occurrence closest to the old offset.
        if let Some((best, _)) = text
            .match_indices(anchor)
            .min_by_key(|(at, _)| at.abs_diff(clamped))
        {
            return best;
        }
    }
    if let Some(heading) = place.heading.as_deref().filter(|s| !s.is_empty())
        && let Some((at, _)) = text
            .match_indices(heading)
            .min_by_key(|(at, _)| at.abs_diff(clamped))
    {
        return at;
    }
    clamped
}

/// Unsaved text and the file it belongs to.
#[derive(Serialize, Deserialize)]
pub struct Unsaved {
    pub document: Document,
    pub text: String,
}

pub struct Profile {
    folder: PathBuf,
    own: PathBuf,
    _own_lock: Option<File>,
    first: Option<File>,
    /// An earlier run of the program left its files here.
    pub used: bool,
}

fn lock(path: &Path) -> io::Result<File> {
    fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .share_mode(0)
        .open(path)
}

fn read<T: for<'a> Deserialize<'a>>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

impl Profile {
    pub fn open(folder: PathBuf) -> Self {
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let own = folder
            .join("recovery")
            .join(format!("{started}-{}", std::process::id()));
        let _ = fs::create_dir_all(&own);
        let used = ["settings.json", "session.json"].iter().any(|name| folder.join(name).exists());
        Self {
            used,
            _own_lock: lock(&own.join("lock")).ok(),
            first: lock(&folder.join("session.lock")).ok(),
            folder,
            own,
        }
    }

    /// Where the themes brought by the person are kept.
    pub fn themes(&self) -> PathBuf {
        self.folder.join("themes")
    }

    /// Where the files of new versions are kept until they are used.
    pub fn updates(&self) -> PathBuf {
        self.folder.join("updates")
    }

    /// What the person already saw; see `guide.rs`.
    pub fn seen(&self) -> Option<crate::guide::Seen> {
        read(&self.folder.join("guide.json"))
    }

    pub fn save_seen(&self, seen: &crate::guide::Seen) -> io::Result<()> {
        document::write(&self.folder.join("guide.json"), &serde_json::to_vec(seen)?)
    }

    /// Another window of the program is using this profile.
    pub fn is_shared(&self) -> bool {
        let folders = fs::read_dir(self.folder.join("recovery")).into_iter().flatten().flatten();
        let locks = folders.filter(|entry| entry.path() != self.own).map(|entry| entry.path().join("lock"));
        self.first.is_none() || locks.filter(|path| path.exists()).any(|path| lock(&path).is_err())
    }

    pub fn is_first(&self) -> bool {
        self.first.is_some()
    }

    pub fn settings(&self) -> Settings {
        let path = self.folder.join("settings.json");
        let settings = read(&path);
        if settings.is_none() && path.exists() {
            // A file that cannot be read is set aside, not lost to the next save.
            let _ = fs::rename(&path, path.with_extension("damaged.json"));
        }
        settings.unwrap_or_else(Settings::default).sane()
    }

    /// Use the setup choice once, before the Welcome Board initializes its language.
    pub fn seed_install_language(&self, code: &str) {
        if self.is_first()
            && !self.used
            && !self.folder.join("guide.json").exists()
            && crate::i18n::LANGUAGES.iter().any(|(_, id, _)| *id == code)
        {
            let _ = self.save_settings(&Settings {
                language: Some(code.into()),
                ..Settings::default()
            });
        }
    }

    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        document::write(
            &self.folder.join("settings.json"),
            &serde_json::to_vec_pretty(settings)?,
        )
    }

    pub fn session(&self) -> Session {
        read(&self.folder.join("session.json")).unwrap_or_default()
    }

    pub fn save_session(&self, session: &Session) -> io::Result<()> {
        if self.is_first() {
            document::write(
                &self.folder.join("session.json"),
                &serde_json::to_vec(session)?,
            )?;
        }
        Ok(())
    }

    /// The file for the unsaved text of one tab. Written outside the interface thread.
    pub fn unsaved_file(&self, tab: u64) -> PathBuf {
        self.own.join(format!("{tab}.json"))
    }

    /// Unsaved text left by windows that did not close normally, with the file of each. The caller
    /// removes the file once the text is safe again.
    pub fn left_behind(&self) -> Vec<(PathBuf, Unsaved)> {
        let mut found = Vec::new();
        let folders = fs::read_dir(self.folder.join("recovery"))
            .into_iter()
            .flatten()
            .flatten();
        for folder in folders
            .map(|entry| entry.path())
            .filter(|path| *path != self.own)
        {
            let Ok(held) = lock(&folder.join("lock")) else {
                continue; // another window is using it
            };
            let files = fs::read_dir(&folder).into_iter().flatten().flatten();
            let before = found.len();
            for file in files.map(|entry| entry.path()) {
                if file.extension().is_some_and(|e| e == "json")
                    && let Some(unsaved) = read(&file)
                {
                    found.push((file, unsaved));
                }
            }
            drop(held);
            if found.len() == before {
                // Only an empty folder goes away; a text that could not be read stays.
                let _ = fs::remove_file(folder.join("lock"));
                let _ = fs::remove_dir(&folder);
            }
        }
        found
    }
}

pub fn write_unsaved(path: &Path, unsaved: &Unsaved) -> io::Result<()> {
    document::write(path, &serde_json::to_vec(unsaved)?)
}

impl Drop for Profile {
    fn drop(&mut self) {
        self._own_lock = None;
        let _ = fs::remove_file(self.own.join("lock"));
        let _ = fs::remove_dir(&self.own);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_text_of_a_dead_window_is_found_and_of_a_live_one_is_not() {
        let folder = std::env::temp_dir().join(format!("mr-profile-{}", std::process::id()));
        let first = Profile::open(folder.clone());
        assert!(first.is_first());
        std::thread::sleep(std::time::Duration::from_millis(2));
        let second = Profile::open(folder.clone());
        assert!(!second.is_first());
        let text = || Unsaved {
            document: Document::untitled("x".into()),
            text: "é\n".into(),
        };
        write_unsaved(&second.unsaved_file(1), &text()).unwrap();
        assert!(
            first.left_behind().is_empty(),
            "the second window is still open"
        );
        drop(second); // its folder is not empty, so it stays, like after a crash
        let found = first.left_behind();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1.text, "é\n");
        fs::remove_file(&found[0].0).unwrap();
        assert!(first.left_behind().is_empty());
        assert_eq!(fs::read_dir(folder.join("recovery")).unwrap().count(), 1);

        first
            .save_session(&Session {
                active: 3,
                ..Default::default()
            })
            .unwrap();
        fs::write(folder.join("settings.json"), "{ damaged").unwrap();
        assert_eq!(first.settings(), Settings::default());
        assert!(folder.join("settings.damaged.json").exists());
        drop(first);
        let third = Profile::open(folder.clone());
        assert!(third.is_first());
        assert_eq!(third.session().active, 3);
        drop(third);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn smart_place_resolution_and_bookmarks() {
        let text = "# Intro\n\nFirst paragraph here.\n\n# Details\n\nUnique anchor sentence.\n";
        let place = Place {
            path: "doc.md".into(),
            mode: Mode::Editing,
            caret: 0,
            top: 0,
            heading: Some("Details".into()),
            anchor: Some("Unique anchor sentence.".into()),
        };
        assert_eq!(resolve_place_offset(text, &place), text.find("Unique anchor sentence.").unwrap());

        let mut session = Session::default();
        let bm = Bookmark {
            path: "doc.md".into(),
            line: 5,
            offset: 32,
            label: "# Details".into(),
        };
        assert!(session.toggle_bookmark(bm.clone()));
        assert_eq!(session.bookmarks.len(), 1);
        assert!(!session.toggle_bookmark(bm));
        assert!(session.bookmarks.is_empty());
    }
}

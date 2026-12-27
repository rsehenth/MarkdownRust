//! What other programs do to the open documents and folders, told by Windows as it happens.
use crate::document::Document;
use crate::workspace::{Body, Workspace};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui::{Context, Window};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Programs write in several steps; the disk is looked at once they rest.
const REST: Duration = Duration::from_millis(300);

/// Windows does not tell the case of names apart.
pub fn key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// `None` when Windows lost count, and anything may have changed.
type Change = Option<PathBuf>;

#[derive(Default)]
pub struct Watch {
    watcher: Option<RecommendedWatcher>,
    places: HashMap<PathBuf, RecursiveMode>,
}

/// What to watch: the folders with all they hold, and the folder of each other document.
fn places(folders: &[PathBuf], documents: &[PathBuf]) -> HashMap<PathBuf, RecursiveMode> {
    let whole = folders.iter().map(|folder| (folder.clone(), RecursiveMode::Recursive));
    let mut places: HashMap<_, _> = whole.collect();
    let alone = documents.iter().filter(|path| !folders.iter().any(|folder| path.starts_with(folder)));
    for folder in alone.filter_map(|path| path.parent()) {
        places.entry(folder.to_owned()).or_insert(RecursiveMode::NonRecursive);
    }
    places
}

fn start(sender: UnboundedSender<Change>) -> Option<RecommendedWatcher> {
    notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let paths = match event {
            Ok(event) if !event.need_rescan() => event.paths,
            _ => Vec::new(),
        };
        if paths.is_empty() {
            let _ = sender.unbounded_send(None);
        }
        for path in paths {
            let _ = sender.unbounded_send(Some(path));
        }
    })
    .ok()
}

/// How the file of a document was found.
enum Found {
    Same,
    Missing,
    Changed,
    /// Nothing would be lost by showing the new text.
    New(Box<Document>, String),
}

fn look(document: &mut Document, clean: bool) -> Found {
    if !document.changed_on_disk() {
        return Found::Same;
    }
    let Some(path) = document.path.clone() else {
        return Found::Same;
    };
    if !path.exists() {
        return Found::Missing;
    }
    match Document::open(&path) {
        Ok((document, text)) if clean => Found::New(Box::new(document), text),
        _ => Found::Changed,
    }
}

impl Workspace {
    /// Follows the folders and documents that are open now.
    pub fn follow_disk(&mut self, window: &Window, cx: &mut Context<Self>) {
        let documents: Vec<_> = self.tabs.iter().filter_map(|tab| tab.document.path.clone()).collect();
        let wanted = places(&self.session.folders, &documents);
        if wanted == self.watch.places {
            return;
        }
        if self.watch.watcher.is_none() {
            let (sender, receiver) = unbounded();
            self.watch.watcher = start(sender);
            self.listen(receiver, window, cx);
        }
        let Some(watcher) = &mut self.watch.watcher else {
            return; // the disk is still looked at each time the window comes to the front
        };
        for (old, mode) in &self.watch.places {
            if wanted.get(old) != Some(mode) {
                let _ = watcher.unwatch(old);
            }
        }
        let before = std::mem::take(&mut self.watch.places);
        for (new, mode) in wanted {
            if before.get(&new) == Some(&mode) || watcher.watch(&new, mode).is_ok() {
                self.watch.places.insert(new, mode);
            }
        }
    }

    fn listen(&self, mut changes: UnboundedReceiver<Change>, window: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            while let Some(first) = changes.next().await {
                cx.background_executor().timer(REST).await;
                let mut all = HashSet::from([first]);
                while let Ok(more) = changes.try_recv() {
                    all.insert(more);
                }
                let told = this.update_in(cx, |this, window, cx| {
                    let every = all.contains(&None);
                    let paths: HashSet<_> = all.iter().flatten().map(|path| key(path)).collect();
                    let own = |path: &PathBuf| every || paths.contains(&key(path));
                    let tabs = this.tabs.iter().filter(|tab| tab.document.path.as_ref().is_some_and(own));
                    let tabs: Vec<_> = tabs.map(|tab| tab.id).collect();
                    tabs.into_iter().for_each(|id| this.check_disk(id, window, cx));
                    let folders: HashSet<_> = all.iter().flatten().filter_map(|path| path.parent().map(key)).collect();
                    this.refresh_folders(|folder| every || folders.contains(&key(folder)), cx);
                });
                if told.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Compares a document with its file, outside the interface thread and once at a time.
    pub fn check_disk(&mut self, id: u64, window: &Window, cx: &mut Context<Self>) {
        let Some(tab) = self.position(id).map(|index| &mut self.tabs[index]) else {
            return;
        };
        if matches!(tab.body, Body::Waiting) || tab.document.path.is_none() {
            return;
        }
        if tab.checking.is_some() {
            tab.checking = Some(true);
            return;
        }
        tab.checking = Some(false);
        let (known, clean, revision) = (tab.document.clone(), !tab.dirty, tab.revision);
        cx.spawn_in(window, async move |this, cx| {
            let mut document = known.clone();
            let mut found;
            let mut tries = 0;
            // Some programs save by removing the file and writing another.
            loop {
                (document, found) = cx
                    .background_executor()
                    .spawn(async move {
                        let found = look(&mut document, clean);
                        (document, found)
                    })
                    .await;
                tries += 1;
                if !matches!(found, Found::Missing) || tries == 3 {
                    break;
                }
                cx.background_executor().timer(REST).await;
            }
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(index) = this.position(id) else {
                    return;
                };
                let tab = &mut this.tabs[index];
                let again = tab.checking.take() == Some(true);
                // Saved, renamed or edited meanwhile: what was found is about another moment.
                if !tab.document.same_file(&known) || tab.revision != revision {
                    return this.check_disk(id, window, cx);
                }
                match found {
                    Found::Same => {
                        tab.document = document;
                        tab.changed_on_disk = false;
                        if tab.missing.take() == Some(true) {
                            tab.dirty = false;
                        }
                    }
                    Found::Missing if tab.missing.is_none() => {
                        // The text exists only here now, so closing has to ask.
                        tab.missing = Some(!tab.dirty);
                        tab.changed_on_disk = true;
                        tab.dirty = true;
                        this.analyze(index, Duration::ZERO, window, cx);
                    }
                    Found::Missing => {}
                    Found::Changed => {
                        tab.missing = None;
                        tab.changed_on_disk = true;
                    }
                    Found::New(document, text) => this.take_text(index, *document, text, window, cx),
                }
                if again {
                    this.check_disk(id, window, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_watched_whole_and_other_documents_by_their_folder() {
        let path = |text: &str| PathBuf::from(text);
        let places = places(&[path(r"C:\a")], &[path(r"C:\a\b\1.md"), path(r"C:\c\2.md"), path(r"C:\c\3.md")]);
        assert_eq!(places.len(), 2);
        assert_eq!(places[&path(r"C:\a")], RecursiveMode::Recursive);
        assert_eq!(places[&path(r"C:\c")], RecursiveMode::NonRecursive);
    }

    #[test]
    fn a_change_is_told_and_what_was_found_is_right() {
        let folder = std::env::temp_dir().join(format!("mr-watch-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a.md");
        std::fs::write(&file, "one").unwrap();
        let (sender, mut changes) = unbounded();
        let mut watcher = start(sender).unwrap();
        watcher.watch(&folder, RecursiveMode::Recursive).unwrap();
        let (mut document, _) = Document::open(&file).unwrap();
        assert!(matches!(look(&mut document, true), Found::Same));

        std::fs::write(&file, "another text").unwrap();
        let told = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            matches!(changes.try_recv(), Ok(Some(path)) if key(&path) == key(&file))
        });
        assert!(told);
        assert!(matches!(look(&mut document, false), Found::Changed));
        assert!(matches!(look(&mut document, true), Found::New(_, text) if text == "another text"));
        std::fs::remove_file(&file).unwrap();
        assert!(matches!(look(&mut document, true), Found::Missing));
        drop(watcher);
        std::fs::remove_dir_all(folder).unwrap();
    }
}

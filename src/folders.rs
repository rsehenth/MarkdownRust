//! The folders of the side panel: their files as a tree, and what can be done to them.
use crate::chrome::{icon, icon_button, kind_icon};
use crate::commands::{Command, Run};
use crate::document::Document;
use crate::i18n::{t, tf};
use crate::settings::Side;
use crate::watch::key;
use crate::workspace::{Workspace, ask};
use gpui::{
    AnyElement, AppContext, ClipboardItem, Context, Entity, Focusable, InteractiveElement, IntoElement,
    ParentElement, PathPromptOptions, Role, ScrollStrategy, SharedString,
    StatefulInteractiveElement, Styled, Subscription, UniformListScrollHandle, Window, div,
    prelude::FluentBuilder, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, Selectable, Sizable, h_flex, v_flex};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, MOVE_FILE_FLAGS, MoveFileExW};
use windows::Win32::System::WindowsProgramming::DRIVE_FIXED;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::{
    FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW,
    SHFileOperationW,
};
use windows::core::{HSTRING, PCWSTR};

const HIDDEN: u32 = 2;

/// The folders and files that 1.3.0 never shows.
pub fn is_left_out(name: &str) -> bool {
    name.starts_with('.') || name.eq_ignore_ascii_case("node_modules") || name.to_lowercase().ends_with(".asar")
}

pub struct Entry {
    path: PathBuf,
    directory: bool,
    modified: SystemTime,
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into())
}

/// The folders and the documents directly inside a folder. Links are not followed.
fn read(folder: &Path) -> Option<Vec<Entry>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let Ok(data) = entry.metadata() else {
            continue;
        };
        let (path, directory) = (entry.path(), data.is_dir());
        let shown = directory || (data.is_file() && Document::is_known(&path));
        if shown && data.file_attributes() & HIDDEN == 0 && !is_left_out(&entry.file_name().to_string_lossy()) {
            let modified = data.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            entries.push(Entry { path, directory, modified });
        }
    }
    Some(entries)
}

/// Folders first, by name; then files, the last changed first or by name.
fn sort(entries: &mut [Entry], by_name: bool) {
    entries.sort_by_cached_key(|entry| {
        let old = entry.modified.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        let age = if entry.directory || by_name { u128::MAX } else { u128::MAX - old.as_nanos() };
        (!entry.directory, age, key(&entry.path))
    });
}

enum Listing {
    Loading,
    Missing,
    Ready(Vec<Entry>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Root,
    Folder,
    File,
    Loading,
    Missing,
    Empty,
    /// The field for the name of something new.
    New,
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    path: PathBuf,
    level: usize,
    what: What,
}

/// A name being written in the tree.
struct Naming {
    /// The folder of the new item, or the item that gets another name.
    path: PathBuf,
    rename: bool,
    directory: bool,
    input: Entity<InputState>,
    _changes: Subscription,
}

#[derive(Default)]
pub struct Tree {
    lists: HashMap<PathBuf, Listing>,
    rows: Rc<Vec<Row>>,
    naming: Option<Naming>,
    scroll: UniformListScrollHandle,
}

fn arrange(folders: &[PathBuf], unfolded: &BTreeSet<PathBuf>, lists: &HashMap<PathBuf, Listing>, new: Option<&Path>) -> Vec<Row> {
    fn inside(
        folder: &Path,
        level: usize,
        unfolded: &BTreeSet<PathBuf>,
        lists: &HashMap<PathBuf, Listing>,
        new: Option<&Path>,
        rows: &mut Vec<Row>,
    ) {
        if !unfolded.contains(folder) {
            return;
        }
        let mut row = |what| rows.push(Row { path: folder.to_owned(), level, what });
        if new == Some(folder) {
            row(What::New);
        }
        match lists.get(folder) {
            None | Some(Listing::Loading) => row(What::Loading),
            Some(Listing::Missing) => row(What::Missing),
            Some(Listing::Ready(entries)) if entries.is_empty() && new != Some(folder) => row(What::Empty),
            Some(Listing::Ready(entries)) => {
                for entry in entries {
                    let what = if entry.directory { What::Folder } else { What::File };
                    rows.push(Row { path: entry.path.clone(), level, what });
                    if entry.directory {
                        inside(&entry.path, level + 1, unfolded, lists, new, rows);
                    }
                }
            }
        }
    }
    let mut rows = Vec::new();
    for folder in folders {
        rows.push(Row { path: folder.clone(), level: 0, what: What::Root });
        inside(folder, 1, unfolded, lists, new, &mut rows);
    }
    rows
}

/// What Windows accepts as a name, without a folder in it.
fn is_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    let port = |start: &str| stem.strip_prefix(start).is_some_and(|rest| rest.chars().count() == 1 && !rest.starts_with(|c: char| c.is_ascii_alphabetic()));
    !name.trim().is_empty()
        && !name.contains(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        && !name.ends_with(['.', ' '])
        && !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        && !port("COM")
        && !port("LPT")
}

/// The name of a document: one that this program would not show again gets an extension.
fn document_name(name: &str, extension: &str) -> String {
    if Document::is_known(Path::new(name)) { name.to_owned() } else { format!("{name}.{extension}") }
}

/// Gives another name, and never replaces what already has it.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    // SAFETY: both are texts that live through the call.
    unsafe { MoveFileExW(&HSTRING::from(from), &HSTRING::from(to), MOVE_FILE_FLAGS(0)) }
        .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xFFFF))
}

/// Whether Windows keeps a Recycle Bin where this is: only the drives inside the computer have one.
fn has_bin(path: &Path) -> bool {
    let root = path.components().next().map(|drive| Path::new(drive.as_os_str()).join("\\"));
    // SAFETY: the text lives through the call.
    root.is_some_and(|root| unsafe { GetDriveTypeW(&HSTRING::from(root.as_path())) } == DRIVE_FIXED)
}

/// Sends to the Recycle Bin. Windows itself asks when the place has none. `false` when given up.
fn recycle(path: &Path) -> io::Result<bool> {
    let from: Vec<u16> = path.to_string_lossy().encode_utf16().chain([0, 0]).collect();
    let mut work = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING).0 as u16,
        ..Default::default()
    };
    // SAFETY: a thread of its own calls this; the list ends in two zeros and lives through the call.
    let code = unsafe {
        let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let code = SHFileOperationW(&mut work);
        if started {
            CoUninitialize();
        }
        code
    };
    match code {
        0 => Ok(!work.fAnyOperationsAborted.as_bool()),
        code => Err(io::Error::other(format!("0x{code:X}"))),
    }
}

impl Workspace {
    fn arrange(&mut self, cx: &mut Context<Self>) {
        let new = self.tree.naming.as_ref().filter(|naming| !naming.rename);
        let new = new.map(|naming| naming.path.as_path());
        let rows = arrange(&self.session.folders, &self.session.unfolded, &self.tree.lists, new);
        self.tree.rows = Rc::new(rows);
        cx.notify();
    }

    fn read_folder(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        self.tree.lists.entry(folder.clone()).or_insert(Listing::Loading);
        cx.spawn(async move |this, cx| {
            let place = folder.clone();
            let entries = cx.background_executor().spawn(async move { read(&place) }).await;
            let _ = this.update(cx, |this, cx| {
                let listing = match entries {
                    Some(mut entries) => {
                        sort(&mut entries, this.settings.sort_by_name);
                        let lists = &this.tree.lists;
                        let open = entries.iter().filter(|entry| {
                            entry.directory
                                && this.session.unfolded.contains(&entry.path)
                                && !lists.contains_key(&entry.path)
                        });
                        let open: Vec<_> = open.map(|entry| entry.path.clone()).collect();
                        open.into_iter().for_each(|folder| this.read_folder(folder, cx));
                        Listing::Ready(entries)
                    }
                    None => Listing::Missing,
                };
                // Closed meanwhile.
                if let Some(old) = this.tree.lists.get_mut(&folder) {
                    *old = listing;
                    this.arrange(cx);
                }
            });
        })
        .detach();
    }

    /// Reads again the folders on the screen that `changed` names.
    pub fn refresh_folders(&mut self, changed: impl Fn(&Path) -> bool, cx: &mut Context<Self>) {
        let lists = self.tree.lists.keys().filter(|folder| changed(folder));
        let folders: Vec<_> = lists.cloned().collect();
        folders.into_iter().for_each(|folder| self.read_folder(folder, cx));
    }

    pub fn load_folders(&mut self, cx: &mut Context<Self>) {
        let folders = self.session.folders.clone();
        folders.into_iter().for_each(|folder| self.read_folder(folder, cx));
        self.arrange(cx);
    }

    /// Shows one side of the panel, opening it.
    pub fn show_side(&mut self, side: Side, cx: &mut Context<Self>) {
        self.settings.side = side;
        if self.narrow {
            self.overlay = Some(Command::Sidebar);
        } else {
            self.settings.outline = true;
        }
        self.save_settings(cx);
        cx.notify();
    }

    pub fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    paths.iter().for_each(|path| this.add_folder(path, window, cx));
                });
            }
        })
        .detach();
    }

    pub fn add_folder(&mut self, folder: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let folder = std::path::absolute(folder).unwrap_or(folder.to_owned());
        self.show_side(Side::Files, cx);
        if self.session.folders.iter().any(|old| key(old) == key(&folder)) {
            self.message = t("sideBar.tree.folderAlreadyAdded");
            return;
        }
        self.session.folders.push(folder.clone());
        self.session.unfolded.insert(folder.clone());
        self.read_folder(folder, cx);
        self.arrange(cx);
        self.tree.scroll.scroll_to_item(self.tree.rows.len().saturating_sub(1), ScrollStrategy::Bottom);
        self.save_session(window, cx);
    }

    fn remove_folder(&mut self, folder: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.session.folders.retain(|old| old != folder);
        self.forget_folder(folder);
        self.arrange(cx);
        self.save_session(window, cx);
    }

    /// Drops what is known of a folder, except what another folder of the panel shows.
    fn forget_folder(&mut self, folder: &Path) {
        let folders = self.session.folders.clone();
        let gone = |path: &PathBuf| path.starts_with(folder) && !folders.iter().any(|own| path.starts_with(own));
        self.tree.lists.retain(|path, _| !gone(path));
        self.session.unfolded.retain(|path| !gone(path));
    }

    fn fold(&mut self, folder: &Path, cx: &mut Context<Self>) {
        if self.session.unfolded.remove(folder) {
            self.tree.lists.retain(|path, _| !path.starts_with(folder));
        } else {
            self.session.unfolded.insert(folder.to_owned());
            self.read_folder(folder.to_owned(), cx);
        }
        self.arrange(cx);
    }

    // --- Names ----------------------------------------------------------------------------

    /// Opens the field for a new item inside `path`, or for another name of `path`.
    fn start_naming(&mut self, path: PathBuf, rename: bool, directory: bool, window: &mut Window, cx: &mut Context<Self>) {
        let old = if rename { file_name(&path) } else { String::new() };
        let stem = if directory { old.len() } else { Path::new(&old).file_stem().map_or(0, |stem| stem.len()) };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(old));
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.set_selected_range(0..stem, cx);
        });
        let changes = cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => this.finish_naming(window, cx),
            InputEvent::Blur => {
                this.stop_naming(cx);
            }
            _ => {}
        });
        if !rename && self.session.unfolded.insert(path.clone()) {
            self.read_folder(path.clone(), cx);
        }
        self.tree.naming = Some(Naming { path, rename, directory, input, _changes: changes });
        self.arrange(cx);
    }

    /// Gives up the name being written. `false` when there was none.
    pub fn stop_naming(&mut self, cx: &mut Context<Self>) -> bool {
        let was = self.tree.naming.take().is_some();
        if was {
            self.arrange(cx);
        }
        was
    }

    pub fn naming_has_focus(&self, window: &Window, cx: &gpui::App) -> bool {
        self.tree.naming.as_ref().is_some_and(|naming| naming.input.focus_handle(cx).is_focused(window))
    }

    fn finish_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.tree.naming.take() else {
            return;
        };
        let name = naming.input.read(cx).value().trim().to_owned();
        self.arrange(cx);
        self.focus_editor(window, cx);
        if name.is_empty() {
            return;
        }
        let result = if is_name(&name) {
            self.give_name(&naming, &name, window, cx)
        } else {
            Err(io::Error::other(t("app.folders.badName").to_string()))
        };
        if let Err(error) = result {
            let detail = match error.kind() {
                io::ErrorKind::AlreadyExists => t("app.folders.exists"),
                _ => error.to_string().into(),
            };
            self.tell(tf("app.folders.failed", &[("name", &name)]), detail, window, cx);
        }
    }

    fn give_name(&mut self, naming: &Naming, name: &str, window: &mut Window, cx: &mut Context<Self>) -> io::Result<()> {
        let path = &naming.path;
        if !naming.rename {
            if naming.directory {
                fs::create_dir(path.join(name))?;
            } else {
                let file = path.join(document_name(name, "md"));
                fs::File::create_new(&file)?;
                self.open_path(&file, window, cx);
            }
            self.read_folder(path.clone(), cx);
            return Ok(());
        }
        let extension = path.extension().unwrap_or_default().to_string_lossy();
        let name = if naming.directory { name.to_owned() } else { document_name(name, &extension) };
        let Some(folder) = path.parent().filter(|_| name != file_name(path)) else {
            return Ok(());
        };
        let new = folder.join(name);
        rename(path, &new)?;
        self.moved(path, &new, window, cx);
        self.read_folder(folder.to_owned(), cx);
        Ok(())
    }

    /// Everything that knew `old` by its name follows it.
    fn moved(&mut self, old: &Path, new: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let after = |path: &Path| {
            let rest = path.strip_prefix(old).ok()?;
            Some(if rest.as_os_str().is_empty() { new.to_owned() } else { new.join(rest) })
        };
        let follow = |path: &mut PathBuf| {
            if let Some(new) = after(path) {
                *path = new;
            }
        };
        self.session.places.iter_mut().for_each(|place| follow(&mut place.path));
        self.session.bookmarks.iter_mut().for_each(|mark| follow(&mut mark.path));
        self.settings.recent.iter_mut().for_each(follow);
        let unfolded = std::mem::take(&mut self.session.unfolded).into_iter();
        self.session.unfolded = unfolded.map(|path| after(&path).unwrap_or(path)).collect();
        self.tree.lists.retain(|path, _| !path.starts_with(old));
        let tabs = self.tabs.iter().filter_map(|tab| Some((tab.id, after(tab.document.path.as_ref()?)?)));
        let tabs: Vec<_> = tabs.collect();
        tabs.into_iter().for_each(|(id, path)| self.take_path(id, path, window, cx));
    }

    /// What deleting this would do, to be read before it happens.
    fn trash_detail(&self, path: &Path) -> String {
        let mut detail = vec![t(match (has_bin(path), path.is_dir()) {
            (false, _) => "app.folders.noBin",
            (_, true) => "app.folders.binFolder",
            _ => "app.folders.binFile",
        })];
        let inside = |tab: &&crate::workspace::Tab| tab.document.path.as_ref().is_some_and(|own| own.starts_with(path));
        for (dirty, text) in [(false, "app.folders.willClose"), (true, "app.folders.staysOpen")] {
            if self.tabs.iter().filter(inside).any(|tab| tab.dirty == dirty) {
                detail.push(t(text));
            }
        }
        detail.join("\n\n")
    }

    fn trash(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let name = file_name(&path);
            let answers = [t("contextMenu.sideBar.moveToTrash"), t("dialog.cancel")];
            let detail = this.update(cx, |this, _| this.trash_detail(&path)).unwrap_or_default();
            if ask(&tf("dialog.moveToTrash", &[("name", &name)]), Some(&detail), &answers, cx).await != 0 {
                return;
            }
            // Unsaved text stays open, and then says that its file is gone.
            let inside = this.update(cx, |this, _| {
                let own = |tab: &&crate::workspace::Tab| tab.document.path.as_ref().is_some_and(|own| own.starts_with(&path));
                let tabs = this.tabs.iter().filter(own).filter(|tab| !tab.dirty);
                tabs.map(|tab| (tab.id, tab.revision)).collect::<Vec<_>>()
            });
            let (sender, receiver) = futures::channel::oneshot::channel();
            let place = path.clone();
            std::thread::spawn(move || sender.send(recycle(&place)));
            let result = receiver.await.unwrap_or(Err(io::ErrorKind::Other.into()));
            let _ = this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(true) => {
                        for (id, revision) in inside.unwrap_or_default() {
                            if this.position(id).is_some_and(|index| this.tabs[index].revision == revision) {
                                this.remove_tab(id, window, cx);
                            }
                        }
                    }
                    Ok(false) => {}
                    Err(error) => {
                        let title = tf("app.folders.failed", &[("name", &name)]);
                        this.tell(title, error.to_string().into(), window, cx);
                    }
                }
                let folder = path.parent().map(key);
                this.refresh_folders(|own| Some(key(own)) == folder, cx);
            });
        })
        .detach();
    }

    // --- The panel ------------------------------------------------------------------------

    fn row_menu(&self, row: &Row, cx: &Context<Self>) -> impl Fn(PopupMenu) -> PopupMenu + use<> {
        let this = cx.weak_entity();
        let Row { path, what, .. } = row.clone();
        type Act = fn(&mut Workspace, PathBuf, bool, &mut Window, &mut Context<Workspace>);
        move |mut menu| {
            let item = |key: &str, act: Act| {
                let (this, path) = (this.clone(), path.clone());
                PopupMenuItem::new(t(key)).on_click(move |_, window, _| {
                    let (this, path) = (this.clone(), path.clone());
                    // The menu gives the focus back to the document as it closes: a name being written before that
                    // would lose it, and what the person types would go to the document.
                    window.on_next_frame(move |window, cx| {
                        let _ = this.update(cx, |this, cx| act(this, path, what != What::File, window, cx));
                    });
                })
            };
            if what != What::File {
                menu = menu
                    .item(item("contextMenu.sideBar.newFile", |this, path, _, window, cx| {
                        this.start_naming(path, false, false, window, cx);
                    }))
                    .item(item("contextMenu.sideBar.newDirectory", |this, path, _, window, cx| {
                        this.start_naming(path, false, true, window, cx);
                    }))
                    .separator();
            }
            if what == What::File {
                menu = menu
                    .item(item("app.folders.open", |this, path, _, window, cx| {
                        this.overlay = None;
                        this.record_nav(cx);
                        this.open_path(&path, window, cx);
                    }))
                    .separator();
            }
            if what == What::Root {
                menu = menu.item(item("sideBar.tree.removeFolder", |this, path, _, window, cx| {
                    this.remove_folder(&path, window, cx);
                }));
            } else {
                menu = menu
                    .item(item("contextMenu.sideBar.rename", |this, path, folder, window, cx| {
                        this.start_naming(path, true, folder, window, cx);
                    }))
                    .item(item("contextMenu.sideBar.moveToTrash", |this, path, _, window, cx| {
                        this.trash(path, window, cx);
                    }));
            }
            menu.separator()
                .item(item("contextMenu.sideBar.copyPath", |_, path, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()));
                }))
                .item(item("contextMenu.sideBar.showInFolder", |_, path, _, _, cx| cx.reveal_path(&path)))
        }
    }

    fn render_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let row = &self.tree.rows[index];
        let line = h_flex().h(px(26.)).w_full().pl(px(4. + 14. * row.level as f32)).pr_1().gap_1p5().text_sm();
        let naming = self.tree.naming.as_ref().filter(|naming| {
            naming.path == row.path && naming.rename == (row.what != What::New) && row.what != What::Root
        });
        let folder = !matches!(row.what, What::File);
        if let Some(naming) = naming {
            let label = match (naming.rename, naming.directory) {
                (true, _) => "contextMenu.sideBar.rename",
                (_, true) => "contextMenu.sideBar.newDirectory",
                _ => "contextMenu.sideBar.newFile",
            };
            let field = Input::new(&naming.input).xsmall().aria_label(t(label));
            return line.child(div().flex_1().child(field)).into_any_element();
        }
        let note = |text: &str| line_note(text, colors);
        match row.what {
            What::New => return line.into_any_element(),
            What::Loading => return line.child(note("sideBar.tree.loadingFolder")).into_any_element(),
            What::Empty => return line.child(note("app.folders.empty")).into_any_element(),
            What::Missing => {
                let path = row.path.clone();
                let retry = Button::new(("retry", index)).ghost().xsmall().label(t("sideBar.tree.retryFolder"));
                let retry = retry.on_click(cx.listener(move |this, _, _, cx| this.read_folder(path.clone(), cx)));
                return line.child(note("sideBar.tree.unavailableFolder")).child(retry).into_any_element();
            }
            _ => {}
        }
        let open = folder && self.session.unfolded.contains(&row.path);
        let active = self.tab().and_then(|tab| tab.document.path.as_ref()) == Some(&row.path);
        let name = SharedString::from(file_name(&row.path));
        let image = match (folder, open) {
            (true, true) => "folder-open",
            (true, false) => "folder",
            _ => kind_icon(Document::kind_of(&row.path)),
        };
        let menu = self.row_menu(row, cx);
        let (click, keys) = (row.clone(), row.clone());
        line.id(("file", index))
            .role(Role::TreeItem)
            .aria_label(name.clone())
            .aria_level(row.level + 1)
            .aria_selected(active)
            .when(folder, |row| row.aria_expanded(open))
            .tab_index(0)
            .rounded_md()
            .cursor_pointer()
            .hover(|row| row.bg(colors.accent))
            .focus_visible(|row| row.bg(colors.accent))
            .when(active, |row| row.bg(colors.primary.opacity(0.18)))
            .child(icon(image).size_4().flex_shrink_0().text_color(colors.muted_foreground))
            .child(div().min_w_0().truncate().child(name))
            .on_click(cx.listener(move |this, _, window, cx| {
                if folder {
                    return this.fold(&click.path, cx);
                }
                this.overlay = None;
                this.record_nav(cx);
                this.open_path(&click.path, window, cx);
            }))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                let path = keys.path.clone();
                match event.keystroke.key.as_str() {
                    "left" if open => this.fold(&path, cx),
                    "right" if folder && !open => this.fold(&path, cx),
                    "f2" if keys.what != What::Root => this.start_naming(path, true, folder, window, cx),
                    "delete" if keys.what != What::Root => this.trash(path, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .context_menu(move |own, _, _| menu(own))
            .into_any_element()
    }

    /// What the tree shows, for the test scripts.
    pub fn tree_names(&self) -> Vec<String> {
        self.tree.rows.iter().map(|row| format!("{} {:?} {}", row.level, row.what, file_name(&row.path))).collect()
    }

    pub fn folder_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let by_name = self.settings.sort_by_name;
        let sort_button = icon_button("sort-by-name", "arrow-down-a-z", t("app.folders.byName"))
            .toggled(by_name)
            .selected(by_name)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.settings.sort_by_name = !by_name;
                this.save_settings(cx);
                for listing in this.tree.lists.values_mut() {
                    if let Listing::Ready(entries) = listing {
                        sort(entries, !by_name);
                    }
                }
                this.arrange(cx);
            }));
        let add = crate::chrome::tool("add-folder", "folder-plus", Command::OpenFolder);
        vec![sort_button.into_any_element(), add.into_any_element()]
    }

    pub fn render_files(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        if self.session.folders.is_empty() {
            return v_flex()
                .p_3()
                .gap_3()
                .items_start()
                .child(div().text_sm().text_color(colors.muted_foreground).child(t("sideBar.search.noFolderOpen")))
                .child(
                    Button::new("first-folder")
                        .small()
                        .icon(icon("folder-open"))
                        .label(t("sideBar.tree.openFolder"))
                        .on_click(|_, window, cx| window.dispatch_action(Box::new(Run(Command::OpenFolder)), cx)),
                )
                .into_any_element();
        }
        let list = uniform_list(
            "files",
            self.tree.rows.len(),
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                range.map(|index| this.render_row(index, cx)).collect::<Vec<_>>()
            }),
        );
        div()
            .id("file-tree")
            .role(Role::Tree)
            .aria_label(t("sideBar.icons.files"))
            .relative()
            .flex_1()
            .min_h_0()
            .px_1p5()
            .child(list.track_scroll(&self.tree.scroll).size_full())
            .vertical_scrollbar(&self.tree.scroll)
            .into_any_element()
    }
}

fn line_note(key: &str, colors: gpui_component::ThemeColor) -> gpui::Div {
    div().flex_1().min_w_0().truncate().text_color(colors.muted_foreground).child(t(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("mr-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn only_documents_and_folders_are_listed_in_order() {
        let folder = scratch("tree");
        for name in ["zeta", "Alpha", ".git", "node_modules"] {
            fs::create_dir_all(folder.join(name)).unwrap();
        }
        for name in ["b.md", "a.txt", "photo.png", ".hidden.md", "app.asar"] {
            fs::write(folder.join(name), "x").unwrap();
        }
        let later = SystemTime::now() + std::time::Duration::from_secs(60);
        fs::File::options().write(true).open(folder.join("b.md")).unwrap().set_modified(later).unwrap();
        let names = |entries: &[Entry]| entries.iter().map(|entry| file_name(&entry.path)).collect::<Vec<_>>();
        let mut entries = read(&folder).unwrap();
        sort(&mut entries, false);
        assert_eq!(names(&entries), ["Alpha", "zeta", "b.md", "a.txt"]);
        sort(&mut entries, true);
        assert_eq!(names(&entries), ["Alpha", "zeta", "a.txt", "b.md"]);

        let lists = HashMap::from([(folder.clone(), Listing::Ready(entries))]);
        let mut unfolded = BTreeSet::new();
        assert_eq!(arrange(std::slice::from_ref(&folder), &unfolded, &lists, None).len(), 1);
        unfolded.insert(folder.clone());
        unfolded.insert(folder.join("zeta"));
        let rows = arrange(std::slice::from_ref(&folder), &unfolded, &lists, Some(&folder));
        let whats: Vec<_> = rows.iter().map(|row| row.what).collect();
        use What::*;
        assert_eq!(whats, [Root, New, Folder, Folder, Loading, File, File]);
        assert!(read(&folder.join("none")).is_none());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn another_name_never_replaces_a_file() {
        let folder = scratch("rename");
        let (a, b) = (folder.join("a.md"), folder.join("b.md"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        assert_eq!(rename(&a, &b).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!((fs::read(&a).unwrap(), fs::read(&b).unwrap()), (b"a".to_vec(), b"b".to_vec()));
        rename(&a, &folder.join("A.md")).unwrap();
        assert!(read(&folder).unwrap().iter().any(|entry| file_name(&entry.path) == "A.md"));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn names_that_windows_or_the_tree_cannot_hold() {
        for good in ["a.md", "ação 1.md", "COM10.md", "comum"] {
            assert!(is_name(good), "{good}");
        }
        for bad in ["", " ", "a/b", r"..\a", "..", "a:b", "nul", "NUL.md", "com1.txt", "a.", "a ", "x\n"] {
            assert!(!is_name(bad), "{bad}");
        }
        assert_eq!(document_name("notes.v2", "md"), "notes.v2.md");
        assert_eq!(document_name("notes.TXT", "md"), "notes.TXT");
    }
}

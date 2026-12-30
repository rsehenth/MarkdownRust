//! Search in the documents of the open folders, outside the interface thread.
use crate::chrome::{icon, icon_button, kind_icon};
use crate::commands::{Command, Run};
use crate::document::Document;
use crate::find::{Matcher, SearchOptions, compile_matcher, find_ranges};
use crate::folders::is_left_out;
use crate::i18n::{t, tf};
use crate::settings::Side;
use crate::workspace::Workspace;
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{
    AnyElement, AppContext, Context, Entity, FontWeight, HighlightStyle, InteractiveElement,
    IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, StyledText,
    Subscription, Task, UniformListScrollHandle, Window, div, prelude::FluentBuilder, px,
    uniform_list,
};
use gpui_component::button::Button;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, Selectable, Sizable, h_flex, v_flex};
use ignore::WalkBuilder;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The search ends at this many documents, as in 1.3.0, or at this many places.
const FILES: usize = 100;
const PLACES: usize = 5000;
/// Larger files are left out, and the panel says so.
const LARGEST: u64 = 64 * 1024 * 1024;
/// Text shown before and after what was found.
const AROUND: (usize, usize) = (24, 120);

#[derive(Debug, PartialEq)]
struct Hit {
    offset: usize,
    line: usize,
    text: String,
    found: Range<usize>,
}

#[derive(Debug)]
struct Found {
    path: PathBuf,
    hits: Vec<Hit>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct End {
    /// Something could not be read.
    partial: bool,
    /// There is more than what is shown.
    limited: bool,
}

/// Stops the thread that searches when nobody waits for it.
struct Stop(Arc<AtomicBool>);

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub struct Search {
    field: Option<(Entity<InputState>, Subscription)>,
    options: SearchOptions,
    found: Rc<Vec<Found>>,
    closed: HashSet<usize>,
    /// The document of each row, and the place in it unless the row names the document.
    rows: Rc<Vec<(usize, Option<usize>)>>,
    end: Option<End>,
    error: Option<String>,
    work: Option<Task<()>>,
    scroll: UniformListScrollHandle,
}

/// The first places, up to `most`: a single letter is in a large log a million times.
fn hits(text: &str, matcher: &Matcher, most: usize) -> Vec<Hit> {
    let (mut line, mut seen) = (1, 0);
    let hit = |range: Range<usize>| {
        line += text[seen..range.start].matches('\n').count();
        seen = range.start;
        let start = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
        let start = start + text[start..range.start].len() - text[start..range.start].trim_start().len();
        let near = text.floor_char_boundary(range.start.saturating_sub(AROUND.0)).max(start);
        let end = text[range.start..].find('\n').map_or(text.len(), |at| range.start + at);
        let end = text.ceil_char_boundary((range.start + AROUND.1).min(text.len())).min(end);
        let mark = if near > start { "…" } else { "" };
        let at = mark.len() + range.start - near;
        Hit {
            offset: range.start,
            line,
            text: format!("{mark}{}", &text[near..end]),
            found: at..at + range.end.min(end) - range.start,
        }
    };
    find_ranges(text, matcher).into_iter().take(most).map(hit).collect()
}

/// `unsaved` holds the text of the open documents that the disk does not have yet.
fn look(folders: &[PathBuf], matcher: &Matcher, unsaved: &HashMap<PathBuf, String>, stop: &AtomicBool, told: &UnboundedSender<Found>) -> End {
    let (mut end, mut files, mut places, mut seen) = (End::default(), 0, 0, HashSet::new());
    // shortcut: one thread reads the files; use `build_parallel` when folders of many thousands need it.
    for folder in folders {
        let walk = WalkBuilder::new(folder)
            .require_git(false)
            .filter_entry(|entry| entry.depth() == 0 || !is_left_out(&entry.file_name().to_string_lossy()))
            .build();
        for entry in walk {
            if stop.load(Ordering::Relaxed) {
                return end;
            }
            let Ok(entry) = entry else {
                end.partial = true;
                continue;
            };
            let path = entry.path();
            if !entry.file_type().is_some_and(|kind| kind.is_file()) || !Document::is_known(path) || !seen.insert(path.to_owned()) {
                continue;
            }
            let read;
            let text = match unsaved.get(path) {
                Some(text) => text,
                None if entry.metadata().is_ok_and(|data| data.len() <= LARGEST) => match Document::open(path) {
                    Ok((_, text)) => {
                        read = text;
                        &read
                    }
                    Err(_) => {
                        end.partial = true;
                        continue;
                    }
                },
                None => {
                    end.partial = true;
                    continue;
                }
            };
            // One more than there is room for tells that there are others.
            let mut hits = hits(text, matcher, PLACES - places + 1);
            if hits.is_empty() {
                continue;
            }
            if files == FILES || places == PLACES {
                end.limited = true;
                return end;
            }
            end.limited |= hits.len() > PLACES - places;
            hits.truncate(PLACES - places);
            (files, places) = (files + 1, places + hits.len());
            if told.unbounded_send(Found { path: path.to_owned(), hits }).is_err() {
                return end;
            }
        }
    }
    end
}

impl Workspace {
    pub fn open_folder_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_side(Side::Search, cx);
        if self.search.field.is_none() {
            let field = cx.new(|cx| InputState::new(window, cx).placeholder(t("sideBar.search.searchInFolders")));
            let changes = cx.subscribe_in(&field, window, |this, _, event, _, cx| match event {
                InputEvent::Change => this.search_folders(Duration::from_millis(300), cx),
                InputEvent::PressEnter { .. } => this.search_folders(Duration::ZERO, cx),
                _ => {}
            });
            self.search.field = Some((field, changes));
        }
        if let Some((field, _)) = &self.search.field {
            field.update(cx, |field, cx| {
                field.focus(window, cx);
                field.select_all(window, cx);
            });
        }
    }

    fn search_folders(&mut self, wait: Duration, cx: &mut Context<Self>) {
        let Some(query) = self.search.field.as_ref().map(|(field, _)| field.read(cx).value().to_string()) else {
            return;
        };
        let search = &mut self.search;
        search.work = None;
        search.error = None;
        let matcher = match compile_matcher(&query, search.options) {
            Ok(Some(matcher)) => matcher,
            other => {
                search.error = other.err();
                search.end = None;
                search.found = Rc::default();
                search.rows = Rc::default();
                return cx.notify();
            }
        };
        let folders = self.session.folders.clone();
        search.work = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let unsaved = this.update(cx, |this, cx| {
                let search = &mut this.search;
                (search.found, search.rows, search.end) = Default::default();
                search.closed.clear();
                cx.notify();
                let dirty = this.tabs.iter().filter(|tab| tab.dirty);
                dirty.filter_map(|tab| Some((tab.document.path.clone()?, tab.text(cx)))).collect::<HashMap<_, _>>()
            });
            let Ok(unsaved) = unsaved else {
                return;
            };
            let (sender, mut receiver) = unbounded();
            let stop = Stop(Arc::default());
            let stopped = stop.0.clone();
            let work = cx.background_executor().spawn(async move { look(&folders, &matcher, &unsaved, &stopped, &sender) });
            while let Some(first) = receiver.next().await {
                let mut more = vec![first];
                while let Ok(next) = receiver.try_recv() {
                    more.push(next);
                }
                let _ = this.update(cx, |this, cx| {
                    match Rc::get_mut(&mut this.search.found) {
                        Some(found) => found.extend(more),
                        None => return,
                    }
                    this.search.arrange();
                    cx.notify();
                });
            }
            let end = work.await;
            let _ = this.update(cx, |this, cx| {
                this.search.end = Some(end);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn go_to_hit(&mut self, file: usize, hit: usize, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.search.found.clone();
        let Some(file) = found.get(file) else {
            return;
        };
        self.overlay = None;
        self.record_nav(cx);
        self.open_path(&file.path, window, cx);
        if self.tab().is_some_and(|tab| tab.is_at(&file.path)) {
            self.go_to(file.hits[hit].offset, true, window, cx);
        }
    }

    /// The documents found and their places, for the test scripts.
    pub fn found_names(&self) -> Vec<String> {
        let name = |found: &Found| format!("{} {}", found.path.file_name().unwrap_or_default().display(), found.hits.len());
        self.search.found.iter().map(name).collect()
    }

    pub fn render_search(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let search = &self.search;
        let options = search.options;
        let toggle = |id: &'static str, name, label, on: bool, flip: fn(&mut SearchOptions)| {
            let button = icon_button(id, name, t(label)).toggled(on).selected(on);
            button.when(on, |button| button.text_color(colors.primary)).on_click(cx.listener(move |this, _, _, cx| {
                flip(&mut this.search.options);
                this.search_folders(Duration::ZERO, cx);
            }))
        };
        let quiet = |text: SharedString| div().text_xs().text_color(colors.muted_foreground).child(text);
        if self.session.folders.is_empty() {
            return v_flex()
                .p_3()
                .gap_3()
                .items_start()
                .child(quiet(t("sideBar.search.noFolderOpen")).text_sm())
                .child(
                    Button::new("search-folder")
                        .small()
                        .icon(icon("folder-open"))
                        .label(t("sideBar.tree.openFolder"))
                        .on_click(|_, window, cx| window.dispatch_action(Box::new(Run(Command::OpenFolder)), cx)),
                )
                .into_any_element();
        }
        let field = search.field.as_ref().map(|(field, _)| Input::new(field).small().aria_label(t("sideBar.search.searchInFolders")));
        let running = search.work.is_some() && search.end.is_none() && search.error.is_none();
        let places: usize = search.found.iter().map(|file| file.hits.len()).sum();
        let count = tf(
            "app.folders.count",
            &[("count", &places.to_string()), ("files", &search.found.len().to_string())],
        );
        let end = search.end.unwrap_or_default();
        let state = v_flex()
            .id("search-state")
            .role(Role::Status)
            .px_3()
            .pb_1()
            .gap_1()
            .children(search.error.clone().map(|error| div().text_xs().text_color(colors.danger).child(error)))
            .when(places > 0, |state| state.child(quiet(count)))
            .when(running, |state| {
                state.child(h_flex().gap_2().child(quiet(t("app.folders.searching")).flex_1()).child(
                    Button::new("stop-search").xsmall().label(t("sideBar.search.cancel")).on_click(cx.listener(|this, _, _, cx| {
                        this.search.work = None;
                        cx.notify();
                    })),
                ))
            })
            .when(places == 0 && search.end.is_some(), |state| state.child(quiet(t("sideBar.search.noResultsFound"))))
            .when(end.limited, |state| state.child(quiet(t("app.folders.limited"))))
            .when(end.partial, |state| state.child(quiet(t("app.folders.partial"))));
        let list = uniform_list(
            "search-rows",
            search.rows.len(),
            cx.processor(|this, range: Range<usize>, _, cx| {
                range.map(|index| this.render_found(index, cx)).collect::<Vec<_>>()
            }),
        );
        v_flex()
            .flex_1()
            .min_h_0()
            .gap_1()
            .child(
                v_flex().px_2().gap_1().children(field).child(
                    h_flex()
                        .child(toggle("fs-case", "case-sensitive", "search.caseSensitive", options.match_case, |o| o.match_case = !o.match_case))
                        .child(toggle("fs-word", "whole-word", "search.wholeWord", options.whole_word, |o| o.whole_word = !o.whole_word))
                        .child(toggle("fs-regex", "regex", "search.useRegex", options.use_regex, |o| o.use_regex = !o.use_regex)),
                ),
            )
            .child(state)
            .child(
                div()
                    .id("search-list")
                    .role(Role::Tree)
                    .aria_label(t("sideBar.search.searchInFolders"))
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .px_1p5()
                    .child(list.track_scroll(&search.scroll).size_full())
                    .vertical_scrollbar(&search.scroll),
            )
            .into_any_element()
    }

    fn render_found(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let (file, hit) = self.search.rows[index];
        let found = &self.search.found[file];
        let row = h_flex()
            .id(("found", index))
            .role(Role::TreeItem)
            .tab_index(0)
            .h(px(24.))
            .w_full()
            .px_1()
            .gap_1p5()
            .text_xs()
            .rounded_md()
            .cursor_pointer()
            .hover(|row| row.bg(colors.accent))
            .focus_visible(|row| row.bg(colors.accent));
        if let Some(hit) = hit {
            let place = &found.hits[hit];
            let style = HighlightStyle {
                color: Some(colors.primary),
                font_weight: Some(FontWeight::BOLD),
                ..Default::default()
            };
            let text = StyledText::new(place.text.clone()).with_highlights([(place.found.clone(), style)]);
            return row
                .aria_label(format!("{}: {}", place.line, place.text))
                .aria_level(2usize)
                .pl_5()
                .child(div().flex_shrink_0().text_color(colors.muted_foreground).child(place.line.to_string()))
                .child(div().min_w_0().truncate().child(text))
                .on_click(cx.listener(move |this, _, window, cx| this.go_to_hit(file, hit, window, cx)))
                .into_any_element();
        }
        let closed = self.search.closed.contains(&file);
        let name = found.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // From the name of the open folder on.
        let root = self.session.folders.iter().find(|folder| found.path.starts_with(folder)).and_then(|folder| folder.parent());
        let place = found.path.parent().map(|folder| root.and_then(|root| folder.strip_prefix(root).ok()).unwrap_or(folder));
        let place = place.map(|folder| folder.display().to_string()).unwrap_or_default();
        let hint = SharedString::from(found.path.display().to_string());
        row.aria_label(name.clone())
            .aria_level(1usize)
            .aria_expanded(!closed)
            .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(hint.clone()).build(window, cx))
            .child(icon(if closed { "chevron-right" } else { "chevron-down" }).size_3p5().flex_shrink_0())
            .child(icon(kind_icon(Document::kind_of(&found.path))).size_3p5().flex_shrink_0())
            .child(div().flex_shrink_0().max_w(px(180.)).truncate().font_weight(FontWeight::MEDIUM).child(name))
            .child(div().flex_1().min_w_0().truncate().text_color(colors.muted_foreground).child(place))
            .child(div().flex_shrink_0().text_color(colors.muted_foreground).child(found.hits.len().to_string()))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.search.closed.remove(&file) {
                    this.search.closed.insert(file);
                }
                this.search.arrange();
                cx.notify();
            }))
            .into_any_element()
    }
}

impl Search {
    fn arrange(&mut self) {
        let mut rows = Vec::new();
        for (index, file) in self.found.iter().enumerate() {
            rows.push((index, None));
            if !self.closed.contains(&index) {
                rows.extend((0..file.hits.len()).map(|hit| (index, Some(hit))));
            }
        }
        self.rows = Rc::new(rows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn matcher(query: &str, use_regex: bool) -> Matcher {
        compile_matcher(query, SearchOptions { use_regex, ..Default::default() }).unwrap().unwrap()
    }

    #[test]
    fn a_place_has_its_line_and_the_text_around_it() {
        let text = "Ação um\n  longe, muito longe daqui, uma ação\nfim";
        let places = hits(text, &matcher("AÇÃO", false), PLACES);
        assert_eq!(hits(text, &matcher("AÇÃO", false), 1).len(), 1);
        assert_eq!(places.iter().map(|hit| hit.line).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(places[0].text, "Ação um");
        assert!(places[1].text.starts_with('…') && places[1].text.ends_with("uma ação"));
        for place in &places {
            assert_eq!(place.text[place.found.clone()].to_lowercase(), "ação");
            assert!(text[place.offset..].to_lowercase().starts_with("ação"));
        }
        // Over several lines, only the first is shown.
        let places = hits("a\nb\nc", &matcher(r"a\nb", true), PLACES);
        assert_eq!((places[0].text.as_str(), places[0].found.clone()), ("a", 0..1));
    }

    #[test]
    fn the_search_reads_only_documents_and_respects_what_is_left_out() {
        let folder = std::env::temp_dir().join(format!("mr-search-{}", std::process::id()));
        for name in ["sub", "node_modules", "build", ".git"] {
            fs::create_dir_all(folder.join(name)).unwrap();
        }
        let files = ["a.md", "sub/b.txt", "node_modules/c.md", "build/d.md", ".git/e.md", "f.png", "open.md"];
        for name in files {
            fs::write(folder.join(name), "one needle here").unwrap();
        }
        fs::write(folder.join(".gitignore"), "build/\n").unwrap();
        fs::write(folder.join("damaged.md"), [b'x', 0, 1]).unwrap();
        let unsaved = HashMap::from([(folder.join("open.md"), "nothing now".to_owned())]);
        let (sender, mut receiver) = unbounded();
        let stop = AtomicBool::new(false);
        // The same folder twice does not repeat results.
        let folders = [folder.clone(), folder.join("sub")];
        let end = look(&folders, &matcher("needle", false), &unsaved, &stop, &sender);
        let mut found = Vec::new();
        while let Ok(file) = receiver.try_recv() {
            found.push(file.path.strip_prefix(&folder).unwrap().to_string_lossy().replace('\\', "/"));
        }
        found.sort();
        assert_eq!(found, ["a.md", "sub/b.txt"]);
        assert_eq!(end, End { partial: true, limited: false });

        stop.store(true, Ordering::Relaxed);
        look(&folders, &matcher("needle", false), &unsaved, &stop, &sender);
        assert!(receiver.try_recv().is_err());
        assert_eq!(look(&[folder.join("gone")], &matcher("x", false), &unsaved, &AtomicBool::new(false), &sender).partial, true);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[ignore = "a measurement: writes 5000 files in the temporary folder"]
    fn time_of_a_search_in_5000_documents() {
        let folder = std::env::temp_dir().join(format!("mr-many-{}", std::process::id()));
        let text = "A line of ordinary text with some words in it, ação.\n".repeat(200);
        for index in 0..5000 {
            let place = folder.join(format!("{}", index % 50));
            fs::create_dir_all(&place).unwrap();
            let end = if index % 100 == 0 { "needle" } else { "" };
            fs::write(place.join(format!("{index}.md")), format!("{text}{end}")).unwrap();
        }
        let (sender, mut receiver) = unbounded();
        let begin = std::time::Instant::now();
        look(std::slice::from_ref(&folder), &matcher("needle", false), &HashMap::new(), &AtomicBool::new(false), &sender);
        println!("{} ms for {} MiB", begin.elapsed().as_millis(), text.len() * 5000 >> 20);
        assert_eq!(std::iter::from_fn(|| receiver.try_recv().ok()).count(), 50);
        fs::remove_dir_all(folder).unwrap();
    }
}

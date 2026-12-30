//! The window: its documents, what each command does to them, and what is kept between sessions.
use crate::commands::{Command, Run};
use crate::document::{Document, Kind, OpenError, SaveError};
use crate::find::Find;
use crate::i18n::{self, t, tf};
use crate::logs::LogState;
use crate::modals::{Modal, PrefsTab};
use crate::session::{self, Mode, Place, Profile, Session, Unsaved};
use crate::settings::{Layout, Settings, Side};
use crate::text::{self, Analysis, analyze};
use crate::theme::{self, Look};
use crate::net::Net;
use crate::{chrome, code, export, format, media, spell, watch};
use gpui::{
    AnyElement, App, AppContext, AsyncWindowContext, ClipboardItem, Context, Entity, EntityInputHandler, FocusHandle,
    Focusable, Keystroke, PathPromptOptions, Pixels, Point, PromptLevel, ScrollHandle, SharedString,
    Subscription, UniformListScrollHandle, WeakEntity, Window, WindowAppearance, point, px,
};
use gpui::{
    Empty, ExternalPaths, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, canvas, div, prelude::FluentBuilder,
};
use gpui_component::input::{self, Editor, EditorState as SourceState, InputEvent};
use gpui_component::menu::AppMenuBar;
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, h_flex, v_flex};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use zorite_editor::{EditorEvent, EditorState as LiveState, Labels};

/// Above this size a file opens in the source editor, which only lays out the visible lines.
const LIVE_LIMIT: usize = 2 * 1024 * 1024;

pub enum Body {
    /// Reopened from the last session and not shown yet, so not read yet.
    Waiting,
    Live(Entity<LiveState>),
    Source(Entity<SourceState>),
}

#[derive(Clone, Debug)]
pub struct NavPoint {
    pub path: Option<PathBuf>,
    pub tab_id: u64,
    pub offset: usize,
}

pub struct Tab {
    pub id: u64,
    pub document: Document,
    pub body: Body,
    pub mode: Mode,
    /// Too large for the visual editor, or not Markdown.
    source_only: bool,
    pub scroll: ScrollHandle,
    pub dirty: bool,
    pub analysis: Rc<Analysis>,
    pub changed_on_disk: bool,
    /// The file is gone; `true` when the text had nothing unsaved until then.
    pub missing: Option<bool>,
    /// The file is being compared; `true` when it has to be compared again.
    pub checking: Option<bool>,
    /// Counts the edits.
    pub revision: u64,
    /// Cached Log Analysis state for this tab.
    pub log: Option<LogState>,
    /// Visual editor undo/redo history preserved while in Source or Log Analysis mode.
    history: Option<zorite_editor::History>,
    /// Document text at the moment `history` was saved, for building a Source edit delta.
    history_text: Option<String>,
    autosave_scheduled: bool,
    /// The themes and the permissions its visual editor was last given.
    dressed: Option<(Look, Net)>,
    /// The text to bring to the top once it is laid out.
    go_to: Option<usize>,
    /// Bring the caret into view after the next paint.
    follow: bool,
    /// Bring this text into view, moving only when it is not there.
    reveal: Option<usize>,
    working: bool,
    _changes: Option<Subscription>,
}

impl Tab {
    fn new(id: u64, document: Document) -> Self {
        Self {
            id,
            source_only: document.kind() != Kind::Markdown,
            document,
            body: Body::Waiting,
            mode: Mode::Editing,
            scroll: ScrollHandle::new(),
            dirty: false,
            analysis: Rc::default(),
            changed_on_disk: false,
            missing: None,
            checking: None,
            revision: 0,
            log: None,
            history: None,
            history_text: None,
            autosave_scheduled: false,
            dressed: None,
            go_to: None,
            follow: false,
            reveal: None,
            working: false,
            _changes: None,
        }
    }

    /// Can be shown in the visual editor.
    pub fn is_visual(&self) -> bool {
        !self.source_only
    }

    pub fn text(&self, cx: &App) -> String {
        match &self.body {
            Body::Waiting => String::new(),
            Body::Live(editor) => editor.read(cx).text().to_owned(),
            Body::Source(editor) => editor.read(cx).value().to_string(),
        }
    }

    pub fn caret(&self, cx: &App) -> usize {
        match &self.body {
            Body::Waiting => 0,
            Body::Live(editor) => editor.read(cx).cursor(),
            Body::Source(editor) => editor.read(cx).cursor(),
        }
    }

    pub fn selection(&self, cx: &App) -> std::ops::Range<usize> {
        match &self.body {
            Body::Waiting => 0..0,
            Body::Live(editor) => editor.read(cx).selection(),
            Body::Source(editor) => editor.read(cx).selected_range(),
        }
    }

    /// Shows this file. Windows does not tell the case of names apart.
    pub fn is_at(&self, path: &Path) -> bool {
        self.document.path.as_ref().is_some_and(|own| watch::key(own) == watch::key(path))
    }

    pub fn live(&self) -> Option<&Entity<LiveState>> {
        match &self.body {
            Body::Live(editor) => Some(editor),
            _ => None,
        }
    }

    pub fn folder(&self) -> PathBuf {
        let folder = self.document.path.as_ref().and_then(|path| path.parent());
        folder.map(Path::to_owned).unwrap_or_default()
    }

    /// The first text whose line is at or below `y` on the screen.
    fn offset_at(&self, y: Pixels, cx: &App) -> usize {
        let Some(editor) = self.live().map(|editor| editor.read(cx)) else {
            return 0;
        };
        let text = editor.text();
        let (mut low, mut high) = (0, text.len());
        while low < high {
            let middle = text.floor_char_boundary((low + high) / 2);
            if editor.offset_screen_top(middle).is_none_or(|top| top < y) {
                low = text.ceil_char_boundary(middle + 1);
            } else {
                high = middle;
            }
        }
        low.min(text.len())
    }

    /// The first text on the screen.
    fn top(&self, cx: &App) -> usize {
        match &self.body {
            Body::Live(_) if self.scroll.offset().y < px(-1.) => {
                self.offset_at(self.scroll.bounds().top(), cx)
            }
            Body::Source(editor) => editor.read(cx).cursor(),
            _ => 0,
        }
    }

    /// The heading being read: the last one at or above the top of the page.
    pub fn current_heading(&self, cx: &App) -> Option<usize> {
        let headings = &self.analysis.headings;
        let next = match &self.body {
            Body::Live(editor) => {
                let editor = editor.read(cx);
                let line = self.scroll.bounds().top() + px(90.);
                headings.partition_point(|heading| {
                    editor
                        .offset_screen_top(heading.offset)
                        .is_some_and(|top| top <= line)
                })
            }
            Body::Source(editor) => {
                let caret = editor.read(cx).cursor();
                headings.partition_point(|heading| heading.offset <= caret)
            }
            Body::Waiting => 0,
        };
        next.checked_sub(1)
    }

    /// How much of the document was read, in percent.
    pub fn progress(&self) -> usize {
        let (offset, end) = (-self.scroll.offset().y, self.scroll.max_offset().y);
        if end <= px(0.) {
            100
        } else {
            (offset / end * 100.).round().clamp(0., 100.) as usize
        }
    }

    fn place(&self, cx: &App) -> Option<Place> {
        let (path, mode) = (self.document.path.clone()?, self.mode);
        if let Body::Waiting = self.body {
            return None;
        }
        let top = self.top(cx);
        let text = self.text(cx);
        let safe_top = text.floor_char_boundary(top.min(text.len()));
        let line_end = text[safe_top..]
            .find('\n')
            .map_or(text.len(), |at| safe_top + at);
        let snippet = text[safe_top..line_end].trim();
        let anchor: Option<String> = if snippet.len() >= 6 {
            Some(snippet.chars().take(48).collect())
        } else {
            None
        };
        let heading = self
            .analysis
            .headings
            .iter()
            .rfind(|h| h.offset <= safe_top)
            .map(|h| h.text.clone());
        Some(Place {
            path,
            mode,
            caret: self.caret(cx),
            top,
            heading,
            anchor,
        })
    }
}

pub struct Workspace {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub settings: Settings,
    /// The themes on the screen.
    pub look: Look,
    /// The themes of the settings, which a theme seen before it is chosen does not change.
    pub chosen: Look,
    pub theme_menu: Option<crate::theme_menu::ThemeMenu>,
    pub theme_focus: FocusHandle,
    /// The address of the PlantUML server, being written in Preferences.
    pub server: Option<(Entity<input::InputState>, Subscription)>,
    /// The dialog that opens files is there, or on its way: a held key asks for it again and again.
    choosing: bool,
    /// The interface scale slider in Preferences → General.
    pub scale_slider: Option<(Entity<gpui_component::slider::SliderState>, Subscription)>,
    /// Live percentage shown while dragging the scale slider before releasing.
    pub scale_preview: Option<u32>,
    pub profile: Profile,
    pub associations: [crate::associations::State; crate::associations::EXTENSIONS.len()],
    pub assoc_selected: [bool; crate::associations::EXTENSIONS.len()],
    pub assoc_notice: Option<SharedString>,
    pub association_error: bool,
    pub session: Session,
    pub tree: crate::folders::Tree,
    pub search: crate::search::Search,
    pub watch: crate::watch::Watch,
    pub focus: FocusHandle,
    pub message: SharedString,
    pub find: Option<Find>,
    pub modal: Option<Modal>,
    /// The focus of the open modal, so its keys do not reach the document.
    pub modal_focus: FocusHandle,
    /// How far the person took the guide from the middle, and where in its header the drag holds it.
    pub guide_moved: Point<Pixels>,
    pub guide_grab: Point<Pixels>,
    pub updates: crate::update_panel::Updates,
    pub quick: Option<crate::quick_insert::QuickInsert>,
    pub nav_back: Vec<NavPoint>,
    pub nav_forward: Vec<NavPoint>,
    pub focus_reading: bool,
    /// Where the side panels are drawn over the page instead of beside it.
    pub narrow: bool,
    /// The panel open over the page of a narrow window.
    pub overlay: Option<Command>,
    pub menu_bar: Entity<AppMenuBar>,
    pub menu_state: String,
    pub tab_scroll: ScrollHandle,
    pub outline_scroll: UniformListScrollHandle,
    /// The document and the row last marked in the outline.
    pub outline_active: (u64, Option<usize>),
    pub panel_scroll: ScrollHandle,
    /// Headings closed in the outline, by document and position in it.
    pub closed_headings: std::collections::HashSet<(u64, usize)>,
    /// When the last frame finished painting; the measurements read it.
    pub painted: Rc<Cell<Option<Instant>>>,
    next_id: u64,
    untitled: usize,
    saving_settings: bool,
    _subscriptions: Vec<Subscription>,
}

pub fn is_dark(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// Asks and returns the position of the answer; closing the question gives the last one.
pub async fn ask(
    title: &str,
    detail: Option<&str>,
    answers: &[SharedString],
    cx: &mut AsyncWindowContext,
) -> usize {
    let answers: Vec<&str> = answers.iter().map(|answer| answer.as_ref()).collect();
    let answer = cx.prompt(PromptLevel::Warning, title, detail, &answers);
    answer.await.unwrap_or(answers.len() - 1)
}

impl Workspace {
    pub fn new(profile: Profile, window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::load(&profile.themes());
        let settings = profile.settings();
        i18n::set(settings.language());
        let look = Look::new(&settings, is_dark(window));
        look.apply(cx);
        let this = cx.weak_entity();
        let subscriptions = vec![
            cx.observe_window_appearance(window, |this, window, cx| this.restyle(window, cx)),
            cx.observe_window_bounds(window, |this, window, cx| this.fit_scale(window, cx)),
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    if matches!(this.modal, Some(Modal::Preferences(PrefsTab::Associations))) {
                        this.associations = crate::associations::states();
                        this.update_assoc_notice();
                        cx.notify();
                    }
                    let tabs: Vec<_> = this.tabs.iter().map(|tab| tab.id).collect();
                    tabs.into_iter().for_each(|id| this.check_disk(id, window, cx));
                } else {
                    this.save_session(window, cx);
                }
            }),
            cx.intercept_keystrokes(move |event, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    if this.plain_key(&event.keystroke, window, cx) {
                        cx.stop_propagation();
                    }
                });
            }),
        ];
        Self {
            tabs: Vec::new(),
            active: 0,
            look,
            chosen: look,
            theme_menu: None,
            theme_focus: cx.focus_handle(),
            server: None,
            choosing: false,
            scale_slider: None,
            scale_preview: None,
            session: if profile.is_first() {
                profile.session()
            } else {
                Session::default()
            },
            profile,
            associations: [crate::associations::State::Unavailable; crate::associations::EXTENSIONS.len()],
            assoc_selected: [false; crate::associations::EXTENSIONS.len()],
            assoc_notice: None,
            association_error: false,
            settings,
            tree: Default::default(),
            search: Default::default(),
            watch: Default::default(),
            focus: cx.focus_handle(),
            message: SharedString::default(),
            find: None,
            modal: None,
            modal_focus: cx.focus_handle(),
            guide_moved: Point::default(),
            guide_grab: Point::default(),
            updates: Default::default(),
            quick: None,
            nav_back: Vec::new(),
            nav_forward: Vec::new(),
            focus_reading: false,
            narrow: false,
            overlay: None,
            menu_bar: AppMenuBar::new(cx),
            menu_state: String::new(),
            tab_scroll: ScrollHandle::new(),
            outline_scroll: UniformListScrollHandle::new(),
            outline_active: (0, None),
            panel_scroll: ScrollHandle::new(),
            closed_headings: Default::default(),
            painted: Rc::default(),
            next_id: 1,
            untitled: 0,
            saving_settings: false,
            _subscriptions: subscriptions,
        }
    }

    /// Brings back unsaved text and, unless the program was started with files, the last session.
    pub fn restore(&mut self, files: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        for path in &self.session.open {
            let mut document = Document::untitled(String::new());
            document.path = Some(path.clone());
            self.tabs.push(Tab::new(self.next_id, document));
            self.next_id += 1;
        }
        self.active = self.session.active.min(self.tabs.len().saturating_sub(1));
        if self.profile.is_first() {
            let (mut recovered, shown) = (false, self.active);
            for (file, unsaved) in self.profile.left_behind() {
                let known = unsaved.document.path.as_ref();
                let same = |tab: &Tab| {
                    !tab.dirty && known.is_some() && tab.document.path.as_ref() == known
                };
                let place = self.tabs.iter().position(same);
                let mut tab = Tab::new(self.next_id, unsaved.document);
                self.next_id += 1;
                tab.dirty = true;
                tab.revision = 1;
                if let Some(place) = place {
                    self.tabs[place] = tab;
                    self.active = place;
                } else {
                    self.tabs.push(tab);
                    self.active = self.tabs.len() - 1;
                }
                let copy = self.unsaved(self.active, unsaved.text.clone());
                self.show_text(unsaved.text, window, cx);
                // The old copy goes away only when the new one is on the disk.
                match session::write_unsaved(&copy.0, &copy.1) {
                    Ok(()) => drop(std::fs::remove_file(file)),
                    Err(error) => self.recovery_failed(&error, cx),
                }
                recovered = true;
            }
            if recovered {
                self.active = shown;
                self.message = t("app.status.recovered");
            }
        }
        self.load_folders(cx);
        for file in files {
            self.open_any(file, window, cx);
        }
        self.follow_disk(window, cx);
        if self.tabs.is_empty() {
            self.focus_editor(window, cx);
        } else if files.is_empty() || matches!(self.tabs[self.active].body, Body::Waiting) {
            // A folder at the start opens no document by itself.
            self.activate(self.active, window, cx);
        }
    }

    pub fn tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active)
    }

    pub fn position(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    /// The text of the shown document.
    pub fn text(&self, cx: &App) -> String {
        self.tab().map(|tab| tab.text(cx)).unwrap_or_default()
    }

    // --- Showing a text -------------------------------------------------------------------

    fn labels() -> Labels {
        Labels {
            editor: t("documentLayout.document"),
            image: t("menu.format.image"),
            cut: t("menu.edit.cut"),
            copy: t("menu.edit.copy"),
            copy_as_markdown: t("app.edit.copyMarkdown"),
            teach: t("contextMenu.addToDictionary"),
            paste: t("menu.edit.paste"),
            code_copy: t("menu.edit.copy"),
            math_copy: t("menu.edit.copy"),
            turn_into: t("app.insert.text"),
            text: t("menu.paragraph.paragraph"),
            heading_1: t("menu.paragraph.heading1"),
            heading_2: t("menu.paragraph.heading2"),
            heading_3: t("menu.paragraph.heading3"),
            heading_4: t("menu.paragraph.heading4"),
            heading_5: t("menu.paragraph.heading5"),
            heading_6: t("menu.paragraph.heading6"),
            bulleted_list: t("menu.paragraph.bulletList"),
            numbered_list: t("menu.paragraph.orderedList"),
            todo: t("menu.paragraph.taskList"),
            quote: t("menu.paragraph.quoteBlock"),
            callout: t("app.insert.alertNote"),
            code_block: t("menu.paragraph.codeFences"),
            math_block: t("menu.paragraph.mathBlock"),
            insert_row_above: t("app.table.rowAbove"),
            insert_row_below: t("app.table.rowBelow"),
            duplicate_row: t("app.table.duplicateRow"),
            insert_column_left: t("app.table.columnLeft"),
            insert_column_right: t("app.table.columnRight"),
            align_left: t("formatPanel.alignLeft"),
            align_center: t("formatPanel.alignCenter"),
            align_right: t("formatPanel.alignRight"),
            grid_style: t("app.table.grid"),
            striped_style: t("app.table.striped"),
            header_style: t("app.table.header"),
            minimal_style: t("app.table.minimal"),
            delete_row: t("app.table.deleteRow"),
            delete_column: t("app.table.deleteColumn"),
            delete_table: t("app.table.delete"),
            edit_properties: t("app.table.editProperties"),
            delete_property: t("app.table.deleteProperty"),
            delete_image: t("app.table.deleteImage"),
        }
    }

    fn spelling(editor: &mut LiveState, settings: &Settings, cx: &mut Context<LiveState>) {
        if !settings.spelling {
            return;
        }
        let mut marks = zorite_editor::DiagnosticStyle::default();
        marks.underline = marks.underline.filter(|_| !settings.spelling_hidden);
        editor.set_diagnostic_style(marks, cx);
        let language = spell::language(settings);
        editor.on_suggest(move |word| {
            let language = language.as_deref();
            language.map(|own| spell::suggest(own, word)).unwrap_or_default()
        });
    }

    /// `was` is what the editor already has; what would not change stays loaded.
    fn style(
        editor: &mut LiveState,
        settings: &Settings,
        look: Look,
        folder: &Path,
        was: Option<(Look, Net)>,
        cx: &mut Context<LiveState>,
    ) {
        editor.set_markdown_style(look.syntax(settings), cx);
        editor.set_auto_pairs(settings.auto_pairs);
        editor.set_labels(Self::labels(), cx);
        Self::spelling(editor, settings, cx);
        let same_code = was.as_ref().is_some_and(|(old, _)| std::ptr::eq(old.code, look.code));
        let was = was.map(|(old, net)| (old.document, net));
        media::install(editor, folder, look.document, Net::of(settings), was, cx);
        if !same_code {
            code::install(editor, look, cx);
        }
    }

    fn live(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Body, Subscription) {
        let (settings, look) = (self.settings.clone(), self.look);
        let tab = &mut self.tabs[self.active];
        let (id, folder, reading) = (tab.id, tab.folder(), tab.mode == Mode::Reading);
        tab.dressed = Some((look, Net::of(&settings)));
        let editor = cx.new(|cx| {
            let mut editor = LiveState::new(window, cx).with_text(text);
            Self::style(&mut editor, &settings, look, &folder, None, cx);
            editor.set_read_only(reading, cx);
            editor
        });
        let changes = cx.subscribe_in(&editor, window, move |this, editor, event, window, cx| {
            this.live_event(id, editor, event, window, cx)
        });
        (Body::Live(editor), changes)
    }

    fn live_event(
        &mut self,
        id: u64,
        editor: &Entity<LiveState>,
        event: &EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            EditorEvent::Changed => {
                if let Some(index) = self.position(id) {
                    self.tabs[index].follow = true;
                    self.changed(index, window, cx);
                    if index == self.active {
                        self.update_quick_insert(cx);
                    }
                }
            }
            EditorEvent::SelectionChanged => {
                if let Some(index) = self.position(id) {
                    self.tabs[index].follow = self.tabs[index].mode == Mode::Editing;
                    if index == self.active && self.quick.is_some() {
                        self.update_quick_insert(cx);
                    }
                    cx.notify();
                }
            }
            EditorEvent::Teach(word) => self.teach(word.clone(), cx),
            EditorEvent::OpenLink(link) => self.follow_link(link, window, cx),
            // Formulas and properties are edited as text: the caret inside shows their source.
            EditorEvent::EditMath { range, at_end, .. }
            | EditorEvent::EditProperties { range, at_end, .. } => {
                let inside = if *at_end {
                    range.end.saturating_sub(1)
                } else {
                    range.start + 1
                };
                editor.update(cx, |editor, cx| {
                    let inside = editor.text().floor_char_boundary(inside);
                    editor.set_cursor(inside, cx);
                });
                editor.focus_handle(cx).focus(window, cx);
            }
            _ => {}
        }
    }

    /// `#heading`, a web address, or a file beside the document.
    fn follow_link(&mut self, link: &str, window: &mut Window, cx: &mut Context<Self>) {
        if link.starts_with("https://")
            || link.starts_with("http://")
            || link.starts_with("mailto:")
        {
            return cx.open_url(link);
        }
        let Some(tab) = self.tab() else {
            return;
        };
        let (path, anchor) = link.split_once('#').unwrap_or((link, ""));
        let decoded = media::percent_decode(anchor).unwrap_or_default();
        if path.is_empty() {
            let headings = &tab.analysis.headings;
            let wanted = decoded.to_lowercase();
            let at = text::anchors(headings).iter().position(|a| *a == wanted);
            let found = at.map(|index| &headings[index]);
            if let Some(offset) = found.map(|heading| heading.offset) {
                self.show_offset(offset, cx);
            }
            return;
        }
        let file = media::local_image(&tab.folder(), path).filter(|file| file.is_file());
        match file {
            Some(file) if Document::is_known(&file) => self.open_path(&file, window, cx),
            // Another kind of file could be a program, so its folder is shown instead.
            Some(file) => cx.reveal_path(&file),
            None => {
                self.message = tf("app.error.link", &[("link", link)]);
                cx.notify();
            }
        }
    }

    fn source(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Body, Subscription) {
        let tab = &self.tabs[self.active];
        let (id, reading) = (tab.id, tab.mode == Mode::Reading);
        let language = match tab.document.kind() {
            Kind::Markdown => "markdown",
            Kind::Configuration => "ini",
            _ => code::detect_language(&text).unwrap_or("text"),
        };
        let (numbers, wrap) = (self.settings.line_numbers, self.settings.wrap);
        let editor = cx.new(|cx| {
            let mut editor = SourceState::new(window, cx)
                .language(language)
                .line_number(numbers)
                .soft_wrap(wrap)
                .default_value(text);
            editor.set_readonly(reading, cx);
            editor
        });
        let changes = Self::follow_source(id, &editor, window, cx);
        (Body::Source(editor), changes)
    }

    fn follow_source(id: u64, editor: &Entity<SourceState>, window: &mut Window, cx: &mut Context<Self>) -> Subscription {
        cx.subscribe_in(editor, window, move |this, _, event, window, cx| {
            if let (InputEvent::Change, Some(index)) = (event, this.position(id)) {
                this.changed(index, window, cx);
            }
        })
    }

    /// Shows `text` in the active tab, in the editor its mode asks for.
    pub fn show_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        tab.source_only = tab.document.kind() != Kind::Markdown || text.len() > LIVE_LIMIT;
        if tab.source_only && tab.mode == Mode::Editing {
            tab.mode = Mode::Source;
        }
        let source = tab.source_only || tab.mode == Mode::Source;
        let (body, changes) = if source {
            self.source(text, window, cx)
        } else {
            self.live(text, window, cx)
        };
        let tab = &mut self.tabs[self.active];
        tab.body = body;
        tab._changes = Some(changes);
        if let Body::Live(editor) = &tab.body
            && let Some(mut history) = tab.history.take()
        {
            if let Some(old_text) = tab.history_text.take() {
                let current_text = editor.read(cx).text().to_owned();
                if old_text != current_text {
                    let caret = editor.read(cx).cursor();
                    history.push_external_change(&old_text, &current_text, caret);
                }
            }
            editor.update(cx, |e, _| e.restore_history(history));
        }
        self.find = None;
        self.quick = None;
        if tab.mode == Mode::LogAnalysis {
            self.ensure_log_analysis(self.active, window, cx);
        }
        self.focus_editor(window, cx);
        self.analyze(self.active, Duration::ZERO, window, cx);
        cx.notify();
    }

    pub fn focus_editor(&self, window: &mut Window, cx: &mut Context<Self>) {
        // The log view does not draw the editor: with the focus there, every command, shortcut and
        // button would act on nothing.
        let shown = self.tab().filter(|tab| tab.mode != Mode::LogAnalysis);
        match shown.map(|tab| &tab.body) {
            Some(Body::Live(editor)) => editor.focus_handle(cx).focus(window, cx),
            Some(Body::Source(editor)) => editor.update(cx, |editor, cx| editor.focus(window, cx)),
            _ => self.focus.focus(window, cx),
        }
    }

    fn set_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        self.quick = None;
        let Some(tab) = self.tab_mut() else {
            return;
        };
        if tab.mode == mode || (tab.source_only && mode == Mode::Editing) {
            return;
        }
        let was_source = matches!(tab.body, Body::Source(_));
        let was_log = tab.mode == Mode::LogAnalysis;
        let source = tab.source_only || matches!(mode, Mode::Source | Mode::LogAnalysis);
        // Preserve visual editor undo/redo history before destroying LiveState.
        if !was_source
            && source
            && mode != Mode::LogAnalysis
            && let Body::Live(editor) = &tab.body
        {
            let text_snapshot = editor.read(cx).text().to_owned();
            let history = editor.update(cx, |e, _| e.take_history());
            tab.history = Some(history);
            tab.history_text = Some(text_snapshot);
        }
        tab.mode = mode;
        if mode == Mode::LogAnalysis {
            let active = self.active;
            self.find = None;
            self.ensure_log_analysis(active, window, cx);
            self.focus_editor(window, cx);
            return cx.notify();
        }
        if was_source == source {
            let reading = mode == Mode::Reading;
            match &tab.body {
                Body::Live(editor) => editor.update(cx, |e, cx| e.set_read_only(reading, cx)),
                Body::Source(editor) => editor.update(cx, |e, cx| e.set_readonly(reading, cx)),
                Body::Waiting => {}
            }
            if was_log {
                self.focus_editor(window, cx);
            }
            return cx.notify();
        }
        let tab = &self.tabs[self.active];
        // Coming from a page, the text being read stays in view; from the source, its caret does.
        let top = tab.top(cx);
        let visible = tab.live().is_some_and(|editor| {
            let caret = editor.read(cx).caret_screen_bounds();
            caret.is_some_and(|caret| tab.scroll.bounds().contains(&caret.origin))
        });
        let place = if visible || was_source {
            tab.caret(cx)
        } else {
            top
        };
        let selection = tab.selection(cx);
        let text = tab.text(cx);
        self.show_text(text, window, cx);
        self.go_to(place, true, window, cx);
        if !selection.is_empty() {
            self.select(selection, cx);
        }
    }

    fn select(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        match self.tab().map(|tab| &tab.body) {
            Some(Body::Live(editor)) => editor.update(cx, |editor, cx| editor.select(range, cx)),
            Some(Body::Source(editor)) => editor.update(cx, |editor, cx| editor.set_selected_range(range, cx)),
            _ => {}
        }
    }

    /// Puts the caret at a place of the text and brings it into view, also in the analysis of a log.
    pub fn go_to(&mut self, offset: usize, caret: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.place_caret(offset, caret, window, cx);
        if let Some(tab) = self.tab().filter(|tab| tab.mode == Mode::LogAnalysis) {
            let text = tab.text(cx);
            let line = text[..text.floor_char_boundary(offset)].matches('\n').count();
            if let Some(log) = self.tab_mut().and_then(|tab| tab.log.as_mut()) {
                log.show_line(line);
            }
        }
    }

    /// The same, leaving the rows of a log where they are.
    fn place_caret(
        &mut self,
        offset: usize,
        caret: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        match &tab.body {
            Body::Live(editor) => {
                if caret {
                    editor.update(cx, |editor, cx| {
                        let offset = editor.text().floor_char_boundary(offset);
                        editor.set_cursor(offset, cx);
                    });
                }
                tab.go_to = Some(offset);
            }
            Body::Source(editor) => editor.update(cx, |editor, cx| {
                let value = editor.value();
                let before = &value[..value.floor_char_boundary(offset)];
                let line = before.matches('\n').count() as u32;
                let column = before
                    .rsplit('\n')
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .count() as u32;
                editor.set_cursor_position(input::Position::new(line, column), window, cx);
            }),
            Body::Waiting => {}
        }
        cx.notify();
    }

    pub fn show_offset(&mut self, offset: usize, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab_mut() {
            tab.go_to = Some(offset);
            cx.notify();
        }
    }

    pub fn reveal(&mut self, offset: usize, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab_mut() {
            tab.reveal = Some(offset);
            cx.notify();
        }
    }

    pub fn record_nav(&mut self, cx: &App) {
        let Some(tab) = self.tab() else {
            return;
        };
        let point = NavPoint {
            path: tab.document.path.clone(),
            tab_id: tab.id,
            offset: tab.caret(cx),
        };
        if let Some(last) = self.nav_back.last()
            && last.tab_id == point.tab_id
            && last.offset.abs_diff(point.offset) < 8
        {
            return;
        }
        self.nav_back.push(point);
        if self.nav_back.len() > 100 {
            self.nav_back.remove(0);
        }
        self.nav_forward.clear();
    }

    pub fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.nav_back.pop() else {
            return;
        };
        if let Some(tab) = self.tab() {
            self.nav_forward.push(NavPoint {
                path: tab.document.path.clone(),
                tab_id: tab.id,
                offset: tab.caret(cx),
            });
        }
        self.jump_to_nav(target, window, cx);
    }

    pub fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.nav_forward.pop() else {
            return;
        };
        if let Some(tab) = self.tab() {
            self.nav_back.push(NavPoint {
                path: tab.document.path.clone(),
                tab_id: tab.id,
                offset: tab.caret(cx),
            });
        }
        self.jump_to_nav(target, window, cx);
    }

    fn jump_to_nav(&mut self, target: NavPoint, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.position(target.tab_id) {
            if index != self.active {
                self.activate(index, window, cx);
            }
        } else if let Some(path) = &target.path {
            self.open_path(path, window, cx);
        } else {
            return;
        }
        self.go_to(target.offset, true, window, cx);
        self.focus_editor(window, cx);
    }

    pub fn copy_section(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.tab() else {
            return;
        };
        let text = tab.text(cx);
        let Some(range) = text::section(&text, &tab.analysis.headings, index) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text[range].trim_end().to_owned()));
        self.message = t("navigation.copySectionSuccess");
        cx.notify();
    }

    /// Whether the text of the shown document can change now.
    pub fn is_editable(&self) -> bool {
        self.tab().is_some_and(|tab| matches!(tab.mode, Mode::Editing | Mode::Source))
    }

    /// Takes a section out of the text, as one step of undo. No file is touched.
    pub fn remove_section(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tab().filter(|_| self.is_editable()) else {
            return;
        };
        // The outline is a moment behind the text, so the place comes from the text itself.
        let text = tab.text(cx);
        let headings = analyze(&text, true).headings;
        let same = |now: &&text::Heading| tab.analysis.headings.get(index).is_some_and(|old| old.text == now.text);
        let Some((name, range)) = headings.get(index).filter(same).map(|heading| heading.text.clone()).zip(text::section(&text, &headings, index)) else {
            return;
        };
        let (id, revision) = (tab.id, tab.revision);
        cx.spawn_in(window, async move |this, cx| {
            let answers = [t("app.outline.removeConfirm"), t("dialog.cancel")];
            let title = tf("app.outline.removeQuestion", &[("name", &name)]);
            if ask(&title, Some(&t("app.outline.removeDetail")), &answers, cx).await != 0 {
                return;
            }
            let _ = this.update_in(cx, |this, window, cx| {
                let same = this.tab().is_some_and(|tab| tab.id == id && tab.revision == revision);
                if !same || !this.is_editable() {
                    return;
                }
                match this.tab().map(|tab| &tab.body) {
                    Some(Body::Live(editor)) => editor.update(cx, |editor, cx| {
                        editor.replace_range(range, "", cx);
                        cx.emit(EditorEvent::Changed);
                    }),
                    Some(Body::Source(editor)) => editor.update(cx, |editor, cx| {
                        editor.set_selected_range(range, cx);
                        editor.replace("", window, cx);
                    }),
                    _ => return,
                }
                this.message = tf("app.outline.removed", &[("name", &name)]);
                this.focus_editor(window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn show_heading(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tab() else {
            return;
        };
        let Some(offset) = tab
            .analysis
            .headings
            .get(index)
            .map(|heading| heading.offset)
        else {
            return;
        };
        let source = matches!(tab.body, Body::Source(_));
        self.record_nav(cx);
        self.go_to(offset, source, window, cx);
    }

    /// After each paint: the layout now exists, so pending movements can be done.
    pub fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Kept as it changes, for the day the program does not get to close.
        let open = self
            .tabs
            .iter()
            .filter_map(|tab| tab.document.path.as_ref());
        if !open.eq(&self.session.open) {
            self.save_session(window, cx);
        }
        self.place_quick(window, cx);
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        let Body::Live(editor) = &tab.body else {
            return;
        };
        let editor = editor.read(cx);
        let page = tab.scroll.bounds();
        let mut move_by = px(0.);
        if let Some(offset) = tab.go_to {
            let Some(top) = editor.offset_screen_top(offset) else {
                return;
            };
            tab.go_to = None;
            tab.follow = false;
            move_by = top - page.top() - px(24.);
        } else if let Some(offset) = tab.reveal.take() {
            tab.follow = false;
            if let Some(top) = editor.offset_screen_top(offset)
                && (top < page.top() + px(8.) || top > page.bottom() - px(48.))
            {
                move_by = top - page.top() - page.size.height / 3.;
            }
        } else if std::mem::take(&mut tab.follow)
            && let Some(caret) = editor.caret_screen_bounds()
        {
            let room = caret.size.height;
            if caret.bottom() + room > page.bottom() {
                move_by = caret.bottom() + room - page.bottom();
            } else if caret.top() - room < page.top() {
                move_by = caret.top() - room - page.top();
            }
        }
        let offset = tab.scroll.offset();
        let y = (offset.y - move_by).clamp(-tab.scroll.max_offset().y, px(0.));
        if (y - offset.y).abs() > px(0.5) {
            tab.scroll.set_offset(point(offset.x, y));
            // This runs while painting, when a refresh is ignored.
            window.on_next_frame(|window, _| window.refresh());
        }
    }

    /// Keys without a shortcut of their own: scrolling and leaving a view.
    fn plain_key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if key.modifiers.modified() {
            return false;
        }
        if key.key == "escape" && self.stop_naming(cx) {
            self.focus_editor(window, cx);
            return true;
        }
        if key.key == "escape" && self.theme_menu.is_some() {
            self.close_theme_menu(window, cx);
            return true;
        }
        if key.key == "escape" && self.modal.is_some() {
            self.close_modal(window, cx);
            return true;
        }
        if self.quick.is_some() && self.modal.is_none() {
            match key.key.as_str() {
                "escape" => {
                    self.quick = None;
                    cx.notify();
                    return true;
                }
                "down" => {
                    self.step_quick(1, cx);
                    return true;
                }
                "up" => {
                    self.step_quick(-1, cx);
                    return true;
                }
                "enter" | "tab" => {
                    if self.accept_quick(None, cx) {
                        return true;
                    }
                }
                _ => {}
            }
        }
        if let Some(Modal::Palette(_)) = &self.modal {
            if key.key == "down" {
                self.step_palette(1, cx);
                return true;
            }
            if key.key == "up" {
                self.step_palette(-1, cx);
                return true;
            }
        }
        let in_editor = match self.tab().map(|tab| &tab.body) {
            Some(Body::Live(editor)) => editor.focus_handle(cx).is_focused(window),
            Some(Body::Source(editor)) => editor.focus_handle(cx).is_focused(window),
            _ => false,
        };
        if key.key == "escape" {
            return (in_editor || self.find_has_focus(window, cx) || self.modal_has_focus(window, cx))
                && self.escape(window, cx);
        }
        in_editor && self.scroll_key(&key.key, cx)
    }

    /// Page keys and, while reading, the arrow keys.
    fn scroll_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(tab) = self.tabs.get(self.active) else {
            return false;
        };
        let Some(editor) = tab.live().cloned() else {
            return false;
        };
        let reading = tab.mode == Mode::Reading;
        let page = tab.scroll.bounds();
        let step = page.size.height * 0.9;
        let distance = match key {
            "pagedown" => step,
            "pageup" => -step,
            "space" if reading => step,
            "down" if reading => px(48.),
            "up" if reading => px(-48.),
            "home" if reading => px(-1e9),
            "end" if reading => px(1e9),
            _ => return false,
        };
        let caret = editor
            .read(cx)
            .caret_screen_bounds()
            .map(|caret| caret.top());
        let offset = tab.scroll.offset();
        let y = (offset.y - distance).clamp(-tab.scroll.max_offset().y, px(0.));
        if !reading && let Some(caret) = caret {
            // The caret keeps its height on the screen, so typing goes on where the person looks.
            let target = caret.clamp(page.top(), page.bottom() - px(40.)) + (offset.y - y);
            let limit = if y == offset.y {
                target + distance
            } else {
                target
            };
            let place = tab.offset_at(limit, cx);
            editor.update(cx, |editor, cx| editor.set_cursor(place, cx));
        }
        tab.scroll.set_offset(point(offset.x, y));
        cx.notify();
        true
    }

    // --- After an edit --------------------------------------------------------------------

    fn changed(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let tab = &mut self.tabs[index];
        tab.dirty = true;
        tab.revision += 1;
        tab.missing = tab.missing.map(|_| false);
        let id = tab.id;
        self.message = SharedString::default();
        self.analyze(index, Duration::from_millis(250), window, cx);
        if self.settings.auto_save {
            self.schedule_autosave(id, window, cx);
        }
        if index == self.active {
            self.search_again(false, cx);
        }
        cx.notify();
    }

    /// Safely saves a dirty file with a known path after the configured delay, never overwriting
    /// files changed externally or creating files for untitled tabs.
    fn schedule_autosave(&mut self, id: u64, window: &Window, cx: &mut Context<Self>) {
        let Some(index) = self.position(id) else {
            return;
        };
        let tab = &mut self.tabs[index];
        if tab.document.path.is_none() || tab.changed_on_disk || tab.autosave_scheduled {
            return;
        }
        tab.autosave_scheduled = true;
        let rev = tab.revision;
        let delay = Duration::from_secs(u64::from(self.settings.auto_save_delay.clamp(1, 120)));
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(index) = this.position(id) else {
                    return;
                };
                this.tabs[index].autosave_scheduled = false;
                if !this.settings.auto_save {
                    return;
                }
                let tab = &this.tabs[index];
                if !tab.dirty || tab.document.path.is_none() || tab.changed_on_disk {
                    return;
                }
                if tab.revision != rev {
                    this.schedule_autosave(id, window, cx);
                    return;
                }
                let (name, encoding) = (tab.document.name(), tab.document.encoding());
                // Making the line endings equal changes the whole file, so the person is asked first, when saving.
                let kept = if tab.document.mixed {
                    t("dialog.mixedLineEndingsTitle")
                } else {
                    match this.write(id, None, false, false, cx) {
                        Ok(()) => return,
                        Err(SaveError::Changed) => {
                            this.tabs[index].changed_on_disk = true;
                            return cx.notify();
                        }
                        Err(SaveError::Character(character)) => {
                            let character = character.to_string();
                            tf("app.error.character", &[("encoding", &encoding), ("character", &character)])
                        }
                        Err(SaveError::Other(error)) => error.into(),
                        Err(SaveError::MixedLineEndings) => t("dialog.mixedLineEndingsTitle"),
                    }
                };
                this.message = format!("{}. {kept}", tf("app.error.save", &[("name", &name)])).into();
                cx.notify();
            });
        })
        .detach();
    }

    fn unsaved(&self, index: usize, text: String) -> (PathBuf, Unsaved) {
        let tab = &self.tabs[index];
        let document = tab.document.clone();
        (
            self.profile.unsaved_file(tab.id),
            Unsaved { document, text },
        )
    }

    /// Counts words, finds headings and keeps a copy of unsaved text, outside the interface
    /// thread and at most one at a time per document.
    pub fn analyze(&mut self, index: usize, wait: Duration, window: &Window, cx: &mut Context<Self>) {
        let tab = &mut self.tabs[index];
        if std::mem::replace(&mut tab.working, true) {
            return;
        }
        let id = tab.id;
        // Larger texts cost more to copy and to write, so they wait longer.
        let length = tab.analysis.characters as u64;
        let wait = if wait.is_zero() {
            wait
        } else {
            wait + Duration::from_micros(length)
        };
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let start = this.update(cx, |this, cx| {
                let index = this.position(id)?;
                let tab = &this.tabs[index];
                let markdown = tab.document.kind() == Kind::Markdown;
                let (text, dirty, revision) = (tab.text(cx), tab.dirty, tab.revision);
                Some((this.unsaved(index, text), markdown, dirty, revision))
            });
            let Ok(Some(((file, unsaved), markdown, dirty, revision))) = start else {
                return;
            };
            let copy = file.clone();
            let work = cx.background_executor().spawn(async move {
                let analysis = analyze(&unsaved.text, markdown);
                let kept = if dirty {
                    session::write_unsaved(&copy, &unsaved)
                } else {
                    Ok(())
                };
                (analysis, kept)
            });
            let (analysis, kept) = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(index) = this.position(id) else {
                    // Closed meanwhile, and its text was saved or given up.
                    let _ = std::fs::remove_file(file);
                    return;
                };
                let tab = &mut this.tabs[index];
                tab.analysis = Rc::new(analysis);
                tab.working = false;
                if !tab.dirty {
                    let _ = std::fs::remove_file(file);
                }
                let again = tab.revision != revision;
                if let Err(error) = kept {
                    this.recovery_failed(&error, cx);
                }
                if again {
                    this.analyze(index, Duration::from_millis(250), window, cx);
                } else if index == this.active && this.settings.spelling {
                    this.spell(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn recovery_failed(&mut self, error: &std::io::Error, cx: &mut Context<Self>) {
        self.message = tf("app.error.recovery", &[("error", &error.to_string())]);
        cx.notify();
    }

    // --- Tabs -----------------------------------------------------------------------------

    pub fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tabs.len() {
            return;
        }
        self.keep_place(cx);
        self.active = index;
        self.find = None;
        self.quick = None;
        self.tab_scroll.scroll_to_item(index);
        if let Body::Waiting = self.tabs[index].body
            && let Some(path) = self.tabs[index].document.path.clone()
        {
            self.read_into_active(&path, window, cx);
        } else {
            self.focus_editor(window, cx);
            self.check_disk(self.tabs[index].id, window, cx);
            if self.settings.spelling {
                self.spell(cx);
            }
        }
        cx.notify();
    }

    fn keep_place(&mut self, cx: &App) {
        if let Some(place) = self.tab().and_then(|tab| tab.place(cx)) {
            self.session.keep_place(place);
        }
    }

    pub fn new_tab(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_place(cx);
        self.untitled += 1;
        let name = format!("{}-{}", t("app.untitled"), self.untitled);
        self.tabs
            .push(Tab::new(self.next_id, Document::untitled(name)));
        self.next_id += 1;
        self.active = self.tabs.len() - 1;
        self.tab_scroll.scroll_to_item(self.active);
        self.show_text(text.to_owned(), window, cx);
    }

    pub fn open_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let path = std::path::absolute(path).unwrap_or(path.to_owned());
        if let Some(index) = self.tabs.iter().position(|tab| tab.is_at(&path)) {
            return self.activate(index, window, cx);
        }
        self.keep_place(cx);
        // An empty document nobody wrote in makes room.
        let unused = |tab: &Tab| tab.document.path.is_none() && !tab.dirty && tab.revision == 0;
        if self
            .tab()
            .is_some_and(|tab| unused(tab) && tab.text(cx).is_empty())
        {
            self.tabs.remove(self.active);
        }
        let mut document = Document::untitled(String::new());
        document.path = Some(path.clone());
        self.tabs.push(Tab::new(self.next_id, document));
        self.next_id += 1;
        self.active = self.tabs.len() - 1;
        self.tab_scroll.scroll_to_item(self.active);
        self.read_into_active(&path, window, cx);
    }

    /// A folder goes to the side panel.
    pub fn open_any(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if path.is_dir() {
            self.add_folder(path, window, cx);
        } else {
            self.open_path(path, window, cx);
        }
    }

    /// Shows what another program wrote, where the person was; undo brings the text from before.
    pub fn take_text(&mut self, index: usize, document: Document, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let tab = &mut self.tabs[index];
        tab.changed_on_disk = false;
        tab.missing = None;
        if let Some(place) = tab.place(cx) {
            self.session.keep_place(place);
        }
        if index != self.active {
            // Read when it is shown.
            tab.body = Body::Waiting;
            tab._changes = None;
            return;
        }
        let in_editor = match &tab.body {
            Body::Live(editor) => {
                tab.history_text = Some(editor.read(cx).text().to_owned());
                tab.history = Some(editor.update(cx, |editor, _| editor.take_history()));
                editor.focus_handle(cx).is_focused(window)
            }
            Body::Source(editor) => editor.focus_handle(cx).is_focused(window),
            Body::Waiting => true,
        };
        let focus = window.focused(cx).filter(|_| !in_editor);
        let place = document.path.as_ref().and_then(|path| self.session.place(path)).cloned();
        let top = place.as_ref().map(|place| session::resolve_place_offset(&text, place));
        tab.document = document;
        // What was worked out of the old text, as the analysis of a log, is out of date.
        tab.revision += 1;
        if self.change_source(index, &text, window, cx) {
            if self.tabs[index].mode == Mode::LogAnalysis {
                self.ensure_log_analysis(index, window, cx);
            }
            self.search_again(false, cx);
            self.analyze(index, Duration::ZERO, window, cx);
        } else {
            self.show_text(text, window, cx);
        }
        if let Some(place) = place {
            self.place_caret(place.caret, true, window, cx);
        }
        if let (Some(top), true) = (top, self.tabs[index].live().is_some()) {
            self.show_offset(top, cx);
        }
        if let Some(focus) = focus {
            focus.focus(window, cx);
        }
    }

    /// Writes in the source editor only what differs, so undo brings the old text back and a log that grows
    /// costs what it grew. `false` when the text needs another editor.
    fn change_source(&mut self, index: usize, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let tab = &mut self.tabs[index];
        let source_only = tab.document.kind() != Kind::Markdown || text.len() > LIVE_LIMIT;
        let Body::Source(editor) = &tab.body else {
            return false;
        };
        if tab.source_only != source_only {
            return false;
        }
        let (id, editor, reading) = (tab.id, editor.clone(), tab.mode == Mode::Reading);
        // This change is on the disk already: nothing here is unsaved.
        tab._changes = None;
        let done = editor.update(cx, |editor, cx| {
            let old = editor.value();
            let (range, new) = text::difference(&old, text);
            let units = |part: &str| part.encode_utf16().count();
            let start = units(&old[..range.start]);
            let range = start..start + units(&old[range]);
            editor.set_readonly(false, cx);
            editor.replace_text_in_range(Some(range), new, window, cx);
            editor.set_readonly(reading, cx);
            // The editor can complete what it is given, such as a bracket.
            editor.value().as_ref() as &str == text
        });
        self.tabs[index]._changes = Some(Self::follow_source(id, &editor, window, cx));
        done
    }

    /// Reads the file of the active tab. Closes the tab when it cannot be read.
    fn read_into_active(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        match Document::open(path) {
            Ok((document, text)) => {
                let place = self.session.place(path).cloned();
                let tab = &mut self.tabs[self.active];
                tab.document = document;
                tab.revision += 1;
                tab.dirty = false;
                tab.changed_on_disk = false;
                tab.missing = None;
                if let Some(place) = &place {
                    tab.mode = place.mode;
                } else if tab.document.kind() == Kind::Log && self.settings.auto_log_analysis {
                    tab.mode = Mode::LogAnalysis;
                }
                self.message = SharedString::default();
                self.settings.remember(path.to_owned());
                self.save_settings(cx);
                let resolved_top = place
                    .as_ref()
                    .map(|p| session::resolve_place_offset(&text, p));
                self.show_text(text, window, cx);
                if let Some(place) = place {
                    self.place_caret(place.caret, true, window, cx);
                    if self.tabs[self.active].live().is_some()
                        && let Some(top) = resolved_top
                    {
                        self.show_offset(top, cx);
                    }
                }
            }
            Err(error) => {
                self.tabs.remove(self.active);
                self.active = self.active.min(self.tabs.len().saturating_sub(1));
                self.settings.recent.retain(|recent| recent != path);
                let name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let detail = match error {
                    OpenError::Binary => t("app.error.binary"),
                    OpenError::Encoding => t("app.error.encoding"),
                    OpenError::Other(error) => error.into(),
                };
                self.tell(tf("app.error.open", &[("name", &name)]), detail, window, cx);
                if !self.tabs.is_empty() {
                    self.activate(self.active, window, cx);
                }
            }
        }
        cx.notify();
    }

    /// A message the person must see.
    pub fn tell(
        &mut self,
        title: SharedString,
        detail: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.message = title.clone();
        let answers = [t("dialog.close")];
        let answers: Vec<&str> = answers.iter().map(|answer| answer.as_ref()).collect();
        let answer = window.prompt(PromptLevel::Warning, &title, Some(&detail), &answers, cx);
        cx.spawn(async move |_, _| answer.await).detach();
    }

    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tab() else {
            return;
        };
        let (id, dirty) = (tab.id, tab.dirty);
        cx.spawn_in(window, async move |this, cx| {
            if dirty {
                let answers = [t("app.disk.reload"), t("dialog.cancel")];
                if ask(&t("app.disk.reloadLoses"), None, &answers, cx).await != 0 {
                    return;
                }
            }
            let _ = this.update_in(cx, |this, window, cx| {
                if this.position(id) != Some(this.active) {
                    return;
                }
                this.keep_place(cx);
                if let Some(path) = this.tabs[this.active].document.path.clone() {
                    this.read_into_active(&path, window, cx);
                }
            });
        })
        .detach();
    }

    /// Keeps the text of the window; the next save writes over the file.
    pub fn keep_mine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (active, Some(tab)) = (self.active, self.tab_mut()) else {
            return;
        };
        tab.changed_on_disk = false;
        tab.document.accept_disk();
        self.changed(active, window, cx);
    }

    // --- Saving ---------------------------------------------------------------------------

    /// Writes the active document to its file, without questions.
    pub fn save_now(&mut self, cx: &mut Context<Self>) -> Result<(), SaveError> {
        match self.tab().map(|tab| tab.id) {
            Some(id) => self.write(id, None, false, false, cx),
            None => Ok(()),
        }
    }

    fn write(
        &mut self,
        id: u64,
        other: Option<&Path>,
        overwrite: bool,
        normalize_mixed: bool,
        cx: &mut Context<Self>,
    ) -> Result<(), SaveError> {
        let Some(index) = self.position(id) else {
            return Ok(());
        };
        let text = self.tabs[index].text(cx);
        let file = self.profile.unsaved_file(id);
        let tab = &mut self.tabs[index];
        if let Some(path) = other {
            tab.document.save_as(path, &text, overwrite, normalize_mixed)?;
        } else {
            tab.document.save(&text, overwrite)?;
        }
        tab.dirty = false;
        tab.changed_on_disk = false;
        tab.missing = None;
        let _ = std::fs::remove_file(file);
        self.message = SharedString::default();
        cx.notify();
        Ok(())
    }

    /// Saves one document, asking what is needed. `false` means it was not saved.
    async fn save(
        this: &WeakEntity<Self>,
        id: u64,
        as_other: bool,
        cx: &mut AsyncWindowContext,
    ) -> bool {
        let find = |this: &mut Self| {
            this.position(id)
                .map(|index| this.tabs[index].document.clone())
        };
        let Ok(Some(document)) = this.update(cx, |this, _| find(this)) else {
            return false;
        };
        let mut overwrite = false;
        let mut other = None;
        if as_other || document.path.is_none() {
            let name = match document.path {
                Some(_) => document.name(),
                None => format!("{}.md", document.name()),
            };
            let chosen = this.update_in(cx, |this, window, _| {
                if std::mem::replace(&mut this.choosing, true) {
                    return None;
                }
                Some(crate::open_dialog::choose_save_path(
                    window,
                    document.path.as_deref(),
                    name,
                ))
            });
            let Ok(Some(chosen)) = chosen else {
                return false;
            };
            let picked = chosen
                .await
                .map_err(|error| error.to_string())
                .and_then(|path| path.map_err(|error| error.to_string()));
            let _ = this.update(cx, |this, _| this.choosing = false);
            other = match picked {
                Ok(Some(path)) => Some(path),
                Ok(None) => return false,
                Err(detail) => {
                    let title = tf("app.error.save", &[("name", &document.name())]);
                    ask(&title, Some(&detail), &[t("dialog.close")], cx).await;
                    return false;
                }
            };
        }
        let name = other.as_deref().and_then(Path::file_name);
        let name = name.map_or_else(|| document.name(), |name| name.to_string_lossy().into_owned());
        if other.is_none() && document.mixed && !Self::confirm_normalizing(&document, cx).await {
            return false;
        }
        let mut normalize_mixed = false;
        loop {
            let result = this.update(cx, |this, cx| {
                this.write(id, other.as_deref(), overwrite, normalize_mixed, cx)
            });
            let error = match result {
                Ok(Ok(())) => {
                    if let Some(path) = other {
                        let _ = this.update_in(cx, |this, window, cx| this.take_path(id, path, window, cx));
                    }
                    return true;
                }
                Ok(Err(error)) => error,
                Err(_) => return false,
            };
            let title = tf("app.error.save", &[("name", &name)]);
            match error {
                SaveError::Changed => {
                    let (title, detail, confirm) = if other.is_some() {
                        (
                            tf("app.saveDialog.replaceTitle", &[("name", &name)]),
                            t("app.saveDialog.replaceDetail"),
                            t("app.saveDialog.replace"),
                        )
                    } else {
                        (title, t("app.disk.changed"), t("app.disk.overwrite"))
                    };
                    if ask(&title, Some(&detail), &[confirm, t("dialog.cancel")], cx).await != 0 {
                        return false;
                    }
                    overwrite = true;
                }
                SaveError::MixedLineEndings => {
                    if !Self::confirm_normalizing(&document, cx).await {
                        return false;
                    }
                    normalize_mixed = true;
                }
                SaveError::Character(character) => {
                    let encoding = document.encoding();
                    let character = character.to_string();
                    let values = [("encoding", encoding.as_str()), ("character", &character)];
                    let answers = [t("app.error.saveUtf8"), t("dialog.cancel")];
                    let detail = tf("app.error.character", &values);
                    if ask(&title, Some(&detail), &answers, cx).await != 0 {
                        return false;
                    }
                    let _ = this.update(cx, |this, _| {
                        if let Some(index) = this.position(id) {
                            this.tabs[index].document.use_utf8();
                        }
                    });
                }
                SaveError::Other(error) => {
                    ask(&title, Some(&error), &[t("dialog.close")], cx).await;
                    return false;
                }
            }
        }
    }

    async fn confirm_normalizing(document: &Document, cx: &mut AsyncWindowContext) -> bool {
        let name = document.name();
        let ending = if document.crlf { "CRLF" } else { "LF" };
        let values = [("filename", name.as_str()), ("lineEnding", ending)];
        let answers = [tf("dialog.saveAndNormalize", &values), t("dialog.cancel")];
        let detail = tf("dialog.mixedLineEndingsMessage", &values);
        ask(&t("dialog.mixedLineEndingsTitle"), Some(&detail), &answers, cx).await == 0
    }

    /// A new name can change the kind of document and the folder of its images.
    pub fn take_path(&mut self, id: u64, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.position(id) else {
            return;
        };
        self.tabs[index].document.path = Some(path.clone());
        self.settings.remember(path);
        self.save_settings(cx);
        let tab = &self.tabs[index];
        let visual = tab.document.kind() == Kind::Markdown;
        if index == self.active && visual == tab.source_only {
            let text = tab.text(cx);
            self.show_text(text, window, cx);
        } else if let Some(editor) = tab.live().cloned() {
            let (settings, look, folder) = (self.settings.clone(), self.look, tab.folder());
            editor.update(cx, |e, cx| Self::style(e, &settings, look, &folder, None, cx));
        }
    }

    /// Asks about unsaved text. `true` means the document can close.
    pub async fn may_close(this: &WeakEntity<Self>, id: u64, cx: &mut AsyncWindowContext) -> bool {
        let state = this.update_in(cx, |this, window, cx| {
            let index = this.position(id)?;
            if this.tabs[index].dirty && index != this.active {
                this.activate(index, window, cx);
            }
            Some((this.tabs[index].dirty, this.tabs[index].document.name()))
        });
        let Ok(Some((true, name))) = state else {
            return true;
        };
        let answers = [t("dialog.save"), t("dialog.dontSave"), t("dialog.cancel")];
        match ask(
            &tf("app.close.question", &[("name", &name)]),
            None,
            &answers,
            cx,
        )
        .await
        {
            0 => Self::save(this, id, false, cx).await,
            1 => true,
            _ => false,
        }
    }

    pub fn close_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tabs(vec![id], window, cx);
    }

    /// Stops at the first document the person decides to keep.
    pub fn close_tabs(&mut self, ids: Vec<u64>, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            for id in ids {
                if !Self::may_close(&this, id, cx).await {
                    return;
                }
                let _ = this.update_in(cx, |this, window, cx| this.remove_tab(id, window, cx));
            }
        })
        .detach();
    }

    pub fn remove_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.position(id) else {
            return;
        };
        if let Some(place) = self.tabs[index].place(cx) {
            self.session.keep_place(place);
        }
        self.tabs.remove(index);
        let _ = std::fs::remove_file(self.profile.unsaved_file(id));
        self.closed_headings.retain(|(tab, _)| *tab != id);
        self.find = None;
        self.quick = None;
        if index < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
        if self.tabs.is_empty() {
            self.focus_reading = false;
            self.focus_editor(window, cx);
        } else {
            // Not `activate`: the place of the closed document is already kept.
            let active = self.active;
            self.active = usize::MAX;
            self.activate(active, window, cx);
        }
        cx.notify();
    }

    /// Closes the window after asking about each unsaved document.
    pub fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        cx.spawn_in(window, async move |this, cx| {
            for id in &ids {
                if !Self::may_close(&this, *id, cx).await {
                    return;
                }
            }
            let _ = this.update_in(cx, |this, window, cx| this.leave(window, cx));
        })
        .detach();
    }

    /// Closes the window. The person already answered for each unsaved document.
    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flush(window, cx);
        for tab in self.tabs.drain(..) {
            let _ = std::fs::remove_file(self.profile.unsaved_file(tab.id));
        }
        window.remove_window();
    }

    pub fn has_unsaved(&self) -> bool {
        self.tabs.iter().any(|tab| tab.dirty)
    }

    pub fn save_session(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.keep_place(cx);
        let bounds = window.window_bounds();
        self.session.maximized = !matches!(bounds, gpui::WindowBounds::Windowed(_));
        let area = bounds.get_bounds();
        let numbers = [area.left(), area.top(), area.size.width, area.size.height];
        // The next window opens at the scale of Windows and only then gets its own.
        let drawn = crate::scale::drawn(window);
        self.session.bounds = Some(numbers.map(|number| f32::from(number) * drawn));
        let saved = |tab: &&Tab| tab.document.path.is_some();
        let before = self.tabs.iter().take(self.active).filter(saved).count();
        self.session.active = before;
        self.session.open = self
            .tabs
            .iter()
            .filter_map(|tab| tab.document.path.clone())
            .collect();
        if let Err(error) = self.profile.save_session(&self.session) {
            self.message = tf("app.error.settings", &[("error", &error.to_string())]);
        }
        self.follow_disk(window, cx);
    }

    // --- Settings -------------------------------------------------------------------------

    /// Changes the settings, shows the result and saves it.
    pub fn set(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Settings),
    ) {
        let before = self.settings.clone();
        change(&mut self.settings);
        self.settings = self.settings.clone().sane();
        if self.settings.language != before.language {
            i18n::set(self.settings.language());
        }
        self.restyle(window, cx);
        let spelling = |s: &Settings| (s.spelling, s.spelling_language.clone(), s.words.clone());
        if spelling(&self.settings) != spelling(&before) {
            self.spell(cx);
        }
        if self.settings.automatic_updates != before.automatic_updates {
            self.schedule_updates(cx);
        }
        self.fit_scale(window, cx);
        self.save_settings(cx);
    }

    /// Writes the settings once the person stops changing them.
    pub fn save_settings(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.saving_settings, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.saving_settings = false;
                this.write_settings(cx);
            });
        })
        .detach();
    }

    fn write_settings(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.profile.save_settings(&self.settings) {
            self.message = tf("app.error.settings", &[("error", &error.to_string())]);
            cx.notify();
        }
    }

    pub fn restyle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen = Look::new(&self.settings, is_dark(window));
        self.dress(&self.settings.clone(), false, window, cx);
    }

    /// Shows these settings; `passing` ones only reach what is on the screen.
    pub fn dress(&mut self, settings: &Settings, passing: bool, window: &mut Window, cx: &mut Context<Self>) {
        let look = Look::new(settings, is_dark(window));
        self.look = look;
        look.apply(cx);
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            if passing && index != self.active {
                continue;
            }
            let folder = tab.folder();
            match &tab.body {
                Body::Live(editor) => {
                    let was = tab.dressed.replace((look, Net::of(settings)));
                    editor.update(cx, |editor, cx| Self::style(editor, settings, look, &folder, was, cx));
                }
                // Its colors come from the interface theme.
                Body::Source(_) if passing => {}
                Body::Source(editor) => editor.update(cx, |editor, cx| {
                    editor.set_line_number(settings.line_numbers, window, cx);
                    editor.set_soft_wrap(settings.wrap, window, cx);
                }),
                Body::Waiting => {}
            }
        }
        cx.notify();
    }

    // --- PDF and printing -----------------------------------------------------------------

    /// The shown document, ready to leave the program.
    pub fn outgoing(&self, cx: &App) -> export::Source {
        // shortcut: the document language is the system one until documents can state their own.
        let locale = sys_locale::get_locale().unwrap_or("en".into());
        export::Source {
            text: self.text(cx),
            folder: self.tab().map(Tab::folder).unwrap_or_default(),
            name: self.title(),
            language: locale.split('-').next().unwrap_or("en").to_owned(),
            options: self.settings.export.clone(),
            net: Net::of(&self.settings),
        }
    }

    /// The document name without its extension.
    pub fn title(&self) -> String {
        let name = self
            .tab()
            .map(|tab| tab.document.name())
            .unwrap_or_default();
        let stem = Path::new(&name).file_stem();
        stem.map_or(name.clone(), |stem| stem.to_string_lossy().into())
    }

    pub fn say(this: &WeakEntity<Self>, message: SharedString, cx: &mut AsyncWindowContext) {
        let _ = this.update(cx, |this, cx| {
            this.message = message;
            cx.notify();
        });
    }

    pub fn update_assoc_notice(&mut self) {
        use crate::associations::State;
        let has_waiting = self.associations.contains(&State::Listed);
        if self.assoc_notice.is_some() && !has_waiting {
            self.assoc_notice = None;
        }
    }

    // --- Commands -------------------------------------------------------------------------

    fn choose_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.choosing, true) {
            return;
        }
        let paths = crate::open_dialog::choose_files(window);
        cx.spawn_in(window, async move |this, cx| {
            let paths = paths
                .await
                .ok()
                .and_then(Result::ok)
                .flatten()
                .unwrap_or_default();
            let _ = this.update_in(cx, |this, window, cx| {
                this.choosing = false;
                paths
                    .iter()
                    .for_each(|path| this.open_path(path, window, cx));
            });
        })
        .detach();
    }

    fn choose_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((editor, folder)) = self
            .tab()
            .and_then(|t| Some((t.live()?.clone(), t.folder())))
        else {
            return;
        };
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |_, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                let address = format::address(&paths[0], &folder);
                editor.update(cx, |e, cx| format::insert_image(e, &address, cx));
            }
        })
        .detach();
    }

    fn copy_all(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.text(cx)));
        self.message = t("toolbar.copied");
        cx.notify();
    }

    /// Undo, copy and the like belong to whichever editor is shown.
    fn edit(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        // The folder's name field has the same input actions as the source editor.
        let naming = self.naming_has_focus(window, cx);
        let source = naming || matches!(self.tab().map(|tab| &tab.body), Some(Body::Source(_)));
        if !naming {
            self.focus_editor(window, cx);
        }
        let action: Box<dyn gpui::Action> = match (command, source) {
            (Command::Undo, false) => Box::new(zorite_editor::Undo),
            (Command::Redo, false) => Box::new(zorite_editor::Redo),
            (Command::Cut, false) => Box::new(zorite_editor::Cut),
            (Command::Copy, false) => Box::new(zorite_editor::Copy),
            (Command::Paste, false) => Box::new(zorite_editor::Paste),
            (Command::SelectAll, false) => Box::new(zorite_editor::SelectAll),
            (Command::Duplicate, false) => Box::new(zorite_editor::DuplicateLines),
            (Command::Undo, true) => Box::new(input::Undo),
            (Command::Redo, true) => Box::new(input::Redo),
            (Command::Cut, true) => Box::new(input::Cut),
            (Command::Copy, true) => Box::new(input::Copy),
            (Command::Paste, true) => Box::new(input::Paste),
            (Command::SelectAll, true) => Box::new(input::SelectAll),
            _ => return,
        };
        window.dispatch_action(action, cx);
    }

    pub fn run(&mut self, run: &Run, window: &mut Window, cx: &mut Context<Self>) {
        let command = run.0;
        self.close_theme_menu(window, cx);
        if self.modal.is_some()
            && (!command.works_over_document() || (self.guide_is_open() && command.opens_window()))
        {
            return;
        }
        if command.formats() && command != Command::Duplicate && command != Command::Image {
            return self.format(command, window, cx);
        }
        let active = self.active;
        match command {
            Command::NewTab => self.new_tab("", window, cx),
            Command::Open => self.choose_files(window, cx),
            Command::OpenFolder => self.choose_folder(window, cx),
            Command::FindInFolder => self.open_folder_search(window, cx),
            Command::OpenRecent(index) => {
                if let Some(path) = self.settings.recent.get(index).cloned() {
                    self.open_path(&path, window, cx);
                }
            }
            Command::ClearRecent => self.set(window, cx, |settings| settings.recent.clear()),
            Command::Save | Command::SaveAs => {
                if let Some(id) = self.tab().map(|tab| tab.id) {
                    let other = command == Command::SaveAs;
                    cx.spawn_in(window, async move |this, cx| {
                        Self::save(&this, id, other, cx).await;
                    })
                    .detach();
                }
            }
            Command::Export(kind) if !self.tabs.is_empty() => self.open_export(kind, window, cx),
            Command::Import => self.import(window, cx),
            Command::CloseTab => {
                if let Some(id) = self.tab().map(|tab| tab.id) {
                    self.close_tab(id, window, cx);
                }
            }
            Command::Quit => self.close_window(window, cx),
            Command::Undo
            | Command::Redo
            | Command::Cut
            | Command::Copy
            | Command::Paste
            | Command::SelectAll
            | Command::Duplicate => self.edit(command, window, cx),
            Command::CopyAll if !self.tabs.is_empty() => self.copy_all(cx),
            Command::Find => self.open_find(false, window, cx),
            Command::Replace => self.open_find(true, window, cx),
            Command::FindNext => self.find_next(true, window, cx),
            Command::FindPrevious => self.find_next(false, window, cx),
            Command::GoToLine => self.open_go_to_line(window, cx),
            Command::SearchOpenDocuments => self.open_search_in_docs(window, cx),
            Command::Palette => self.open_palette(window, cx),
            Command::Preferences => self.open_preferences(PrefsTab::General, window, cx),
            Command::ApplyFileTypes => {
                use crate::associations::State;
                let chosen: Vec<usize> = self
                    .assoc_selected
                    .iter()
                    .enumerate()
                    .filter_map(|(index, &checked)| {
                        (checked && self.associations[index] == State::NotRegistered)
                            .then_some(index)
                    })
                    .collect();
                if chosen.is_empty() {
                    return;
                }
                let ok = crate::associations::add_many(&chosen);
                self.associations = crate::associations::states();
                if ok {
                    self.association_error = false;
                    let mut waiting = false;
                    for index in chosen {
                        match self.associations[index] {
                            State::Listed => {
                                self.assoc_selected[index] = false;
                                waiting = true;
                            }
                            State::Default => {
                                self.assoc_selected[index] = false;
                            }
                            _ => {}
                        }
                    }
                    if waiting {
                        self.assoc_notice = Some(t("app.associations.confirmNotice"));
                        cx.open_url(crate::associations::default_apps_url());
                    } else {
                        self.assoc_notice = Some(t("app.associations.allConfirmed"));
                    }
                } else {
                    self.association_error = true;
                    self.assoc_notice = None;
                }
                cx.notify();
            }
            Command::RefreshFileTypes => {
                self.association_error = false;
                self.associations = crate::associations::states();
                self.update_assoc_notice();
                cx.notify();
            }
            Command::OpenDefaultApps => cx.open_url(crate::associations::default_apps_url()),
            Command::ToggleBookmark => self.toggle_bookmark(window, cx),
            Command::Bookmarks => self.open_bookmarks(window, cx),
            Command::GoBack => self.go_back(window, cx),
            Command::GoForward => self.go_forward(window, cx),
            Command::LineEnding { crlf } => {
                if let Some(tab) = self.tab_mut()
                    && tab.mode != Mode::Reading
                    && tab.document.crlf != crlf
                {
                    tab.document.crlf = crlf;
                    self.changed(active, window, cx);
                }
            }
            Command::Mode(mode) => self.set_mode(mode, window, cx),
            Command::ToggleSource | Command::ToggleReading | Command::ToggleLogAnalysis => {
                let Some(tab) = self.tab() else {
                    return;
                };
                let edit = if tab.source_only {
                    Mode::Source
                } else {
                    Mode::Editing
                };
                let other = match command {
                    Command::ToggleSource => Mode::Source,
                    Command::ToggleLogAnalysis => Mode::LogAnalysis,
                    _ => Mode::Reading,
                };
                let next = if tab.mode == other { edit } else { other };
                self.set_mode(next, window, cx);
            }
            Command::Layout(layout) => {
                self.focus_reading = false;
                self.set(window, cx, |settings| settings.layout = layout);
            }
            Command::FocusReading if !self.tabs.is_empty() => {
                self.focus_reading = !self.focus_reading;
                self.focus_editor(window, cx);
                cx.notify();
            }
            Command::FullScreen => window.toggle_fullscreen(),
            Command::Outline if !self.shows(Command::Sidebar) || self.settings.side != Side::Contents => {
                if self.bare() {
                    self.leave_focus(window, cx);
                }
                self.show_side(Side::Contents, cx);
            }
            Command::Sidebar | Command::Outline => self.toggle_side(Command::Sidebar, window, cx),
            Command::Panel => self.toggle_side(command, window, cx),
            Command::LineGuides => self.set(window, cx, |s| s.line_guides = !s.line_guides),
            Command::LineNumbers => self.set(window, cx, |s| s.line_numbers = !s.line_numbers),
            Command::WrapLines => self.set(window, cx, |s| s.wrap = !s.wrap),
            Command::FollowSystem
            | Command::InterfaceTheme(_)
            | Command::DocumentTheme(_)
            | Command::CodeTheme(_) => {
                let system = is_dark(window);
                self.set(window, cx, |settings| crate::theme_menu::choose(settings, command, system));
            }
            Command::ImportTheme => self.choose_theme(window, cx),
            Command::ResetScale => {
                self.scale_preview = None;
                if let Some((slider, _)) = &self.scale_slider {
                    slider.update(cx, |state, cx| state.set_value(100., window, cx));
                }
                self.set(window, cx, |settings| settings.scale = 100);
            }
            Command::Language(index) => {
                let code = index.map(|index| i18n::LANGUAGES[index].1.to_owned());
                self.set(window, cx, |settings| settings.language = code);
            }
            Command::Image => {
                if self.formattable(command, cx).is_some() {
                    self.choose_image(window, cx);
                }
            }
            Command::NextTab if !self.tabs.is_empty() => {
                self.activate((active + 1) % self.tabs.len(), window, cx);
            }
            Command::PreviousTab if !self.tabs.is_empty() => {
                let count = self.tabs.len();
                self.activate((active + count - 1) % count, window, cx);
            }
            Command::Tab(index) => self.activate(index, window, cx),
            Command::Welcome | Command::Demo => {
                macro_rules! guides {
                    ($($name:literal),*) => { [$(include_str!(concat!("../assets/welcome/", $name))),*] };
                }
                // In the order of `i18n::LANGUAGES`.
                let guides = if command == Command::Welcome {
                    guides!["en.md", "pt.md", "es.md"]
                } else {
                    guides!["demo-en.md", "demo-pt.md", "demo-es.md"]
                };
                self.new_tab(guides[self.settings.language() as usize], window, cx);
            }
            Command::Board => self.open_board(window, cx),
            Command::CheckUpdates => {
                self.open_preferences(PrefsTab::Updates, window, cx);
                self.check_updates(false, cx);
            }
            Command::About => self.open_about(window, cx),
            _ => {}
        }
    }

    /// The visual editor, when the command can act at its caret; otherwise says why not.
    fn formattable(
        &mut self,
        command: Command,
        cx: &mut Context<Self>,
    ) -> Option<Entity<LiveState>> {
        let editing = self.tab().filter(|tab| tab.mode == Mode::Editing);
        let editor = editing.and_then(Tab::live)?.clone();
        if format::Place::of(editor.read(cx)).takes(command) {
            return Some(editor);
        }
        let name = command.label();
        self.message = tf("formatPanel.unavailableHere", &[("name", &name)]);
        cx.notify();
        None
    }

    fn format(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.formattable(command, cx) {
            editor.update(cx, |editor, cx| format::run(editor, command, window, cx));
        }
        self.focus_editor(window, cx);
    }

    pub fn insert_heading(&mut self, level: usize, window: &mut Window, cx: &mut Context<Self>) {
        let editing = self.tab().filter(|tab| tab.mode == Mode::Editing);
        if let Some(editor) = editing.and_then(Tab::live).cloned() {
            editor.update(cx, |editor, cx| format::insert_heading(editor, level, cx));
            self.focus_editor(window, cx);
        }
    }

    /// Leaves the special views, one at a time.
    pub fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.modal.is_some() {
            self.close_modal(window, cx);
        } else if self.find.is_some() {
            self.close_find(window, cx);
        } else if self.focus_reading || self.settings.layout == Layout::Focus {
            self.leave_focus(window, cx);
        } else {
            return false;
        }
        true
    }

    pub fn leave_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_reading = false;
        if self.settings.layout == Layout::Focus {
            self.set(window, cx, |settings| settings.layout = Layout::Document);
        }
        cx.notify();
    }

    /// Writes what is still waiting, before the window goes away.
    pub fn flush(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.save_session(window, cx);
        self.write_settings(cx);
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.narrow = f32::from(window.viewport_size().width) < chrome::NARROW;
        let title = match self.tab() {
            Some(tab) => {
                let mark = if tab.dirty { "* " } else { "" };
                format!("{mark}{} - Markdown Rust", tab.document.name())
            }
            None => "Markdown Rust".into(),
        };
        window.set_window_title(&title);
        let bare = self.bare();
        let painted = self.painted.clone();
        let this = cx.weak_entity();
        let title_bar = (!self.focus_reading).then(|| self.render_title_bar(window, cx));
        let outline = (!bare && self.shows(Command::Sidebar)).then(|| self.render_side(cx));
        let panel = (!bare && self.shows(Command::Panel)).then(|| self.render_panel(cx));
        let page = match self.tab().map(|tab| (tab.mode, &tab.body)) {
            None => self.render_empty(cx),
            Some((_, Body::Waiting)) => div().into_any_element(),
            Some((Mode::LogAnalysis, _)) => self.render_log_analysis(cx),
            Some((_, Body::Live(editor))) => self.render_page(editor.clone(), cx),
            Some((_, Body::Source(editor))) => {
                let read_only = self.tab().is_some_and(|tab| tab.mode == Mode::Reading);
                div()
                    .size_full()
                    .bg(self.look.document.document("background"))
                    .font_family(theme::CODE_FONT)
                    .text_size(px(self.settings.typography.code_size))
                    .child(
                        Editor::new(editor)
                            .bordered(false)
                            .readonly(read_only)
                            .h_full(),
                    )
                    .into_any_element()
            }
        };
        let (narrow, open) = (self.narrow, self.overlay.is_some());
        let over = |side: Option<Option<AnyElement>>, left: bool| {
            let side = side.flatten()?;
            let place = div().h_full().flex_shrink_0().when(narrow, |place| {
                let place = place.absolute().top_0().bottom_0().shadow_lg().occlude();
                if left {
                    place.left_0()
                } else {
                    place.right_0()
                }
            });
            Some(place.child(side))
        };
        let middle = h_flex()
            .id("middle")
            .relative()
            .flex_1()
            .min_h_0()
            .items_stretch()
            .children(over(outline, true).filter(|_| !narrow))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .children(self.render_banner(cx))
                    .children(self.render_find(cx))
                    .child(div().flex_1().min_h_0().child(page)),
            );
        // In a narrow window the panels come after the page, to be drawn over it.
        let middle = middle.when(narrow && open && !bare, |middle| {
            middle.child(
                div()
                    .id("shade")
                    .absolute()
                    .inset_0()
                    .bg(gpui::black().opacity(0.25))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.overlay = None;
                        cx.notify();
                    })),
            )
        });
        let outline = if narrow && !bare && self.overlay == Some(Command::Sidebar) {
            over(Some(self.render_side(cx)), true)
        } else {
            None
        };
        let middle = middle.children(outline).children(over(panel, false));
        let middle = Self::resize_outline(middle, cx);
        v_flex()
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::run))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                paths.paths().iter().for_each(|path| this.open_any(path, window, cx));
            }))
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .children(title_bar)
            .when(!bare && !self.tabs.is_empty(), |page| {
                page.child(self.render_tabs(cx))
            })
            .child(middle)
            .children(self.render_focus_bar(cx))
            .when(!self.focus_reading, |page| {
                page.children(self.render_status(cx))
                    .children(self.render_path(cx))
            })
            .children(self.render_modal(window, cx))
            .children(self.render_update_notice(cx))
            .children(self.render_quick_insert(cx))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, cx| {
                        painted.set(Some(Instant::now()));
                        let _ = this.update(cx, |this, cx| this.settle(window, cx));
                    },
                )
                .absolute()
                .size_0(),
            )
    }
}

impl Workspace {
    fn render_page(&self, editor: Entity<LiveState>, cx: &mut Context<Self>) -> AnyElement {
        let Some(tab) = self.tab() else {
            return Empty.into_any_element();
        };
        let (values, layout) = (&self.settings.typography, self.settings.layout);
        let full = matches!(layout, Layout::Wide | Layout::Technical) && !self.focus_reading;
        let margin = if self.narrow {
            values.margin.min(20.)
        } else {
            values.margin
        };
        let top = if layout == Layout::Technical {
            16.
        } else {
            36.
        };
        let ink = |key: &str| self.look.document.document(key);
        // A click below the last line goes to the end of the text.
        let end = cx.listener(|this, _, window, cx| {
            if let Some(editor) = this.tab().and_then(Tab::live).cloned() {
                editor.update(cx, |editor, cx| editor.set_cursor(editor.text().len(), cx));
                this.focus_editor(window, cx);
            }
        });
        div()
            .relative()
            .size_full()
            .bg(ink("background"))
            .text_color(ink("text"))
            .child(
                div()
                    .id("page")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&tab.scroll)
                    .child(
                        // Not a flex column: that would lay the whole text out more than once per frame.
                        div()
                            .min_h_full()
                            .w_full()
                            .when(!full, |page| {
                                page.max_w(px(values.width + 2. * margin)).mx_auto()
                            })
                            .px(px(margin))
                            .pt(px(top))
                            .font_family(values.font.clone())
                            .text_size(px(values.size))
                            .child(editor)
                            .child(
                                div()
                                    .id("after")
                                    .h(px(160.))
                                    .on_mouse_down(MouseButton::Left, end),
                            ),
                    ),
            )
            .vertical_scrollbar(&tab.scroll)
            .into_any_element()
    }
}

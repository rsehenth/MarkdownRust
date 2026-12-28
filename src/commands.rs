//! Everything the menus, the shortcuts and the buttons can do, in one list.
use crate::i18n::{self, t};
use crate::session::Mode;
use crate::settings::{LAYOUTS, Layout, Side};
use crate::workspace::Workspace;
use crate::{pandoc, theme};
use gpui::{Action, App, KeyBinding, Menu, MenuItem, SharedString};
use zorite_editor::TurnKind;

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = markdown_rust, no_json)]
pub struct Run(pub Command);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    Bold,
    Italic,
    Underline,
    Strike,
    Highlight,
    Code,
    Math,
}

/// The names of the GitHub alerts, as written in the document, and their labels.
pub const ALERTS: [(&str, &str); 5] = [
    ("NOTE", "app.insert.alertNote"),
    ("TIP", "app.insert.alertTip"),
    ("IMPORTANT", "app.insert.alertImportant"),
    ("WARNING", "app.insert.alertWarning"),
    ("CAUTION", "app.insert.alertCaution"),
];

/// The ways a document leaves the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Pdf,
    Html,
    Print,
    /// A position in `pandoc::FORMATS`.
    Pandoc(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewTab,
    Open,
    OpenFolder,
    OpenRecent(usize),
    ClearRecent,
    Save,
    SaveAs,
    Export(Output),
    Import,
    CloseTab,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    CopyAll,
    Paste,
    SelectAll,
    Duplicate,
    Find,
    FindNext,
    FindPrevious,
    Replace,
    GoToLine,
    SearchOpenDocuments,
    FindInFolder,
    Palette,
    Preferences,
    ToggleBookmark,
    Bookmarks,
    GoBack,
    GoForward,
    LineEnding {
        crlf: bool,
    },
    Mode(Mode),
    ToggleSource,
    ToggleReading,
    ToggleLogAnalysis,
    Layout(Layout),
    FocusReading,
    FullScreen,
    Sidebar,
    Outline,
    Panel,
    LineGuides,
    LineNumbers,
    WrapLines,
    FollowSystem,
    ImportTheme,
    /// The interface at the size Windows asks for.
    ResetScale,
    /// Positions in `theme::all()`.
    InterfaceTheme(usize),
    DocumentTheme(Option<usize>),
    CodeTheme(Option<usize>),
    /// A position in `i18n::LANGUAGES`.
    Language(Option<usize>),
    Turn(TurnKind),
    Promote,
    Demote,
    Wrap(Wrap),
    ClearFormat,
    Link,
    Image,
    Table,
    Alert(usize),
    Rule,
    NextTab,
    PreviousTab,
    Tab(usize),
    /// The Welcome Board; `Welcome` is the guide as a document.
    Board,
    Welcome,
    Demo,
    CheckUpdates,
    ApplyFileTypes,
    RefreshFileTypes,
    OpenDefaultApps,
    About,
}

use Command::*;

/// The shortcuts of Markdown Core 1.3.0 on Windows, and one of ours for the scale.
pub const KEYS: [(&str, Command); 86] = [
    ("ctrl-t", NewTab),
    ("ctrl-o", Open),
    ("ctrl-shift-o", OpenFolder),
    ("ctrl-s", Save),
    ("ctrl-shift-s", SaveAs),
    ("ctrl-alt-e", Export(Output::Pdf)),
    ("ctrl-alt-p", Export(Output::Print)),
    ("ctrl-w", CloseTab),
    ("ctrl-f4", CloseTab),
    ("ctrl-q", Quit),
    ("ctrl-shift-a", CopyAll),
    ("ctrl-alt-d", Duplicate),
    ("ctrl-f", Find),
    ("f3", FindNext),
    ("shift-f3", FindPrevious),
    ("ctrl-r", Replace),
    ("ctrl-alt-g", GoToLine),
    ("ctrl-shift-f", FindInFolder),
    ("ctrl-alt-shift-f", SearchOpenDocuments),
    ("ctrl-shift-p", Palette),
    ("f1", Palette),
    ("ctrl-,", Preferences),
    ("ctrl-alt-b", ToggleBookmark),
    ("ctrl-shift-b", Bookmarks),
    ("ctrl-alt-left", GoBack),
    ("ctrl-alt-right", GoForward),
    ("ctrl-e", ToggleSource),
    ("ctrl-alt-r", ToggleReading),
    ("ctrl-shift-l", ToggleLogAnalysis),
    ("ctrl-shift-f11", FocusReading),
    ("f11", FullScreen),
    ("ctrl-j", Sidebar),
    ("ctrl-k", Outline),
    ("ctrl-alt-a", Panel),
    ("ctrl-1", Tab(0)),
    ("ctrl-2", Tab(1)),
    ("ctrl-3", Tab(2)),
    ("ctrl-4", Tab(3)),
    ("ctrl-5", Tab(4)),
    ("ctrl-6", Tab(5)),
    ("ctrl-7", Tab(6)),
    ("ctrl-8", Tab(7)),
    ("ctrl-9", Tab(8)),
    ("ctrl-0", Tab(9)),
    ("ctrl-alt-0", ResetScale),
    ("ctrl-tab", NextTab),
    ("ctrl-shift-tab", PreviousTab),
    ("ctrl-pagedown", NextTab),
    ("ctrl-pageup", PreviousTab),
    ("ctrl-alt-1", Turn(TurnKind::H1)),
    ("ctrl-alt-2", Turn(TurnKind::H2)),
    ("ctrl-alt-3", Turn(TurnKind::H3)),
    ("ctrl-alt-4", Turn(TurnKind::H4)),
    ("ctrl-alt-5", Turn(TurnKind::H5)),
    ("ctrl-alt-6", Turn(TurnKind::H6)),
    ("ctrl-shift-1", Turn(TurnKind::H1)),
    ("ctrl-shift-2", Turn(TurnKind::H2)),
    ("ctrl-shift-3", Turn(TurnKind::H3)),
    ("ctrl-shift-4", Turn(TurnKind::H4)),
    ("ctrl-shift-5", Turn(TurnKind::H5)),
    ("ctrl-shift-6", Turn(TurnKind::H6)),
    ("ctrl-shift-0", Turn(TurnKind::Text)),
    ("ctrl-=", Promote),
    ("ctrl--", Demote),
    ("ctrl-shift-t", Table),
    ("ctrl-shift-k", Turn(TurnKind::Code)),
    ("ctrl-shift-q", Turn(TurnKind::Quote)),
    ("ctrl-alt-n", Turn(TurnKind::Math)),
    ("ctrl-g", Turn(TurnKind::Numbered)),
    ("ctrl-h", Turn(TurnKind::Bullet)),
    ("ctrl-alt-x", Turn(TurnKind::Todo)),
    ("ctrl-shift-u", Rule),
    ("ctrl-b", Wrap(self::Wrap::Bold)),
    ("ctrl-i", Wrap(self::Wrap::Italic)),
    ("ctrl-u", Wrap(self::Wrap::Underline)),
    ("ctrl-d", Wrap(self::Wrap::Strike)),
    ("ctrl-shift-h", Wrap(self::Wrap::Highlight)),
    ("ctrl-`", Wrap(self::Wrap::Code)),
    ("ctrl-shift-m", Wrap(self::Wrap::Math)),
    ("ctrl-l", Link),
    ("ctrl-shift-i", Image),
    ("ctrl-shift-r", ClearFormat),
    ("ctrl-alt-w", Layout(self::Layout::Wide)),
    ("ctrl-alt-l", Layout(self::Layout::Document)),
    ("ctrl-alt-t", Layout(self::Layout::Technical)),
    ("ctrl-alt-f", Layout(self::Layout::Focus)),
];

/// The editors and text fields answer these themselves. Bound without a context
/// they come last: menus can show them, and they work with the focus elsewhere.
const EDITOR_KEYS: [(&str, Command); 6] = [
    ("ctrl-z", Undo),
    ("ctrl-y", Redo),
    ("ctrl-x", Cut),
    ("ctrl-c", Copy),
    ("ctrl-v", Paste),
    ("ctrl-a", SelectAll),
];

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(
        EDITOR_KEYS
            .into_iter()
            .map(|(key, command)| KeyBinding::new(key, Run(command), None)),
    );
    // Also for the two editors, or their own shortcuts would come first.
    let contexts = [None, Some("Editor || Input")];
    cx.bind_keys(contexts.into_iter().flat_map(|context| {
        KEYS.into_iter()
            .map(move |(key, command)| KeyBinding::new(key, Run(command), context))
    }));
}

impl Command {
    /// The text of commands with a fixed one; menus build the others.
    pub fn label(self) -> SharedString {
        t(match self {
            NewTab => "menu.file.newTab",
            Open => "menu.file.openFile",
            OpenFolder => "menu.file.openFolder",
            ClearRecent => "menu.file.clearRecentlyUsed",
            Save => "menu.file.save",
            SaveAs => "menu.file.saveAs",
            Export(Output::Pdf) => "menu.file.exportPdf",
            Export(Output::Html) => "menu.file.exportHtml",
            Export(Output::Print) => "menu.file.print",
            Export(Output::Pandoc(index)) => {
                return pandoc::FORMATS[index.min(pandoc::FORMATS.len() - 1)].name.into();
            }
            Import => "app.file.import",
            CloseTab => "menu.file.closeTab",
            Quit => "menu.file.quit",
            Undo => "menu.edit.undo",
            Redo => "menu.edit.redo",
            Cut => "menu.edit.cut",
            Copy => "menu.edit.copy",
            CopyAll => "toolbar.copyAll",
            Paste => "menu.edit.paste",
            SelectAll => "menu.edit.selectAll",
            Duplicate => "menu.edit.duplicate",
            Find => "menu.edit.find",
            FindNext => "menu.edit.findNext",
            FindPrevious => "menu.edit.findPrevious",
            Replace => "menu.edit.replace",
            GoToLine => "navigation.goToLine",
            SearchOpenDocuments => "navigation.searchOpenDocuments",
            FindInFolder => "menu.edit.findInFolder",
            Palette => "app.palette.title",
            Preferences => "preferences.title",
            ToggleBookmark => "navigation.addBookmark",
            Bookmarks => "navigation.bookmarks",
            GoBack => "navigation.back",
            GoForward => "navigation.forward",
            LineEnding { crlf: true } => "menu.edit.lineEndingCrlf",
            LineEnding { crlf: false } => "menu.edit.lineEndingLf",
            Mode(self::Mode::Reading) => "toolbar.read",
            Mode(self::Mode::Editing) => "toolbar.edit",
            Mode(self::Mode::Source) | ToggleSource => "toolbar.source",
            Mode(self::Mode::LogAnalysis) | ToggleLogAnalysis => "logAnalysis.title",
            ToggleReading => "toolbar.read",
            Layout(layout) => LAYOUTS
                .iter()
                .find(|(own, _)| *own == layout)
                .map_or("", |l| l.1),
            FocusReading => "app.view.focus",
            FullScreen => "app.view.fullScreen",
            Sidebar => "app.view.sidebar",
            Outline => "app.view.outline",
            Panel => "formatPanel.title",
            LineGuides => "app.view.guides",
            LineNumbers => "statusBar.viewLineNumbers",
            WrapLines => "statusBar.viewWrap",
            FollowSystem => "app.theme.system",
            ImportTheme => "app.theme.import",
            ResetScale => "app.view.resetScale",
            DocumentTheme(None) => "app.theme.sameInterface",
            CodeTheme(None) => "app.theme.sameDocument",
            Language(None) => "app.view.systemLanguage",
            Turn(kind) => match kind {
                TurnKind::Text => "menu.paragraph.paragraph",
                TurnKind::H1 => "menu.paragraph.heading1",
                TurnKind::H2 => "menu.paragraph.heading2",
                TurnKind::H3 => "menu.paragraph.heading3",
                TurnKind::H4 => "menu.paragraph.heading4",
                TurnKind::H5 => "menu.paragraph.heading5",
                TurnKind::H6 => "menu.paragraph.heading6",
                TurnKind::Bullet => "menu.paragraph.bulletList",
                TurnKind::Numbered => "menu.paragraph.orderedList",
                TurnKind::Todo => "menu.paragraph.taskList",
                TurnKind::Quote => "menu.paragraph.quoteBlock",
                TurnKind::Callout => "menu.paragraph.githubAlerts",
                TurnKind::Code => "menu.paragraph.codeFences",
                TurnKind::Math => "menu.paragraph.mathBlock",
            },
            Promote => "menu.paragraph.promoteHeading",
            Demote => "menu.paragraph.demoteHeading",
            Wrap(wrap) => match wrap {
                self::Wrap::Bold => "menu.format.bold",
                self::Wrap::Italic => "menu.format.italic",
                self::Wrap::Underline => "menu.format.underline",
                self::Wrap::Strike => "menu.format.strikethrough",
                self::Wrap::Highlight => "menu.format.highlight",
                self::Wrap::Code => "menu.format.inlineCode",
                self::Wrap::Math => "menu.format.inlineMath",
            },
            ClearFormat => "menu.format.clearFormat",
            Link => "menu.format.hyperlink",
            Image => "app.insert.image",
            Table => "menu.paragraph.table",
            Alert(kind) => ALERTS[kind.min(ALERTS.len() - 1)].1,
            Rule => "menu.paragraph.horizontalRule",
            Board => "menu.help.welcome",
            Welcome => "app.help.welcome",
            Demo => "app.help.demo",
            CheckUpdates => "menu.help.checkUpdates",
            ApplyFileTypes => "app.associations.apply",
            RefreshFileTypes => "app.associations.refresh",
            OpenDefaultApps => "app.associations.open",
            About => "app.help.about",
            InterfaceTheme(index) | DocumentTheme(Some(index)) | CodeTheme(Some(index)) => {
                return theme::all()
                    .get(index)
                    .map_or("", |theme| theme.name.as_str())
                    .into();
            }
            Language(Some(index)) => return i18n::LANGUAGES[index.min(2)].2.into(),
            OpenRecent(_) | NextTab | PreviousTab | Tab(_) => return SharedString::default(),
        })
    }

    /// Works while a window of the program covers the document; anything else waits until it closes.
    pub fn works_over_document(self) -> bool {
        matches!(
            self,
            ClearRecent
                | Layout(_)
                | LineGuides
                | LineNumbers
                | WrapLines
                | FollowSystem
                | InterfaceTheme(_)
                | DocumentTheme(_)
                | CodeTheme(_)
                | ImportTheme
                | ResetScale
                | Language(_)
                | ApplyFileTypes
                | RefreshFileTypes
                | OpenDefaultApps
                | FullScreen
                | Quit
        ) || self.opens_window()
    }

    /// Changes one window over the document for another.
    pub fn opens_window(self) -> bool {
        matches!(
            self,
            Palette | Preferences | Bookmarks | SearchOpenDocuments | Board | CheckUpdates | About
        )
    }

    /// Needs a document in visual editing.
    pub fn formats(self) -> bool {
        matches!(
            self,
            Turn(_)
                | Promote
                | Demote
                | Wrap(_)
                | ClearFormat
                | Link
                | Image
                | Table
                | Alert(_)
                | Rule
                | Duplicate
        )
    }
}

/// Finds the primary shortcut string for a command, if any.
pub fn shortcut_of(command: Command) -> Option<&'static str> {
    let lookup = match command {
        Mode(self::Mode::Source) => ToggleSource,
        Mode(self::Mode::Reading) => ToggleReading,
        Mode(self::Mode::LogAnalysis) => ToggleLogAnalysis,
        other => other,
    };
    KEYS.iter()
        .chain(EDITOR_KEYS.iter())
        .find(|(_, own)| *own == lookup)
        .map(|(key, _)| *key)
}

/// All shortcut rows shown in Preferences -> Shortcuts, derived from the real bindings.
pub fn shortcuts() -> Vec<(Command, &'static str)> {
    let mut rows = Vec::new();
    for (key, cmd) in EDITOR_KEYS.iter().chain(KEYS.iter()) {
        if !rows.iter().any(|(existing, _)| existing == cmd) {
            rows.push((*cmd, *key));
        }
    }
    rows
}

/// Actionable commands listed in the Command Palette.
pub fn palette_commands() -> Vec<Command> {
    use self::Wrap as W;
    vec![
        NewTab,
        Open,
        OpenFolder,
        Save,
        SaveAs,
        Export(Output::Pdf),
        Export(Output::Html),
        Export(Output::Print),
        Import,
        CloseTab,
        Preferences,
        Find,
        Replace,
        GoToLine,
        FindInFolder,
        SearchOpenDocuments,
        ToggleBookmark,
        Bookmarks,
        GoBack,
        GoForward,
        Mode(self::Mode::Reading),
        Mode(self::Mode::Editing),
        Mode(self::Mode::Source),
        Mode(self::Mode::LogAnalysis),
        Sidebar,
        Outline,
        Panel,
        LineGuides,
        LineNumbers,
        WrapLines,
        Layout(self::Layout::Document),
        Layout(self::Layout::Wide),
        Layout(self::Layout::Technical),
        Layout(self::Layout::Focus),
        FocusReading,
        FullScreen,
        FollowSystem,
        ImportTheme,
        ResetScale,
        CopyAll,
        SelectAll,
        Duplicate,
        Undo,
        Redo,
        Turn(TurnKind::H1),
        Turn(TurnKind::H2),
        Turn(TurnKind::H3),
        Turn(TurnKind::Bullet),
        Turn(TurnKind::Numbered),
        Turn(TurnKind::Todo),
        Turn(TurnKind::Quote),
        Turn(TurnKind::Code),
        Turn(TurnKind::Math),
        Wrap(W::Bold),
        Wrap(W::Italic),
        Wrap(W::Underline),
        Wrap(W::Strike),
        Wrap(W::Highlight),
        Wrap(W::Code),
        Link,
        Image,
        Table,
        Rule,
        ClearFormat,
        Board,
        Welcome,
        Demo,
        CheckUpdates,
        About,
        Quit,
    ]
}

/// The menus as they are now. `folded` puts all of them inside one, for narrow windows.
pub fn menus(workspace: &Workspace, folded: bool) -> Vec<Menu> {
    let settings = &workspace.settings;
    let tab = workspace.tab();
    let mode = tab.map(|tab| tab.mode);
    let markdown = tab.is_some_and(|tab| tab.is_visual());
    let item = |command: Command| {
        let enabled = match command {
            _ if command.formats() => mode == Some(self::Mode::Editing),
            Save | SaveAs | Export(_) | CloseTab | Copy | CopyAll | SelectAll | Find
            | FindNext | FindPrevious | GoToLine | ToggleBookmark | FocusReading => tab.is_some(),
            Undo | Redo | Cut | Paste | Replace | LineEnding { .. } => {
                tab.is_some()
                    && !matches!(mode, Some(self::Mode::Reading | self::Mode::LogAnalysis))
            }
            Mode(self::Mode::Editing) => markdown,
            Mode(self::Mode::LogAnalysis) | ToggleLogAnalysis => tab.is_some(),
            GoBack => !workspace.nav_back.is_empty(),
            GoForward => !workspace.nav_forward.is_empty(),
            SearchOpenDocuments => !workspace.tabs.is_empty(),
            ResetScale => settings.scale != 100,
            Mode(_) => tab.is_some(),
            _ => true,
        };
        let theme = |index: usize| theme::all()[index].id.as_str();
        let checked = match command {
            Mode(own) => mode == Some(own),
            Layout(own) => settings.layout == own,
            Sidebar | Panel => workspace.shows(command),
            Outline => workspace.shows(Sidebar) && settings.side == Side::Contents,
            LineGuides => settings.line_guides,
            LineNumbers => settings.line_numbers,
            WrapLines => settings.wrap,
            FollowSystem => settings.follow_system,
            InterfaceTheme(index) => theme(index) == workspace.chosen.interface.id,
            DocumentTheme(index) => index.map(theme) == settings.document_theme.as_deref(),
            CodeTheme(index) => index.map(theme) == settings.code_theme.as_deref(),
            Language(index) => index.map(|i| i18n::LANGUAGES[i].1) == settings.language.as_deref(),
            LineEnding { crlf } => tab.is_some_and(|tab| tab.document.crlf == crlf),
            _ => false,
        };
        let label = match command {
            OpenRecent(index) => settings.recent[index].display().to_string().into(),
            _ => command.label(),
        };
        MenuItem::action(label, Run(command))
            .checked(checked)
            .disabled(!enabled)
    };
    let line = MenuItem::separator;
    let group = |key: &str, commands: Vec<Command>| {
        MenuItem::submenu(Menu::new(t(key)).items(commands.into_iter().map(item)))
    };
    let themes = |key: &str, first: Vec<Command>, code: bool, of: fn(usize) -> Command| {
        let list = |dark: bool| {
            let themes = theme::all().iter().enumerate();
            let fits = themes.filter(move |(_, t)| t.dark == dark && (code || t.is_complete()));
            fits.map(|(index, _)| of(index)).collect::<Vec<_>>()
        };
        let mut items: Vec<_> = first.into_iter().map(item).collect();
        items.push(line());
        items.push(group("menu.theme.lightThemes", list(false)));
        items.push(group("menu.theme.darkThemes", list(true)));
        MenuItem::submenu(Menu::new(t(key)).items(items))
    };
    let mut recent: Vec<_> = (0..settings.recent.len())
        .map(OpenRecent)
        .map(item)
        .collect();
    if recent.is_empty() {
        recent.push(MenuItem::action(t("app.file.recentEmpty"), Run(ClearRecent)).disabled(true));
    } else {
        recent.extend([line(), item(ClearRecent)]);
    }
    let mut exports = vec![item(Export(Output::Html)), item(Export(Output::Pdf)), line()];
    exports.extend((0..pandoc::FORMATS.len()).map(|index| item(Export(Output::Pandoc(index)))));
    let headings = [
        TurnKind::H1,
        TurnKind::H2,
        TurnKind::H3,
        TurnKind::H4,
        TurnKind::H5,
        TurnKind::H6,
    ];
    let mut heading_items = headings.map(Turn).to_vec();
    heading_items.extend([Turn(TurnKind::Text), Promote, Demote]);
    use self::Wrap as W;
    let menus = vec![
        Menu::new(t("menu.file.file")).items([
            item(NewTab),
            item(Open),
            item(OpenFolder),
            MenuItem::submenu(Menu::new(t("menu.file.openRecent")).items(recent)),
            line(),
            item(Save),
            item(SaveAs),
            line(),
            MenuItem::submenu(Menu::new(t("menu.file.export")).items(exports)),
            item(Export(Output::Print)),
            item(Import),
            line(),
            item(CloseTab),
            line(),
            item(Preferences),
            line(),
            item(Quit),
        ]),
        Menu::new(t("menu.edit.edit")).items([
            item(Undo),
            item(Redo),
            line(),
            item(Cut),
            item(Copy),
            item(Paste),
            item(CopyAll),
            item(SelectAll),
            item(Duplicate),
            line(),
            item(Find),
            item(FindNext),
            item(FindPrevious),
            item(Replace),
            item(GoToLine),
            item(FindInFolder),
            item(SearchOpenDocuments),
            line(),
            item(ToggleBookmark),
            item(Bookmarks),
            item(GoBack),
            item(GoForward),
            line(),
            group(
                "menu.edit.lineEnding",
                vec![LineEnding { crlf: true }, LineEnding { crlf: false }],
            ),
        ]),
        Menu::new(t("menu.view.view")).items([
            item(Palette),
            line(),
            item(Mode(self::Mode::Reading)),
            item(Mode(self::Mode::Editing)),
            item(Mode(self::Mode::Source)),
            item(Mode(self::Mode::LogAnalysis)),
            line(),
            item(Sidebar),
            item(Outline),
            item(Panel),
            item(LineGuides),
            item(LineNumbers),
            item(WrapLines),
            line(),
            group(
                "app.view.layout",
                LAYOUTS.map(|(layout, _)| Layout(layout)).to_vec(),
            ),
            item(FocusReading),
            item(FullScreen),
            item(ResetScale),
            line(),
            themes(
                "app.theme.interface",
                vec![FollowSystem],
                false,
                InterfaceTheme,
            ),
            themes(
                "app.theme.document",
                vec![DocumentTheme(None)],
                false,
                |i| DocumentTheme(Some(i)),
            ),
            themes("app.theme.code", vec![CodeTheme(None)], true, |i| {
                CodeTheme(Some(i))
            }),
            item(ImportTheme),
            group(
                "app.view.language",
                [None, Some(0), Some(1), Some(2)].map(Language).to_vec(),
            ),
        ]),
        Menu::new(t("formatPanel.insert")).items([
            group("app.insert.heading", heading_items),
            group(
                "app.insert.text",
                vec![
                    Wrap(W::Bold),
                    Wrap(W::Italic),
                    Wrap(W::Underline),
                    Wrap(W::Strike),
                    Wrap(W::Highlight),
                    Wrap(W::Code),
                    Wrap(W::Math),
                    ClearFormat,
                ],
            ),
            group(
                "app.insert.list",
                [TurnKind::Bullet, TurnKind::Numbered, TurnKind::Todo]
                    .map(Turn)
                    .to_vec(),
            ),
            line(),
            item(Link),
            item(Image),
            item(Table),
            item(Rule),
            line(),
            item(Turn(TurnKind::Code)),
            item(Turn(TurnKind::Math)),
            item(Turn(TurnKind::Quote)),
            group(
                "menu.paragraph.githubAlerts",
                (0..ALERTS.len()).map(Alert).collect(),
            ),
        ]),
        Menu::new(t("menu.help.help")).items([
            item(Board),
            item(Welcome),
            item(Demo),
            line(),
            item(CheckUpdates),
            line(),
            item(About),
        ]),
    ];
    if folded {
        return vec![Menu::new("Menu").items(menus.into_iter().map(MenuItem::submenu))];
    }
    menus
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_shortcut_has_two_commands() {
        for (index, (key, _)) in KEYS.iter().enumerate() {
            assert!(
                !KEYS[..index].iter().any(|(other, _)| other == key),
                "{key}"
            );
            assert!(gpui::Keystroke::parse(key).is_ok(), "{key}");
        }
    }
}

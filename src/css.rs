//! Brings the colors of a CSS theme of Markdown Core to a native theme. Nothing else of CSS exists
//! here: what cannot come is counted and told. The names are those of `tools/themes.mjs`.
use crate::commands::{Command, Run};
use crate::document::{self, Document};
use crate::i18n::{t, tf};
use crate::theme::{self, Palette};
use crate::workspace::Workspace;
use gpui::{Context, Hsla, PathPromptOptions, SharedString, Window, hsla};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const LARGEST: usize = 1024 * 1024;
/// How many of the rules left behind are told by name.
const NAMES: usize = 12;

const UI: [(&str, &str); 18] = [
    ("accent", "themeColor"),
    ("text", "editorColor"),
    ("strong_text", "editorColor80"),
    ("muted", "editorColor60"),
    ("faint", "editorColor30"),
    ("line", "editorColor10"),
    ("background", "editorBgColor"),
    ("icon", "iconColor"),
    ("selection", "selectionColor"),
    ("match", "highlightColor"),
    ("sidebar", "sideBarBgColor"),
    ("sidebar_text", "sideBarColor"),
    ("sidebar_title", "sideBarTitleColor"),
    ("hover", "sideBarItemHoverBgColor"),
    ("float", "floatBgColor"),
    ("float_text", "floatFontColor"),
    ("primary", "buttonPrimaryBgColor"),
    ("primary_text", "buttonPrimaryFontColor"),
];
const DOCUMENT: [(&str, &str); 22] = [
    ("background", "editorBgColor"),
    ("text", "editorColor"),
    ("muted", "editorColor50"),
    ("faint", "editorColor30"),
    ("line", "editorColor10"),
    ("selection", "selectionColor"),
    ("match", "highlightColor"),
    ("h1", "h1Color"),
    ("h2", "h2Color"),
    ("h3", "h3Color"),
    ("h4", "h4Color"),
    ("h5", "h5Color"),
    ("h6", "h6Color"),
    ("strong", "strongColor"),
    ("emphasis", "emColor"),
    ("link", "linkColor"),
    ("quote", "blockquoteTextColor"),
    ("quote_bar", "blockquoteBorderColor"),
    ("rule", "hrColor"),
    ("marker", "listMarkerColor"),
    ("table", "tableBorderColor"),
    ("code", "codeBgColor"),
];
/// The classes of Prism; the first two are variables.
const CODE: [(&str, &str); 15] = [
    ("background", "codeBlockBgColor"),
    ("text", "codeBlockColor"),
    ("comment", "comment"),
    ("keyword", "keyword"),
    ("string", "string"),
    ("number", "number"),
    ("function", "function"),
    ("type", "class-name"),
    ("tag", "tag"),
    ("property", "property"),
    ("attribute", "attr-name"),
    ("operator", "operator"),
    ("punctuation", "punctuation"),
    ("variable", "variable"),
    ("constant", "constant"),
];
/// Where 1.3.0 takes a color that the theme does not name.
const FROM: [(&str, &str); 16] = [
    ("blockquoteBorderColor", "themeColor"),
    ("blockquoteTextColor", "editorColor50"),
    ("buttonPrimaryBgColor", "themeColor"),
    ("codeBlockColor", "editorColor"),
    ("emColor", "editorColor"),
    ("h1Color", "headingColor"),
    ("h2Color", "headingColor"),
    ("h3Color", "headingColor"),
    ("h4Color", "headingColor"),
    ("h5Color", "headingColor"),
    ("h6Color", "headingColor"),
    ("headingColor", "editorColor80"),
    ("hrColor", "editorColor10"),
    ("linkColor", "themeColor"),
    ("listMarkerColor", "editorColor50"),
    ("strongColor", "editorColor"),
];
const NAMED: [(&str, u32); 18] = [
    ("white", 0xffffffff),
    ("black", 0x000000ff),
    ("transparent", 0x00000000),
    ("red", 0xff0000ff),
    ("green", 0x008000ff),
    ("blue", 0x0000ffff),
    ("yellow", 0xffff00ff),
    ("orange", 0xffa500ff),
    ("purple", 0x800080ff),
    ("teal", 0x008080ff),
    ("navy", 0x000080ff),
    ("maroon", 0x800000ff),
    ("silver", 0xc0c0c0ff),
    ("gray", 0x808080ff),
    ("grey", 0x808080ff),
    ("slategray", 0x708090ff),
    ("whitesmoke", 0xf5f5f5ff),
    ("tomato", 0xff6347ff),
];

fn regex(text: &str) -> Regex {
    Regex::new(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}
static NOTE: LazyLock<Regex> = LazyLock::new(|| regex(r"(?s)/\*.*?\*/"));
static TOKEN: LazyLock<Regex> = LazyLock::new(|| regex(r"^\.token\.([\w-]+)$"));

/// What came from the style sheet, and what did not.
#[derive(Debug, Default, PartialEq)]
pub struct Report {
    /// Colors of the theme that the style sheet decides, of all a theme has.
    pub taken: usize,
    pub all: usize,
    /// What is not a color with a known name: selectors and properties.
    pub dropped: Vec<String>,
}

/// `selector { body }` at the outer level; blocks inside others stay in the body.
fn rules(text: &str) -> Vec<(&str, &str)> {
    let (mut rules, mut depth, mut start, mut open) = (Vec::new(), 0usize, 0, 0);
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'{' => {
                if depth == 0 {
                    open = at;
                }
                depth += 1;
            }
            b'}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    rules.push((text[start..open].trim(), &text[open + 1..at]));
                    start = at + 1;
                }
            }
            b';' if depth == 0 => start = at + 1,
            _ => {}
        }
    }
    rules
}

struct Sheet {
    variables: HashMap<String, String>,
    tokens: HashMap<String, String>,
    dropped: Vec<String>,
}

fn read(text: &str) -> Sheet {
    let text = NOTE.replace_all(text, "");
    let mut sheet = Sheet { variables: HashMap::new(), tokens: HashMap::new(), dropped: vec!["@import".into(); text.matches("@import").count()] };
    for (selector, body) in rules(&text) {
        let selectors: Vec<_> = selector.split(',').map(str::trim).collect();
        let page = selectors.iter().any(|selector| matches!(*selector, ":root" | "html" | "body"));
        let tokens: Vec<_> = selectors.iter().filter_map(|selector| Some(TOKEN.captures(selector)?[1].to_owned())).collect();
        if body.contains('{') || (!page && tokens.is_empty()) {
            sheet.dropped.push(selector.split_whitespace().collect::<Vec<_>>().join(" "));
            continue;
        }
        for (name, value) in body.split(';').filter_map(|line| line.split_once(':')) {
            let (name, value) = (name.trim(), value.trim().trim_end_matches("!important").trim());
            if let Some(name) = name.strip_prefix("--").filter(|_| page) {
                sheet.variables.insert(name.to_owned(), value.to_owned());
            } else if name == "color" && !tokens.is_empty() {
                sheet.tokens.extend(tokens.iter().map(|token| (token.clone(), value.to_owned())));
            } else {
                sheet.dropped.push(name.to_owned());
            }
        }
    }
    sheet
}

/// A number or a percentage of `whole`.
fn number(text: &str, whole: f32) -> Option<f32> {
    match text.strip_suffix('%') {
        Some(text) => Some(text.parse::<f32>().ok()? / 100. * whole),
        None => text.trim_end_matches("deg").parse().ok(),
    }
}

fn color(value: &str) -> Option<u32> {
    let value = value.trim().to_ascii_lowercase();
    if let Some((_, color)) = NAMED.iter().find(|(name, _)| *name == value) {
        return Some(*color);
    }
    if let Some(hex) = value.strip_prefix('#').filter(|hex| hex.bytes().all(|byte| byte.is_ascii_hexdigit())) {
        let long: String = match hex.len() {
            3 | 4 => hex.chars().flat_map(|digit| [digit, digit]).collect(),
            6 | 8 => hex.to_owned(),
            _ => return None,
        };
        return u32::from_str_radix(&format!("{long:f<8}"), 16).ok();
    }
    let (name, rest) = value.split_once('(')?;
    let inside = rest.strip_suffix(')')?;
    if name == "linear-gradient" {
        // The first color stands for all.
        return inside.split(',').find_map(color);
    }
    let parts: Vec<_> = inside.split([',', ' ', '/']).filter(|part| !part.is_empty()).collect();
    let [a, b, c, ..] = parts[..] else {
        return None;
    };
    let alpha = parts.get(3).map_or(Some(1.), |alpha| number(alpha, 1.))?;
    let byte = |value: f32| (value.clamp(0., 255.).round()) as u32;
    let [r, g, b] = match name {
        "rgb" | "rgba" => [number(a, 255.)?, number(b, 255.)?, number(c, 255.)?],
        "hsl" | "hsla" => {
            let color = hsla(number(a, 360.)?.rem_euclid(360.) / 360., number(b, 1.)?, number(c, 1.)?, 1.);
            let color = gpui::Rgba::from(color);
            [color.r, color.g, color.b].map(|channel| channel * 255.)
        }
        _ => return None,
    };
    Some(byte(r) << 24 | byte(g) << 16 | byte(b) << 8 | byte(alpha * 255.))
}

impl Sheet {
    /// Puts the values of other variables in the place of `var(...)`.
    fn expand(&self, value: &str, depth: usize) -> Option<String> {
        let Some(start) = value.find("var(") else {
            return Some(value.to_owned());
        };
        let (mut level, inside) = (1, start + 4);
        let end = value[inside..].char_indices().find_map(|(at, letter)| {
            level += match letter {
                '(' => 1,
                ')' => -1,
                _ => 0,
            };
            (level == 0).then_some(inside + at)
        })?;
        if depth == 0 || value.len() > 2000 {
            return None; // a variable that names itself
        }
        let (name, other) = value[inside..end].split_once(',').map_or((&value[inside..end], None), |(name, other)| (name, Some(other)));
        let name = name.trim().strip_prefix("--")?;
        let own = match self.variables.get(name) {
            Some(own) => own.trim(),
            None => match other {
                Some(other) => other.trim(),
                None => &self.derived(name, depth - 1).map(|color| format!("#{color:08x}"))?,
            },
        };
        self.expand(&format!("{}{own}{}", &value[..start], &value[end + 1..]), depth - 1)
    }

    fn variable(&self, name: &str, depth: usize) -> Option<u32> {
        match self.variables.get(name) {
            Some(value) => color(&self.expand(value, depth)?),
            None => self.derived(name, depth),
        }
    }

    /// A color with no name of its own in the style sheet.
    fn derived(&self, name: &str, depth: usize) -> Option<u32> {
        let depth = depth.checked_sub(1)?;
        if let Some((_, from)) = FROM.iter().find(|(own, _)| *own == name) {
            return self.variable(from, depth);
        }
        // `editorColor30` is `editorColor` at 30%.
        let whole = name.trim_end_matches(|digit: char| digit.is_ascii_digit());
        let percent: u32 = name[whole.len()..].parse().ok()?;
        let color = self.variable(whole, depth)?;
        Some((color & 0xFFFF_FF00) | ((color & 0xFF) * percent.min(100) / 100))
    }
}

fn is_dark(background: Hsla) -> bool {
    theme::contrast_ratio(gpui::white(), background) > theme::contrast_ratio(gpui::black(), background)
}

/// The theme in the format of `assets/themes.json`. `now` completes a sheet that names no background.
fn convert(text: &str, id: &str, name: &str, now: &Palette) -> Option<(Value, Report)> {
    let sheet = read(text);
    let background = sheet.variable("editorBgColor", 9).map(|color| Hsla::from(gpui::rgba(color | 0xFF)));
    let dark = background.map_or(now.dark, is_dark);
    let base = match background {
        Some(_) => theme::find(if dark { "dark" } else { "light" })?,
        None => now,
    };
    let mut report = Report { dropped: sheet.dropped.clone(), ..Default::default() };
    let mut group = |group: &str, names: &[(&str, &str)]| {
        let mut colors = Map::new();
        for (index, (key, own)) in names.iter().enumerate() {
            let found = if group == "code" && index > 1 {
                sheet.tokens.get(*own).and_then(|value| color(&sheet.expand(value, 9)?))
            } else {
                sheet.variable(own, 9)
            };
            report.all += 1;
            report.taken += usize::from(found.is_some());
            let value = match found {
                Some(color) => format!("#{color:08x}"),
                None => base.text(group, key)?.to_owned(),
            };
            colors.insert((*key).to_owned(), value.into());
        }
        Some(Value::Object(colors))
    };
    let theme = json!({ "id": id, "name": name, "dark": dark,
        "ui": group("ui", &UI)?, "document": group("document", &DOCUMENT)?, "code": group("code", &CODE)? });
    (report.taken > 0).then_some((theme, report))
}

/// Whether a file of the profile is a whole theme of this program.
pub fn is_theme(theme: &Value) -> bool {
    let whole = |group: &str, names: &[(&str, &str)]| {
        names.iter().all(|(key, _)| theme[group][key].as_str().is_some_and(|text| text.starts_with('#') && color(text).is_some()))
    };
    let named = ["id", "name"].iter().all(|key| theme[key].as_str().is_some_and(|text| !text.is_empty()));
    named && theme["dark"].is_boolean() && whole("ui", &UI) && whole("document", &DOCUMENT) && whole("code", &CODE)
}

/// "My Theme (2).theme.css" is "My Theme (2)", in a file named "own-my-theme-2".
fn names(path: &Path) -> (String, String) {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let name = name.strip_suffix(".theme").unwrap_or(&name).trim().to_owned();
    let words = name.to_lowercase();
    let words: Vec<_> = words.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    (format!("own-{}", words.join("-")), name)
}

impl Workspace {
    pub fn choose_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                let _ = this.update_in(cx, |this, window, cx| this.import_theme(&paths[0], window, cx));
            }
        })
        .detach();
    }

    /// Keeps the colors of a style sheet as a theme of the profile, and shows it.
    pub fn import_theme(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let (id, name) = names(path);
        let failed = tf("app.theme.importFailed", &[("name", &name)]);
        let text = match Document::open(path) {
            Ok((_, text)) if text.len() <= LARGEST => text,
            _ => return self.tell(failed, t("app.theme.importUnreadable"), window, cx),
        };
        let Some((theme, report)) = convert(&text, &id, &name, self.look.interface) else {
            return self.tell(failed, t("app.theme.importNothing"), window, cx);
        };
        let file = self.profile.themes().join(format!("{id}.json"));
        let kept = serde_json::to_vec_pretty(&theme).map_err(std::io::Error::from).and_then(|bytes| {
            std::fs::create_dir_all(self.profile.themes())?;
            document::write(&file, &bytes)
        });
        if let Err(error) = kept {
            return self.tell(failed, error.to_string().into(), window, cx);
        }
        theme::load(&self.profile.themes());
        if let Some(index) = theme::all().iter().position(|theme| theme.id == id) {
            self.run(&Run(Command::InterfaceTheme(index)), window, cx);
        }
        let numbers = [report.taken, report.all, report.dropped.len()].map(|number| number.to_string());
        let mut left = report.dropped;
        left.sort();
        left.dedup();
        let more = if left.len() > NAMES { "…" } else { "" };
        left.truncate(NAMES);
        let names = if left.is_empty() { "–".to_owned() } else { left.join(", ") + more };
        let values = [("taken", numbers[0].as_str()), ("all", &numbers[1]), ("dropped", &numbers[2]), ("names", &names)];
        self.tell(tf("app.theme.imported", &[("name", &name)]), tf("app.theme.importReport", &values), window, cx);
    }

    /// The themes brought by the person.
    pub fn own_themes() -> impl Iterator<Item = (SharedString, SharedString)> {
        let own = theme::all().iter().filter(|theme| theme.id.starts_with("own-"));
        own.map(|theme| (theme.id.clone().into(), theme.name.clone().into()))
    }

    pub fn remove_theme(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) = std::fs::remove_file(self.profile.themes().join(format!("{id}.json"))) {
            return self.tell(tf("app.theme.removeFailed", &[("name", id)]), error.to_string().into(), window, cx);
        }
        theme::load(&self.profile.themes());
        // The settings that name it go back to the first theme of each place.
        self.set(window, cx, |settings| {
            for slot in [&mut settings.document_theme, &mut settings.code_theme] {
                slot.take_if(|own| own == id);
            }
            let fresh = crate::settings::Settings::default();
            if settings.light_theme == id {
                settings.light_theme = fresh.light_theme;
            }
            if settings.dark_theme == id {
                settings.dark_theme = fresh.dark_theme;
            }
        });
    }
}

/// The themes kept in a folder; a damaged file is passed over. No two have the same name inside.
pub fn kept(folder: &Path) -> Vec<Value> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let files: BTreeSet<PathBuf> = files.filter(|path| path.extension().is_some_and(|own| own == "json")).collect();
    let read = |path: &PathBuf| {
        let mut theme: Map<String, Value> = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        // The file decides the identifier, which is also what removes it.
        let id = path.file_stem()?.to_string_lossy().into_owned();
        theme.insert("id".into(), id.into());
        let theme = Value::Object(theme);
        (is_theme(&theme) && theme["id"].as_str()?.starts_with("own-")).then_some(theme)
    };
    files.iter().filter_map(read).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_read_as_css_writes_them() {
        for (text, expected) in [
            ("#abc", Some(0xaabbccff)),
            ("#ABCD", Some(0xaabbccdd)),
            ("#112233", Some(0x112233ff)),
            ("rgba(1, 2, 3, 0.5)", Some(0x01020380)),
            ("rgb(1 2 3 / 50%)", Some(0x01020380)),
            ("hsl(120, 100%, 50%)", Some(0x00ff00ff)),
            ("linear-gradient(90deg, #ff0000, #00ff00)", Some(0xff0000ff)),
            ("White", Some(0xffffffff)),
            ("url(x.png)", None),
            ("#12", None),
            ("rgb(1,2)", None),
            ("rgb(a,b,c)", None),
            ("", None),
        ] {
            assert_eq!(color(text), expected, "{text}");
        }
    }

    #[test]
    fn a_style_sheet_gives_its_colors_and_tells_what_stays_behind() {
        let css = "
            @import 'other.css';
            /* --themeColor: red; */
            :root { --themeColor: #ff0000; --editorBgColor: #101010; --editorColor: rgb(200, 200, 200);
                    --own: var(--themeColor); --h1Color: var(--own, blue); --loop: var(--loop); --iconColor: var(--loop);
                    font-size: 14px; }
            .token.comment, .token.other { color: var(--editorColor50) !important; font-style: italic }
            .mu-editor h1 { letter-spacing: 2px }
            @media print { :root { --themeColor: #00ff00 } }";
        let (theme, report) = convert(css, "own-a", "A", theme::find("light").unwrap()).unwrap();
        assert_eq!(theme["dark"], true);
        assert_eq!(theme["ui"]["accent"], "#ff0000ff");
        assert_eq!(theme["ui"]["muted"], "#c8c8c899", "60% of the text color");
        assert_eq!(theme["document"]["h1"], "#ff0000ff");
        assert_eq!(theme["document"]["h2"], "#c8c8c8cc", "headings come from the text color");
        assert_eq!(theme["document"]["link"], "#ff0000ff");
        assert_eq!(theme["code"]["comment"], "#c8c8c87f");
        let dark = theme::find("dark").unwrap();
        assert_eq!(theme["ui"]["icon"].as_str(), dark.text("ui", "icon"), "a loop ends");
        assert_eq!(theme["code"]["keyword"].as_str(), dark.text("code", "keyword"));
        assert!(is_theme(&theme));
        // The import, the font size, the style of the comment, the heading and the print block.
        assert_eq!(report.dropped, ["@import", "font-size", "font-style", ".mu-editor h1", "@media print"]);
        assert!(report.taken > 20 && report.taken < report.all, "{report:?}");

        assert!(convert("h1 { color: red }", "own-b", "B", dark).is_none());
        let (accent, _) = convert(":root{--themeColor:#123456}", "own-c", "C", theme::find("nord").unwrap()).unwrap();
        assert_eq!((accent["dark"].clone(), accent["ui"]["background"].as_str()), (true.into(), theme::find("nord").unwrap().text("ui", "background")));
    }

    #[test]
    fn only_whole_themes_are_read_from_the_profile() {
        let folder = std::env::temp_dir().join(format!("mr-themes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (theme, _) = convert(":root{--themeColor:#123456}", "x", "Mine", theme::find("light").unwrap()).unwrap();
        std::fs::write(folder.join("own-good.json"), theme.to_string()).unwrap();
        std::fs::write(folder.join("light.json"), theme.to_string()).unwrap();
        std::fs::write(folder.join("own-damaged.json"), "{\"id\":").unwrap();
        std::fs::write(folder.join("own-list.json"), "[]").unwrap();
        std::fs::write(folder.join("own-partial.json"), "{\"id\":\"a\",\"name\":\"b\",\"dark\":true}").unwrap();
        let ids: Vec<_> = kept(&folder).iter().map(|theme| theme["id"].as_str().unwrap().to_owned()).collect();
        assert_eq!(ids, ["own-good"]);
        assert!(kept(&folder.join("none")).is_empty());
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(names(Path::new("C:/x/My Theme (2).theme.css")), ("own-my-theme-2".into(), "My Theme (2)".into()));
    }

    /// The other converter, `tools/themes.mjs`, was checked theme by theme in stage 2.
    #[test]
    #[ignore = "needs MR_REFERENCE, a checkout of Markdown Core 1.3.0"]
    fn official_themes_come_out_as_the_converted_ones() {
        let root = std::env::var("MR_REFERENCE").unwrap();
        let folder = Path::new(&root).join("packages/desktop/src/renderer/src/assets/themes");
        let (mut compared, mut different) = (0, Vec::new());
        for theme in theme::all().iter().filter(|theme| theme.is_complete() && theme.id != "light") {
            let css = std::fs::read_to_string(folder.join(format!("{}.theme.css", theme.id))).unwrap();
            let (own, report) = convert(&css, &theme.id, &theme.name, theme::find("light").unwrap()).unwrap();
            println!("{} {report:?}", theme.id);
            assert_eq!(own["dark"], theme.dark, "{}", theme.id);
            let sheet = read(&css);
            for (group, names) in [("ui", &UI[..]), ("document", &DOCUMENT[..]), ("code", &CODE[..2])] {
                for (key, name) in names {
                    let known = sheet.variable(name, 9).is_some();
                    compared += usize::from(known);
                    if known && own[group][key].as_str() != theme.text(group, key) {
                        different.push(format!("{} {group} {key} {} {:?}", theme.id, own[group][key], theme.text(group, key)));
                    }
                }
            }
        }
        println!("{compared} compared, {} different\n{}", different.len(), different.join("\n"));
        assert!(compared > 1000 && different.is_empty());
    }
}

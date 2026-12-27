//! Markdown to PDF. The document becomes Typst source, and Typst lays it out as a tagged PDF.
//! Nothing outside the document and its pictures is read. What may be downloaded is in `net.rs`.
use crate::export::{
    self, Cells, Entry, Options, SYNTAX, Strip, Theme, end_of, headings, is_toc, plain,
};
use crate::html::{Piece, decode, pieces};
use crate::i18n::t;
use crate::media;
use pulldown_cmark::{Alignment, BlockQuoteKind, Event, Parser, Tag, TagEnd};
use ratex_layout::{LayoutOptions, layout, to_display_list};
use std::collections::HashMap;
use std::fmt::Write;
use std::ops::Range;
use std::path::Path;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration, Smart};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::visualize::{ExchangeFormat, RasterImage, SvgImage};
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

pub const FORMULA_PT: f64 = 12.;
/// Always loaded: text, code, symbols and emoji.
const FONTS: [&str; 9] = [
    "segoeui.ttf",
    "segoeuib.ttf",
    "segoeuii.ttf",
    "segoeuiz.ttf",
    "consola.ttf",
    "consolab.ttf",
    "consolai.ttf",
    "seguisym.ttf",
    "seguiemj.ttf",
];
/// Large files, loaded only when the document has a character the fonts above lack.
const MORE_FONTS: [&str; 8] = [
    "msyh.ttc",
    "YuGothM.ttc",
    "malgun.ttf",
    "Nirmala.ttc",
    "LeelawUI.ttf",
    "tahoma.ttf",
    "cambria.ttc",
    "simsunb.ttf",
];
/// The fonts offered for documents: regular, bold, italic and bold italic.
const FAMILIES: [(&str, [&str; 4]); 7] = [
    ("Calibri", ["calibri.ttf", "calibrib.ttf", "calibrii.ttf", "calibriz.ttf"]),
    ("Arial", ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf"]),
    ("Verdana", ["verdana.ttf", "verdanab.ttf", "verdanai.ttf", "verdanaz.ttf"]),
    ("Georgia", ["georgia.ttf", "georgiab.ttf", "georgiai.ttf", "georgiaz.ttf"]),
    ("Cambria", ["cambria.ttc", "cambriab.ttf", "cambriai.ttf", "cambriaz.ttf"]),
    ("Times New Roman", ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"]),
    ("Consolas", ["consola.ttf", "consolab.ttf", "consolai.ttf", "consolaz.ttf"]),
];
const STYLE: &str = r##"
#set list(spacing: 0.75em)
#set enum(spacing: 0.75em)
#set table(stroke: 0.5pt + luma(190), inset: 6pt)
#show table.cell.where(y: 0): strong
#show heading: set block(above: 1.6em, below: 0.9em)
#show raw: set text(font: ("Consolas", "Segoe UI"), size: 1.1em)
#show raw.where(block: true): it => block(fill: luma(246), inset: 9pt, radius: 3pt, width: 100%, it)
#show quote.where(block: true): set block(spacing: 1.2em)
#show quote.where(block: true): it => block(stroke: (left: 2.5pt + luma(200)), inset: (left: 11pt, y: 3pt), it.body)
"##;
const DEFAULT: &str = r##"
#show heading.where(level: 1): set text(size: 1.35em)
#show heading.where(level: 2): set text(size: 1.2em)
#show link: set text(fill: rgb("#0b5cad"))
"##;
/// The export themes of Markdown Core 1.3.0, in the terms of Typst.
const ACADEMIC: &str = r##"
#set text(fill: rgb("#1a1a1a"))
#set table(stroke: 0.6pt + rgb("#1a1a1a"), inset: (x: 5pt, y: 2pt))
#show heading: set text(fill: rgb("#282828"))
#show heading.where(level: 1): set text(size: 1.28em)
#show heading.where(level: 2): set text(size: 1.33em)
#show heading.where(level: 3): set text(size: 1.4em)
#show heading.where(level: 4): set text(size: 1.2em)
#show heading.where(level: 5): set text(size: 1.2em)
#show link: it => underline(text(fill: rgb("#212121"), it))
"##;
const LIBER: &str = r##"
#set text(fill: rgb("#212121"))
#show heading: set text(fill: rgb("#282828"), weight: 600)
#show heading.where(level: 1): set text(size: 1.28em)
#show heading.where(level: 2): set text(size: 1.33em)
#show heading.where(level: 3): set text(size: 1.4em)
#show heading.where(level: 4): set text(size: 1.2em)
#show heading.where(level: 5): set text(size: 1.2em)
#show heading.where(level: 6): set text(weight: 400)
#show raw.where(block: true): it => block(stroke: 0.6pt + rgb("#e5e5e5"), width: 100%, it)
#show link: set text(fill: rgb("#0b5cad"))
"##;
/// HTML tags with the same meaning in Typst, where each opening has its closing.
const INLINE: [(&str, &str); 14] = [
    ("b", "#strong["),
    ("strong", "#strong["),
    ("i", "#emph["),
    ("em", "#emph["),
    ("u", "#underline["),
    ("ins", "#underline["),
    ("s", "#strike["),
    ("del", "#strike["),
    ("strike", "#strike["),
    ("sub", "#sub["),
    ("sup", "#super["),
    ("mark", "#highlight(fill: rgb(\"#fff3a3\"))["),
    ("small", "#text(size: 0.85em)["),
    (
        "kbd",
        "#box(stroke: 0.5pt + luma(190), radius: 2pt, inset: (x: 3pt), outset: (y: 2pt))[",
    ),
];

struct List {
    /// Where the options go once the whole list was read.
    at: usize,
    options: String,
}

struct Writer<'a> {
    out: String,
    source: &'a export::Source,
    files: HashMap<FileId, Bytes>,
    /// Footnote definitions, already written as Typst source.
    notes: HashMap<String, String>,
    noted: Vec<String>,
    lists: Vec<List>,
    /// The description of the picture being read.
    alt: Option<String>,
    entries: Vec<Entry>,
    headings: usize,
}

/// A Typst string literal; everything the document says goes through here, so none of it is code.
fn literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            c if c.is_control() && c != '\t' => {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn file_id(name: &str) -> FileId {
    let path = VirtualPath::new(name).expect("a fixed, valid name");
    FileId::new(RootedPath::new(VirtualRoot::Project, path))
}

impl Writer<'_> {
    fn text(&mut self, text: &str) {
        match &mut self.alt {
            Some(alt) => alt.push_str(text),
            None => {
                let _ = write!(self.out, "#{};", literal(text));
            }
        }
    }

    fn raw(&mut self, text: &str, block: bool, language: &str) {
        let _ = write!(self.out, "#raw({}, block: {block}", literal(text));
        if !language.is_empty() {
            let _ = write!(self.out, ", lang: {}", literal(language));
        }
        self.out.push_str(");");
    }

    /// Writes a picture, unless Typst could not read it: one bad picture must not stop the export.
    fn picture(&mut self, data: Vec<u8>, alt: &str, size: &str) -> bool {
        let data = Bytes::new(data);
        let extension = match ExchangeFormat::detect(&data) {
            Some(format) if RasterImage::plain(data.clone(), format).is_ok() => "img",
            None if SvgImage::new(data.clone()).is_ok() => "svg",
            _ => return false,
        };
        let name = format!("/{}.{extension}", self.files.len());
        self.files.insert(file_id(&name), data);
        let _ = write!(
            self.out,
            "#box(image(\"{name}\", alt: {}{size}));",
            literal(alt)
        );
        true
    }

    fn formula(&mut self, latex: &str, block: bool) {
        let Some((svg, height, depth)) = formula(latex) else {
            return self.raw(latex, block, "latex");
        };
        let before = self.out.len();
        let size = format!(", height: {height:.3}pt), baseline: {depth:.3}pt, inset: (x: 0.5pt");
        if self.picture(svg.into_bytes(), latex, &size) {
            if block {
                self.out.insert_str(before, "#align(center)[");
                self.out.push_str("];");
            }
        } else {
            self.raw(latex, block, "latex");
        }
    }

    fn code(&mut self, language: &str, text: &str) {
        if ["math", "latex-math"].contains(&language) {
            return self.formula(text, true);
        }
        if export::Source::is_diagram(language) {
            let drawing = self.source.drawing(language, text);
            if drawing.is_some_and(|svg| self.picture(svg.into_bytes(), text, "")) {
                return self.out.push_str("#parbreak();");
            }
            let note = crate::i18n::tf("app.export.notDrawn", &[("name", language)]);
            let _ = write!(self.out, "#emph(text(size: 0.85em, {}));", literal(&note));
        }
        self.raw(text, true, language);
    }

    fn image(&mut self, source: &str, alt: &str) {
        let data = self.source.picture(source);
        if !data.is_some_and(|data| self.picture(data, alt, "")) {
            self.text(&format!("[{}]", if alt.is_empty() { source } else { alt }));
        }
    }

    fn contents(&mut self) {
        let options = &self.source.options;
        let title = match options.toc_title.trim() {
            "" => t("exportSettings.toc.title").to_string(),
            title => title.to_owned(),
        };
        let first = if options.toc_top { 1 } else { 2 };
        let levels = (first..=6).map(|level| format!("heading.where(level: {level})"));
        let levels = levels.reduce(|all, one| format!("{all}.or({one})"));
        let _ = write!(
            self.out,
            "#outline(title: {}, target: {});",
            literal(&title),
            levels.unwrap_or_default()
        );
    }

    /// Writes the part of a link before its text; what follows it is always `[text];`.
    fn link(&mut self, target: &str) {
        let known = ["https://", "http://", "mailto:"];
        if let Some(anchor) = target.strip_prefix('#') {
            let anchor = media::percent_decode(anchor).unwrap_or_default();
            let anchor = anchor.to_lowercase();
            if let Some(at) = self.entries.iter().position(|entry| entry.anchor == anchor) {
                let _ = write!(self.out, "#link(<h{}>)", at + 1);
                return;
            }
        } else if known.iter().any(|scheme| target.starts_with(scheme)) && target.len() < 8000 {
            let _ = write!(self.out, "#link({})", literal(target));
            return;
        }
        self.out.push_str("#[]; #underline");
    }

    /// One tag inside a paragraph. Returns how many of the events after it were written too.
    fn tag(&mut self, html: &str, rest: &[Event]) -> usize {
        for piece in pieces(html) {
            let Piece::Open(name, attributes) = piece else {
                continue;
            };
            let known = INLINE.iter().find(|(own, _)| *own == name);
            match (name.as_str(), known) {
                ("br", _) => self.out.push_str("#linebreak();"),
                ("img", _) => self.html_image(&attributes),
                (_, Some((_, open))) => {
                    // Without its closing tag in the same text, the tag means nothing.
                    let Some(end) = closing(&name, rest) else {
                        continue;
                    };
                    self.out.push_str(open);
                    self.write(&rest[..end]);
                    self.out.push_str("];");
                    return end + 1;
                }
                _ => {}
            }
        }
        0
    }

    fn html_image(&mut self, attributes: &[(String, String)]) {
        let get = |key: &str| {
            let mut found = attributes.iter().filter(|(name, _)| name == key);
            found.next().map(|(_, value)| value.as_str()).unwrap_or_default()
        };
        self.image(get("src"), get("alt"));
    }

    /// shortcut: a block of HTML gives its text, its pictures and its paragraphs, not its layout.
    fn html(&mut self, html: &str) {
        for piece in pieces(html) {
            match piece {
                Piece::Text(text) => {
                    let words: Vec<_> = text.split_whitespace().collect();
                    if words.is_empty() {
                        continue;
                    }
                    let space = |end: bool| match end {
                        true => " ",
                        false => "",
                    };
                    let before = space(text.starts_with(char::is_whitespace));
                    let after = space(text.ends_with(char::is_whitespace));
                    self.text(&decode(&format!("{before}{}{after}", words.join(" "))));
                }
                Piece::Open(name, attributes) => match name.as_str() {
                    "img" => self.html_image(&attributes),
                    "br" => self.out.push_str("#linebreak();"),
                    "li" => self.out.push_str("#parbreak();•#h(0.5em);"),
                    "td" | "th" => self.out.push_str("#h(1em);"),
                    "hr" => self.out.push_str("#line(length: 100%, stroke: 0.5pt + luma(190));"),
                    _ if is_block(&name) => self.out.push_str("#parbreak();"),
                    _ => {}
                },
                Piece::Close(name) if is_block(&name) => self.out.push_str("#parbreak();"),
                Piece::Close(_) => {}
            }
        }
    }

    fn write(&mut self, events: &[Event]) {
        let mut i = 0;
        while i < events.len() {
            let event = &events[i];
            i += 1;
            let inside = |start: usize| -> Range<usize> { start..end_of(events, start - 1) - 1 };
            match event {
                Event::Text(text) => self.text(text),
                _ if self.alt.is_some() && !matches!(event, Event::Start(_) | Event::End(_)) => {
                    let text = plain(std::slice::from_ref(event));
                    self.text(&text);
                }
                Event::Code(code) => self.raw(code, false, ""),
                Event::InlineMath(latex) => self.formula(latex, false),
                Event::DisplayMath(latex) => self.formula(latex, true),
                Event::InlineHtml(html) | Event::Html(html) => i += self.tag(html, &events[i..]),
                Event::SoftBreak => self.out.push(' '),
                Event::HardBreak => self.out.push_str("#linebreak();"),
                Event::Rule => self
                    .out
                    .push_str("#line(length: 100%, stroke: 0.5pt + luma(190));"),
                Event::TaskListMarker(done) => {
                    if let Some(list) = self.lists.last_mut() {
                        list.options = "marker: [],".into();
                    }
                    let mark = if *done { '\u{2611}' } else { '\u{2610}' };
                    let _ = write!(self.out, "#text(font: \"Segoe UI Symbol\")[{mark}] ");
                }
                Event::FootnoteReference(label) => {
                    let label = &**label;
                    if let Some(number) = self.noted.iter().position(|noted| noted == label) {
                        let _ = write!(self.out, "#footnote(<n{number}>);");
                    } else if let Some(note) = self.notes.get(label) {
                        let _ = write!(self.out, "#footnote[{note}]<n{}>", self.noted.len());
                        self.noted.push(label.to_owned());
                    } else {
                        self.text(&format!("[^{label}]"));
                    }
                }
                Event::Start(Tag::CodeBlock(kind)) => {
                    let body = inside(i);
                    i = body.end + 1;
                    let text = plain(&events[body]);
                    let text = text.strip_suffix('\n').unwrap_or(&text);
                    self.code(&export::language(kind), text);
                }
                Event::Start(Tag::HtmlBlock) => {
                    let body = inside(i);
                    i = body.end + 1;
                    let html = events[body].iter().filter_map(|event| match event {
                        Event::Html(html) | Event::Text(html) => Some(&**html),
                        _ => None,
                    });
                    let html: String = html.collect();
                    self.html(&html);
                }
                Event::Start(Tag::MetadataBlock(_)) => {
                    let body = inside(i);
                    i = body.end + 1;
                    if self.source.options.front_matter {
                        self.raw(plain(&events[body]).trim_end(), true, "yaml");
                    }
                }
                Event::Start(Tag::FootnoteDefinition(_)) => i = inside(i).end + 1,
                Event::Start(Tag::Paragraph) if is_toc(&events[inside(i)]) => {
                    i = inside(i).end + 1;
                    self.contents();
                }
                Event::Start(Tag::Image { dest_url, .. }) => {
                    let body = inside(i);
                    i = body.end + 1;
                    self.image(dest_url, &plain(&events[body]));
                }
                Event::Start(tag) => self.start(tag),
                Event::End(tag) => self.end(tag),
            }
        }
    }

    fn start(&mut self, tag: &Tag) {
        let open = match tag {
            Tag::Heading { level, .. } => {
                let _ = write!(self.out, "#[#heading(level: {})[", *level as u8);
                let number = self.entries.get(self.headings).map(|entry| entry.number.clone());
                self.text(&number.unwrap_or_default());
                return;
            }
            Tag::BlockQuote(kind) => match kind {
                None => "#quote(block: true)[",
                Some(BlockQuoteKind::Note) => "#quote(block: true)[*Note* #parbreak();",
                Some(BlockQuoteKind::Tip) => "#quote(block: true)[*Tip* #parbreak();",
                Some(BlockQuoteKind::Important) => "#quote(block: true)[*Important* #parbreak();",
                Some(BlockQuoteKind::Warning) => "#quote(block: true)[*Warning* #parbreak();",
                Some(BlockQuoteKind::Caution) => "#quote(block: true)[*Caution* #parbreak();",
            },
            Tag::List(first) => {
                self.out
                    .push_str(if first.is_some() { "#enum(" } else { "#list(" });
                self.lists.push(List {
                    at: self.out.len(),
                    options: first.map_or(String::new(), |first| format!("start: {first},")),
                });
                return;
            }
            Tag::Item => "[",
            Tag::Table(columns) => {
                let _ = write!(self.out, "#table(columns: {}, align: (", columns.len());
                for column in columns {
                    self.out.push_str(match column {
                        Alignment::Right => "right,",
                        Alignment::Center => "center,",
                        _ => "left,",
                    });
                }
                "),"
            }
            Tag::TableHead => "table.header(",
            Tag::TableCell => "[",
            Tag::Emphasis => "#emph[",
            Tag::Strong => "#strong[",
            Tag::Strikethrough => "#strike[",
            Tag::Link { dest_url, .. } => {
                self.link(dest_url);
                "["
            }
            _ => "",
        };
        self.out.push_str(open);
    }

    fn end(&mut self, tag: &TagEnd) {
        let close = match tag {
            TagEnd::Paragraph => "#parbreak();",
            TagEnd::Heading(_) => {
                self.headings += 1;
                let _ = write!(self.out, "]<h{}>];", self.headings);
                return;
            }
            TagEnd::List(_) => {
                if let Some(list) = self.lists.pop() {
                    self.out.insert_str(list.at, &list.options);
                }
                ");"
            }
            TagEnd::Item | TagEnd::TableCell => "],",
            TagEnd::TableHead => "),",
            TagEnd::Table => ");",
            TagEnd::BlockQuote(_)
            | TagEnd::Emphasis
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Link => "];",
            _ => "",
        };
        self.out.push_str(close);
    }
}

fn is_block(name: &str) -> bool {
    let blocks = [
        "p", "div", "center", "details", "summary", "ul", "ol", "table", "tr", "blockquote", "pre", "dl",
        "dt", "dd", "figure", "figcaption", "h1", "h2", "h3", "h4", "h5", "h6",
    ];
    blocks.contains(&name)
}

/// Where the closing tag of `name` is among the events that follow, inside the same element.
fn closing(name: &str, rest: &[Event]) -> Option<usize> {
    let (mut depth, mut open) = (0, 0);
    for (i, event) in rest.iter().enumerate() {
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) if depth == 0 => return None,
            Event::End(_) => depth -= 1,
            Event::InlineHtml(html) if depth == 0 => {
                for piece in pieces(html) {
                    match piece {
                        Piece::Open(own, _) if own == name => open += 1,
                        Piece::Close(own) if own == name && open == 0 => return Some(i),
                        Piece::Close(own) if own == name => open -= 1,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    None
}

/// The formula as an SVG with its glyphs as outlines, its height and its depth in points.
pub fn formula(latex: &str) -> Option<(String, f64, f64)> {
    let nodes = ratex_parser::parse(latex).ok()?;
    let list = to_display_list(&layout(&nodes, &LayoutOptions::default()));
    let options = ratex_svg::SvgOptions {
        font_size: FORMULA_PT,
        padding: 0.,
        embed_glyphs: true,
        ..Default::default()
    };
    let height = (list.height + list.depth) * FORMULA_PT;
    let svg = ratex_svg::render_to_svg(&list, &options);
    (height > 0.).then_some((svg, height, list.depth * FORMULA_PT))
}

struct Document {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    source: Source,
    files: HashMap<FileId, Bytes>,
}

impl World for Document {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }
    fn main(&self) -> FileId {
        self.source.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        match id == self.source.id() {
            true => Ok(self.source.clone()),
            false => Err(FileError::AccessDenied),
        }
    }
    /// Only the pictures already checked. An SVG that points to another file gets an empty one.
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let empty = b"<svg xmlns='http://www.w3.org/2000/svg' width='1' height='1'/>";
        Ok(self.files.get(&id).cloned().unwrap_or(Bytes::new(*empty)))
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }
    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

fn fonts(text: &str, families: &[String]) -> Vec<Font> {
    let folder = std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into());
    let folder = Path::new(&folder).join("Fonts");
    let load = |name: &&str| -> Vec<Font> {
        let data = std::fs::read(folder.join(name)).unwrap_or_default();
        Font::iter(Bytes::new(data)).collect()
    };
    let covers = |fonts: &[Font], c: char| {
        let mut fonts = fonts.iter();
        fonts.any(|font| font.info().coverage.contains(c as u32))
    };
    let wanted = FAMILIES.iter().filter(|(name, _)| families.iter().any(|own| own == name));
    let wanted = wanted.flat_map(|(_, files)| files).filter(|file| !FONTS.contains(file));
    let mut fonts: Vec<Font> = FONTS.iter().chain(wanted).flat_map(load).collect();
    if families.iter().any(|own| ["Open Sans", crate::theme::CODE_FONT].contains(&own.as_str())) {
        fonts.extend(crate::FONTS.iter().flat_map(|data| Font::iter(Bytes::new(*data))));
    }
    let mut missing: Vec<char> = text.chars().filter(|c| !c.is_ascii()).collect();
    missing.sort_unstable();
    missing.dedup();
    missing.retain(|c| !c.is_control() && !covers(&fonts, *c));
    for name in &MORE_FONTS {
        if missing.is_empty() {
            break;
        }
        let more = load(name);
        let before = missing.len();
        missing.retain(|c| !covers(&more, *c));
        if missing.len() < before {
            fonts.extend(more);
        }
    }
    fonts
}

/// A header or footer as Typst content; `None` when there is none.
fn strip(strip: &Strip, options: &Options, header: bool) -> Option<String> {
    let cell = |text: &str| {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find("{page") {
            let (before, tail) = rest.split_at(at);
            let (code, length) = if tail.starts_with("{page}") {
                ("#counter(page).display();", 6)
            } else if tail.starts_with("{pages}") {
                ("#counter(page).final().first();", 7)
            } else {
                ("", 1)
            };
            let _ = write!(out, "#{};{code}", literal(before));
            if code.is_empty() {
                let _ = write!(out, "#{};", literal("{"));
            }
            rest = &tail[length..];
        }
        let _ = write!(out, "#{};", literal(rest));
        out
    };
    let cells = match strip.cells {
        Cells::None => return None,
        Cells::One => format!("#align(center)[{}]", cell(&strip.texts[1])),
        Cells::Three => {
            let [left, center, right] = strip.texts.each_ref().map(|text| cell(text));
            format!(
                "#grid(columns: (1fr, 1fr, 1fr), align: (left, center, right), [{left}], [{center}], [{right}])"
            )
        }
    };
    let line = match (options.strip_line, header) {
        (false, _) => "none",
        (_, true) => "(bottom: 0.5pt + rgb(\"#1c1c1c\"))",
        (_, false) => "(top: 0.5pt + rgb(\"#1c1c1c\"))",
    };
    let size = options.strip_size * 0.75;
    Some(format!(
        "context block(width: 100%, stroke: {line}, inset: (y: 3pt))[#set text(size: {size}pt)\n{cells}]"
    ))
}

/// The page, the theme and the font. Also returns the families it uses.
fn style(options: &Options, paper: (f64, f64)) -> (String, Vec<String>) {
    let [top, right, bottom, left] = options.margins;
    let mut out = format!(
        "#set page(width: {:.2}pt, height: {:.2}pt, margin: (top: {top}mm, right: {right}mm, \
        bottom: {bottom}mm, left: {left}mm), numbering: \"1\")\n",
        paper.0, paper.1
    );
    if let Some(header) = strip(&options.header, options, true) {
        let _ = writeln!(out, "#set page(header: {header})");
    }
    if let Some(footer) = strip(&options.footer, options, false) {
        let _ = writeln!(out, "#set page(footer: {footer})");
    }
    let (mut family, mut size, mut leading, theme) = match options.theme {
        Theme::Default => ("Segoe UI", 10.5, 0.75, DEFAULT),
        Theme::Academic => ("Georgia", 11., 0.65, ACADEMIC),
        Theme::Liber => ("Segoe UI", 11., 0.6, LIBER),
    };
    if options.own_font {
        // CSS pixels, and a line height that counts the letters: Typst wants only the space between.
        (family, size, leading) = (&options.font, options.size * 0.75, options.line_height - 0.7);
    }
    let _ = writeln!(
        out,
        "#set text(font: ({}, \"Segoe UI\", \"Segoe UI Emoji\", \"Segoe UI Symbol\"), size: {size}pt)\n\
        #set par(leading: {leading:.2}em, spacing: {:.2}em)",
        literal(family),
        leading + 0.4
    );
    (out + STYLE + theme, vec![family.to_owned()])
}

/// Markdown as Typst source, and the pictures it uses.
fn typeset(source: &export::Source, look: &str) -> (String, HashMap<FileId, Bytes>) {
    let events: Vec<Event> = Parser::new_ext(&source.text, SYNTAX).collect();
    let entries = headings(&events, &source.options);
    let title = source.title(&entries);
    let mut writer = Writer {
        out: String::new(),
        source,
        files: HashMap::new(),
        notes: HashMap::new(),
        noted: Vec::new(),
        lists: Vec::new(),
        alt: None,
        entries,
        headings: 0,
    };
    // A definition is written before any note is known, so a note inside a note stays as text.
    let mut notes = HashMap::new();
    for (i, event) in events.iter().enumerate() {
        if let Event::Start(Tag::FootnoteDefinition(label)) = event {
            writer.write(&events[i + 1..end_of(&events, i) - 1]);
            notes.insert(label.to_string(), std::mem::take(&mut writer.out));
        }
    }
    writer.notes = notes;
    writer.headings = 0;
    writer.write(&events);
    let text = format!(
        "#set document(title: {})\n#set text(lang: {})\n{look}\n{}",
        literal(&title),
        literal(&source.language),
        writer.out
    );
    (text, writer.files)
}

/// `paper` is the one of the printer; without it, the one of the options.
pub fn export(source: &export::Source, paper: Option<(f64, f64)>) -> Result<Vec<u8>, String> {
    let options = &source.options;
    let (look, families) = style(options, paper.unwrap_or_else(|| options.paper()));
    let (text, files) = typeset(source, &look);
    let strips = [&options.header, &options.footer].map(|strip| strip.texts.concat());
    let fonts = fonts(&[&source.text, &strips.concat()].map(String::as_str).concat(), &families);
    let document = Document {
        library: LazyHash::new(Library::default()),
        book: LazyHash::new(FontBook::from_fonts(&fonts)),
        fonts,
        source: Source::new(file_id("/main.typ"), text),
        files,
    };
    let message = |errors: &[typst::diag::SourceDiagnostic]| -> String {
        errors
            .first()
            .map_or("unknown error".into(), |error| error.message.to_string())
    };
    let pages = typst::compile::<PagedDocument>(&document).output;
    let options = typst_pdf::PdfOptions {
        creator: Smart::Custom(Some("Markdown Rust".into())),
        ..Default::default()
    };
    let pdf = pages
        .and_then(|pages| typst_pdf::pdf(&pages, &options))
        .map_err(|errors| message(&errors));
    // Typst remembers layouts between runs; here every export starts over.
    typst::comemo::evict(0);
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(text: &str, options: Options) -> export::Source {
        export::Source {
            text: text.into(),
            folder: env!("CARGO_MANIFEST_DIR").into(),
            name: "x".into(),
            language: "en".into(),
            options,
            net: Default::default(),
        }
    }

    const TEXT: &str = "---\na: 1\n---\n\na #set page(width: 1pt) \"q\" \\ $x$ *b* <h1> @x ] ) `#eval(\"1\")`\n\n\
        | a |\n|---|\n| #[x] |\n\n[l](https://e.com/\"#x) ![no](https://e.com/a.png)\n\n\
        - [x] t\n\n3. n\n   > q[^1] [^1] [^2]\n\n[^1]: note [^1]\n\n\
        # T\n# T\n[go](#t-1) [bad](#none) [js](javascript:1)\n\n![broken](Cargo.toml)\n\n[TOC]\n\n\
        ## <u>U *x</u> y*\n\na <u>b <i>c</u> d</i> <sup>e</sup> <kbd>f] #g</kbd> </b> <mark>**h**</mark>\n\n\
        <div align=center><p>x &amp; #y]<br>z</div>\n\n```plantuml\na -> b\n```\n";

    #[test]
    fn document_text_never_becomes_code() {
        let pdf = export(&source(TEXT, Options::default()), None).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(export(&source("", Options::default()), None).is_ok());
    }

    #[test]
    fn every_option_gives_a_document() {
        let texts = [r#"{page} of {pages}"#, r#"#eval("1") ] {pagex {page"#, "\\ \" *x*"].map(String::from);
        for (theme, font) in [(Theme::Academic, "Arial"), (Theme::Liber, "Open Sans"), (Theme::Default, "\"#x")] {
            let options = Options {
                theme,
                own_font: theme != Theme::Academic,
                font: font.into(),
                numbering: true,
                front_matter: true,
                toc_top: theme == Theme::Liber,
                header: Strip { cells: Cells::Three, texts: texts.clone() },
                footer: Strip { cells: Cells::One, texts: texts.clone() },
                strip_line: theme == Theme::Liber,
                ..Options::default()
            };
            let done = export(&source(TEXT, options), Some((300., 400.)));
            assert!(done.is_ok(), "{theme:?}: {done:?}");
        }
    }
}

//! Markdown to PDF. The document becomes Typst source, and Typst lays it out as a tagged PDF.
//! Nothing outside the document and the pictures beside it is read, and nothing is downloaded.
use crate::media;
use pulldown_cmark::{
    Alignment, BlockQuoteKind, CodeBlockKind, Event, Options, Parser, Tag, TagEnd,
};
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

/// Width and height in points.
pub const A4: (f64, f64) = (595.28, 841.89);
const FORMULA_PT: f64 = 12.;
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
const STYLE: &str = r##"
#set page(margin: (x: 2.2cm, y: 2.2cm), numbering: "1")
#set text(font: ("Segoe UI", "Segoe UI Emoji", "Segoe UI Symbol"), size: 10.5pt)
#set par(leading: 0.75em, spacing: 1.15em)
#set list(spacing: 0.75em)
#set enum(spacing: 0.75em)
#set table(stroke: 0.5pt + luma(190), inset: 6pt)
#show table.cell.where(y: 0): strong
#show heading: set block(above: 1.6em, below: 0.9em)
#show heading.where(level: 1): set text(size: 1.35em)
#show heading.where(level: 2): set text(size: 1.2em)
#show link: set text(fill: rgb("#0b5cad"))
#show raw: set text(font: ("Consolas", "Segoe UI"), size: 1.1em)
#show raw.where(block: true): it => block(fill: luma(246), inset: 9pt, radius: 3pt, width: 100%, it)
#show quote.where(block: true): set block(spacing: 1.2em)
#show quote.where(block: true): it => block(stroke: (left: 2.5pt + luma(200)), inset: (left: 11pt, y: 3pt), it.body)
"##;
/// Diagram languages of Markdown Core 1.3.0 that are not drawn yet.
const NOT_DRAWN: [&str; 5] = ["vega", "vega-lite", "flowchart", "sequence", "plantuml"];

struct List {
    /// Where the options go once the whole list was read.
    at: usize,
    options: String,
}

struct Writer<'a> {
    out: String,
    folder: &'a Path,
    files: HashMap<FileId, Bytes>,
    /// Footnote definitions, already written as Typst source.
    notes: HashMap<String, String>,
    noted: Vec<String>,
    lists: Vec<List>,
    /// The description of the picture being read.
    alt: Option<String>,
    slugs: HashMap<String, usize>,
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

/// The anchor GitHub gives to a heading.
fn slug(text: &str) -> String {
    let kept = text.trim().chars().filter_map(|c| match c {
        ' ' => Some('-'),
        c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
        _ => None,
    });
    kept.collect::<String>().to_lowercase()
}

/// The index just past the element that starts at `from`.
fn end_of(events: &[Event], from: usize) -> usize {
    let mut depth = 0;
    for (i, event) in events.iter().enumerate().skip(from) {
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return i + 1;
        }
    }
    events.len()
}

fn plain(events: &[Event]) -> String {
    let text = events.iter().filter_map(|event| match event {
        Event::Text(text) | Event::Code(text) | Event::InlineMath(text) => Some(&**text),
        Event::SoftBreak | Event::HardBreak => Some(" "),
        _ => None,
    });
    text.collect()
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

    fn code(&mut self, kind: &CodeBlockKind, text: &str) {
        let info = match kind {
            CodeBlockKind::Fenced(info) => &**info,
            CodeBlockKind::Indented => "",
        };
        let language = info.split([' ', ',', '{']).next().unwrap_or_default();
        let text = text.strip_suffix('\n').unwrap_or(text);
        match language {
            "math" | "latex-math" => return self.formula(text, true),
            "mermaid" => {
                let svg = merman::Renderer::new().render_svg(text);
                let svg = svg.ok().map(|svg| svg.svg().as_bytes().to_vec());
                if svg.is_some_and(|svg| self.picture(svg, text, "")) {
                    return self.out.push_str("#parbreak();");
                }
            }
            _ => {}
        }
        if language == "mermaid" || NOT_DRAWN.contains(&language) {
            let note = format!("{language}: shown as code, this diagram is not drawn");
            let _ = write!(self.out, "#emph(text(size: 0.85em, {}));", literal(&note));
        }
        self.raw(text, true, language);
    }

    fn image(&mut self, source: &str, alt: &str) {
        let data = media::local_image(self.folder, source).and_then(|path| media::read(&path));
        if !data.is_some_and(|data| self.picture(data, alt, "")) {
            self.text(&format!("[{}]", if alt.is_empty() { source } else { alt }));
        }
    }

    /// Writes the part of a link before its text; what follows it is always `[text];`.
    fn link(&mut self, target: &str) {
        let known = ["https://", "http://", "mailto:"];
        if let Some(anchor) = target.strip_prefix('#') {
            let anchor = media::percent_decode(anchor).unwrap_or_default();
            if let Some(number) = self.slugs.get(&anchor.to_lowercase()) {
                let _ = write!(self.out, "#link(<h{number}>)");
                return;
            }
        } else if known.iter().any(|scheme| target.starts_with(scheme)) && target.len() < 8000 {
            let _ = write!(self.out, "#link({})", literal(target));
            return;
        }
        self.out.push_str("#[]; #underline");
    }

    fn html(&mut self, html: &str, block: bool) {
        let tag = html.trim();
        if ["<br>", "<br/>", "<br />"].contains(&tag) {
            self.out.push_str("#linebreak();");
        } else if !tag.is_empty() && !tag.starts_with("<!--") {
            self.raw(tag, block, "html");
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
                Event::InlineHtml(html) | Event::Html(html) => self.html(html, false),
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
                    self.code(kind, &plain(&events[body]));
                }
                Event::Start(Tag::HtmlBlock) => {
                    let body = inside(i);
                    i = body.end + 1;
                    let html = events[body].iter().filter_map(|event| match event {
                        Event::Html(html) | Event::Text(html) => Some(&**html),
                        _ => None,
                    });
                    let html: String = html.collect();
                    self.html(&html, true);
                }
                Event::Start(Tag::MetadataBlock(_) | Tag::FootnoteDefinition(_)) => {
                    i = inside(i).end + 1;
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

/// The formula as an SVG with its glyphs as outlines, its height and its depth in points.
fn formula(latex: &str) -> Option<(String, f64, f64)> {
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

fn fonts(text: &str) -> Vec<Font> {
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
    let mut fonts: Vec<Font> = FONTS.iter().flat_map(load).collect();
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

/// Markdown as Typst source, and the pictures it uses.
fn typeset(
    markdown: &str,
    folder: &Path,
    name: &str,
    language: &str,
    paper: (f64, f64),
) -> (String, HashMap<FileId, Bytes>) {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH
        | Options::ENABLE_GFM
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let events: Vec<Event> = Parser::new_ext(markdown, options).collect();
    let mut writer = Writer {
        out: String::new(),
        folder,
        files: HashMap::new(),
        notes: HashMap::new(),
        noted: Vec::new(),
        lists: Vec::new(),
        alt: None,
        slugs: HashMap::new(),
        headings: 0,
    };
    let mut title = None;
    let mut headings = 0;
    for (i, event) in events.iter().enumerate() {
        if let Event::Start(Tag::Heading { .. }) = event {
            headings += 1;
            let text = plain(&events[i..end_of(&events, i)]);
            let base = slug(&text);
            let mut anchor = base.clone();
            for again in 1.. {
                if !writer.slugs.contains_key(&anchor) {
                    break;
                }
                anchor = format!("{base}-{again}");
            }
            writer.slugs.insert(anchor, headings);
            title.get_or_insert(text);
        }
    }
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
    let title = title.filter(|title| !title.is_empty());
    let source = format!(
        "#set document(title: {})\n#set text(lang: {})\n\
        #set page(width: {:.2}pt, height: {:.2}pt)\n{STYLE}\n{}",
        literal(title.as_deref().unwrap_or(name)),
        literal(language),
        paper.0,
        paper.1,
        writer.out
    );
    (source, writer.files)
}

/// `language` is the ISO 639 code that assistive technology reads in the PDF.
pub fn export(
    markdown: &str,
    folder: &Path,
    name: &str,
    language: &str,
    paper: (f64, f64),
) -> Result<Vec<u8>, String> {
    let (source, files) = typeset(markdown, folder, name, language, paper);
    let fonts = fonts(markdown);
    let document = Document {
        library: LazyHash::new(Library::default()),
        book: LazyHash::new(FontBook::from_fonts(&fonts)),
        fonts,
        source: Source::new(file_id("/main.typ"), source),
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

    #[test]
    fn document_text_never_becomes_code() {
        let text = "a #set page(width: 1pt) \"q\" \\ $x$ *b* <h1> @x ] ) `#eval(\"1\")`\n\n\
            | a |\n|---|\n| #[x] |\n\n[l](https://e.com/\"#x) ![no](https://e.com/a.png)\n\n\
            - [x] t\n\n3. n\n   > q[^1] [^1] [^2]\n\n[^1]: note [^1]\n\n\
            # T\n# T\n[go](#t-1) [bad](#none) [js](javascript:1)\n\n![broken](Cargo.toml)\n";
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pdf = export(text, folder, "x", "en", A4).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(export("", folder, "x", "en", A4).is_ok());
    }
}

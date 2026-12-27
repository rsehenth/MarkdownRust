//! Markdown to one HTML file that needs nothing else: pictures, diagrams and formulas are inside it,
//! it runs no script and asks nothing from the network. HTML written in the document is rebuilt from
//! an allow-list, never copied.
use crate::export::{Entry, SYNTAX, Source, Theme, end_of, headings, is_toc, language, plain};
use crate::{code, media, pdf, theme};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use gpui::Hsla;
use pulldown_cmark::{Alignment, BlockQuoteKind, Event, Parser, Tag, TagEnd};
use std::fmt::Write;
use std::path::Path;

const POLICY: &str = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; \
    base-uri 'none'; form-action 'none'";
const TAGS: [&str; 63] = [
    "a", "abbr", "b", "bdi", "bdo", "blockquote", "br", "caption", "center", "cite", "code", "col",
    "colgroup", "dd", "del", "details", "dfn", "div", "dl", "dt", "em", "figcaption", "figure", "h1",
    "h2", "h3", "h4", "h5", "h6", "hr", "i", "img", "ins", "kbd", "li", "mark", "ol", "p", "pre", "q",
    "rp", "rt", "ruby", "s", "samp", "small", "span", "strike", "strong", "sub", "summary", "sup",
    "table", "tbody", "td", "tfoot", "th", "thead", "tr", "u", "ul", "var", "wbr",
];
const ATTRIBUTES: [&str; 16] = [
    "align", "alt", "cite", "colspan", "dir", "height", "id", "lang", "open", "reversed", "rowspan",
    "start", "title", "valign", "width", "name",
];
/// Elements whose content is not text of the document.
const OPAQUE: [&str; 11] = [
    "script", "style", "template", "noscript", "iframe", "object", "svg", "math", "textarea", "title",
    "xmp",
];
const STYLES: [&str; 9] = [
    "color", "background-color", "text-align", "font-weight", "font-style", "font-size",
    "text-decoration", "width", "margin-left",
];
const STYLE: &str = r#"
body{margin:0;background:#fff}
main{box-sizing:border-box;max-width:900px;margin:0 auto;padding:40px 32px;color:#1f2328;font:16px/1.6 "Open Sans","Segoe UI",system-ui,sans-serif;overflow-wrap:break-word}
main>:first-child{margin-top:0}
h1,h2,h3,h4,h5,h6{margin:1.5em 0 .6em;line-height:1.25;font-weight:600}
h1{font-size:2em}h2{font-size:1.5em}h3{font-size:1.25em}h4{font-size:1em}h5{font-size:.875em}h6{font-size:.85em}
h1,h2{padding-bottom:.3em;border-bottom:1px solid #d1d9e0}
p,ul,ol,dl,table,pre,blockquote,details{margin:0 0 1em}
ul,ol{padding-left:2em}li>ul,li>ol{margin-bottom:0}li+li{margin-top:.25em}
li.task{list-style:none}li.task>input{margin:0 .4em 0 -1.4em}
a{color:#0969da}hr{height:1px;margin:1.5em 0;border:0;background:#d1d9e0}
img{max-width:100%}
code,pre,kbd,samp{font-family:"DejaVu Sans Mono",Consolas,monospace;font-size:.875em}
code{padding:.15em .35em;border-radius:5px;background:#eff1f3}
pre{padding:1em;overflow:auto;border-radius:6px;background:#f6f8fa;line-height:1.45}
pre code{padding:0;background:none;font-size:inherit}
kbd{padding:.15em .4em;border:1px solid #d1d9e0;border-bottom-width:2px;border-radius:5px}
mark{background:#fff3a3}
blockquote{padding:0 1em;border-left:4px solid #d1d9e0;color:#59636e}
blockquote>:last-child{margin-bottom:0}
.alert{color:inherit}.alert>.name{font-weight:600}
.note{border-color:#0969da}.note>.name{color:#0969da}.tip{border-color:#1a7f37}.tip>.name{color:#1a7f37}
.important{border-color:#8250df}.important>.name{color:#8250df}
.warning{border-color:#9a6700}.warning>.name{color:#9a6700}.caution{border-color:#cf222e}.caution>.name{color:#cf222e}
table{display:block;width:max-content;max-width:100%;overflow:auto;border-collapse:collapse}
th,td{padding:.4em .8em;border:1px solid #d1d9e0}tr:nth-child(2n)>td{background:#f6f8fa}
.formula{display:block;margin:1em auto}
figure.diagram{margin:0 0 1em;text-align:center}
.undrawn{color:#59636e;font-size:.85em}
.contents ul{list-style:none;padding:0}.contents a{text-decoration:none}
.footnotes{margin-top:2em;border-top:1px solid #d1d9e0;font-size:.875em}
@media print{main{max-width:none;padding:0}pre,table{overflow:visible;white-space:pre-wrap}h1,h2,h3{break-after:avoid}}
"#;
/// The export themes of Markdown Core 1.3.0, MIT.
const ACADEMIC: &str = r#"
main{color:#1a1a1a;font:12pt/1.3 Georgia,Palatino,"Palatino Linotype","Times New Roman",serif}
h1,h2,h3,h4,h5,h6{color:#282828}h1{font-size:1.8em}h2{font-size:1.6em}h3{font-size:1.4em}h4,h5{font-size:1.2em}h6{font-size:1em}
h1,h2{padding:0;border:0}a{color:#212121}hr{background:#b0b0b0}
blockquote:not(.alert){margin-left:20px;border:0;color:#282828}
th,td{padding:2px 6px;border-color:#1a1a1a}tr:nth-child(2n)>td{background:none}
"#;
const LIBER: &str = r#"
main{color:#212121;font:16px/1.3 "Source Sans Pro","Segoe UI","Helvetica Neue","Open Sans",sans-serif}
h1,h2,h3,h4,h5,h6{color:#282828}h1{font-size:1.8em}h2{font-size:1.6em}h3{font-size:1.4em}h4,h5{font-size:1.2em}h6{font-size:1em;font-weight:400}
h1,h2{padding:0;border:0}hr{background:#d7d8d9}pre{border:1px solid #e5e5e5;border-radius:0}
"#;

pub enum Piece<'a> {
    /// With its character references as written.
    Text(&'a str),
    Open(String, Vec<(String, String)>),
    Close(String),
}

/// Splits HTML into text and tags, without comments and the content of `OPAQUE` elements.
pub fn pieces(html: &str) -> Vec<Piece<'_>> {
    let mut list = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        let (text, tag) = rest.split_at(at);
        let name_at = if tag.starts_with("</") { 2 } else { 1 };
        let after = &tag[name_at..];
        let mut skip = None;
        if tag.starts_with("<!--") {
            skip = Some(tag.find("-->").map_or(tag.len(), |end| end + 3));
        } else if after.starts_with(['!', '?']) {
            skip = Some(tag.find('>').map_or(tag.len(), |end| end + 1));
        }
        if let Some(skip) = skip {
            list.push(Piece::Text(text));
            rest = &tag[skip..];
            continue;
        }
        let end = after.find(|c: char| !c.is_ascii_alphanumeric() && c != '-');
        let name = after[..end.unwrap_or(after.len())].to_ascii_lowercase();
        let parsed = attributes(&after[name.len()..]);
        let (Some((attributes, tail)), true) = (parsed, after.starts_with(|c: char| c.is_ascii_alphabetic()))
        else {
            let (text, tail) = rest.split_at(at + 1);
            list.push(Piece::Text(text));
            rest = tail;
            continue;
        };
        list.push(Piece::Text(text));
        rest = tail;
        if name_at == 2 {
            list.push(Piece::Close(name));
        } else if OPAQUE.contains(&name.as_str()) {
            let close = format!("</{name}");
            let end = rest.to_ascii_lowercase().find(&close);
            rest = end.map_or("", |end| &rest[end..]);
        } else {
            list.push(Piece::Open(name, attributes));
        }
    }
    list.push(Piece::Text(rest));
    list
}

type Attributes = Vec<(String, String)>;

/// What follows a tag name, and the text after its `>`.
fn attributes(mut rest: &str) -> Option<(Attributes, &str)> {
    let mut list = Vec::new();
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        if let Some(tail) = rest.strip_prefix('>') {
            return Some((list, tail));
        }
        let end = rest.find(|c: char| c.is_ascii_whitespace() || "/>=".contains(c))?;
        let end = end.max(rest.chars().next()?.len_utf8());
        let name = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_ascii_start();
        let mut value = "";
        if let Some(tail) = rest.strip_prefix('=') {
            let tail = tail.trim_ascii_start();
            let quote = tail.chars().next().filter(|c| ['"', '\''].contains(c));
            (value, rest) = match quote {
                Some(quote) => tail[1..].split_once(quote)?,
                None => tail.split_at(tail.find(|c: char| c.is_ascii_whitespace() || c == '>')?),
            };
        }
        list.push((name, decode(value)));
    }
}

/// Character references as characters.
/// shortcut: only the common names; the others stay as written, which is safe.
pub fn decode(text: &str) -> String {
    const NAMES: [(&str, char); 18] = [
        ("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("apos", '\''), ("nbsp", '\u{a0}'),
        ("colon", ':'), ("sol", '/'), ("Tab", '\t'), ("NewLine", '\n'), ("copy", '©'), ("reg", '®'),
        ("mdash", '—'), ("ndash", '–'), ("hellip", '…'), ("rarr", '→'), ("larr", '←'), ("times", '×'),
    ];
    let mut out = String::with_capacity(text.len());
    let mut parts = text.split('&');
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let known = part.split_once(';').and_then(|(name, tail)| {
            let number = name.strip_prefix('#').and_then(|number| match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok(),
                None => number.parse().ok(),
            });
            let named = NAMES.iter().find(|(own, _)| *own == name).map(|(_, c)| *c);
            Some((named.or_else(|| char::from_u32(number?))?, tail))
        });
        match known {
            Some((c, tail)) => {
                out.push(c);
                out.push_str(tail);
            }
            None => {
                out.push('&');
                out.push_str(part);
            }
        }
    }
    out
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 16);
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// The declarations of a `style` attribute that only change how the text looks.
fn style(value: &str) -> String {
    let declarations = value.split(';').filter_map(|line| line.split_once(':'));
    let declarations = declarations.map(|(name, value)| (name.trim().to_lowercase(), value.trim()));
    let plain = |value: &str| {
        let fits = |c: char| c.is_ascii_alphanumeric() || "#%., ()-".contains(c);
        !value.is_empty() && value.chars().all(fits) && !value.to_lowercase().contains("url")
    };
    let kept = declarations.filter(|(name, value)| STYLES.contains(&name.as_str()) && plain(value));
    kept.map(|(name, value)| format!("{name}:{value};")).collect()
}

fn data(bytes: &[u8]) -> Option<String> {
    let kind = media::format(bytes)?.mime_type();
    Some(format!("data:{kind};base64,{}", BASE64_STANDARD.encode(bytes)))
}

struct Writer<'a> {
    out: String,
    source: &'a Source,
    /// The file will be beside the document, so relative links keep working.
    beside: bool,
    headings: Vec<Entry>,
    next_heading: usize,
    /// Footnotes by the order they are first used.
    noted: Vec<String>,
    columns: Vec<Alignment>,
    column: usize,
    in_head: bool,
}

impl Writer<'_> {
    /// Where a link may go; `None` for addresses that could run something.
    fn address(&self, target: &str) -> Option<String> {
        let target = target.trim();
        let lower = target.to_lowercase();
        let known = ["#", "https://", "http://", "mailto:"];
        if known.iter().any(|start| lower.starts_with(start)) {
            return Some(target.to_owned());
        }
        let head = target.split(['/', '?', '#']).next().unwrap_or_default();
        if target.is_empty() || head.contains(':') || target.starts_with("//") || target.contains(|c: char| c == '\\' || c.is_control()) {
            return None;
        }
        if self.beside {
            return Some(target.to_owned());
        }
        let (path, anchor) = target.split_at(target.find('#').unwrap_or(target.len()));
        let path = media::local_image(&self.source.folder, path)?;
        Some(format!("{}{anchor}", file_address(&path)))
    }

    fn image(&mut self, address: &str, alt: &str, more: &str) {
        let picture = self.source.picture(address).and_then(|bytes| data(&bytes));
        let alt = escape(alt);
        if let Some(data) = picture {
            let _ = write!(self.out, "<img src=\"{data}\" alt=\"{alt}\"{more}>");
            return;
        }
        // A picture that is not in the file: its text, and the way to it.
        let alt = if alt.is_empty() { escape(address) } else { alt };
        match self.address(address) {
            Some(link) => {
                let _ = write!(self.out, "<a href=\"{}\">{alt}</a>", escape(&link));
            }
            None => self.out.push_str(&alt),
        }
    }

    fn html(&mut self, html: &str) {
        for piece in pieces(html) {
            match piece {
                Piece::Text(text) => {
                    self.out.push_str(&text.replace('<', "&lt;").replace('>', "&gt;"));
                }
                Piece::Close(name) if TAGS.contains(&name.as_str()) => {
                    if !["br", "hr", "img", "col"].contains(&name.as_str()) {
                        let _ = write!(self.out, "</{name}>");
                    }
                }
                Piece::Open(name, attributes) if TAGS.contains(&name.as_str()) => {
                    let get = |key: &str| attributes.iter().find(|(name, _)| name == key).map(|a| a.1.as_str());
                    let mut more = String::new();
                    for (key, value) in &attributes {
                        if ATTRIBUTES.contains(&key.as_str()) && !(name == "img" && key == "alt") {
                            let _ = write!(more, " {key}=\"{}\"", escape(value));
                        }
                    }
                    let looks = get("style").map(style).unwrap_or_default();
                    if !looks.is_empty() {
                        let _ = write!(more, " style=\"{}\"", escape(&looks));
                    }
                    if name == "img" {
                        self.image(get("src").unwrap_or_default(), get("alt").unwrap_or_default(), &more);
                        continue;
                    }
                    if let Some(link) = get("href").filter(|_| name == "a").and_then(|link| self.address(link)) {
                        let _ = write!(more, " href=\"{}\"", escape(&link));
                    }
                    let _ = write!(self.out, "<{name}{more}>");
                }
                _ => {}
            }
        }
    }

    fn formula(&mut self, latex: &str, block: bool) {
        let Some((svg, height, depth)) = pdf::formula(latex) else {
            let _ = write!(self.out, "<code>{}</code>", escape(latex));
            return;
        };
        let em = |points: f64| points / pdf::FORMULA_PT;
        let class = if block { " class=\"formula\"" } else { "" };
        let _ = write!(
            self.out,
            "<img{class} src=\"{}\" alt=\"{}\" style=\"height:{:.3}em;vertical-align:-{:.3}em\">",
            data(svg.as_bytes()).unwrap_or_default(),
            escape(latex),
            em(height),
            em(depth)
        );
    }

    fn code(&mut self, language: &str, text: &str) {
        if ["math", "latex-math"].contains(&language) {
            return self.formula(text, true);
        }
        if Source::is_diagram(language) {
            let drawing = self.source.drawing(language, text);
            if let Some(data) = drawing.and_then(|svg| data(svg.as_bytes())) {
                let _ = writeln!(
                    self.out,
                    "<figure class=\"diagram\"><img src=\"{data}\" alt=\"{}\"></figure>",
                    escape(text)
                );
                return;
            }
            let note = crate::i18n::tf("app.export.notDrawn", &[("name", language)]);
            let _ = write!(self.out, "<p class=\"undrawn\">{}</p>", escape(&note));
        }
        self.out.push_str("<pre><code>");
        let colors = match language {
            "" => Vec::new(),
            _ => futures::executor::block_on(code::color(language.into(), text.into())),
        };
        let mut done = 0;
        for (range, kind) in colors {
            self.out.push_str(&escape(&text[done..range.start]));
            let _ = write!(self.out, "<span class=\"c-{kind}\">{}</span>", escape(&text[range.clone()]));
            done = range.end;
        }
        self.out.push_str(&escape(&text[done..]));
        self.out.push_str("</code></pre>\n");
    }

    fn contents(&mut self) {
        let options = &self.source.options;
        let title = match options.toc_title.trim() {
            "" => crate::i18n::t("exportSettings.toc.title").to_string(),
            title => title.to_owned(),
        };
        let _ = write!(self.out, "<nav class=\"contents\"><p><strong>{}</strong></p><ul>", escape(&title));
        for heading in self.headings.iter().filter(|heading| options.toc_top || heading.level > 1) {
            let _ = write!(
                self.out,
                "<li style=\"margin-left:{}em\"><a href=\"#{}\">{}{}</a></li>",
                (heading.level - 1) as f32 * 1.2,
                escape(&heading.anchor),
                heading.number,
                escape(&heading.text)
            );
        }
        self.out.push_str("</ul></nav>\n");
    }

    fn write(&mut self, events: &[Event]) {
        let mut i = 0;
        while i < events.len() {
            let start = i;
            i += 1;
            match &events[start] {
                Event::Text(text) => self.out.push_str(&escape(text)),
                Event::Code(code) => {
                    let _ = write!(self.out, "<code>{}</code>", escape(code));
                }
                Event::InlineMath(latex) => self.formula(latex, false),
                Event::DisplayMath(latex) => self.formula(latex, true),
                Event::InlineHtml(html) | Event::Html(html) => self.html(html),
                Event::SoftBreak => self.out.push('\n'),
                Event::HardBreak => self.out.push_str("<br>\n"),
                Event::Rule => self.out.push_str("<hr>\n"),
                Event::TaskListMarker(done) => {
                    let checked = if *done { " checked" } else { "" };
                    // The item was opened just before, alone or with its paragraph.
                    if let Some(at) = self.out.rfind("<li>") {
                        self.out.insert_str(at + 3, " class=\"task\"");
                    }
                    let _ = write!(self.out, "<input type=\"checkbox\" disabled{checked}>");
                }
                Event::FootnoteReference(label) => {
                    let known = self.noted.iter().position(|noted| **noted == **label);
                    let number = known.unwrap_or_else(|| {
                        self.noted.push(label.to_string());
                        self.noted.len() - 1
                    }) + 1;
                    // Only the first reference can be the target of the way back.
                    let id = known.map_or(format!(" id=\"ref-{number}\""), |_| String::new());
                    let _ = write!(self.out, "<sup><a href=\"#note-{number}\"{id}>{number}</a></sup>");
                }
                Event::Start(Tag::Paragraph) if is_toc(&events[start..end_of(events, start)]) => {
                    i = end_of(events, start);
                    self.contents();
                }
                Event::Start(Tag::CodeBlock(kind)) => {
                    i = end_of(events, start);
                    let text = plain(&events[start..i]);
                    self.code(&language(kind), text.strip_suffix('\n').unwrap_or(&text));
                }
                Event::Start(Tag::HtmlBlock) => {
                    i = end_of(events, start);
                    let html = events[start..i].iter().filter_map(|event| match event {
                        Event::Html(html) | Event::Text(html) => Some(&**html),
                        _ => None,
                    });
                    let html: String = html.collect();
                    self.html(&html);
                }
                Event::Start(Tag::MetadataBlock(_)) => {
                    i = end_of(events, start);
                    if self.source.options.front_matter {
                        self.code("yaml", plain(&events[start..i]).trim_end());
                    }
                }
                Event::Start(Tag::FootnoteDefinition(_)) => i = end_of(events, start),
                Event::Start(Tag::Image { dest_url, title, .. }) => {
                    i = end_of(events, start);
                    let more = match title.is_empty() {
                        true => String::new(),
                        false => format!(" title=\"{}\"", escape(title)),
                    };
                    self.image(dest_url, &plain(&events[start..i]), &more);
                }
                Event::Start(tag) => self.start(tag),
                Event::End(tag) => self.end(tag),
            }
        }
    }

    fn start(&mut self, tag: &Tag) {
        let open = match tag {
            Tag::Paragraph => "<p>",
            Tag::Heading { level, .. } => {
                let heading = &self.headings[self.next_heading];
                let (id, number) = (escape(&heading.anchor), &heading.number);
                let _ = write!(self.out, "<{level} id=\"{id}\">{number}");
                self.next_heading += 1;
                return;
            }
            Tag::BlockQuote(None) => "<blockquote>\n",
            Tag::BlockQuote(Some(kind)) => {
                let (class, name) = match kind {
                    BlockQuoteKind::Note => ("note", "app.insert.alertNote"),
                    BlockQuoteKind::Tip => ("tip", "app.insert.alertTip"),
                    BlockQuoteKind::Important => ("important", "app.insert.alertImportant"),
                    BlockQuoteKind::Warning => ("warning", "app.insert.alertWarning"),
                    BlockQuoteKind::Caution => ("caution", "app.insert.alertCaution"),
                };
                let name = crate::i18n::t(name);
                let _ = writeln!(self.out, "<blockquote class=\"alert {class}\"><p class=\"name\">{name}</p>");
                return;
            }
            Tag::List(None) => "<ul>\n",
            Tag::List(Some(1)) => "<ol>\n",
            Tag::List(Some(first)) => {
                let _ = writeln!(self.out, "<ol start=\"{first}\">");
                return;
            }
            Tag::Item => "<li>",
            Tag::Table(columns) => {
                self.columns = columns.clone();
                "<table>\n"
            }
            Tag::TableHead => {
                (self.in_head, self.column) = (true, 0);
                "<thead><tr>"
            }
            Tag::TableRow => {
                self.column = 0;
                "<tr>"
            }
            Tag::TableCell => {
                let side = match self.columns.get(self.column) {
                    Some(Alignment::Left) => " align=\"left\"",
                    Some(Alignment::Center) => " align=\"center\"",
                    Some(Alignment::Right) => " align=\"right\"",
                    _ => "",
                };
                self.column += 1;
                let cell = if self.in_head { "th" } else { "td" };
                let _ = write!(self.out, "<{cell}{side}>");
                return;
            }
            Tag::Emphasis => "<em>",
            Tag::Strong => "<strong>",
            Tag::Strikethrough => "<del>",
            Tag::Link { dest_url, title, .. } => {
                self.out.push_str("<a");
                if let Some(link) = self.address(dest_url) {
                    let _ = write!(self.out, " href=\"{}\"", escape(&link));
                }
                if !title.is_empty() {
                    let _ = write!(self.out, " title=\"{}\"", escape(title));
                }
                ">"
            }
            _ => "",
        };
        self.out.push_str(open);
    }

    fn end(&mut self, tag: &TagEnd) {
        let close = match tag {
            TagEnd::Paragraph => "</p>\n",
            TagEnd::Heading(level) => {
                let _ = writeln!(self.out, "</{level}>");
                return;
            }
            TagEnd::BlockQuote(_) => "</blockquote>\n",
            TagEnd::List(true) => "</ol>\n",
            TagEnd::List(false) => "</ul>\n",
            TagEnd::Item => "</li>\n",
            TagEnd::Table => "</tbody></table>\n",
            TagEnd::TableHead => {
                self.in_head = false;
                "</tr></thead><tbody>\n"
            }
            TagEnd::TableRow => "</tr>\n",
            TagEnd::TableCell if self.in_head => "</th>",
            TagEnd::TableCell => "</td>",
            TagEnd::Emphasis => "</em>",
            TagEnd::Strong => "</strong>",
            TagEnd::Strikethrough => "</del>",
            TagEnd::Link => "</a>",
            _ => "",
        };
        self.out.push_str(close);
    }
}

fn file_address(path: &Path) -> String {
    let mut out = String::from("file:///");
    for byte in path.display().to_string().replace('\\', "/").bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte.into());
            }
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

/// The colors of code of the light theme.
fn code_colors() -> String {
    let light = theme::all().iter().find(|theme| theme.id == "light");
    let mut out = String::new();
    for kind in [
        "comment", "constant", "number", "string", "tag", "attribute", "function", "type", "property",
        "keyword", "operator", "variable", "punctuation",
    ] {
        let color = light.map_or(gpui::black(), |light| light.code(kind));
        let color = theme::ensure_contrast(color, Hsla::from(gpui::rgb(0xf6f8fa)), 4.5);
        let color = gpui::Rgba::from(color);
        let byte = |value: f32| (value * 255.).round() as u8;
        let _ = write!(out, ".c-{kind}{{color:#{:02x}{:02x}{:02x}}}", byte(color.r), byte(color.g), byte(color.b));
    }
    out
}

/// `to` is the file that will be written: links to files beside the document depend on it.
pub fn export(source: &Source, to: &Path) -> String {
    let events: Vec<Event> = Parser::new_ext(&source.text, SYNTAX).collect();
    let options = &source.options;
    let list = headings(&events, options);
    let title = source.title(&list);
    let mut writer = Writer {
        out: String::new(),
        source,
        beside: to.parent() == Some(&source.folder),
        headings: list,
        next_heading: 0,
        noted: Vec::new(),
        columns: Vec::new(),
        column: 0,
        in_head: false,
    };
    writer.write(&events);
    // A note can use another one, so the list may grow while it is written.
    let mut number = 0;
    while let Some(label) = writer.noted.get(number).cloned() {
        writer.out.push_str(match number {
            0 => "<section class=\"footnotes\"><ol>\n",
            _ => "",
        });
        number += 1;
        let _ = write!(writer.out, "<li id=\"note-{number}\">");
        let place = events.iter().position(
            |event| matches!(event, Event::Start(Tag::FootnoteDefinition(own)) if **own == *label),
        );
        if let Some(at) = place {
            writer.write(&events[at + 1..end_of(&events, at) - 1]);
        }
        let _ = writeln!(writer.out, "<a href=\"#ref-{number}\">↩</a></li>");
    }
    if number > 0 {
        writer.out.push_str("</ol></section>\n");
    }
    let mut look = format!("{STYLE}{}", code_colors());
    look += match options.theme {
        Theme::Default => "",
        Theme::Academic => ACADEMIC,
        Theme::Liber => LIBER,
    };
    if options.own_font {
        let font: String = options.font.chars().filter(|c| c.is_alphanumeric() || " -".contains(*c)).collect();
        let _ = write!(
            look,
            "\nmain{{font:{}px/{} \"{font}\",\"Segoe UI\",sans-serif}}",
            options.size, options.line_height
        );
    }
    format!(
        "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n\
        <meta http-equiv=\"Content-Security-Policy\" content=\"{POLICY}\">\n\
        <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
        <meta name=\"generator\" content=\"Markdown Rust\">\n<title>{}</title>\n\
        <style>{look}</style>\n</head>\n<body>\n<main>\n{}</main>\n</body>\n</html>\n",
        escape(&source.language),
        escape(&title),
        writer.out
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::Options;

    fn source(text: &str) -> Source {
        Source {
            text: text.into(),
            folder: env!("CARGO_MANIFEST_DIR").into(),
            name: "x".into(),
            language: "en".into(),
            options: Options::default(),
            net: Default::default(),
        }
    }

    fn body(text: &str) -> String {
        let page = export(&source(text), Path::new("Z:/other/x.html"));
        page.split_once("<main>\n").unwrap().1.split_once("</main>").unwrap().0.to_owned()
    }

    #[test]
    fn markdown_becomes_html() {
        let cases = [
            ("# A b\n\n[x](#a-b)", "<h1 id=\"a-b\">A b</h1>\n<p><a href=\"#a-b\">x</a></p>\n"),
            ("<u>a</u> **b** *c* ~~d~~ `<e>`  \nf", "<p><u>a</u> <strong>b</strong> <em>c</em> <del>d</del> <code>&lt;e&gt;</code><br>\nf</p>\n"),
            ("3. x\n4. y", "<ol start=\"3\">\n<li>x</li>\n<li>y</li>\n</ol>\n"),
            ("- [x] t\n- u", "<ul>\n<li class=\"task\"><input type=\"checkbox\" disabled checked>t</li>\n<li>u</li>\n</ul>\n"),
            ("|a|b|\n|-|-:|\n|1|2|", "<table>\n<thead><tr><th>a</th><th align=\"right\">b</th></tr></thead><tbody>\n<tr><td>1</td><td align=\"right\">2</td></tr>\n</tbody></table>\n"),
            ("```\n<x>\n```", "<pre><code>&lt;x&gt;</code></pre>\n"),
        ];
        for (text, html) in cases {
            assert_eq!(body(text), html, "{text}");
        }
        let notes = body("a[^1] b[^1]\n\n[^1]: n");
        assert_eq!(notes.matches("id=\"ref-1\"").count(), 1);
        assert!(notes.contains("<li id=\"note-1\"><p>n</p>"), "{notes}");
        assert!(body("```rust\nfn a() {}\n```").contains("<span class=\"c-keyword\">fn</span>"));
        assert!(body("[TOC]\n\n# T\n## U").contains("<li style=\"margin-left:1.2em\"><a href=\"#u\">U</a></li>"));
        assert!(body("$x^2$").contains("src=\"data:image/svg+xml;base64,"));
        assert!(body("```mermaid\nflowchart LR\nA-->B\n```").contains("<figure class=\"diagram\"><img src=\"data:image/svg+xml"));
        assert!(body("```plantuml\na -> b\n```").contains("<pre>"), "not drawn while the server is off");
    }

    #[test]
    fn html_of_the_document_cannot_run_or_load_anything() {
        let hostile = [
            "<script>alert(1)</script>",
            "<ScRiPt\n>alert(1)</sCrIpT >",
            "<img src=x onerror=alert(1)>",
            "<img src=\"https://e.com/a.png\">",
            "a <b onclick='alert(1)' style=\"background:url(//e.com)\">b</b>",
            "<a href=\"java&#115;cript:alert(1)\">x</a>",
            "<a href=\" JaVaScRiPt:alert(1)\">x</a>",
            "<a href=\"java\nscript:alert(1)\">x</a>",
            "[x](javascript:alert(1)) [y](data:text/html,x) [z](vbscript:x)",
            "<svg onload=alert(1)><script>alert(1)</script></svg>",
            "<iframe src=\"https://e.com\"></iframe><object data=x></object>",
            "<div style=\"color:red;width:expression(alert(1));behavior:url(x)\">x</div>",
            "<p title='\"><script>alert(1)</script>'>x</p>",
            "<!--><script>alert(1)</script>-->",
            "<math><mtext><style><img src=x onerror=alert(1)></style></mtext></math>",
            "<form action=//e.com><input name=a><button>x</button></form>",
            "<base href=//e.com><meta http-equiv=refresh content=0><link rel=stylesheet href=//e.com>",
        ];
        for text in hostile {
            let html = body(text);
            let kept = pieces(&html);
            let tags = kept.iter().filter_map(|piece| match piece {
                Piece::Open(name, attributes) => Some((name, attributes)),
                _ => None,
            });
            for (name, attributes) in tags {
                assert!(TAGS.contains(&name.as_str()), "{text}: {html}");
                for (key, value) in attributes {
                    assert!(!key.starts_with("on"), "{text}: {html}");
                    let value = value.trim().to_lowercase();
                    assert!(!value.starts_with("java") && !value.starts_with("vb") && !value.contains("url("), "{text}: {html}");
                    assert!(key != "src" || value.starts_with("data:image/"), "{text}: {html}");
                    assert!(key != "href" || !value.starts_with("data:"), "{text}: {html}");
                }
            }
        }
        assert!(body("<div align=\"center\"><b>x</b></div>").contains("<div align=\"center\"><b>x</b></div>"));
        assert!(body("a <span style=\"color: red\">b</span>").contains("<span style=\"color:red;\">b</span>"));
    }

    #[test]
    fn links_to_files_follow_the_place_of_the_page() {
        let here = source("[a](b%20c.md#d)");
        let page = export(&here, &here.folder.join("x.html"));
        assert!(page.contains("<a href=\"b%20c.md#d\">"));
        let page = export(&here, Path::new("Z:/other/x.html"));
        assert!(page.contains("<a href=\"file:///") && page.contains("/b%20c.md#d\">"), "{page}");
    }
}

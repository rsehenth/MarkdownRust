//! What PDF, printing and HTML have in common: the export options of Markdown Core 1.3.0 and the
//! parts of a document that need more than Markdown.
use crate::net::Net;
use crate::text::{Heading, anchors};
use crate::{diagrams, media};
use pulldown_cmark::{CodeBlockKind, Event, Options as Syntax, Tag};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const SYNTAX: Syntax = Syntax::ENABLE_TABLES
    .union(Syntax::ENABLE_FOOTNOTES)
    .union(Syntax::ENABLE_STRIKETHROUGH)
    .union(Syntax::ENABLE_TASKLISTS)
    .union(Syntax::ENABLE_MATH)
    .union(Syntax::ENABLE_GFM)
    .union(Syntax::ENABLE_YAML_STYLE_METADATA_BLOCKS);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    A3,
    #[default]
    A4,
    A5,
    Legal,
    Letter,
    Tabloid,
    Custom,
}

/// The papers, their names and their sizes in millimetres.
pub const PAGES: [(Page, &str, [f32; 2]); 7] = [
    (Page::A3, "exportSettings.options.pageSizes.a3", [297., 420.]),
    (Page::A4, "exportSettings.options.pageSizes.a4", [210., 297.]),
    (Page::A5, "exportSettings.options.pageSizes.a5", [148., 210.]),
    (Page::Legal, "app.export.legal", [215.9, 355.6]),
    (Page::Letter, "exportSettings.options.pageSizes.letter", [215.9, 279.4]),
    (Page::Tabloid, "app.export.tabloid", [279.4, 431.8]),
    (Page::Custom, "exportSettings.options.pageSizes.custom", [0., 0.]),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Default,
    Academic,
    Liber,
}

pub const THEMES: [(Theme, &str); 3] = [
    (Theme::Default, "exportSettings.options.themes.default"),
    (Theme::Academic, "exportSettings.options.themes.academic"),
    (Theme::Liber, "exportSettings.options.themes.liber"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cells {
    #[default]
    None,
    One,
    Three,
}

pub const CELLS: [(Cells, &str); 3] = [
    (Cells::None, "exportSettings.options.headerFooterTypes.none"),
    (Cells::One, "exportSettings.options.headerFooterTypes.singleCell"),
    (Cells::Three, "exportSettings.options.headerFooterTypes.threeCells"),
];

/// A header or a footer. `{page}` and `{pages}` in its texts become numbers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Strip {
    pub cells: Cells,
    /// Left, center and right; with one cell only the center counts.
    pub texts: [String; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub page: Page,
    /// Width and height in millimetres, for `Page::Custom`.
    pub custom: [f32; 2],
    pub landscape: bool,
    /// Top, right, bottom and left, in millimetres.
    pub margins: [f32; 4],
    pub own_font: bool,
    pub font: String,
    pub size: f32,
    pub line_height: f32,
    pub numbering: bool,
    pub front_matter: bool,
    pub theme: Theme,
    pub header: Strip,
    pub footer: Strip,
    /// A line between them and the text.
    pub strip_line: bool,
    pub strip_size: f32,
    pub toc_title: String,
    pub toc_top: bool,
    /// The title of an HTML page; empty takes the one of the document.
    pub title: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            page: Page::A4,
            custom: [210., 297.],
            landscape: false,
            margins: [20., 15., 20., 15.],
            own_font: false,
            font: "Open Sans".into(),
            size: 14.,
            line_height: 1.5,
            numbering: false,
            front_matter: false,
            theme: Theme::Default,
            header: Strip::default(),
            footer: Strip::default(),
            strip_line: true,
            strip_size: 12.,
            toc_title: String::new(),
            toc_top: true,
            title: String::new(),
        }
    }
}

impl Options {
    /// Keeps hand-edited values within what the window offers.
    pub fn sane(mut self) -> Self {
        let own = Self::default();
        let within = |value: &mut f32, low: f32, high: f32, usual: f32| {
            *value = if value.is_finite() { value.clamp(low, high) } else { usual };
        };
        for (value, usual) in self.custom.iter_mut().zip(own.custom) {
            within(value, 100., 2000., usual);
        }
        for (value, usual) in self.margins.iter_mut().zip(own.margins) {
            within(value, 0., 100., usual);
        }
        within(&mut self.size, 8., 32., own.size);
        within(&mut self.line_height, 1., 2., own.line_height);
        within(&mut self.strip_size, 8., 20., own.strip_size);
        self
    }

    /// Width and height in points.
    pub fn paper(&self) -> (f64, f64) {
        let known = PAGES.iter().find(|(page, ..)| *page == self.page);
        let [width, height] = match self.page {
            Page::Custom => self.custom,
            _ => known.map_or(self.custom, |page| page.2),
        };
        let points = |size: f32| f64::from(size) * 72. / 25.4;
        match self.landscape {
            true => (points(height), points(width)),
            false => (points(width), points(height)),
        }
    }
}

/// A document on its way out.
#[derive(Clone)]
pub struct Source {
    pub text: String,
    /// Where its pictures are.
    pub folder: PathBuf,
    /// Its name without the extension.
    pub name: String,
    /// The ISO 639 code that assistive technology reads.
    pub language: String,
    pub options: Options,
    pub net: Net,
}

pub struct Entry {
    pub level: usize,
    /// "1.2. " when headings are numbered, otherwise empty.
    pub number: String,
    pub text: String,
    pub anchor: String,
}

/// The index just past the element that starts at `from`.
pub fn end_of(events: &[Event], from: usize) -> usize {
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

pub fn plain(events: &[Event]) -> String {
    let text = events.iter().filter_map(|event| match event {
        Event::Text(text) | Event::Code(text) | Event::InlineMath(text) => Some(&**text),
        Event::SoftBreak | Event::HardBreak => Some(" "),
        _ => None,
    });
    text.collect()
}

/// The headings, numbered as 1.3.0 does: from level 2 on.
pub fn headings(events: &[Event], options: &Options) -> Vec<Entry> {
    let (mut list, mut numbers) = (Vec::new(), Vec::new());
    let mut counts = [0; 7];
    for (i, event) in events.iter().enumerate() {
        let Event::Start(Tag::Heading { level, .. }) = event else {
            continue;
        };
        let level = *level as usize;
        let mut number = String::new();
        if options.numbering && level > 1 {
            counts[level] += 1;
            for count in &counts[2..=level] {
                number += &format!("{count}.");
            }
            number.push(' ');
        }
        counts[level + 1..].fill(0);
        numbers.push(number);
        let text = plain(&events[i..end_of(events, i)]);
        list.push(Heading { level, text, offset: i });
    }
    let anchors = anchors(&list);
    let list = list.into_iter().zip(numbers).zip(anchors);
    list.map(|((heading, number), anchor)| Entry {
        level: heading.level,
        number,
        text: heading.text,
        anchor,
    })
    .collect()
}

impl Source {
    /// The bytes of a picture of the document: a local file, or a web address when allowed.
    pub fn picture(&self, address: &str) -> Option<Vec<u8>> {
        media::bytes(&self.folder, address, &self.net)
    }

    /// The diagram of a code block as SVG, for a light page.
    pub fn drawing(&self, language: &str, text: &str) -> Option<String> {
        match language {
            "mermaid" => {
                let svg = merman::Renderer::new().render_svg(text).ok()?;
                Some(svg.svg().to_owned())
            }
            "plantuml" | "puml" => self.net.plantuml(text),
            _ => diagrams::render_extra_svg(language, text, false),
        }
    }

    /// Languages whose block is a diagram, drawn or not.
    pub fn is_diagram(language: &str) -> bool {
        [
            "mermaid", "plantuml", "puml", "flow", "flowchart", "sequence", "seq", "vega", "vega-lite",
        ]
        .contains(&language)
    }

    /// The title a reader sees: the chosen one, the first heading or the name of the file.
    pub fn title(&self, headings: &[Entry]) -> String {
        let first = headings.first().map(|heading| heading.text.trim());
        let chosen = [Some(self.options.title.trim()), first];
        let mut chosen = chosen.into_iter().flatten().filter(|text| !text.is_empty());
        chosen.next().unwrap_or(&self.name).to_owned()
    }
}

/// `[TOC]` alone in a paragraph is where the table of contents goes.
pub fn is_toc(paragraph: &[Event]) -> bool {
    paragraph.len() < 9 && plain(paragraph).trim().eq_ignore_ascii_case("[toc]")
}

/// The first word after the fence is the language; the rest are options of the block.
pub fn language(kind: &CodeBlockKind) -> String {
    let info = match kind {
        CodeBlockKind::Fenced(info) => &**info,
        CodeBlockKind::Indented => "",
    };
    info.split([' ', ',', '{']).next().unwrap_or_default().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulldown_cmark::Parser;

    #[test]
    fn headings_are_numbered_from_the_second_level() {
        let text = "# T\n## A\n### B\n## C\n### D\n# U\n## A\n";
        let events: Vec<_> = Parser::new_ext(text, SYNTAX).collect();
        let options = Options { numbering: true, ..Options::default() };
        let list = headings(&events, &options);
        let numbers: Vec<_> = list.iter().map(|entry| entry.number.trim()).collect();
        assert_eq!(numbers, ["", "1.", "1.1.", "2.", "2.1.", "", "1."]);
        assert_eq!(list[6].anchor, "a-1");
        assert!(headings(&events, &Options::default())[1].number.is_empty());
    }

    #[test]
    fn wild_values_and_papers() {
        let options = Options { margins: [f32::NAN, -5., 900., 7.], ..Options::default() };
        assert_eq!(options.sane().margins, [20., 0., 100., 7.]);
        let wide = Options { page: Page::A5, landscape: true, ..Options::default() }.paper();
        assert!((wide.0 - 595.28).abs() < 0.1 && (wide.1 - 419.53).abs() < 0.1, "{wide:?}");
    }
}

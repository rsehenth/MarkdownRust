//! Colors. `assets/themes.json` is this application's own format, written by `tools/themes.mjs`
//! from the themes of Markdown Core 1.3.0. Interface, document and code can each use another theme.
use crate::settings::Settings;
use gpui::{App, Hsla, font, hsla, px, rgba};
use gpui_component::highlighter::HighlightTheme;
use gpui_component::{Theme, ThemeMode};
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};
use zorite_editor::SyntaxStyle;

pub const CODE_FONT: &str = "DejaVu Sans Mono";

pub struct Palette {
    pub id: String,
    pub name: String,
    pub dark: bool,
    colors: Value,
}

static ALL: LazyLock<Vec<Palette>> = LazyLock::new(|| {
    let themes: Vec<Value> = serde_json::from_str(include_str!("../assets/themes.json"))
        .unwrap_or_else(|error| panic!("themes.json: {error}"));
    let text = |theme: &Value, key: &str| theme[key].as_str().unwrap_or_default().to_owned();
    let palette = |theme: Value| Palette {
        id: text(&theme, "id"),
        name: text(&theme, "name"),
        dark: theme["dark"] == true,
        colors: theme,
    };
    themes.into_iter().map(palette).collect()
});

impl Palette {
    /// Two entries only color code.
    pub fn is_complete(&self) -> bool {
        self.colors["ui"].is_object()
    }

    fn find(&self, group: &str, key: &str) -> Option<Hsla> {
        let text = self.colors[group][key].as_str()?;
        Some(rgba(u32::from_str_radix(text.strip_prefix('#')?, 16).ok()?).into())
    }

    fn color(&self, group: &str, key: &str) -> Hsla {
        self.find(group, key).unwrap_or(hsla(0., 0., 0.5, 1.))
    }

    pub fn ui(&self, key: &str) -> Hsla {
        self.color("ui", key)
    }

    pub fn document(&self, key: &str) -> Hsla {
        self.color("document", key)
    }

    pub fn code(&self, key: &str) -> Hsla {
        self.color("code", key)
    }
}

pub fn all() -> &'static [Palette] {
    &ALL
}

fn find(id: &str) -> Option<&'static Palette> {
    ALL.iter().find(|theme| theme.id == id)
}

/// The three themes in use.
#[derive(Clone, Copy)]
pub struct Look {
    pub interface: &'static Palette,
    pub document: &'static Palette,
    pub code: &'static Palette,
}

impl Look {
    pub fn new(settings: &Settings, system_dark: bool) -> Self {
        let dark = if settings.follow_system {
            system_dark
        } else {
            settings.dark
        };
        let (id, fallback) = if dark {
            (&settings.dark_theme, "dark")
        } else {
            (&settings.light_theme, "light")
        };
        let complete = |id: &str| find(id).filter(|theme| theme.is_complete());
        let interface = complete(id).or_else(|| find(fallback)).unwrap_or(&ALL[0]);
        let document = settings
            .document_theme
            .as_deref()
            .and_then(complete)
            .unwrap_or(interface);
        let code = settings
            .code_theme
            .as_deref()
            .and_then(find)
            .unwrap_or(document);
        Self {
            interface,
            document,
            code,
        }
    }

    /// Hands the interface colors to the component library.
    pub fn apply(&self, cx: &mut App) {
        let ui = self.interface;
        let mode = if ui.dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        Theme::change(mode, None, cx);
        let highlight = self.highlight();
        Theme::update(cx, |theme| {
            theme.font_family = "Segoe UI".into();
            theme.font_size = px(14.);
            theme.mono_font_family = CODE_FONT.into();
            theme.radius = px(5.);
            theme.radius_lg = px(8.);
            theme.highlight_theme = highlight;
            let background = ui.ui("background");
            let line = ui.ui("line");
            let (text, muted) = (ui.ui("text"), ui.ui("muted"));
            let hover = background.blend(ui.ui("hover")).blend(text.opacity(0.05));
            let colors = &mut theme.colors;
            colors.background = background;
            colors.foreground = text;
            colors.muted = background.blend(text.opacity(0.06));
            colors.muted_foreground = muted;
            colors.border = line;
            colors.input = background.blend(text.opacity(0.22));
            colors.accent = hover;
            colors.accent_foreground = ui.ui("strong_text");
            colors.primary = ui.ui("primary");
            colors.primary_hover = ui.ui("primary").opacity(0.9);
            colors.primary_active = ui.ui("primary").opacity(0.8);
            colors.primary_foreground = ui.ui("primary_text");
            colors.button_primary = colors.primary;
            colors.button_primary_hover = colors.primary_hover;
            colors.button_primary_active = colors.primary_active;
            colors.button_primary_foreground = colors.primary_foreground;
            colors.secondary = background.blend(text.opacity(0.06));
            colors.secondary_hover = background.blend(text.opacity(0.1));
            colors.secondary_active = background.blend(text.opacity(0.14));
            colors.secondary_foreground = ui.ui("strong_text");
            colors.popover = background.blend(ui.ui("float"));
            colors.popover_foreground = colors.popover.blend(ui.ui("strong_text"));
            colors.link = ui.ui("accent");
            colors.ring = ui.ui("accent");
            colors.caret = ui.ui("accent");
            colors.selection = ui.ui("selection");
            colors.title_bar = background.blend(ui.ui("sidebar"));
            colors.title_bar_border = line;
            colors.status_bar = colors.title_bar;
            colors.status_bar_border = line;
            colors.sidebar = background.blend(ui.ui("sidebar"));
            colors.sidebar_foreground = ui.ui("sidebar_text");
            colors.sidebar_border = line;
            colors.scrollbar_thumb = text.opacity(0.22);
            colors.scrollbar_thumb_hover = text.opacity(0.4);
            colors.window_border = line;
        });
    }

    /// The code colors, for the source view and for code blocks.
    pub fn highlight(&self) -> Arc<HighlightTheme> {
        let hex = |color: Hsla| {
            let color = gpui::Rgba::from(color);
            let byte = |value: f32| (value * 255.).round() as u8;
            let (r, g, b, a) = (byte(color.r), byte(color.g), byte(color.b), byte(color.a));
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
        };
        let code = |key: &str| json!({ "color": hex(self.code.code(key)) });
        let page = |key: &str| hex(self.document.document(key));
        let syntax = json!({
            "comment": code("comment"), "comment.doc": code("comment"),
            "keyword": code("keyword"), "string": code("string"), "string.escape": code("constant"),
            "string.regex": code("string"), "string.special": code("string"),
            "number": code("number"), "boolean": code("constant"), "constant": code("constant"),
            "constructor": code("type"), "enum": code("type"), "type": code("type"),
            "function": code("function"), "tag": code("tag"), "property": code("property"),
            "attribute": code("attribute"), "operator": code("operator"),
            "punctuation": code("punctuation"), "punctuation.bracket": code("punctuation"),
            "punctuation.delimiter": code("punctuation"),
            "punctuation.list_marker": code("keyword"), "variable": code("variable"),
            "variable.special": code("variable"), "text.literal": code("string"),
            "title": { "color": page("h1"), "font_weight": 700 },
            "emphasis": { "color": page("emphasis"), "font_style": "italic" },
            "emphasis.strong": { "color": page("strong"), "font_weight": 700 },
            "link_text": { "color": page("link") }, "link_uri": { "color": page("muted") },
        });
        let theme = json!({
            "name": self.code.name,
            "appearance": if self.document.dark { "dark" } else { "light" },
            "style": {
                "editor.background": page("background"), "editor.foreground": page("text"),
                "editor.active_line.background": hex(self.document.document("text").opacity(0.04)),
                "editor.line_number": page("faint"), "editor.active_line_number": page("text"),
                "editor.gutter.background": page("background"),
                "syntax": syntax,
            },
        });
        serde_json::from_value(theme).map_or_else(|_| HighlightTheme::default_light(), Arc::new)
    }

    /// The document colors and spacing, for the visual editor.
    pub fn syntax(&self, settings: &Settings) -> SyntaxStyle {
        let page = |key: &str| self.document.document(key);
        let ui = self.interface;
        let menu = ui.ui("background").blend(ui.ui("float"));
        // The alert colors of 1.3.0, which are GitHub's.
        let alert = |light: u32, dark: u32| -> Hsla {
            gpui::rgb(if self.document.dark { dark } else { light }).into()
        };
        SyntaxStyle {
            block_label: None,
            block_label_gen: 0,
            block_ref_count: None,
            marker: page("marker").opacity(0.7),
            code: self.code.code("text"),
            code_bg: self.code.code("background"),
            link: page("link"),
            tag: page("text"),
            quote: page("quote"),
            alert_note: alert(0x0969da, 0x4493f8),
            alert_tip: alert(0x1a7f37, 0x3fb950),
            alert_important: alert(0x8250df, 0xab7df8),
            alert_warning: alert(0x9a6700, 0xd29922),
            alert_caution: alert(0xcf222e, 0xf85149),
            alert_icons: None,
            rule: page("rule"),
            mark_bg: hsla(0.13, 1., 0.5, 0.4),
            popover_bg: menu,
            popover_border: ui.ui("line"),
            popover_fg: menu.blend(ui.ui("strong_text")),
            popover_hover: ui.ui("strong_text").opacity(0.08),
            popover_divider: ui.ui("line"),
            popover_danger: alert(0xcf222e, 0xf85149),
            mono: font(CODE_FONT),
            property_icon: None,
            headings: ["h1", "h2", "h3", "h4", "h5", "h6"].map(page),
            strong: page("strong"),
            emphasis: page("emphasis"),
            quote_bar: page("quote_bar"),
            line_height: settings.typography.line_height,
            // The empty line between two paragraphs stands for the margins of 1.3.0.
            block_gap: 0.5 + settings.typography.paragraph,
            line_guides: settings.line_guides.then(|| page("line")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_has_every_color() {
        let source = include_str!("theme.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let keys = |call: &str| {
            let calls = source.split(call).skip(1);
            calls
                .filter_map(|rest| rest.split('"').next())
                .collect::<Vec<_>>()
        };
        let (ui, page, code) = (keys("ui(\""), keys("page(\""), keys("code(\""));
        assert!(ui.len() > 20 && page.len() > 10 && code.len() > 15);
        for theme in all() {
            for key in &code {
                assert!(
                    theme.find("code", key).is_some(),
                    "{}: code {key}",
                    theme.id
                );
            }
            for (group, keys) in [("ui", &ui), ("document", &page)] {
                for key in keys.iter().filter(|_| theme.is_complete()) {
                    assert!(
                        theme.find(group, key).is_some(),
                        "{}: {group} {key}",
                        theme.id
                    );
                }
            }
        }
        assert_eq!(all().iter().filter(|theme| theme.is_complete()).count(), 33);
    }

    #[test]
    fn themes_are_chosen_separately() {
        let mut settings = Settings::default();
        let look = Look::new(&settings, true);
        assert_eq!(
            (look.interface.id.as_str(), look.code.id.as_str()),
            ("dark", "dark")
        );
        settings.document_theme = Some("solarized-light".into());
        settings.code_theme = Some("nord".into());
        let look = Look::new(&settings, true);
        assert_eq!(look.document.id, "solarized-light");
        assert_eq!(look.code.id, "nord");
        settings.document_theme = Some("removed".into());
        assert_eq!(Look::new(&settings, false).document.id, "light");
        assert_ne!(look.highlight().name, "", "the code colors were accepted");
    }
}

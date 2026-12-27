//! Colors. `assets/themes.json` is this application's own format, written by `tools/themes.mjs`
//! from the themes of Markdown Core 1.3.0. Interface, document and code can each use another theme.
use crate::settings::Settings;
use gpui::{App, Hsla, font, hsla, px, rgba};
use gpui_component::highlighter::HighlightTheme;
use gpui_component::{Theme, ThemeMode};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};
use zorite_editor::SyntaxStyle;

pub const CODE_FONT: &str = "DejaVu Sans Mono";
pub const MIN_TEXT_CONTRAST: f32 = 4.5;

fn linear(channel: f32) -> f32 {
    if channel <= 0.03928 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(color: Hsla) -> f32 {
    let rgba = gpui::Rgba::from(color);
    0.2126 * linear(rgba.r) + 0.7152 * linear(rgba.g) + 0.0722 * linear(rgba.b)
}

/// WCAG 2.1 contrast ratio between `fg` (composited over `bg`) and opaque `bg`.
pub fn contrast_ratio(fg: Hsla, bg: Hsla) -> f32 {
    let bg = bg.opacity(1.);
    let fg = bg.blend(fg);
    let (l1, l2) = (luminance(fg), luminance(bg));
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

/// Keeps the hue and saturation of `fg`, shifting lightness just enough to reach `min_ratio` on `bg`.
pub fn ensure_contrast(fg: Hsla, bg: Hsla, min_ratio: f32) -> Hsla {
    let bg = bg.opacity(1.);
    let solid = bg.blend(fg);
    if contrast_ratio(solid, bg) >= min_ratio {
        return solid;
    }
    let toward_light = contrast_ratio(hsla(0., 0., 1., 1.), bg)
        >= contrast_ratio(hsla(0., 0., 0., 1.), bg);
    let (mut low, mut high) = if toward_light {
        (solid.l, 1.)
    } else {
        (0., solid.l)
    };
    let mut best = hsla(solid.h, solid.s, if toward_light { 1. } else { 0. }, 1.);
    for _ in 0..16 {
        let mid = (low + high) * 0.5;
        let candidate = hsla(solid.h, solid.s, mid, 1.);
        if contrast_ratio(candidate, bg) >= min_ratio {
            best = candidate;
            if toward_light {
                high = mid;
            } else {
                low = mid;
            }
        } else if toward_light {
            low = mid;
        } else {
            high = mid;
        }
    }
    best
}

/// Returns the foreground color over `bg` ensured to meet WCAG AA (4.5:1) for normal text.
fn readable(fg: Hsla, bg: Hsla) -> Hsla {
    ensure_contrast(fg, bg, MIN_TEXT_CONTRAST)
}

/// Ensures `fg` meets WCAG AA against two surfaces (e.g. background and sidebar).
fn readable_on_both(fg: Hsla, a: Hsla, b: Hsla) -> Hsla {
    let cand_a = readable(fg, a);
    if contrast_ratio(cand_a, b) >= MIN_TEXT_CONTRAST {
        return cand_a;
    }
    let cand_b = readable(fg, b);
    if contrast_ratio(cand_b, a) >= MIN_TEXT_CONTRAST {
        return cand_b;
    }
    // Fall back to the stronger of pure black/white on whichever surface is harder.
    let min_for = |c: Hsla| contrast_ratio(c, a).min(contrast_ratio(c, b));
    let (black, white) = (hsla(0., 0., 0., 1.), hsla(0., 0., 1., 1.));
    if min_for(black) >= min_for(white) {
        black
    } else {
        white
    }
}

pub struct Palette {
    pub id: String,
    pub name: String,
    pub dark: bool,
    colors: Value,
}

type Themes = &'static [&'static Palette];

static OFFICIAL: LazyLock<Themes> = LazyLock::new(|| {
    let themes: Vec<Value> = serde_json::from_str(include_str!("../assets/themes.json"))
        .unwrap_or_else(|error| panic!("themes.json: {error}"));
    palettes(themes).leak()
});
/// The official themes and those of the person.
static ALL: LazyLock<RwLock<Themes>> = LazyLock::new(|| RwLock::new(*OFFICIAL));

fn palettes(themes: Vec<Value>) -> Vec<&'static Palette> {
    let text = |theme: &Value, key: &str| theme[key].as_str().unwrap_or_default().to_owned();
    let palette = |theme: Value| Palette {
        id: text(&theme, "id"),
        name: text(&theme, "name"),
        dark: theme["dark"] == true,
        colors: theme,
    };
    // Themes are used everywhere until the program ends.
    // shortcut: each import leaves the few kilobytes of the themes it replaces; count users when that matters.
    themes.into_iter().map(|theme| &*Box::leak(Box::new(palette(theme)))).collect()
}

/// Reads again the themes that the person brought.
pub fn load(folder: &Path) {
    let mut themes = OFFICIAL.to_vec();
    themes.extend(palettes(crate::css::kept(folder)));
    *ALL.write().unwrap_or_else(PoisonError::into_inner) = themes.leak();
}

impl Palette {
    /// Two entries only color code.
    pub fn is_complete(&self) -> bool {
        self.colors["ui"].is_object()
    }

    /// `#rrggbbaa`
    pub fn text(&self, group: &str, key: &str) -> Option<&str> {
        self.colors[group][key].as_str()
    }

    fn find(&self, group: &str, key: &str) -> Option<Hsla> {
        let text = self.text(group, key)?;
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

pub fn all() -> Themes {
    *ALL.read().unwrap_or_else(PoisonError::into_inner)
}

pub fn find(id: &str) -> Option<&'static Palette> {
    all().iter().copied().find(|theme| theme.id == id)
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
        let interface = complete(id).or_else(|| find(fallback)).unwrap_or(all()[0]);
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

    pub fn is(&self, other: &Self) -> bool {
        let same = |one: &Palette, other| std::ptr::eq(one, other);
        same(self.interface, other.interface) && same(self.document, other.document) && same(self.code, other.code)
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
            let sidebar = background.blend(ui.ui("sidebar"));
            let text = readable(ui.ui("text"), background);
            let strong_text = readable(ui.ui("strong_text"), background);
            let muted = readable_on_both(ui.ui("muted"), background.blend(text.opacity(0.06)), sidebar);
            let sidebar_text = readable(ui.ui("sidebar_text"), sidebar);
            let primary = ui.ui("primary");
            let primary_text = readable(ui.ui("primary_text"), primary);
            let accent_ink = readable(ui.ui("accent"), background);
            let popover = background.blend(ui.ui("float"));
            let popover_text = readable(popover.blend(ui.ui("strong_text")), popover);
            let hover = background.blend(ui.ui("hover")).blend(text.opacity(0.05));
            let colors = &mut theme.colors;
            colors.background = background;
            colors.foreground = text;
            colors.muted = background.blend(text.opacity(0.06));
            colors.muted_foreground = muted;
            colors.border = line;
            colors.input = background.blend(text.opacity(0.22));
            colors.accent = hover;
            colors.accent_foreground = strong_text;
            colors.primary = primary;
            colors.primary_hover = primary.opacity(0.9);
            colors.primary_active = primary.opacity(0.8);
            colors.primary_foreground = primary_text;
            colors.button_primary = colors.primary;
            colors.button_primary_hover = colors.primary_hover;
            colors.button_primary_active = colors.primary_active;
            colors.button_primary_foreground = colors.primary_foreground;
            colors.secondary = background.blend(text.opacity(0.06));
            colors.secondary_hover = background.blend(text.opacity(0.1));
            colors.secondary_active = background.blend(text.opacity(0.14));
            colors.secondary_foreground = strong_text;
            colors.popover = popover;
            colors.popover_foreground = popover_text;
            colors.link = accent_ink;
            colors.ring = accent_ink;
            colors.caret = accent_ink;
            colors.selection = ui.ui("selection");
            colors.title_bar = sidebar;
            colors.title_bar_border = line;
            colors.status_bar = colors.title_bar;
            colors.status_bar_border = line;
            colors.sidebar = sidebar;
            colors.sidebar_foreground = sidebar_text;
            colors.sidebar_border = line;
            colors.scrollbar_thumb = text.opacity(0.22);
            colors.scrollbar_thumb_hover = text.opacity(0.4);
            colors.window_border = line;
            colors.switch = background.blend(text.opacity(0.3));
            colors.switch_thumb = background;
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
        let bg = self.document.document("background");
        let page = |key: &str| hex(readable(self.document.document(key), bg));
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
                "editor.background": hex(bg), "editor.foreground": page("text"),
                "editor.active_line.background": hex(self.document.document("text").opacity(0.04)),
                "editor.line_number": page("faint"), "editor.active_line_number": page("text"),
                "editor.gutter.background": hex(bg),
                "syntax": syntax,
            },
        });
        serde_json::from_value(theme).map_or_else(|_| HighlightTheme::default_light(), Arc::new)
    }

    /// The document colors and spacing, for the visual editor.
    pub fn syntax(&self, settings: &Settings) -> SyntaxStyle {
        let page = |key: &str| self.document.document(key);
        let bg = page("background");
        let page_text = |key: &str| readable(page(key), bg);
        let ui = self.interface;
        let menu = ui.ui("background").blend(ui.ui("float"));
        // The alert colors of 1.3.0, which are GitHub's.
        let alert = |light: u32, dark: u32| -> Hsla {
            readable(gpui::rgb(if self.document.dark { dark } else { light }).into(), bg)
        };
        SyntaxStyle {
            block_label: None,
            block_label_gen: 0,
            block_ref_count: None,
            marker: page("marker").opacity(0.7),
            code: self.code.code("text"),
            code_bg: self.code.code("background"),
            link: page_text("link"),
            tag: page_text("text"),
            quote: page_text("quote"),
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
            popover_fg: readable(menu.blend(ui.ui("strong_text")), menu),
            popover_hover: ui.ui("strong_text").opacity(0.08),
            popover_divider: ui.ui("line"),
            popover_danger: readable(alert(0xcf222e, 0xf85149), menu),
            mono: font(CODE_FONT),
            property_icon: None,
            headings: ["h1", "h2", "h3", "h4", "h5", "h6"].map(page_text),
            strong: page_text("strong"),
            emphasis: page_text("emphasis"),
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
        let (ui, mut page, code) = (keys("ui(\""), keys("page(\""), keys("code(\""));
        page.extend(keys("page_text(\""));
        page.extend(["h1", "h2", "h3", "h4", "h5", "h6"]);
        assert!(ui.len() >= 15 && page.len() > 10 && code.len() > 15, "{} {} {}", ui.len(), page.len(), code.len());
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

    #[test]
    fn adjusted_themes_meet_wcag_aa_contrast() {
        let complete: Vec<_> = all().iter().filter(|t| t.is_complete()).collect();
        assert_eq!(complete.len(), 33);
        for theme in complete {
            let bg = theme.ui("background");
            let sidebar = bg.blend(theme.ui("sidebar"));
            let popover = bg.blend(theme.ui("float"));
            let primary = theme.ui("primary");
            let muted_bg = bg.blend(readable(theme.ui("text"), bg).opacity(0.06));
            let muted = readable_on_both(theme.ui("muted"), muted_bg, sidebar);
            for (label, fg, surface) in [
                ("ui.text", readable(theme.ui("text"), bg), bg),
                ("ui.strong", readable(theme.ui("strong_text"), bg), bg),
                ("ui.muted/bg", muted, bg),
                ("ui.muted/sidebar", muted, sidebar),
                ("ui.sidebar_text", readable(theme.ui("sidebar_text"), sidebar), sidebar),
                ("ui.primary_text", readable(theme.ui("primary_text"), primary), primary),
                ("ui.accent", readable(theme.ui("accent"), bg), bg),
                ("ui.popover_text", readable(popover.blend(theme.ui("strong_text")), popover), popover),
            ] {
                let ratio = contrast_ratio(fg, surface);
                assert!(ratio >= MIN_TEXT_CONTRAST - 0.01, "{}: {label} = {ratio:.2}", theme.id);
            }
            let doc_bg = theme.document("background");
            for key in ["text", "muted", "link", "quote", "strong", "emphasis", "h1", "h2", "h3", "h4", "h5", "h6"] {
                let fg = readable(theme.document(key), doc_bg);
                let ratio = contrast_ratio(fg, doc_bg);
                assert!(ratio >= MIN_TEXT_CONTRAST - 0.01, "{}: doc.{key} = {ratio:.2}", theme.id);
            }
        }
    }
}

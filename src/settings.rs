//! What the person chose. Kept in `settings.json` in the profile folder.
use crate::export;
use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Typography {
    pub font: String,
    pub size: f32,
    pub line_height: f32,
    /// Space between paragraphs, in multiples of the text size.
    pub paragraph: f32,
    pub margin: f32,
    pub width: f32,
    pub code_size: f32,
}

impl Default for Typography {
    fn default() -> Self {
        typography("Open Sans", 16., 1.6, 0.5, 50., 750., 14.)
    }
}

fn typography(
    font: &str,
    size: f32,
    line_height: f32,
    paragraph: f32,
    margin: f32,
    width: f32,
    code_size: f32,
) -> Typography {
    Typography {
        font: font.into(),
        size,
        line_height,
        paragraph,
        margin,
        width,
        code_size,
    }
}

/// The reading presets of Markdown Core 1.3.0 (`readingPresets.ts`), with the same values.
pub fn presets() -> [(&'static str, Typography); 4] {
    [
        (
            "readingPreset.comfortable",
            typography("Open Sans", 17., 1.7, 0.8, 50., 760., 15.),
        ),
        (
            "readingPreset.compact",
            typography("Open Sans", 14., 1.4, 0.3, 32., 1000., 13.),
        ),
        (
            "readingPreset.extended",
            typography("Georgia", 19., 1.8, 1.1, 64., 640., 16.),
        ),
        (
            "readingPreset.technical",
            typography("Open Sans", 15., 1.5, 0.6, 40., 960., 14.),
        ),
    ]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    #[default]
    Document,
    Wide,
    Technical,
    Focus,
}

pub const LAYOUTS: [(Layout, &str); 4] = [
    (Layout::Document, "documentLayout.document"),
    (Layout::Wide, "documentLayout.wide"),
    (Layout::Technical, "documentLayout.technical"),
    (Layout::Focus, "documentLayout.focus"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Files,
    #[default]
    Contents,
    Search,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None` follows Windows.
    pub language: Option<String>,
    pub follow_system: bool,
    pub dark: bool,
    pub light_theme: String,
    pub dark_theme: String,
    /// `None` uses the interface theme.
    pub document_theme: Option<String>,
    /// `None` uses the document theme.
    pub code_theme: Option<String>,
    pub typography: Typography,
    /// The person's own values, kept while a preset is in use.
    pub custom: Option<Typography>,
    pub layout: Layout,
    pub line_guides: bool,
    pub line_numbers: bool,
    pub wrap: bool,
    pub outline: bool,
    pub panel: bool,
    pub outline_width: f32,
    /// Percent of the size Windows asks for, for the whole interface.
    pub scale: u32,
    pub auto_save: bool,
    /// Seconds to wait after the last edit before auto-saving.
    pub auto_save_delay: u32,
    /// Open `.log` files directly in Log Analysis mode.
    pub auto_log_analysis: bool,
    /// Automatically close brackets and quotes when typing in visual Editing mode.
    pub auto_pairs: bool,
    /// Offer `/` and `@` quick-insert menus while typing in visual Editing mode.
    pub quick_insert: bool,
    /// Show the pictures of web addresses. Off, like everything that uses the network.
    pub remote_images: bool,
    pub plantuml_online: bool,
    pub plantuml_server: String,
    pub spelling: bool,
    /// A language of Windows, such as `pt-BR`; `None` follows Windows.
    pub spelling_language: Option<String>,
    /// Mistakes keep their suggestions, without the line under them.
    pub spelling_hidden: bool,
    /// Words the person taught. Never written to the dictionary of Windows.
    pub words: Vec<String>,
    /// What the left panel shows.
    pub side: Side,
    pub sort_by_name: bool,
    pub export: export::Options,
    pub recent: Vec<PathBuf>,
    /// Look for a new version about once a day.
    pub automatic_updates: bool,
    /// Seconds since 1970 of the last answer; 0 is never.
    pub updates_checked: u64,
    /// The version whose notice was closed.
    pub update_dismissed: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: None,
            follow_system: true,
            dark: false,
            light_theme: "light".into(),
            dark_theme: "dark".into(),
            document_theme: None,
            code_theme: None,
            typography: Typography::default(),
            custom: None,
            layout: Layout::Document,
            line_guides: false,
            line_numbers: true,
            wrap: true,
            outline: true,
            panel: false,
            outline_width: 260.,
            scale: 100,
            auto_save: false,
            auto_save_delay: 5,
            auto_log_analysis: true,
            auto_pairs: true,
            quick_insert: true,
            remote_images: false,
            plantuml_online: false,
            plantuml_server: crate::net::PLANTUML_SERVER.into(),
            spelling: false,
            spelling_language: None,
            spelling_hidden: false,
            words: Vec::new(),
            side: Side::Contents,
            sort_by_name: false,
            export: export::Options::default(),
            recent: Vec::new(),
            automatic_updates: false,
            updates_checked: 0,
            update_dismissed: None,
        }
    }
}

const RECENT: usize = 15;

impl Settings {
    pub fn language(&self) -> Language {
        crate::i18n::choose(self.language.as_deref())
    }

    /// The preset with exactly the current values; `None` means they are the person's own.
    pub fn preset(&self) -> Option<&'static str> {
        let mut presets = presets().into_iter();
        presets
            .find(|(_, values)| *values == self.typography)
            .map(|(name, _)| name)
    }

    /// `None` brings back the person's own values.
    pub fn use_preset(&mut self, name: Option<&str>) {
        if self.preset().is_none() {
            self.custom = Some(self.typography.clone());
        }
        let preset = presets().into_iter().find(|(own, _)| Some(*own) == name);
        self.typography = match preset {
            Some((_, values)) => values,
            None => self.custom.clone().unwrap_or_default(),
        };
    }

    /// Keeps hand-edited or damaged values within what the interface offers.
    pub fn sane(mut self) -> Self {
        let within = |value: f32, low: f32, high: f32, default: f32| {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                default
            }
        };
        let own = Typography::default();
        for values in std::iter::once(&mut self.typography).chain(self.custom.as_mut()) {
            values.size = within(values.size, 12., 32., own.size);
            values.line_height = within(values.line_height, 1.2, 2.4, own.line_height);
            values.paragraph = within(values.paragraph, 0., 3., own.paragraph);
            values.margin = within(values.margin, 0., 200., own.margin);
            values.width = within(values.width, 480., 1600., own.width);
            values.code_size = within(values.code_size, 12., 28., own.code_size);
        }
        self.outline_width = within(self.outline_width, 180., 480., 260.);
        self.scale = self.sane_scale();
        self.auto_save_delay = self.auto_save_delay.clamp(1, 120);
        self.export = self.export.sane();
        if crate::net::valid_server(&self.plantuml_server).is_none() {
            self.plantuml_server = crate::net::PLANTUML_SERVER.into();
        }
        self
    }

    pub fn remember(&mut self, path: PathBuf) {
        self.recent.retain(|old| *old != path);
        self.recent.insert(0, path);
        self.recent.truncate(RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_keep_the_persons_own_values() {
        let mut settings = Settings::default();
        assert_eq!(settings.preset(), None);
        settings.typography.size = 18.;
        settings.use_preset(Some("readingPreset.compact"));
        assert_eq!(settings.preset(), Some("readingPreset.compact"));
        settings.use_preset(Some("readingPreset.extended"));
        settings.use_preset(None);
        assert_eq!(settings.typography.size, 18.);
    }

    #[test]
    fn unknown_missing_and_wild_values_are_survived() {
        let text = r#"{"typography":{"size":9000},"later":1,"outline_width":-3}"#;
        let settings = serde_json::from_str::<Settings>(text).unwrap().sane();
        assert_eq!(
            (settings.typography.size, settings.outline_width),
            (32., 180.)
        );
        assert_eq!(settings.typography.line_height, 1.6);
    }
}

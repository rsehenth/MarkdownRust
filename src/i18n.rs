//! Interface texts. `assets/locales/{en,pt,es}.json` come from Markdown Core 1.3.0 unchanged;
//! `es-own.json` has the Spanish of what is still in English there, and `app.json` holds the texts that only this application has, in the same three languages.
use gpui::SharedString;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Portuguese,
    Spanish,
}

pub const LANGUAGES: [(Language, &str, &str); 3] = [
    (Language::English, "en", "English"),
    (Language::Portuguese, "pt", "Português (Brasil)"),
    (Language::Spanish, "es", "Español"),
];

type Texts = HashMap<String, String>;

fn flatten(prefix: &str, value: &Value, texts: &mut Texts) {
    match value {
        Value::Object(entries) => {
            for (key, value) in entries {
                let dot = if prefix.is_empty() { "" } else { "." };
                flatten(&format!("{prefix}{dot}{key}"), value, texts);
            }
        }
        Value::String(text) => {
            texts.insert(prefix.to_owned(), text.clone());
        }
        _ => {}
    }
}

fn load(language: Language) -> Texts {
    let shared = match language {
        Language::English => include_str!("../assets/locales/en.json"),
        Language::Portuguese => include_str!("../assets/locales/pt.json"),
        Language::Spanish => include_str!("../assets/locales/es.json"),
    };
    let own: Value = serde_json::from_str(include_str!("../assets/locales/app.json"))
        .unwrap_or_else(|error| panic!("app.json: {error}"));
    let mut texts = Texts::new();
    if let Ok(shared) = serde_json::from_str(shared) {
        flatten("", &shared, &mut texts);
        // There the program speaks of itself.
        texts.values_mut().for_each(|text| *text = text.replace("Markdown Core", "Markdown Rust"));
    }
    if language == Language::Spanish
        && let Ok(own) = serde_json::from_str(include_str!("../assets/locales/es-own.json"))
    {
        flatten("", &own, &mut texts);
    }
    let code = LANGUAGES[language as usize].1;
    for (key, values) in own.as_object().into_iter().flatten() {
        flatten(&format!("app.{key}"), &values[code], &mut texts);
    }
    texts
}

static CURRENT: LazyLock<RwLock<Texts>> = LazyLock::new(|| RwLock::new(load(Language::English)));

/// The language with this code, or the one of Windows, or English.
pub fn choose(code: Option<&str>) -> Language {
    let system = || sys_locale::get_locale().unwrap_or_default();
    let code = code.map_or_else(system, str::to_owned);
    let found = LANGUAGES.iter().find(|(_, own, _)| code.starts_with(own));
    found.map_or(Language::English, |(language, ..)| *language)
}

pub fn set(language: Language) {
    if let Ok(mut texts) = CURRENT.write() {
        *texts = load(language);
    }
}

pub fn t(key: &str) -> SharedString {
    let texts = CURRENT.read().ok();
    let text = texts.as_ref().and_then(|texts| texts.get(key));
    // Windows menus of 1.3.0 mark the access key with `&`.
    text.map_or(key.to_owned(), |text| text.replace('&', ""))
        .into()
}

/// `t` with `{name}` replaced by its value.
pub fn tf(key: &str, values: &[(&str, &str)]) -> SharedString {
    let mut text = t(key).to_string();
    for (name, value) in values {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key written in the source exists in the three languages.
    #[test]
    fn every_text_is_translated() {
        let mut keys = Vec::new();
        for file in std::fs::read_dir("src").unwrap() {
            let source = std::fs::read_to_string(file.unwrap().path()).unwrap();
            let source = source.split("#[cfg(test)]").next().unwrap().to_owned();
            // Keys are the only strings with this form: `group.name`, inside quotes.
            for piece in source.split('"').skip(1).step_by(2) {
                let group = piece.split('.').next().unwrap_or_default();
                let groups = [
                    "app",
                    "menu",
                    "toolbar",
                    "statusBar",
                    "formatPanel",
                    "readingPreset",
                    "documentLayout",
                    "focusReading",
                    "sideBar",
                    "titleBar",
                    "recent",
                    "dialog",
                    "search",
                    "navigation",
                    "preferences",
                    "welcome",
                ];
                if piece.contains('.')
                    && groups.contains(&group)
                    && !piece.contains(['{', ' ', '/'])
                {
                    keys.push(piece.to_owned());
                }
            }
        }
        assert!(keys.len() > 80, "{} keys", keys.len());
        for (language, code, _) in LANGUAGES {
            let texts = load(language);
            let missing: Vec<_> = keys
                .iter()
                .filter(|key| !texts.contains_key(*key))
                .collect();
            assert!(missing.is_empty(), "{code}: {missing:?}");
        }
    }

    /// `t` leaves `{name}` as it is, so a text with a place for a value needs `tf`.
    #[test]
    fn no_text_is_shown_with_an_empty_place() {
        let texts = load(Language::English);
        for file in std::fs::read_dir("src").unwrap() {
            let path = file.unwrap().path();
            let source = std::fs::read_to_string(&path).unwrap();
            for call in source.split("#[cfg(test)]").next().unwrap().split(" t(\"").chain(source.split("(t(\"")).skip(1) {
                let key = call.split('"').next().unwrap_or_default();
                let text = texts.get(key).map_or("", |text| text);
                assert!(!text.contains('{'), "{}: {key} is {text}", path.display());
            }
        }
    }

    #[test]
    fn the_system_language_or_english_is_used() {
        assert_eq!(choose(Some("pt-BR")), Language::Portuguese);
        assert_eq!(choose(Some("es-MX")), Language::Spanish);
        assert_eq!(choose(Some("ja")), Language::English);
    }
}

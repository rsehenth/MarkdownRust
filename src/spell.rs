//! Spelling, by the checker that comes with Windows. Its dictionary is only read: the words the
//! person teaches stay in the settings of this program.
use crate::export::SYNTAX;
use crate::settings::Settings;
use crate::workspace::{Body, Workspace};
use futures::channel::oneshot;
use gpui::Context;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{LazyLock, OnceLock};
use windows::Win32::Globalization::*;
use windows::Win32::System::Com::*;
use windows::core::{HSTRING, PWSTR, Result};
use zorite_editor::Diagnostic;

/// Checked pieces of text kept by language, so an edit only checks its own paragraph.
const KEPT: usize = 20_000;
const SUGGESTIONS: usize = 6;

fn text_of(text: PWSTR) -> String {
    let copy = unsafe { text.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(text.0.cast())) };
    copy
}

fn strings(list: &IEnumString) -> Vec<String> {
    let mut found = Vec::new();
    loop {
        let mut next = [PWSTR::null()];
        let mut count = 0;
        let done = unsafe { list.Next(&mut next, Some(&mut count)) };
        if done.is_err() || count == 0 {
            return found;
        }
        found.push(text_of(next[0]));
    }
}

fn factory() -> Result<ISpellCheckerFactory> {
    unsafe { CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER) }
}

/// The languages Windows can check here. Call it on a thread that uses COM.
pub fn languages() -> &'static [String] {
    static LIST: OnceLock<Vec<String>> = OnceLock::new();
    LIST.get_or_init(|| {
        let list = factory().and_then(|factory| unsafe { factory.SupportedLanguages() });
        let mut list = list.map(|list| strings(&list)).unwrap_or_default();
        list.sort();
        list
    })
}

/// The chosen language when Windows has it, or the one of Windows, or a relative of it.
pub fn language(settings: &Settings) -> Option<String> {
    pick(settings.spelling_language.as_deref(), sys_locale::get_locale().as_deref(), languages())
}

fn pick(chosen: Option<&str>, system: Option<&str>, known: &[String]) -> Option<String> {
    let exact = |tag: &str| known.iter().find(|own| own.eq_ignore_ascii_case(tag)).cloned();
    let family = |tag: &str| tag.split('-').next().unwrap_or_default().to_lowercase();
    match chosen {
        Some(tag) => exact(tag),
        None => {
            let tag = system?;
            exact(tag).or_else(|| known.iter().find(|own| family(own) == family(tag)).cloned())
        }
    }
}

struct Checker {
    windows: ISpellChecker,
    known: HashMap<String, Vec<Range<usize>>>,
}

thread_local! {
    static CHECKERS: RefCell<HashMap<String, Checker>> = RefCell::default();
}

fn with_checker<T>(language: &str, work: impl FnOnce(&mut Checker) -> T) -> Option<T> {
    CHECKERS.with_borrow_mut(|checkers| {
        if !checkers.contains_key(language) {
            let windows = unsafe { factory().ok()?.CreateSpellChecker(&HSTRING::from(language)).ok()? };
            checkers.insert(language.to_owned(), Checker { windows, known: HashMap::new() });
        }
        checkers.get_mut(language).map(work)
    })
}

impl Checker {
    /// The mistakes in `text`, as byte ranges of it.
    fn check(&mut self, text: &str) -> &[Range<usize>] {
        if self.known.len() > KEPT {
            self.known.clear();
        }
        if !self.known.contains_key(text) {
            let found = self.ask(text).unwrap_or_default();
            self.known.insert(text.to_owned(), found);
        }
        &self.known[text]
    }

    fn ask(&self, text: &str) -> Result<Vec<Range<usize>>> {
        // Windows counts in UTF-16; `places[unit]` is the byte where that unit starts.
        let mut places = Vec::with_capacity(text.len() + 1);
        for (at, c) in text.char_indices() {
            places.extend(std::iter::repeat_n(at, c.len_utf16()));
        }
        places.push(text.len());
        let mut found = Vec::new();
        unsafe {
            let errors = self.windows.Check(&HSTRING::from(text))?;
            loop {
                let mut next = None;
                let _ = errors.Next(&mut next);
                let Some(error) = next else {
                    return Ok(found);
                };
                let action = error.CorrectiveAction()?;
                if action != CORRECTIVE_ACTION_GET_SUGGESTIONS && action != CORRECTIVE_ACTION_REPLACE {
                    continue;
                }
                let start = error.StartIndex()? as usize;
                let end = start + error.Length()? as usize;
                if let (Some(start), Some(end)) = (places.get(start), places.get(end)) {
                    found.push(*start..*end);
                }
            }
        }
    }
}

/// Corrections for a word, the likely ones first. Quick enough for a right click.
pub fn suggest(language: &str, word: &str) -> Vec<String> {
    let list = with_checker(language, |checker| unsafe {
        checker.windows.Suggest(&HSTRING::from(word)).map(|list| strings(&list))
    });
    let mut list = list.and_then(Result::ok).unwrap_or_default();
    // For a correct word Windows answers with the word.
    list.retain(|own| own != word);
    list.truncate(SUGGESTIONS);
    list
}

/// Where the document has words of a person: no code, formulas, HTML, addresses or properties.
fn prose(text: &str) -> Vec<Range<usize>> {
    let mut list: Vec<Range<usize>> = Vec::new();
    let mut skip = 0;
    for (event, range) in Parser::new_ext(text, SYNTAX).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::MetadataBlock(_) | Tag::HtmlBlock) => skip += 1,
            Event::End(TagEnd::CodeBlock | TagEnd::MetadataBlock(_) | TagEnd::HtmlBlock) => skip -= 1,
            Event::Text(_) if skip == 0 => match list.last_mut() {
                // An apostrophe or a bracket ends an event, but not a word.
                Some(last) if last.end == range.start => last.end = range.end,
                _ => list.push(range),
            },
            _ => {}
        }
    }
    list
}

/// Addresses, paths and names with symbols are not words.
fn is_word(text: &str, range: &Range<usize>) -> bool {
    let start = text[..range.start].rfind(char::is_whitespace).map_or(0, |at| at + 1);
    let end = text[range.end..].find(char::is_whitespace).map_or(text.len(), |at| range.end + at);
    let start = text.ceil_char_boundary(start);
    let whole = &text[start.min(range.start)..end];
    let word = &text[range.clone()];
    !whole.contains(['@', '\\', '_', '/', '#']) && !whole.starts_with("www.") && !word.contains(|c: char| c.is_ascii_digit())
}

struct Task {
    text: String,
    language: String,
    words: HashSet<String>,
    number: u64,
    done: oneshot::Sender<Vec<Range<usize>>>,
}

/// The newest question; older ones stop.
static NEWEST: AtomicU64 = AtomicU64::new(0);

fn check(task: Task) {
    let mistakes = with_checker(&task.language, |checker| {
        let mut mistakes = Vec::new();
        for range in prose(&task.text) {
            if NEWEST.load(Ordering::Relaxed) != task.number {
                return None;
            }
            let part = &task.text[range.clone()];
            for found in checker.check(part) {
                let known = || task.words.contains(&part[found.clone()].to_lowercase());
                if is_word(part, found) && !known() {
                    mistakes.push(range.start + found.start..range.start + found.end);
                }
            }
        }
        Some(mistakes)
    });
    if let Some(Some(mistakes)) = mistakes {
        let _ = task.done.send(mistakes);
    }
}

/// One thread keeps the checker and what it already answered.
static WORKER: LazyLock<Sender<Task>> = LazyLock::new(|| {
    let (sender, tasks) = channel::<Task>();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        tasks.into_iter().for_each(check);
    });
    sender
});

impl Workspace {
    /// Marks the mistakes of the shown document, or takes the marks away when spelling is off.
    pub fn spell(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tab() else {
            return;
        };
        let Body::Live(editor) = &tab.body else {
            return;
        };
        let language = self.settings.spelling.then(|| language(&self.settings)).flatten();
        let Some(language) = language else {
            NEWEST.fetch_add(1, Ordering::Relaxed);
            return editor.update(cx, |editor, cx| editor.set_diagnostics(Vec::new(), cx));
        };
        let (done, answer) = oneshot::channel();
        let number = NEWEST.fetch_add(1, Ordering::Relaxed) + 1;
        let words = self.settings.words.iter().map(|word| word.to_lowercase()).collect();
        let task = Task { text: tab.text(cx), language, words, number, done };
        let (id, revision) = (tab.id, tab.revision);
        let _ = WORKER.send(task);
        cx.spawn(async move |this, cx| {
            let Ok(mistakes) = answer.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                let tab = this.position(id).map(|index| &this.tabs[index]);
                let Some(tab) = tab.filter(|tab| tab.revision == revision) else {
                    return;
                };
                if let Body::Live(editor) = &tab.body {
                    let mistakes = mistakes.into_iter().map(|range| Diagnostic { range }).collect();
                    editor.update(cx, |editor, cx| editor.set_diagnostics(mistakes, cx));
                }
            });
        })
        .detach();
    }

    /// Accepts a word from now on.
    pub fn teach(&mut self, word: String, cx: &mut Context<Self>) {
        let known = self.settings.words.iter().any(|own| own.to_lowercase() == word.to_lowercase());
        if !known && !word.trim().is_empty() {
            self.settings.words.push(word);
            self.settings.words.sort_by_key(|word| word.to_lowercase());
            self.save_settings(cx);
        }
        self.spell(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_words_of_the_text_are_checked() {
        let text = "---\nzz: qq\n---\n# Ab `cd` [ef](gh.md)\n\n```\nij\n```\n\nkl's $mn$ <b>op</b>\n\n<div>qr</div>\n";
        let parts = prose(text).into_iter().map(|range| &text[range]);
        let found: Vec<_> = parts.filter(|part| !part.trim().is_empty()).collect();
        assert_eq!(found, ["Ab ", "ef", "kl's ", "op"]);
        let word = |text: &str, part: &str| {
            let at = text.find(part).unwrap();
            is_word(text, &(at..at + part.len()))
        };
        assert!(word("água qeu é", "qeu"));
        assert!(!word("see http://exmple.com now", "exmple") && !word("a_qeu", "qeu") && !word("ab1", "ab1"));
    }

    #[test]
    fn the_language_is_the_chosen_one_or_a_relative_of_the_system() {
        let known = ["en-GB", "en-US", "pt-BR"].map(String::from);
        assert_eq!(pick(Some("pt-br"), None, &known).as_deref(), Some("pt-BR"));
        assert_eq!(pick(Some("fr-FR"), Some("en-US"), &known), None);
        assert_eq!(pick(None, Some("pt-PT"), &known).as_deref(), Some("pt-BR"));
        assert_eq!(pick(None, Some("ja-JP"), &known), None);
    }

    #[test]
    fn windows_finds_a_mistake_after_wide_characters() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let Some(language) = languages().iter().find(|language| language.starts_with("en")) else {
            return eprintln!("not checked: Windows has no English here");
        };
        let text = "Água 😀 the gardn grows";
        let found = with_checker(language, |checker| checker.check(text).to_vec()).unwrap();
        let words: Vec<_> = found.iter().map(|range| &text[range.clone()]).collect();
        assert!(words.contains(&"gardn"), "{words:?}");
        assert!(suggest(language, "gardn").iter().any(|word| word == "garden"));
    }
}

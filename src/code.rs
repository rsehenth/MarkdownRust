//! Colors for the code blocks of the visual editor, computed outside the interface thread.
use gpui::{App, AsyncApp, HighlightStyle, WeakEntity};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures::lock::Mutex;
use syntect::parsing::{ParseState, ScopeStack, SyntaxSet};
use zorite_editor::EditorState;

use crate::theme::Look;

/// Loaded for the first code block, in the background, and released when no block needed it for a
/// while. The lock also keeps it to one block at a time: every thread that uses a grammar gives its
/// regular expressions another set of caches, which took 80 MiB in a document with 99 blocks.
static SYNTAXES: Mutex<Option<SyntaxSet>> = Mutex::new(None);
static USES: AtomicUsize = AtomicUsize::new(0);
const IDLE: Duration = Duration::from_secs(20);

async fn color(language: String, text: String) -> Tokens {
    let mut set = SYNTAXES.lock().await;
    let set = set.get_or_insert_with(two_face::syntax::extra_newlines);
    tokens(set, &language, &text)
}

/// Offered in the language menu of a code block.
pub const LANGUAGES: [&str; 26] = [
    "bash",
    "batch",
    "c",
    "cpp",
    "csharp",
    "css",
    "diff",
    "go",
    "html",
    "ini",
    "java",
    "javascript",
    "json",
    "markdown",
    "mermaid",
    "php",
    "powershell",
    "python",
    "ruby",
    "rust",
    "sql",
    "toml",
    "typescript",
    "vb",
    "xml",
    "yaml",
];

/// Scopes from the most to the least specific, and the theme color of each.
const KINDS: [(&str, &str); 30] = [
    ("comment", "comment"),
    ("constant.character.escape", "constant"),
    ("constant.numeric", "number"),
    ("constant", "constant"),
    ("string", "string"),
    ("entity.name.tag", "tag"),
    ("entity.other.attribute-name", "attribute"),
    ("entity.name.function", "function"),
    ("support.function", "function"),
    ("variable.function", "function"),
    ("entity.name", "type"),
    ("entity.other.inherited-class", "type"),
    ("support.type.property-name", "property"),
    ("support.type", "type"),
    ("support.class", "type"),
    ("storage.type.function", "keyword"),
    ("storage", "keyword"),
    ("keyword.operator", "operator"),
    ("keyword", "keyword"),
    ("variable.language", "variable"),
    ("variable.parameter", "variable"),
    ("variable.other.member", "property"),
    ("meta.mapping.key", "property"),
    ("punctuation", "punctuation"),
    ("markup.inserted", "string"),
    ("markup.deleted", "tag"),
    ("markup.heading", "keyword"),
    ("markup.changed", "attribute"),
    ("support", "function"),
    ("invalid", "tag"),
];

type Tokens = Vec<(Range<usize>, &'static str)>;

fn language_name(name: &str) -> &str {
    // The first word is the language; the rest are options of the block.
    let name = name.split([' ', ',', '{']).next().unwrap_or(name);
    match name.to_lowercase().as_str() {
        "shell" | "sh" | "console" => "bash",
        "batch" | "cmd" => "bat",
        "csharp" | "c#" => "cs",
        "ps" | "ps1" | "pwsh" => "powershell",
        "vb" | "vbs" | "vbscript" => "vb",
        "conf" | "cfg" => "ini",
        _ => name,
    }
}

fn tokens(set: &SyntaxSet, language: &str, text: &str) -> Tokens {
    let name = language_name(language);
    let Some(syntax) = set.find_syntax_by_token(name) else {
        return Vec::new();
    };
    let kinds: Vec<_> = KINDS
        .iter()
        .filter_map(|(scope, kind)| Some((syntect::parsing::Scope::new(scope).ok()?, *kind)))
        .collect();
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut tokens = Tokens::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let Ok(parsed) = state.parse_line(line, set) else {
            break;
        };
        let mut position = 0;
        let changes = parsed.iter().map(|(at, op)| (*at, Some(op)));
        for (at, op) in changes.chain([(line.len(), None)]) {
            if at > position {
                // The innermost scope that has a color.
                let scopes = stack.as_slice().iter().rev();
                let kind = scopes
                    .filter_map(|scope| kinds.iter().find(|(own, _)| own.is_prefix_of(*scope)))
                    .next();
                if let Some((_, kind)) = kind {
                    match tokens.last_mut() {
                        Some((last, old)) if last.end == start + position && old == kind => {
                            last.end = start + at;
                        }
                        _ => tokens.push((start + position..start + at, kind)),
                    }
                }
                position = at;
            }
            if let Some(op) = op {
                let _ = stack.apply(op);
            }
        }
        start += line.len();
    }
    tokens
}

struct Block {
    language: String,
    text: String,
    /// `None` while a background task works on it.
    tokens: Option<Rc<Tokens>>,
}

/// While new colors are computed, those of the same block before the last edit still fit
/// everything outside the edited part.
fn adjusted(old: &Block, text: &str) -> Option<Tokens> {
    let tokens = old.tokens.as_ref()?;
    let same = |a: &mut dyn Iterator<Item = (u8, u8)>| a.take_while(|(a, b)| a == b).count();
    let head = same(&mut old.text.bytes().zip(text.bytes()));
    let room = old.text.len().min(text.len()) - head;
    let tail = same(&mut old.text.bytes().rev().zip(text.bytes().rev())).min(room);
    if head + tail < text.len() / 2 {
        return None;
    }
    let (old_end, new_end) = (old.text.len() - tail, text.len() - tail);
    let moved = |(range, kind): &(Range<usize>, &'static str)| {
        if range.end <= head {
            return Some((range.clone(), *kind));
        }
        let start = range.start.checked_sub(old_end)?;
        Some((new_end + start..new_end + range.end - old_end, *kind))
    };
    Some(tokens.iter().filter_map(moved).collect())
}

/// Blocks kept per document. shortcut: cleared as a whole; keep the visible ones if a document
/// with more code blocks than this ever flickers.
const KEPT: usize = 400;
/// Larger blocks stay in one color.
const LARGEST: usize = 512 * 1024;

pub fn install(editor: &mut EditorState, look: Look, cx: &mut gpui::Context<EditorState>) {
    let blocks: Rc<RefCell<Vec<Block>>> = Rc::default();
    let (weak, app): (WeakEntity<EditorState>, AsyncApp) = (cx.weak_entity(), cx.to_async());
    let style = move |tokens: &Tokens| {
        let color = |kind| Some(look.code.code(kind));
        let style = |kind| HighlightStyle {
            color: color(kind),
            ..Default::default()
        };
        tokens
            .iter()
            .map(|(range, kind)| (range.clone(), style(kind)))
            .collect::<Vec<_>>()
    };
    editor.set_code_languages(LANGUAGES.map(Into::into).to_vec());
    editor.set_code_highlighter(move |language, text| {
        if text.len() > LARGEST {
            return Vec::new();
        }
        let mut kept = blocks.borrow_mut();
        let known = kept
            .iter()
            .find(|b| b.text == text && b.language == language);
        let mut fallback = Vec::new();
        if known.is_none_or(|block| block.tokens.is_none()) {
            let mut before = kept.iter().rev().filter(|b| b.language == language);
            fallback = before.find_map(|b| adjusted(b, text)).unwrap_or_default();
        }
        if let Some(block) = known {
            return block
                .tokens
                .as_ref()
                .map_or_else(|| style(&fallback), |t| style(t));
        }
        if kept.len() >= KEPT {
            kept.clear();
        }
        let (language, text) = (language.to_owned(), text.to_owned());
        kept.push(Block {
            language: language.clone(),
            text: text.clone(),
            tokens: None,
        });
        let blocks = blocks.clone();
        let weak = weak.clone();
        let use_number = USES.fetch_add(1, Ordering::Relaxed) + 1;
        let work = app
            .background_executor()
            .spawn(color(language.clone(), text.clone()));
        app.spawn(async move |cx| {
            let tokens = Rc::new(work.await);
            if let Some(b) = blocks
                .borrow_mut()
                .iter_mut()
                .find(|b| b.text == text && b.language == language)
            {
                b.tokens = Some(tokens);
            }
            cx.update(|cx: &mut App| {
                let _ = weak.update(cx, |_, cx| cx.notify());
            });
            cx.background_executor().timer(IDLE).await;
            if USES.load(Ordering::Relaxed) == use_number {
                *SYNTAXES.lock().await = None;
            }
        })
        .detach();
        style(&fallback)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offered_languages_have_colors() {
        let set = two_face::syntax::extra_newlines();
        let unknown = LANGUAGES.into_iter().filter(|language| {
            // Mermaid is drawn, not colored.
            // shortcut: PowerShell has a grammar only for the C engine Oniguruma and Visual Basic
            // has none, so both stay plain; add grammars of our own when their colors are needed.
            let name = language_name(language);
            !["mermaid", "powershell", "vb"].contains(language)
                && set.find_syntax_by_token(name).is_none()
        });
        assert_eq!(unknown.collect::<Vec<_>>(), [""; 0]);
        let text = "fn main() {\n    let x = \"é\"; // done\n}\n";
        let found = tokens(&set, "rust", text);
        let kind = |part: &str| {
            let at = text.find(part).unwrap();
            found
                .iter()
                .find(|(range, _)| range.contains(&at))
                .map(|(_, kind)| *kind)
        };
        assert_eq!(kind("fn"), Some("keyword"));
        assert_eq!(kind("é"), Some("string"));
        assert_eq!(kind("done"), Some("comment"));
        assert!(tokens(&set, "no such language", text).is_empty());
    }

    #[test]
    fn colors_follow_an_edit_until_the_new_ones_are_ready() {
        let text = "let a = 1;\nlet b = 2;\n";
        let block = Block {
            language: "rust".into(),
            text: text.into(),
            tokens: Some(Rc::new(vec![(0..3, "keyword"), (11..14, "keyword")])),
        };
        let edited = "let a = 1000;\nlet b = 2;\n";
        assert_eq!(
            adjusted(&block, edited).unwrap(),
            [(0..3, "keyword"), (14..17, "keyword")]
        );
        assert_eq!(adjusted(&block, "completely different text, longer"), None);
    }
}

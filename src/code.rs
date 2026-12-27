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

pub async fn color(language: String, text: String) -> Tokens {
    match language_name(&language) {
        "powershell" => return tokenize_powershell(&text),
        "vb" => return tokenize_vb(&text),
        _ => {}
    }
    let mut set = SYNTAXES.lock().await;
    let set = set.get_or_insert_with(two_face::syntax::extra_newlines);
    tokens(set, &language, &text)
}

/// Best-effort language detection for code blocks and source files without an explicit tag.
pub fn detect_language(text: &str) -> Option<&'static str> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let first = trimmed.lines().next().unwrap_or("");
    if first.starts_with("#!") {
        let lower = first.to_lowercase();
        if lower.contains("python") {
            return Some("python");
        }
        if lower.contains("node") || lower.contains("deno") || lower.contains("bun") {
            return Some("javascript");
        }
        if lower.contains("pwsh") || lower.contains("powershell") {
            return Some("powershell");
        }
        if lower.contains("ruby") {
            return Some("ruby");
        }
        if lower.contains("php") {
            return Some("php");
        }
        return Some("bash");
    }
    if ((trimmed.starts_with('{') && trimmed.ends_with('}'))
        || (trimmed.starts_with('[') && trimmed.ends_with(']')))
        && serde_json::from_str::<serde_json::Value>(trimmed).is_ok()
    {
        return Some("json");
    }
    let sample: String = trimmed.lines().take(60).collect::<Vec<_>>().join("\n");
    let lower = sample.to_lowercase();
    if sample.starts_with("<?xml") || sample.starts_with("<!DOCTYPE html") {
        return Some(if lower.contains("html") { "html" } else { "xml" });
    }
    if sample.starts_with("<?php") {
        return Some("php");
    }
    if sample.contains("```") || (sample.starts_with("# ") && sample.contains("\n## ")) {
        return Some("markdown");
    }
    let scores: [(&str, usize); 14] = [
        ("mermaid", count_any(&sample, &["flowchart ", "graph TD", "graph LR", "sequenceDiagram", "classDiagram", "stateDiagram", "erDiagram", "gantt"]) * 4),
        ("rust", count_any(&sample, &["fn main(", "fn ", "let mut ", "impl ", "use std::", "pub struct ", "pub fn ", "println!("]) * 2),
        ("python", count_any(&sample, &["def ", "import ", "from ", "elif ", "if __name__", "print(", "self."]) * 2),
        ("powershell", count_any(&lower, &["param(", "write-host", "get-childitem", "get-content", "set-item", "$env:", "foreach (", "-eq ", "-ne ", "<#"]) * 2),
        ("vb", count_any(&lower, &["end sub", "end function", "dim ", " as integer", " as string", " as boolean", "msgbox", "wscript.", "option explicit"]) * 2),
        ("typescript", count_any(&sample, &["interface ", "type ", ": string", ": number", ": boolean", "export const ", "import {"]) * 2),
        ("javascript", count_any(&sample, &["const ", "function ", "=>", "console.log", "module.exports", "document."]) * 2),
        ("go", count_any(&sample, &["package ", "func ", ":=", "fmt.Println", "defer "]) * 2),
        ("csharp", count_any(&sample, &["using System", "namespace ", "Console.WriteLine", "public class ", "async Task"]) * 2),
        ("sql", count_any(&lower, &["select ", " from ", " where ", "insert into ", "create table ", "join "]) * 2),
        ("html", count_any(&lower, &["<html", "<div", "<span", "<script", "<body", "<head", "</html>"]) * 2),
        ("xml", count_any(&sample, &["</", "/>", "xmlns="])),
        ("css", count_any(&sample, &["{", "}", "display:", "color:", "margin:", "padding:", "@media"])),
        ("toml", count_any(&sample, &["[package]", "[dependencies]", " = \"", " = true", " = false"])),
    ];
    let (best, score) = scores.into_iter().max_by_key(|(_, s)| *s)?;
    if score >= 3 {
        return Some(best);
    }
    None
}

fn count_any(haystack: &str, needles: &[&str]) -> usize {
    needles.iter().filter(|n| haystack.contains(**n)).count()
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

fn push_tok(tokens: &mut Tokens, range: Range<usize>, kind: &'static str) {
    if range.is_empty() {
        return;
    }
    match tokens.last_mut() {
        Some((last, old)) if last.end == range.start && *old == kind => last.end = range.end,
        _ => tokens.push((range, kind)),
    }
}

/// Lightweight zero-dependency tokenizer for PowerShell (`.ps1`, `pwsh`).
fn tokenize_powershell(text: &str) -> Tokens {
    const KEYWORDS: &[&str] = &[
        "begin", "break", "catch", "class", "continue", "data", "do", "dynamicparam", "else",
        "elseif", "end", "enum", "exit", "filter", "finally", "for", "foreach", "from", "function",
        "if", "in", "param", "process", "return", "switch", "throw", "trap", "try", "until",
        "using", "while", "workflow",
    ];
    const CONSTANTS: &[&str] = &["$true", "$false", "$null"];
    let bytes = text.as_bytes();
    let mut out = Tokens::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        // Block comment <# ... #>
        if b == b'<' && i + 1 < bytes.len() && bytes[i + 1] == b'#' {
            let start = i;
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'#' && bytes[i + 1] == b'>') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            push_tok(&mut out, start..i, "comment");
            continue;
        }
        // Line comment # ...
        if b == b'#' {
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            push_tok(&mut out, start..i, "comment");
            continue;
        }
        // Strings "..." and '...'
        if b == b'"' || b == b'\'' {
            let quote = b;
            let start = i;
            i += 1;
            while i < bytes.len() {
                if quote == b'"' && bytes[i] == b'`' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    if quote == b'\'' && i < bytes.len() && bytes[i] == b'\'' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            push_tok(&mut out, start..i, "string");
            continue;
        }
        // Variables $foo, $env:PATH
        if b == b'$' {
            let start = i;
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b':'))
            {
                i += 1;
            }
            let word = text[start..i].to_lowercase();
            let kind = if CONSTANTS.contains(&word.as_str()) {
                "constant"
            } else {
                "variable"
            };
            push_tok(&mut out, start..i, kind);
            continue;
        }
        // Numbers
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_hexdigit() || matches!(bytes[i], b'.' | b'x' | b'X' | b'_')) {
                i += 1;
            }
            push_tok(&mut out, start..i, "number");
            continue;
        }
        // Dash operators like -eq, -ne, -match, -and
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_alphabetic() {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            let op = text[start..i].to_lowercase();
            if matches!(
                op.as_str(),
                "-eq" | "-ne" | "-gt" | "-ge" | "-lt" | "-le" | "-like" | "-notlike" | "-match"
                    | "-notmatch" | "-contains" | "-notcontains" | "-in" | "-notin" | "-and"
                    | "-or" | "-not" | "-xor" | "-is" | "-isnot" | "-as" | "-replace" | "-split"
                    | "-join" | "-f"
            ) {
                push_tok(&mut out, start..i, "operator");
            } else {
                push_tok(&mut out, start..i, "attribute");
            }
            continue;
        }
        // [TypeName]
        if b == b'[' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_alphabetic() {
            let start = i;
            let mut j = i + 1;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || matches!(bytes[j], b'.' | b'_')) {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b']' {
                push_tok(&mut out, start + 1..j, "type");
                i = j + 1;
                continue;
            }
        }
        // Identifiers, keywords, and Cmdlet Verb-Noun
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'-')) {
                i += 1;
            }
            let word = &text[start..i];
            let lower = word.to_lowercase();
            if KEYWORDS.contains(&lower.as_str()) {
                push_tok(&mut out, start..i, "keyword");
            } else if word.contains('-') {
                push_tok(&mut out, start..i, "function");
            }
            continue;
        }
        // Next UTF-8 char
        let ch = text[i..].chars().next().unwrap();
        i += ch.len_utf8();
    }
    out
}

/// Lightweight zero-dependency tokenizer for Visual Basic / VBScript (`.vb`, `.vbs`).
fn tokenize_vb(text: &str) -> Tokens {
    const KEYWORDS: &[&str] = &[
        "addhandler", "and", "andalso", "as", "byref", "byval", "call", "case", "catch", "class",
        "const", "continue", "dim", "do", "each", "else", "elseif", "end", "enum", "event", "exit",
        "finally", "for", "friend", "function", "get", "goto", "handles", "if", "implements",
        "imports", "in", "inherits", "interface", "is", "isnot", "let", "loop", "mod", "module",
        "namespace", "new", "next", "not", "of", "on", "option", "or", "orelse", "overrides",
        "private", "property", "protected", "public", "readonly", "redim", "return", "select",
        "set", "shared", "static", "step", "structure", "sub", "then", "throw", "to", "try",
        "typeof", "until", "wend", "while", "with", "writeonly", "xor",
    ];
    const TYPES: &[&str] = &[
        "boolean", "byte", "char", "date", "decimal", "double", "integer", "long", "object",
        "sbyte", "short", "single", "string", "uinteger", "ulong", "ushort", "variant",
    ];
    const CONSTANTS: &[&str] = &["true", "false", "nothing", "me", "mybase", "myclass", "empty", "null"];
    let bytes = text.as_bytes();
    let mut out = Tokens::new();
    let mut i = 0;
    let mut line_start = true;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            line_start = true;
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Single-quote comment
        if b == b'\'' {
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            push_tok(&mut out, start..i, "comment");
            line_start = false;
            continue;
        }
        // String "..." with "" escape
        if b == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != b'\n' {
                if bytes[i] == b'"' {
                    i += 1;
                    if i < bytes.len() && bytes[i] == b'"' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            push_tok(&mut out, start..i, "string");
            line_start = false;
            continue;
        }
        // Numbers
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.') {
                i += 1;
            }
            push_tok(&mut out, start..i, "number");
            line_start = false;
            continue;
        }
        // Identifiers, Rem comments, keywords, types, constants
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let lower = text[start..i].to_lowercase();
            if line_start && lower == "rem" && (i == bytes.len() || bytes[i].is_ascii_whitespace()) {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                push_tok(&mut out, start..i, "comment");
                continue;
            }
            if KEYWORDS.contains(&lower.as_str()) {
                push_tok(&mut out, start..i, "keyword");
            } else if TYPES.contains(&lower.as_str()) {
                push_tok(&mut out, start..i, "type");
            } else if CONSTANTS.contains(&lower.as_str()) {
                push_tok(&mut out, start..i, "constant");
            }
            line_start = false;
            continue;
        }
        let ch = text[i..].chars().next().unwrap();
        i += ch.len_utf8();
        line_start = false;
    }
    out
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
        let detected = if language.trim().is_empty() {
            detect_language(text).unwrap_or("")
        } else {
            language
        };
        let mut kept = blocks.borrow_mut();
        let known = kept
            .iter()
            .find(|b| b.text == text && b.language == detected);
        let mut fallback = Vec::new();
        if known.is_none_or(|block| block.tokens.is_none()) {
            let mut before = kept.iter().rev().filter(|b| b.language == detected);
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
        let (language, text) = (detected.to_owned(), text.to_owned());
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
        // Native lightweight tokenizers for PowerShell and Visual Basic.
        let ps = "<# block #>\nparam($Name = \"world\")\nif ($Name -eq $null) { Write-Host $Name } # end\n";
        let ps_tokens = tokenize_powershell(ps);
        assert!(ps_tokens.iter().any(|(_, k)| *k == "comment"));
        assert!(ps_tokens.iter().any(|(_, k)| *k == "keyword"));
        assert!(ps_tokens.iter().any(|(_, k)| *k == "variable"));
        assert!(ps_tokens.iter().any(|(_, k)| *k == "function"));
        assert!(ps_tokens.iter().any(|(_, k)| *k == "string"));
        assert!(ps_tokens.iter().any(|(_, k)| *k == "operator"));
        assert!(ps_tokens.iter().any(|(_, k)| *k == "constant"));
        let vb = "Rem header\nSub Main()\n    Dim count As Integer = 42\n    ' greet\n    MsgBox \"hi\"\nEnd Sub\n";
        let vb_tokens = tokenize_vb(vb);
        assert!(vb_tokens.iter().any(|(_, k)| *k == "comment"));
        assert!(vb_tokens.iter().any(|(_, k)| *k == "keyword"));
        assert!(vb_tokens.iter().any(|(_, k)| *k == "type"));
        assert!(vb_tokens.iter().any(|(_, k)| *k == "number"));
        assert!(vb_tokens.iter().any(|(_, k)| *k == "string"));
    }

    #[test]
    fn detects_common_languages() {
        assert_eq!(detect_language("#!/usr/bin/env python3\nprint(1)"), Some("python"));
        assert_eq!(detect_language("{\"a\": 1, \"b\": true}"), Some("json"));
        assert_eq!(detect_language("fn main() {\n    let mut x = 1;\n    println!(\"{x}\");\n}"), Some("rust"));
        assert_eq!(detect_language("param($x)\nWrite-Host $x\nif ($x -eq $null) {}"), Some("powershell"));
        assert_eq!(detect_language("Sub Run()\n  Dim s As String\nEnd Sub"), Some("vb"));
        assert_eq!(detect_language("SELECT * FROM users WHERE id = 1"), Some("sql"));
        assert_eq!(detect_language("plain note with nothing special"), None);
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

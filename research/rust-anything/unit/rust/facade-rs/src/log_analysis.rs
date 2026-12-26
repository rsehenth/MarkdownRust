//! Read-only analysis of a log: the level of each line and the lines a filter keeps.
//! Port of Markdown Core's `logAnalysis.ts` and the log part of `semanticStatus.ts` (MIT).
//! Offsets are UTF-16 units and white space is JavaScript's, as in the original.
use regex::Regex;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;
use std::collections::HashSet;
use std::sync::LazyLock;

/// Most severe first. A level is an index here plus one; zero means none.
const LEVELS: [(&str, &str); 10] = [
    ("FATAL", "FATAL"),
    ("CRITICAL", "CRITICAL|CRÍTICO|CRÍTICA|CRITICO|CRITICA"),
    ("ERROR", "ERROR|ERR|SEVERE|ERRO"),
    (
        "FAIL",
        "FAIL|FAILED|FAILURE|FALHA|FALHOU|REPROVADO|REPROVADA",
    ),
    (
        "WARN",
        "WARN|WARNING|CAUTION|SKIP|SKIPPED|PENDING|AVISO|ALERTA|ATENÇÃO|ATENCAO|IGNORADO|IGNORADA|PENDENTE",
    ),
    (
        "SUCCESS",
        "SUCCESS|SUCCEEDED|SUCCESSFUL|OK|DONE|COMPLETED|SUCESSO|CONCLUÍDO|CONCLUÍDA|CONCLUIDO|CONCLUIDA",
    ),
    ("PASS", "PASS|PASSED|PASSOU|APROVADO|APROVADA"),
    ("INFO", "INFO|NOTICE|INFORMAÇÃO|INFORMACAO"),
    ("DEBUG", "DEBUG"),
    ("TRACE", "TRACE"),
];
const FATAL: u8 = 1;
const INFO: u8 = 8;

/// The members of JavaScript's `\s`.
const SPACE: &str = r"\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}";
const DATE: &str = "(?:[0-9]{4}[-/][0-9]{2}[-/][0-9]{2}|[0-9]{2}[/.][0-9]{2}[/.][0-9]{4})";
const TIME: &str = "[0-9]{2}:[0-9]{2}(?::[0-9]{2}(?:[.,][0-9]+)?)?(?:Z|[+-][0-9]{2}:?[0-9]{2})?";

fn compile(pattern: String) -> Regex {
    Regex::new(&pattern).expect("a constant pattern")
}

static TIMESTAMP: LazyLock<Regex> = LazyLock::new(|| {
    compile(format!(
        r"^[{SPACE}]*\[?(?:{DATE}(?:[T ]{TIME})?|(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) [ 0-9]?[0-9] {TIME}|{TIME})\]?"
    ))
});
static TRACE_LINE: LazyLock<Regex> = LazyLock::new(|| {
    compile(format!(
        r"^(?:[{SPACE}]|at |Caused by:|Suppressed:|Traceback(?-u:\b)|During handling |The above exception|\.\.\. |goroutine |panic:|[A-Za-z0-9_.$]*(?:Error|Exception)(?-u:\b))"
    ))
});
/// The original also looks ahead for the end of the word. What may follow here already implies it.
static LOG_LEVEL: LazyLock<Regex> = LazyLock::new(|| {
    let words = LEVELS.map(|(_, words)| words).join("|");
    compile(format!(
        r"(?i)^([ \t]*)(\[?(?:{DATE}(?:[T ]{TIME})?|{TIME})\]?[{SPACE}]+(?:(?:\[[^\]\n]{{1,60}}\]|-[{SPACE}]+[A-Za-z0-9_.$/]{{1,60}}[{SPACE}]+-|-)[{SPACE}]+){{0,3}}?)?(\[?)({words})(\]?)(?:[:{SPACE}]|$)"
    ))
});
static PAIR: LazyLock<Regex> = LazyLock::new(|| {
    compile(format!(
        r#"(?:^|[{SPACE}])(([A-Za-z_][A-Za-z0-9_.-]*)=("(?:[^"\\]|\\[^\n\r\x{{2028}}\x{{2029}}])*"|[^{SPACE}]*))"#
    ))
});
static PIPE_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    compile(format!(
        r"^[{SPACE}]*[\[\]A-Za-z0-9_.:-]{{0,60}}[{SPACE}]*$"
    ))
});

fn is_space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn units(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.encode_utf16().count()
    }
}

/// The byte position of a UTF-16 position.
fn byte_at(text: &str, wanted: usize) -> usize {
    let mut seen = 0;
    for (byte, c) in text.char_indices() {
        if seen >= wanted {
            return byte;
        }
        seen += c.len_utf16();
    }
    text.len()
}

fn level_of(word: &str) -> Option<u8> {
    let upper = word.to_uppercase();
    let found = LEVELS
        .iter()
        .position(|(_, words)| words.split('|').any(|word| word == upper));
    found.map(|index| index as u8 + 1)
}

fn field_level(value: &str) -> Option<u8> {
    let extra = ["panic", "emergency", "alert"];
    level_of(value).or_else(|| {
        extra
            .iter()
            .any(|word| word.eq_ignore_ascii_case(value))
            .then_some(FATAL)
    })
}

fn is_level_key(key: &str) -> bool {
    key.eq_ignore_ascii_case("level") || key.eq_ignore_ascii_case("severity")
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

type LevelSpan = (Span, u8);

/// A span given in bytes, returned in UTF-16 units.
fn span(line: &str, start: usize, end: usize) -> Span {
    let start_units = units(&line[..start]);
    Span {
        start: start_units,
        end: start_units + units(&line[start..end]),
    }
}

fn timestamp_end(line: &str) -> Option<usize> {
    TIMESTAMP.find(line).map(|found| found.end())
}

pub fn timestamp(line: &str) -> Option<Span> {
    let end = timestamp_end(line)?;
    let start = end - line[..end].trim_start_matches(is_space).len();
    Some(span(line, start, end))
}

/// A key read as bytes, because JavaScript accepts half of a surrogate pair where `String` cannot.
struct Key(String);

impl<'de> serde::Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Bytes;
        impl Visitor<'_> for Bytes {
            type Value = Key;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a key")
            }
            fn visit_bytes<E>(self, bytes: &[u8]) -> Result<Key, E> {
                Ok(Key(String::from_utf8_lossy(bytes).into_owned()))
            }
        }
        deserializer.deserialize_bytes(Bytes)
    }
}

/// Top-level fields in order. Values stay unparsed: only `level` and `severity` are ever read.
struct Fields(Vec<(String, Box<RawValue>)>);

impl<'de> serde::Deserialize<'de> for Fields {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = Fields;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Fields, A::Error> {
                let mut fields: Vec<(String, Box<RawValue>)> = Vec::new();
                while let Some((Key(key), value)) = map.next_entry::<Key, Box<RawValue>>()? {
                    // A repeated key keeps its first place and its last value.
                    match fields.iter_mut().find(|(known, _)| *known == key) {
                        Some(field) => field.1 = value,
                        None => fields.push((key, value)),
                    }
                }
                Ok(Fields(fields))
            }
        }
        deserializer.deserialize_map(Object)
    }
}

/// A JSON object written on one line, optionally after a timestamp.
fn json_line(line: &str) -> Option<Fields> {
    if !line.contains('{') {
        return None;
    }
    let body = line[timestamp_end(line).unwrap_or(0)..].trim_matches(is_space);
    (body.starts_with('{') && body.ends_with('}')).then(|| serde_json::from_str(body).ok())?
}

fn json_level(line: &str, fields: &Fields) -> Option<LevelSpan> {
    for (key, value) in &fields.0 {
        let value = is_level_key(key).then(|| serde_json::from_str::<String>(value.get()).ok());
        let Some(value) = value.flatten() else {
            continue;
        };
        let Some(level) = field_level(&value) else {
            continue;
        };
        let from = match line.find(&format!("\"{key}\"")) {
            Some(at) => at + key.len() + 2,
            None => byte_at(line, key.len() + 1),
        };
        let at = line[from..]
            .find(&format!("\"{value}\""))
            .map(|at| from + at + 1);
        let found = at.map_or(Span { start: 0, end: 0 }, |at| {
            span(line, at, at + value.len())
        });
        return Some((found, level));
    }
    None
}

/// `level=error`, in a line that is a record: only pairs, or a timestamp with the field first or
/// among others.
fn pair_level(line: &str) -> Option<LevelSpan> {
    let time = timestamp_end(line);
    let from = time.unwrap_or(0);
    let rest = &line[from..];
    let mut chosen = None;
    let (mut count, mut last, mut only_pairs) = (0, 0, true);
    for found in PAIR.captures_iter(rest) {
        let pair = found.get(1)?;
        only_pairs &= rest[last..pair.start()].chars().all(is_space);
        last = pair.end();
        count += 1;
        if chosen.is_none() && is_level_key(&found[2]) {
            chosen = Some((pair.start(), found.get(3)?));
        }
    }
    only_pairs &= rest[last..].chars().all(is_space);
    let (pair_start, field) = chosen?;
    let value = field.as_str();
    let value = value.strip_prefix('"').unwrap_or(value);
    let value = value.strip_suffix('"').unwrap_or(value);
    let level = field_level(value)?;
    let record = match time {
        Some(_) => count > 1 || rest[..pair_start].chars().all(is_space),
        None => count > 1 && only_pairs,
    };
    let start = from + field.start() + field.as_str().find(value)?;
    record.then(|| (span(line, start, start + value.len()), level))
}

/// `| ERROR |`: one of the first fields after a timestamp, or an upper-case opening field on a line
/// that is not a table row.
fn pipe_level(line: &str) -> Option<LevelSpan> {
    let time = timestamp_end(line);
    let from = time.unwrap_or(0);
    let fields: Vec<&str> = line[from..].split('|').collect();
    let before = fields[0];
    let plausible = match time {
        Some(_) => PIPE_PREFIX.is_match(before),
        None => before.chars().all(is_space) && !line.trim_end_matches(is_space).ends_with('|'),
    };
    if fields.len() < 2 || !plausible {
        return None;
    }
    let mut offset = from + before.len() + 1;
    let limit = if time.is_some() { 4 } else { 2 };
    for field in &fields[1..(fields.len() - 1).clamp(1, limit)] {
        let word = field.trim_matches(is_space);
        if let Some(level) =
            level_of(word).filter(|_| time.is_some() || word == word.to_uppercase())
        {
            let start = offset + field.find(word)?;
            return Some((span(line, start, start + word.len()), level));
        }
        offset += field.len() + 1;
    }
    None
}

/// `Failed: 0` reports the absence of failures. Only the next 12 characters are read.
fn is_zero_count(rest: &str) -> bool {
    let end = rest.char_indices().nth(12).map_or(rest.len(), |(at, _)| at);
    let rest = &rest[..rest[..end].find(is_line_end).unwrap_or(end)];
    let Some(value) = rest.trim_start_matches(is_space).strip_prefix([':', '=']) else {
        return false;
    };
    let value = value.trim_start_matches(is_space);
    let after = value.trim_start_matches('0');
    after.len() < value.len()
        && !after.starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == ',')
}

/// A level that opens a line, after an optional timestamp and logger fields.
fn leading_level(text: &str) -> Option<LevelSpan> {
    let mut from = 0;
    loop {
        let part = &text[from..];
        let mut end = 0;
        if let Some(found) = LOG_LEVEL.captures(part) {
            let get = |index| {
                found
                    .get(index)
                    .map_or("", |group: regex::Match| group.as_str())
            };
            let (word, close) = (found.get(4)?, found.get(5)?);
            let rest = &part[close.end()..];
            let bare = get(2).is_empty() && get(3).is_empty();
            let prose =
                bare && word.as_str() != word.as_str().to_uppercase() && !rest.starts_with(':');
            if get(3).is_empty() == close.is_empty() && !is_zero_count(rest) && !prose {
                let start = from + word.start();
                // The Kelvin sign matches `K` without regard to case but has no upper case.
                let level = level_of(word.as_str()).unwrap_or(INFO);
                return Some((span(text, start, start + word.len()), level));
            }
            end = close.end();
        }
        from += end + part[end..].find(is_line_end)?;
        from += text[from..].chars().next()?.len_utf8();
    }
}

fn level_in(line: &str, json: Option<&Fields>) -> Option<LevelSpan> {
    match json {
        Some(fields) => json_level(line, fields),
        None => leading_level(line)
            .or_else(|| line.contains('=').then(|| pair_level(line))?)
            .or_else(|| line.contains('|').then(|| pipe_level(line))?),
    }
}

/// The level a log record declares. A word elsewhere in the line is not one.
pub fn level(line: &str) -> Option<LevelSpan> {
    level_in(line, json_line(line).as_ref())
}

fn split_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(['\r', '\n']) {
        lines.push(&rest[..at]);
        rest = &rest[at + if rest[at..].starts_with("\r\n") { 2 } else { 1 }..];
    }
    if !rest.is_empty() || lines.is_empty() {
        lines.push(rest);
    }
    lines
}

pub struct Analysis<'a> {
    pub lines: Vec<&'a str>,
    /// For each line, the line that starts its record.
    pub head: Vec<u32>,
    /// For the first line of a record, its level; otherwise zero.
    pub level: Vec<u8>,
    pub counts: [u32; LEVELS.len()],
}

pub fn analyze(text: &str) -> Analysis<'_> {
    let lines = split_lines(text);
    let mut head: Vec<u32> = (0..lines.len() as u32).collect();
    let mut level = vec![0; lines.len()];
    let mut counts = [0; LEVELS.len()];
    // The record that continuation lines can still join, and the blank lines waiting to see.
    let mut open: Option<u32> = None;
    let (mut timestamped, mut blanks) = (false, 0..0);
    for (i, line) in lines.iter().enumerate() {
        if line.chars().all(is_space) {
            if open.is_some() {
                blanks = if blanks.is_empty() {
                    i..i + 1
                } else {
                    blanks.start..i + 1
                };
            }
            continue;
        }
        let json = json_line(line);
        let found = level_in(line, json.as_ref());
        let stamped = timestamp_end(line).is_some();
        let is_record = |key: &str| {
            is_level_key(key)
                || ["message", "msg"]
                    .iter()
                    .any(|k| k.eq_ignore_ascii_case(key))
        };
        if found.is_some()
            || stamped
            || json.is_some_and(|json| json.0.iter().any(|(key, _)| is_record(key)))
        {
            (open, timestamped) = (Some(i as u32), stamped);
            if let Some((_, found)) = found {
                level[i] = found;
                counts[found as usize - 1] += 1;
            }
        } else if let Some(record) =
            open.filter(|_| TRACE_LINE.is_match(line) || (timestamped && blanks.is_empty()))
        {
            head[blanks].fill(record);
            head[i] = record;
        } else {
            open = None;
        }
        blanks = 0..0;
    }
    Analysis {
        lines,
        head,
        level,
        counts,
    }
}

/// The visible lines, and the positions among them that navigation steps through.
/// Whole records are kept: a match or a level keeps its continuation lines.
pub fn filter(log: &Analysis, levels: &HashSet<u8>, query: &str) -> (Vec<u32>, Vec<u32>) {
    let needle = query.to_lowercase();
    let matching: Option<Vec<bool>> = (!needle.is_empty()).then(|| {
        log.lines
            .iter()
            .map(|line| line.to_lowercase().contains(&needle))
            .collect()
    });
    let mut matched = vec![false; log.lines.len()];
    for (i, _) in matching
        .iter()
        .flatten()
        .enumerate()
        .filter(|(_, matches)| **matches)
    {
        matched[log.head[i] as usize] = true;
    }
    let (mut visible, mut occurrences) = (Vec::new(), Vec::new());
    for i in 0..log.lines.len() {
        let record = log.head[i] as usize;
        if (!levels.is_empty() && !levels.contains(&log.level[record]))
            || (matching.is_some() && !matched[record])
        {
            continue;
        }
        if matching
            .as_ref()
            .map_or(log.level[i] > 0, |matching| matching[i])
        {
            occurrences.push(visible.len() as u32);
        }
        visible.push(i as u32);
    }
    (visible, occurrences)
}

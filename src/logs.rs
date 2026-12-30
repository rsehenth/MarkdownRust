//! Read-only Log Analysis mode, reusing the structured log rules ported from Markdown Core 1.3.0
//! (evaluated in `research/rust-anything/unit/rust/facade-rs/src/log_analysis.rs`, MIT).
//! Byte spans are stored directly so semantic highlighting stays O(1) and Unicode-safe.
use crate::chrome::{icon, icon_button};
use crate::find::{SearchOptions, compile_matcher, find_ranges};
use crate::i18n::{t, tf};
use crate::theme::ensure_contrast;
use crate::workspace::Workspace;
use gpui::{
    AnyElement, AppContext, Context, Entity, FontWeight, Hsla, InteractiveElement, IntoElement,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, StyledText,
    Subscription, UniformListScrollHandle, Window, div, hsla, prelude::FluentBuilder, px, rgb,
    uniform_list,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, Disableable, Selectable, Sizable, h_flex, v_flex};
use regex::Regex;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::{Arc, LazyLock};

/// Most severe first. Level index in records is position here + 1; 0 means none.
pub const LEVELS: [(&str, &str); 10] = [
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
/// Bytes of a line that are drawn, more than the widest screen shows.
const ROW: usize = 8 * 1024;
const FATAL: u8 = 1;
const INFO: u8 = 8;

/// JavaScript's `\s` definition, matching Markdown Core 1.3.0.
const SPACE: &str =
    r"\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}";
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

fn level_of(word: &str) -> Option<u8> {
    let upper = word.to_uppercase();
    let found = LEVELS
        .iter()
        .position(|(_, words)| words.split('|').any(|candidate| candidate == upper));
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

fn timestamp_span(line: &str) -> Option<(usize, usize)> {
    let end = TIMESTAMP.find(line)?.end();
    let start = end - line[..end].trim_start_matches(is_space).len();
    Some((start, end))
}

fn json_line(line: &str) -> Option<Fields> {
    if !line.contains('{') {
        return None;
    }
    let body = line[timestamp_span(line).map_or(0, |(_, e)| e)..].trim_matches(is_space);
    (body.starts_with('{') && body.ends_with('}')).then(|| serde_json::from_str(body).ok())?
}

fn json_level(line: &str, fields: &Fields) -> Option<(usize, usize, u8)> {
    for (key, value) in &fields.0 {
        let value = is_level_key(key).then(|| serde_json::from_str::<String>(value.get()).ok());
        let Some(value) = value.flatten() else {
            continue;
        };
        let Some(level) = field_level(&value) else {
            continue;
        };
        let from = line
            .find(&format!("\"{key}\""))
            .map_or(0, |at| at + key.len() + 2);
        let span = line[from..]
            .find(&format!("\"{value}\""))
            .map(|at| {
                let s = from + at + 1;
                (s, s + value.len())
            })
            .unwrap_or((0, 0));
        return Some((span.0, span.1, level));
    }
    None
}

fn pair_level(line: &str) -> Option<(usize, usize, u8)> {
    let time = timestamp_span(line).map(|(_, e)| e);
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
    record.then_some((start, start + value.len(), level))
}

fn pipe_level(line: &str) -> Option<(usize, usize, u8)> {
    let time = timestamp_span(line).map(|(_, e)| e);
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
            return Some((start, start + word.len(), level));
        }
        offset += field.len() + 1;
    }
    None
}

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

fn leading_level(line: &str) -> Option<(usize, usize, u8)> {
    let found = LOG_LEVEL.captures(line)?;
    let get = |index| {
        found
            .get(index)
            .map_or("", |group: regex::Match| group.as_str())
    };
    let (word, close) = (found.get(4)?, found.get(5)?);
    let rest = &line[close.end()..];
    let bare = get(2).is_empty() && get(3).is_empty();
    let prose = bare && word.as_str() != word.as_str().to_uppercase() && !rest.starts_with(':');
    if get(3).is_empty() == close.is_empty() && !is_zero_count(rest) && !prose {
        let level = level_of(word.as_str()).unwrap_or(INFO);
        return Some((word.start(), word.end(), level));
    }
    None
}

fn level_in(line: &str, json: Option<&Fields>) -> Option<(usize, usize, u8)> {
    match json {
        Some(fields) => json_level(line, fields),
        None => leading_level(line)
            .or_else(|| line.contains('=').then(|| pair_level(line))?)
            .or_else(|| line.contains('|').then(|| pipe_level(line))?),
    }
}

/// Byte offsets of each line inside the backing document text (without line endings).
#[derive(Clone, Debug)]
pub struct LineSlice {
    pub start: u32,
    pub end: u32,
}

/// Owned, compact analysis result safe to send across threads.
#[derive(Clone, Debug)]
pub struct LogAnalysis {
    pub text: Arc<String>,
    pub lines: Vec<LineSlice>,
    /// Index of the line that starts this line's record.
    pub head: Vec<u32>,
    /// Level (1..=10) on the first line of a record, or 0.
    pub level: Vec<u8>,
    /// Byte span of the timestamp inside the line (`start..end` relative to line start).
    pub ts_span: Vec<(u32, u32)>,
    /// Byte span of the level word inside the line (`start..end` relative to line start).
    pub lvl_span: Vec<(u32, u32)>,
    pub counts: [u32; LEVELS.len()],
}

impl LogAnalysis {
    pub fn line(&self, index: usize) -> &str {
        let slice = &self.lines[index];
        &self.text[slice.start as usize..slice.end as usize]
    }
}

pub fn analyze(text: Arc<String>) -> LogAnalysis {
    let mut lines: Vec<LineSlice> = Vec::new();
    let mut offset = 0usize;
    let src = text.as_str();
    while let Some(rel) = src[offset..].find(['\r', '\n']) {
        let at = offset + rel;
        lines.push(LineSlice {
            start: offset as u32,
            end: at as u32,
        });
        offset = at + if src[at..].starts_with("\r\n") { 2 } else { 1 };
    }
    if offset < src.len() || lines.is_empty() {
        lines.push(LineSlice {
            start: offset as u32,
            end: src.len() as u32,
        });
    }
    let count = lines.len();
    let mut head: Vec<u32> = (0..count as u32).collect();
    let mut level = vec![0u8; count];
    let mut ts_span = vec![(0u32, 0u32); count];
    let mut lvl_span = vec![(0u32, 0u32); count];
    let mut counts = [0u32; LEVELS.len()];
    let mut open: Option<u32> = None;
    let (mut timestamped, mut blanks) = (false, 0..0usize);
    for i in 0..count {
        let slice = &lines[i];
        let line = &src[slice.start as usize..slice.end as usize];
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
        let ts = timestamp_span(line);
        if let Some((s, e)) = ts {
            ts_span[i] = (s as u32, e as u32);
        }
        let found = level_in(line, json.as_ref());
        let stamped = ts.is_some();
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
            if let Some((ls, le, found_level)) = found {
                level[i] = found_level;
                lvl_span[i] = (ls as u32, le as u32);
                counts[found_level as usize - 1] += 1;
            }
        } else if let Some(record) =
            open.filter(|_| TRACE_LINE.is_match(line) || (timestamped && blanks.is_empty()))
        {
            head[blanks.clone()].fill(record);
            head[i] = record;
        } else {
            open = None;
        }
        blanks = 0..0;
    }
    LogAnalysis {
        text,
        lines,
        head,
        level,
        ts_span,
        lvl_span,
        counts,
    }
}

pub struct LogView {
    /// Original 0-based line indexes visible after filtering.
    pub visible: Vec<u32>,
    /// Positions in `visible` that Prev/Next occurrence steps through.
    pub occurrences: Vec<u32>,
    pub regex_error: Option<String>,
}

/// Filters whole records: a level or search match keeps all continuation lines of its record.
pub fn filter(
    log: &LogAnalysis,
    levels: &HashSet<u8>,
    query: &str,
    options: SearchOptions,
) -> LogView {
    let matcher = match compile_matcher(query, options) {
        Ok(m) => m,
        Err(error) => {
            return LogView {
                visible: Vec::new(),
                occurrences: Vec::new(),
                regex_error: Some(error),
            };
        }
    };
    let count = log.lines.len();
    let matching: Option<Vec<bool>> = matcher.as_ref().map(|m| {
        (0..count)
            .map(|i| !find_ranges(log.line(i), m).is_empty())
            .collect()
    });
    let mut matched = vec![false; count];
    if let Some(hits) = &matching {
        for (i, hit) in hits.iter().enumerate() {
            if *hit {
                matched[log.head[i] as usize] = true;
            }
        }
    }
    let mut visible = Vec::new();
    let mut occurrences = Vec::new();
    for i in 0..count {
        let record = log.head[i] as usize;
        if !levels.is_empty() && !levels.contains(&log.level[record]) {
            continue;
        }
        if matching.is_some() && !matched[record] {
            continue;
        }
        let is_occurrence = matching
            .as_ref()
            .map_or(log.level[i] > 0, |hits| hits[i]);
        if is_occurrence {
            occurrences.push(visible.len() as u32);
        }
        visible.push(i as u32);
    }
    LogView {
        visible,
        occurrences,
        regex_error: None,
    }
}

pub fn export_filtered(log: &LogAnalysis, visible: &[u32]) -> String {
    let mut out = String::new();
    for (idx, &line_no) in visible.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(log.line(line_no as usize));
    }
    out
}

/// Semantic level color, adjusted against `bg` to guarantee WCAG >= 4.5:1 readability.
pub fn level_color(level: u8, bg: Hsla, dark: bool) -> Hsla {
    let raw: Hsla = match level {
        1 => rgb(if dark { 0xff7b72 } else { 0xb62324 }).into(), // FATAL
        2 => rgb(if dark { 0xff8f7a } else { 0xcf222e }).into(), // CRITICAL
        3 => rgb(if dark { 0xf85149 } else { 0xd1242f }).into(), // ERROR
        4 => rgb(if dark { 0xffa657 } else { 0xbc4c00 }).into(), // FAIL
        5 => rgb(if dark { 0xd29922 } else { 0x9a6700 }).into(), // WARN
        6 => rgb(if dark { 0x3fb950 } else { 0x1a7f37 }).into(), // SUCCESS
        7 => rgb(if dark { 0x56d364 } else { 0x116329 }).into(), // PASS
        8 => rgb(if dark { 0x58a6ff } else { 0x0969da }).into(), // INFO
        9 => rgb(if dark { 0xbc8cff } else { 0x6639ba }).into(), // DEBUG
        10 => rgb(if dark { 0x8b949e } else { 0x57606a }).into(), // TRACE
        _ => return bg.blend(hsla(0., 0., if dark { 0.8 } else { 0.2 }, 1.)),
    };
    ensure_contrast(raw, bg, 4.5)
}

/// Per-tab UI state for Log Analysis mode.
pub struct LogState {
    pub analysis: Option<Arc<LogAnalysis>>,
    pub analyzing: bool,
    pub revision: u64,
    pub levels: HashSet<u8>,
    pub query: Entity<InputState>,
    pub options: SearchOptions,
    pub view: LogView,
    pub current: usize,
    /// The line to show once the analysis has it.
    go_to: Option<usize>,
    pub show_filters: bool,
    pub scroll: UniformListScrollHandle,
    _sub: Subscription,
}

impl LogState {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let query = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t("logAnalysis.search"))
        });
        let sub = cx.subscribe_in(&query, window, |this, _, event, _, cx| match event {
            InputEvent::Change => this.refresh_log_filter(cx),
            InputEvent::PressEnter { shift, .. } => this.step_log_occurrence(!shift, cx),
            _ => {}
        });
        Self {
            analysis: None,
            analyzing: false,
            revision: 0,
            levels: HashSet::new(),
            query,
            options: SearchOptions::default(),
            view: LogView {
                visible: Vec::new(),
                occurrences: Vec::new(),
                regex_error: None,
            },
            current: 0,
            go_to: None,
            show_filters: true,
            scroll: UniformListScrollHandle::new(),
            _sub: sub,
        }
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<Workspace>) {
        self.query.update(cx, |input, cx| input.focus(window, cx));
    }

    pub fn recompute(&mut self, cx: &gpui::App) {
        let Some(analysis) = &self.analysis else {
            self.view = LogView {
                visible: Vec::new(),
                occurrences: Vec::new(),
                regex_error: None,
            };
            self.current = 0;
            return;
        };
        let query = self.query.read(cx).value().to_string();
        self.view = filter(analysis, &self.levels, &query, self.options);
        if self.current >= self.view.occurrences.len() {
            self.current = 0;
        }
        if let Some(line) = self.go_to.take() {
            self.show_line(line);
        }
    }

    /// Brings a line of the text into view, or the next one that the filters show.
    pub fn show_line(&mut self, line: usize) {
        if self.analysis.is_none() || self.analyzing {
            self.go_to = Some(line);
            return;
        }
        let row = self.view.visible.partition_point(|shown| (*shown as usize) < line);
        let row = row.min(self.view.visible.len().saturating_sub(1));
        if let Ok(occurrence) = self.view.occurrences.binary_search(&(row as u32)) {
            self.current = occurrence;
        }
        self.scroll.scroll_to_item(row, gpui::ScrollStrategy::Center);
    }
}

impl Workspace {
    pub fn ensure_log_analysis(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        let id = tab.id;
        let rev = tab.revision;
        let state = tab
            .log
            .get_or_insert_with(|| LogState::new(window, cx));
        if state.analysis.is_some() && state.revision == rev && !state.analyzing {
            return;
        }
        state.analyzing = true;
        state.revision = rev;
        let text = Arc::new(tab.text(cx));
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { Arc::new(analyze(text)) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let Some(index) = this.position(id) else {
                    return;
                };
                if let Some(state) = &mut this.tabs[index].log
                    && state.revision == rev
                {
                    state.analysis = Some(result);
                    state.analyzing = false;
                    state.recompute(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn refresh_log_filter(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = self.tabs.get_mut(self.active).and_then(|t| t.log.as_mut()) {
            state.recompute(cx);
            if let Some(&vis_row) = state.view.occurrences.get(state.current) {
                state
                    .scroll
                    .scroll_to_item(vis_row as usize, gpui::ScrollStrategy::Center);
            }
            cx.notify();
        }
    }

    pub fn step_log_occurrence(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(state) = self.tabs.get_mut(self.active).and_then(|t| t.log.as_mut()) {
            let count = state.view.occurrences.len();
            if count == 0 {
                return;
            }
            state.current = (state.current + if forward { 1 } else { count - 1 }) % count;
            let row = state.view.occurrences[state.current] as usize;
            state
                .scroll
                .scroll_to_item(row, gpui::ScrollStrategy::Center);
            cx.notify();
        }
    }

    pub fn copy_filtered_logs(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.tab().and_then(|t| t.log.as_ref()) else {
            return;
        };
        let Some(analysis) = &state.analysis else {
            return;
        };
        let output = export_filtered(analysis, &state.view.visible);
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(output));
        self.message = t("toolbar.copied");
        cx.notify();
    }

    pub fn export_filtered_logs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tab() else {
            return;
        };
        let Some(state) = &tab.log else {
            return;
        };
        let Some(analysis) = state.analysis.clone() else {
            return;
        };
        let visible = state.view.visible.clone();
        let folder = tab.folder();
        let name = format!("{}-filtered.log", tab.document.name());
        let chosen = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = chosen.await else {
                return;
            };
            let output = export_filtered(&analysis, &visible);
            let res = cx
                .background_executor()
                .spawn(async move { std::fs::write(&path, output).map(|_| path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.message = match res {
                    Ok(p) => tf("logAnalysis.exported", &[("path", &p.display().to_string())]),
                    Err(e) => tf("logAnalysis.exportFailed", &[("error", &e.to_string())]),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_log_analysis(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let bg = self.look.document.document("background");
        let fg = ensure_contrast(self.look.document.document("text"), bg, 4.5);
        let dark = self.look.document.dark;
        let Some(tab) = self.tab() else {
            return div().into_any_element();
        };
        let Some(state) = &tab.log else {
            return div()
                .size_full()
                .bg(bg)
                .text_color(fg)
                .p_4()
                .child(t("app.log.analyzing"))
                .into_any_element();
        };
        let total = state.analysis.as_ref().map_or(0, |a| a.lines.len());
        let shown = state.view.visible.len();
        let occ_count = state.view.occurrences.len();
        let occ_label = if let Some(err) = &state.view.regex_error {
            SharedString::from(err.clone())
        } else if occ_count == 0 {
            t("logAnalysis.noResults")
        } else {
            tf(
                "app.find.count",
                &[
                    ("current", &(state.current + 1).to_string()),
                    ("count", &occ_count.to_string()),
                ],
            )
        };
        let counts_text = tf(
            "app.log.summary",
            &[
                ("shown", &shown.to_string()),
                ("total", &total.to_string()),
            ],
        );
        let has_filters = !state.levels.is_empty() || !state.query.read(cx).value().is_empty();
        let opts = state.options;
        let toggle = |id: &'static str, icon_name: &'static str, label: &'static str, on: bool, field: fn(&mut SearchOptions)| {
            icon_button(id, icon_name, t(label))
                .toggled(on)
                .selected(on)
                .when(on, |b| b.text_color(colors.primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(state) = this.tabs.get_mut(this.active).and_then(|t| t.log.as_mut()) {
                        field(&mut state.options);
                        this.refresh_log_filter(cx);
                    }
                }))
        };
        let toolbar = h_flex()
            .id("log-toolbar")
            .flex_shrink_0()
            .flex_wrap()
            .gap_1p5()
            .px_3()
            .py_1p5()
            .bg(colors.title_bar)
            .border_b_1()
            .border_color(colors.border)
            .child(
                icon("scroll-text")
                    .small()
                    .text_color(colors.primary),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("logAnalysis.title")),
            )
            .child(
                div()
                    .w(px(240.))
                    .min_w(px(120.))
                    .flex_shrink_1()
                    .child(Input::new(&state.query).small().aria_label(t("logAnalysis.search"))),
            )
            .child(toggle("log-case", "case-sensitive", "search.caseSensitive", opts.match_case, |o| o.match_case = !o.match_case))
            .child(toggle("log-word", "whole-word", "search.wholeWord", opts.whole_word, |o| o.whole_word = !o.whole_word))
            .child(toggle("log-regex", "regex", "search.useRegex", opts.use_regex, |o| o.use_regex = !o.use_regex))
            .child(
                icon_button("log-prev", "arrow-up", t("logAnalysis.previous"))
                    .disabled(occ_count == 0)
                    .on_click(cx.listener(|this, _, _, cx| this.step_log_occurrence(false, cx))),
            )
            .child(
                icon_button("log-next", "arrow-down", t("logAnalysis.next"))
                    .disabled(occ_count == 0)
                    .on_click(cx.listener(|this, _, _, cx| this.step_log_occurrence(true, cx))),
            )
            .child(
                div()
                    .text_xs()
                    .min_w(px(72.))
                    .text_color(if state.view.regex_error.is_some() {
                        colors.danger
                    } else {
                        colors.muted_foreground
                    })
                    .child(occ_label),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(counts_text),
            )
            .child(
                icon_button("log-copy", "copy", t("logAnalysis.copyResults"))
                    .disabled(shown == 0)
                    .on_click(cx.listener(|this, _, _, cx| this.copy_filtered_logs(cx))),
            )
            .child(
                icon_button("log-export", "download", t("logAnalysis.exportResults"))
                    .disabled(shown == 0)
                    .on_click(cx.listener(|this, _, window, cx| this.export_filtered_logs(window, cx))),
            )
            .child(
                icon_button(
                    "log-toggle-filters",
                    "list-filter",
                    t(if state.show_filters {
                        "logAnalysis.hideFilters"
                    } else {
                        "logAnalysis.showFilters"
                    }),
                )
                .toggled(state.show_filters)
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(state) = this.tabs.get_mut(this.active).and_then(|t| t.log.as_mut()) {
                        state.show_filters = !state.show_filters;
                        cx.notify();
                    }
                })),
            );

        let level_strip = state.show_filters.then(|| {
            let analysis_counts = state
                .analysis
                .as_ref()
                .map(|a| a.counts)
                .unwrap_or([0; LEVELS.len()]);
            let any_level = analysis_counts.iter().any(|&c| c > 0);
            let chips = LEVELS.iter().enumerate().filter_map(|(idx, (name, _))| {
                let count = analysis_counts[idx];
                let lvl = (idx + 1) as u8;
                let on = state.levels.contains(&lvl);
                if count == 0 && !on {
                    return None;
                }
                let ink = level_color(lvl, bg, dark);
                Some(
                    Button::new(("log-lvl", lvl as usize))
                        .ghost()
                        .xsmall()
                        .compact()
                        .toggled(on)
                        .selected(on)
                        .border_1()
                        .border_color(if on { ink } else { colors.border })
                        .when(on, |b| b.bg(ink.opacity(0.16)))
                        .child(
                            h_flex()
                                .gap_1()
                                .text_xs()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(ink)
                                        .child(*name),
                                )
                                .child(
                                    div()
                                        .text_color(colors.muted_foreground)
                                        .child(count.to_string()),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(state) =
                                this.tabs.get_mut(this.active).and_then(|t| t.log.as_mut())
                            {
                                if !state.levels.remove(&lvl) {
                                    state.levels.insert(lvl);
                                }
                                this.refresh_log_filter(cx);
                            }
                        })),
                )
            });
            h_flex()
                .id("log-levels")
                .flex_shrink_0()
                .flex_wrap()
                .gap_1()
                .px_3()
                .py_1()
                .bg(colors.sidebar)
                .border_b_1()
                .border_color(colors.border)
                .children(chips)
                .when(!any_level, |strip| {
                    strip.child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(t("logAnalysis.noLevels")),
                    )
                })
                .when(has_filters, |strip| {
                    strip.child(
                        Button::new("log-clear")
                            .ghost()
                            .xsmall()
                            .label(t("logAnalysis.clearFilters"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                if let Some(state) =
                                    this.tabs.get_mut(this.active).and_then(|t| t.log.as_mut())
                                {
                                    state.levels.clear();
                                    state
                                        .query
                                        .update(cx, |input, cx| input.set_value("", window, cx));
                                    this.refresh_log_filter(cx);
                                }
                            })),
                    )
                })
        });

        let body = if state.analysis.is_none() {
            div()
                .flex_1()
                .p_6()
                .text_sm()
                .text_color(colors.muted_foreground)
                .child(t("app.log.analyzing"))
                .into_any_element()
        } else if shown == 0 {
            div()
                .flex_1()
                .p_6()
                .text_sm()
                .text_color(colors.muted_foreground)
                .child(t("logAnalysis.noResults"))
                .into_any_element()
        } else {
            let analysis = state.analysis.clone().unwrap();
            let visible = Arc::new(state.view.visible.clone());
            let current_vis = state.view.occurrences.get(state.current).copied();
            let query_str = state.query.read(cx).value().to_string();
            let matcher = compile_matcher(&query_str, state.options).ok().flatten();
            let matcher = Arc::new(matcher);
            let ts_color = ensure_contrast(self.look.code.code("comment"), bg, 4.5);
            let gutter_fg = ensure_contrast(self.look.document.document("muted"), bg, 4.5);
            let code_size = self.settings.typography.code_size;
            let row_h = (code_size * 1.55).round().max(20.);
            let line_digits = analysis.lines.len().max(1).to_string().len();
            let gutter_w = (line_digits as f32 * (code_size * 0.65) + 18.).max(44.);
            let match_bg = hsla(0.13, 1., 0.5, if dark { 0.34 } else { 0.42 });
            let active_row_bg = colors.primary.opacity(if dark { 0.22 } else { 0.14 });
            let scroll = state.scroll.clone();
            let list = uniform_list(
                "log-rows",
                shown,
                cx.processor(move |_, range: Range<usize>, _, _| {
                    range
                        .map(|vis_idx| {
                            let line_idx = visible[vis_idx] as usize;
                            let rec_idx = analysis.head[line_idx] as usize;
                            let rec_level = analysis.level[rec_idx];
                            // The row ends at the edge of the window; a line of megabytes would be drawn whole for nothing.
                            let line = analysis.line(line_idx);
                            let line = &line[..line.floor_char_boundary(ROW)];
                            let mut highlights: Vec<(Range<usize>, gpui::HighlightStyle)> =
                                Vec::new();
                            let (ts_s, ts_e) = analysis.ts_span[line_idx];
                            if ts_e > ts_s && (ts_e as usize) <= line.len() {
                                highlights.push((
                                    ts_s as usize..ts_e as usize,
                                    gpui::HighlightStyle {
                                        color: Some(ts_color),
                                        ..Default::default()
                                    },
                                ));
                            }
                            let (lv_s, lv_e) = analysis.lvl_span[line_idx];
                            if lv_e > lv_s && (lv_e as usize) <= line.len() {
                                highlights.push((
                                    lv_s as usize..lv_e as usize,
                                    gpui::HighlightStyle {
                                        color: Some(level_color(analysis.level[line_idx], bg, dark)),
                                        font_weight: Some(FontWeight::BOLD),
                                        ..Default::default()
                                    },
                                ));
                            }
                            if let Some(m) = matcher.as_ref() {
                                for r in find_ranges(line, m) {
                                    highlights.push((
                                        r,
                                        gpui::HighlightStyle {
                                            background_color: Some(match_bg),
                                            ..Default::default()
                                        },
                                    ));
                                }
                            }
                            highlights.sort_by_key(|(r, _)| r.start);
                            let is_current = current_vis == Some(vis_idx as u32);
                            let row_tint = if is_current {
                                Some(active_row_bg)
                            } else if rec_level > 0 && rec_level <= 4 {
                                Some(level_color(rec_level, bg, dark).opacity(0.07))
                            } else if rec_level == 5 {
                                Some(level_color(rec_level, bg, dark).opacity(0.05))
                            } else {
                                None
                            };
                            let text_el = if highlights.is_empty() {
                                div().child(line.to_owned()).into_any_element()
                            } else {
                                // Ensure non-overlapping sorted ranges for StyledText.
                                let clean = non_overlapping(highlights, line.len());
                                StyledText::new(line.to_owned())
                                    .with_highlights(clean)
                                    .into_any_element()
                            };
                            h_flex()
                                .id(("log-line", line_idx))
                                .w_full()
                                .h(px(row_h))
                                .items_center()
                                .whitespace_nowrap()
                                .font_family(crate::theme::CODE_FONT)
                                .text_size(px(code_size))
                                .when_some(row_tint, |row, tint| row.bg(tint))
                                .child(
                                    div()
                                        .w(px(gutter_w))
                                        .flex_shrink_0()
                                        .pr_2()
                                        .text_right()
                                        .text_color(gutter_fg)
                                        .border_r_1()
                                        .border_color(colors.border)
                                        .child((line_idx + 1).to_string()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .pl_2()
                                        .pr_3()
                                        .overflow_hidden()
                                        .text_color(fg)
                                        .child(text_el),
                                )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&scroll)
            .size_full();
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(list)
                .vertical_scrollbar(&scroll)
                .into_any_element()
        };

        v_flex()
            .id("log-analysis")
            .role(Role::Region)
            .aria_label(t("logAnalysis.title"))
            .size_full()
            .bg(bg)
            .text_color(fg)
            .child(toolbar)
            .children(level_strip)
            .child(body)
            .into_any_element()
    }
}

fn non_overlapping(
    sorted: Vec<(Range<usize>, gpui::HighlightStyle)>,
    len: usize,
) -> Vec<(Range<usize>, gpui::HighlightStyle)> {
    let mut out: Vec<(Range<usize>, gpui::HighlightStyle)> = Vec::new();
    let mut cursor = 0usize;
    for (range, style) in sorted {
        let start = range.start.max(cursor).min(len);
        let end = range.end.min(len);
        if start < end {
            out.push((start..end, style));
            cursor = end;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyzes_structured_formats_and_multiline_traces() {
        let sample = [
            "2026-12-26T10:00:00Z [ERROR] Failed to connect",
            "    at db::connect (src/db.rs:42)",
            "Caused by: timeout",
            "2026-12-26T10:00:01Z level=warn retry=1 msg=\"slow\"",
            "2026-12-26T10:00:02Z {\"severity\":\"critical\",\"msg\":\"disk full\"}",
            "2026-12-26 10:00:03 | INFO | server ready",
            "2026-12-26 10:00:04 | PASS | suite ok",
            "Failed: 0",
            "Plain unrelated note",
        ]
        .join("\n");
        let log = analyze(Arc::new(sample));
        assert_eq!(log.counts[1], 1, "CRITICAL");
        assert_eq!(log.counts[2], 1, "ERROR");
        assert_eq!(log.counts[4], 1, "WARN");
        assert_eq!(log.counts[6], 1, "PASS");
        assert_eq!(log.counts[7], 1, "INFO");
        // Continuation lines stay attached to line 0.
        assert_eq!(log.head[1], 0);
        assert_eq!(log.head[2], 0);
        // Failed: 0 is NOT counted as a failure.
        assert_eq!(log.level[7], 0);

        let mut only_error = HashSet::new();
        only_error.insert(3);
        let view = filter(&log, &only_error, "", SearchOptions::default());
        assert_eq!(view.visible, vec![0, 1, 2]);
        assert_eq!(view.occurrences, vec![0]);

        let view_search = filter(&log, &only_error, "timeout", SearchOptions::default());
        assert_eq!(view_search.visible, vec![0, 1, 2]);
        assert_eq!(view_search.occurrences, vec![2]);
        let exported = export_filtered(&log, &view_search.visible);
        assert!(exported.contains("Failed to connect"));
        assert!(exported.contains("Caused by: timeout"));
    }

    #[test]
    fn unicode_and_portuguese_levels_work() {
        let sample = "2026-12-26 12:00:00 [CRÍTICO] Falha na conexão\n2026-12-26 12:00:01 [CONCLUÍDO] Tudo certo\n";
        let log = analyze(Arc::new(sample.to_owned()));
        assert_eq!(log.counts[1], 1, "CRÍTICO");
        assert_eq!(log.counts[5], 1, "CONCLUÍDO");
        let view = filter(&log, &HashSet::new(), "CONEXÃO", SearchOptions::default());
        assert_eq!(view.visible, vec![0]);
    }

    #[test]
    #[ignore = "performance benchmark run manually in release mode"]
    fn bench_10k_and_100k_lines() {
        let base = [
            "2026-12-26T10:00:00.123Z [INFO] [worker] Handling request id=42",
            "2026-12-26T10:00:01.004Z [ERROR] [db] Connection timeout after 3000ms",
            "    at db::connect (src/db.rs:42)",
            "Caused by: network unreachable",
            "2026-12-26T10:00:02.005Z {\"level\":\"warn\",\"msg\":\"slow query\"}",
            "2026-12-26T10:00:03.006Z level=debug cache=hit key=doc_1",
            "2026-12-26 10:00:04 | PASS | integrity check ok",
            "2026-12-26 10:00:05 | FAIL | retry exhausted",
            "2026-12-26T10:00:06.007Z [CRÍTICO] Falha ao gravar estado",
            "2026-12-26T10:00:07.008Z [TRACE] frame painted in 6.2ms",
        ];
        for total in [10_000usize, 100_000usize] {
            let mut text = String::with_capacity(total * 64);
            for i in 0..total {
                text.push_str(base[i % base.len()]);
                text.push('\n');
            }
            let arc = Arc::new(text);
            let t0 = std::time::Instant::now();
            let analyzed = analyze(arc);
            let analyze_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let mut errors = HashSet::new();
            errors.insert(3);
            let t1 = std::time::Instant::now();
            let filtered = filter(&analyzed, &errors, "timeout", SearchOptions::default());
            let filter_ms = t1.elapsed().as_secs_f64() * 1000.0;
            println!(
                "LOG_BENCH lines={total} analyze_ms={analyze_ms:.2} filter_ms={filter_ms:.2} visible={} occ={}",
                filtered.visible.len(),
                filtered.occurrences.len()
            );
            assert_eq!(analyzed.lines.len(), total);
        }
    }
}

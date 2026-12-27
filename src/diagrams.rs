//! Pure-Rust SVG renderers for fenced diagram blocks beyond Mermaid:
//! - `flowchart.js` (`flow`, `flowchart`)
//! - `js-sequence` (`sequence`, `seq`)
//! - `vega-lite` / `vega` (core inline-data subset: bar, line, point, area, arc, rule)
//!
//! No network access, no JavaScript engine, and no extra dependencies. Anything outside the
//! supported grammar returns `None` so the editor leaves the literal source block visible.
use serde_json::Value;
use std::collections::HashMap;
use std::fmt::Write as _;

const FONT: &str = "Open Sans, Segoe UI, sans-serif";
const SERIES: [&str; 6] = [
    "#0f766e", "#2563eb", "#d97706", "#dc2626", "#7c3aed", "#059669",
];

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Dispatches a diagram source prefixed by `\0<kind>\n` (or unprefixed Mermaid).
pub fn dispatch(raw: &str) -> (&str, &str) {
    if let Some(rest) = raw.strip_prefix('\0')
        && let Some((kind, body)) = rest.split_once('\n')
    {
        return (kind, body);
    }
    ("mermaid", raw)
}

pub fn render_extra_svg(kind: &str, source: &str, dark: bool) -> Option<String> {
    match kind {
        "flow" | "flowchart" => render_flowchart(source, dark),
        "sequence" | "seq" => render_sequence(source, dark),
        "vega" | "vega-lite" => render_vega_lite(source, dark),
        _ => None,
    }
}

struct Theme {
    bg: &'static str,
    surface: &'static str,
    fg: &'static str,
    muted: &'static str,
    stroke: &'static str,
    accent: &'static str,
}

fn theme(dark: bool) -> Theme {
    if dark {
        Theme {
            bg: "#1e1e1e",
            surface: "#2a2d2e",
            fg: "#e6edf3",
            muted: "#9ca3af",
            stroke: "#6b7280",
            accent: "#0f766e",
        }
    } else {
        Theme {
            bg: "#ffffff",
            surface: "#f3f4f6",
            fg: "#1f2937",
            muted: "#4b5563",
            stroke: "#6b7280",
            accent: "#0f766e",
        }
    }
}

// ---------------------------------------------------------------------------
// flowchart.js
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct FlowNode {
    id: String,
    kind: String,
    label: String,
}

#[derive(Clone, Debug)]
struct FlowEdge {
    from: String,
    to: String,
    label: Option<String>,
}

fn parse_node_ref(token: &str) -> (String, Option<String>) {
    let token = token.trim();
    if let Some((id, rest)) = token.split_once('(') {
        let label = rest.trim_end_matches(')').trim();
        let label = (!label.is_empty()
            && !matches!(
                label.to_lowercase().as_str(),
                "left" | "right" | "top" | "bottom"
            ))
        .then(|| label.to_owned());
        (id.trim().to_owned(), label)
    } else {
        (token.to_owned(), None)
    }
}

fn render_flowchart(source: &str, dark: bool) -> Option<String> {
    let mut nodes: Vec<FlowNode> = Vec::new();
    let mut node_index: HashMap<String, usize> = HashMap::new();
    let mut edges: Vec<FlowEdge> = Vec::new();
    for line in source.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if let Some((id, rest)) = line.split_once("=>") {
            let id = id.trim();
            let (kind, label) = rest
                .split_once(':')
                .map(|(k, l)| (k.trim().to_lowercase(), l.trim()))
                .unwrap_or((rest.trim().to_lowercase(), id));
            let label = label.split("|>").next().unwrap_or(label).trim();
            if let Some(&idx) = node_index.get(id) {
                nodes[idx].kind = kind;
                nodes[idx].label = label.to_owned();
            } else {
                node_index.insert(id.to_owned(), nodes.len());
                nodes.push(FlowNode {
                    id: id.to_owned(),
                    kind,
                    label: label.to_owned(),
                });
            }
        } else if line.contains("->") {
            let parts: Vec<&str> = line.split("->").collect();
            for pair in parts.windows(2) {
                let (from, label) = parse_node_ref(pair[0]);
                let (to, _) = parse_node_ref(pair[1]);
                if from.is_empty() || to.is_empty() {
                    continue;
                }
                for id in [&from, &to] {
                    if !node_index.contains_key(id.as_str()) {
                        node_index.insert(id.clone(), nodes.len());
                        nodes.push(FlowNode {
                            id: id.clone(),
                            kind: "operation".into(),
                            label: id.clone(),
                        });
                    }
                }
                edges.push(FlowEdge { from, to, label });
            }
        }
    }
    if nodes.is_empty() {
        return None;
    }
    // Simple layered BFS layout from roots.
    let mut has_incoming = vec![false; nodes.len()];
    for e in &edges {
        if let Some(&to) = node_index.get(&e.to) {
            has_incoming[to] = true;
        }
    }
    let mut depth = vec![usize::MAX; nodes.len()];
    let mut queue = std::collections::VecDeque::new();
    for (i, inc) in has_incoming.iter().enumerate() {
        if !inc {
            depth[i] = 0;
            queue.push_back(i);
        }
    }
    if queue.is_empty() {
        depth[0] = 0;
        queue.push_back(0);
    }
    while let Some(cur) = queue.pop_front() {
        let cur_id = &nodes[cur].id;
        for e in &edges {
            if &e.from == cur_id
                && let Some(&next) = node_index.get(&e.to)
                && depth[next] == usize::MAX
            {
                depth[next] = depth[cur] + 1;
                queue.push_back(next);
            }
        }
    }
    for d in &mut depth {
        if *d == usize::MAX {
            *d = 0;
        }
    }
    let max_depth = *depth.iter().max().unwrap_or(&0);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_depth + 1];
    for (i, &d) in depth.iter().enumerate() {
        layers[d].push(i);
    }
    let col_w = 180.0f32;
    let row_h = 92.0f32;
    let node_w = 136.0f32;
    let node_h = 44.0f32;
    let max_cols = layers.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let pad = 28.0f32;
    let width = max_cols as f32 * col_w + pad * 2.0;
    let height = (max_depth + 1) as f32 * row_h + pad * 2.0;
    let mut pos: Vec<(f32, f32)> = vec![(0.0, 0.0); nodes.len()];
    for (layer_idx, layer) in layers.iter().enumerate() {
        let total_w = layer.len() as f32 * col_w;
        let start_x = (width - total_w) * 0.5 + col_w * 0.5;
        let cy = pad + layer_idx as f32 * row_h + node_h * 0.5 + 8.0;
        for (pos_idx, &node_idx) in layer.iter().enumerate() {
            pos[node_idx] = (start_x + pos_idx as f32 * col_w, cy);
        }
    }
    let t = theme(dark);
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" font-family="{FONT}" font-size="13">"#
    );
    let _ = write!(
        svg,
        r#"<defs><marker id="arr" markerWidth="8" markerHeight="6" refX="7" refY="3" orient="auto"><polygon points="0 0, 8 3, 0 6" fill="{}"/></marker></defs>"#,
        t.stroke
    );
    let _ = write!(
        svg,
        r#"<rect width="{width}" height="{height}" rx="8" fill="{}"/>"#,
        t.bg
    );
    for e in &edges {
        let (Some(&a), Some(&b)) = (node_index.get(&e.from), node_index.get(&e.to)) else {
            continue;
        };
        let ((x1, y1), (x2, y2)) = (pos[a], pos[b]);
        let sy = y1 + node_h * 0.5;
        let ey = y2 - node_h * 0.5;
        if (y2 - y1).abs() < 1.0 {
            let (sx, ex) = if x2 > x1 {
                (x1 + node_w * 0.5, x2 - node_w * 0.5)
            } else {
                (x1 - node_w * 0.5, x2 + node_w * 0.5)
            };
            let _ = write!(
                svg,
                r#"<line x1="{sx}" y1="{y1}" x2="{ex}" y2="{y2}" stroke="{}" stroke-width="1.5" marker-end="url(#arr)"/>"#,
                t.stroke
            );
            if let Some(lbl) = &e.label {
                let _ = write!(
                    svg,
                    r#"<text x="{}" y="{}" text-anchor="middle" fill="{}" font-size="11">{}</text>"#,
                    (sx + ex) * 0.5,
                    y1 - 6.0,
                    t.muted,
                    esc(lbl)
                );
            }
        } else if y2 > y1 {
            let mid_y = (sy + ey) * 0.5;
            let _ = write!(
                svg,
                r#"<path d="M {x1} {sy} C {x1} {mid_y}, {x2} {mid_y}, {x2} {ey}" fill="none" stroke="{}" stroke-width="1.5" marker-end="url(#arr)"/>"#,
                t.stroke
            );
            if let Some(lbl) = &e.label {
                let _ = write!(
                    svg,
                    r#"<text x="{}" y="{}" text-anchor="middle" fill="{}" font-size="11">{}</text>"#,
                    (x1 + x2) * 0.5 + 12.0,
                    mid_y - 4.0,
                    t.muted,
                    esc(lbl)
                );
            }
        } else {
            // Back-edge routed cleanly along the right margin.
            let rx = x1.max(x2) + node_w * 0.5 + 22.0;
            let _ = write!(
                svg,
                r#"<path d="M {} {y1} L {rx} {y1} L {rx} {y2} L {} {y2}" fill="none" stroke="{}" stroke-width="1.4" stroke-dasharray="4 3" marker-end="url(#arr)"/>"#,
                x1 + node_w * 0.5,
                x2 + node_w * 0.5,
                t.stroke
            );
        }
    }
    for (i, n) in nodes.iter().enumerate() {
        let (cx, cy) = pos[i];
        let (x, y) = (cx - node_w * 0.5, cy - node_h * 0.5);
        let fill = if n.kind == "start" || n.kind == "end" {
            t.accent
        } else {
            t.surface
        };
        let text_fill = if n.kind == "start" || n.kind == "end" {
            "#ffffff"
        } else {
            t.fg
        };
        let stroke = if n.kind == "start" || n.kind == "end" {
            t.accent
        } else {
            t.stroke
        };
        match n.kind.as_str() {
            "start" | "end" => {
                let _ = write!(
                    svg,
                    r#"<rect x="{x}" y="{y}" width="{node_w}" height="{node_h}" rx="22" fill="{fill}" stroke="{stroke}" stroke-width="1.5"/>"#
                );
            }
            "condition" => {
                let hh = node_h * 0.62;
                let hw = node_w * 0.54;
                let _ = write!(
                    svg,
                    r#"<polygon points="{cx},{} {},{cy} {cx},{} {},{cy}" fill="{fill}" stroke="{stroke}" stroke-width="1.5"/>"#,
                    cy - hh,
                    cx + hw,
                    cy + hh,
                    cx - hw
                );
            }
            "inputoutput" => {
                let s = 12.0;
                let _ = write!(
                    svg,
                    r#"<polygon points="{},{y} {},{y} {},{} {x},{}" fill="{fill}" stroke="{stroke}" stroke-width="1.5"/>"#,
                    x + s,
                    x + node_w,
                    x + node_w - s,
                    y + node_h,
                    y + node_h
                );
            }
            "subroutine" => {
                let _ = write!(
                    svg,
                    r#"<rect x="{x}" y="{y}" width="{node_w}" height="{node_h}" rx="4" fill="{fill}" stroke="{stroke}" stroke-width="1.5"/>"#
                );
                let _ = write!(
                    svg,
                    r#"<line x1="{}" y1="{y}" x2="{}" y2="{}" stroke="{stroke}" stroke-width="1.2"/><line x1="{}" y1="{y}" x2="{}" y2="{}" stroke="{stroke}" stroke-width="1.2"/>"#,
                    x + 10.0,
                    x + 10.0,
                    y + node_h,
                    x + node_w - 10.0,
                    x + node_w - 10.0,
                    y + node_h
                );
            }
            _ => {
                let _ = write!(
                    svg,
                    r#"<rect x="{x}" y="{y}" width="{node_w}" height="{node_h}" rx="6" fill="{fill}" stroke="{stroke}" stroke-width="1.5"/>"#
                );
            }
        }
        let label = esc(&truncate_chars(&n.label, 20));
        let _ = write!(
            svg,
            r#"<text x="{cx}" y="{}" text-anchor="middle" dominant-baseline="middle" fill="{text_fill}" font-weight="500">{label}</text>"#,
            cy + 0.5
        );
    }
    svg.push_str("</svg>");
    Some(svg)
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        let mut s: String = text.chars().take(max.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

// ---------------------------------------------------------------------------
// js-sequence
// ---------------------------------------------------------------------------

enum SeqItem {
    Message {
        from: usize,
        to: usize,
        text: String,
        dashed: bool,
    },
    Note {
        from: usize,
        to: usize,
        side: &'static str,
        text: String,
    },
}

fn render_sequence(source: &str, dark: bool) -> Option<String> {
    let mut title: Option<String> = None;
    let mut actors: Vec<String> = Vec::new();
    let mut actor_idx: HashMap<String, usize> = HashMap::new();
    let mut items: Vec<SeqItem> = Vec::new();
    let mut ensure_actor = |name: &str| -> usize {
        let clean = name.trim();
        if let Some(&i) = actor_idx.get(clean) {
            return i;
        }
        let i = actors.len();
        actors.push(clean.to_owned());
        actor_idx.insert(clean.to_owned(), i);
        i
    };
    for line in source.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("Title:")
            .or_else(|| line.strip_prefix("title:"))
        {
            title = Some(rest.trim().to_owned());
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("participant ")
            .or_else(|| line.strip_prefix("Participant "))
        {
            let name = rest.split(" as ").next().unwrap_or(rest).trim();
            if !name.is_empty() {
                ensure_actor(name);
            }
            continue;
        }
        let lower = line.to_lowercase();
        if lower.starts_with("note ")
            && let Some((head, text)) = line[5..].split_once(':')
        {
            let head_l = head.trim().to_lowercase();
            let (side, who) = if let Some(w) = head_l.strip_prefix("left of ") {
                ("left", &head.trim()[8..8 + w.len()])
            } else if let Some(w) = head_l.strip_prefix("right of ") {
                ("right", &head.trim()[9..9 + w.len()])
            } else if let Some(w) = head_l.strip_prefix("over ") {
                ("over", &head.trim()[5..5 + w.len()])
            } else {
                continue;
            };
            let (a, b) = who.split_once(',').unwrap_or((who, who));
            let from = ensure_actor(a);
            let to = ensure_actor(b);
            items.push(SeqItem::Note {
                from,
                to,
                side,
                text: text.trim().to_owned(),
            });
            continue;
        }
        let arrow = ["-->>", "-->", "->>", "->"]
            .into_iter()
            .find(|a| line.contains(a));
        if let Some(arrow) = arrow
            && let Some((left, right_all)) = line.split_once(arrow)
        {
            let (to_name, msg) = right_all.split_once(':').unwrap_or((right_all, ""));
            let from = ensure_actor(left);
            let to = ensure_actor(to_name);
            items.push(SeqItem::Message {
                from,
                to,
                text: msg.trim().to_owned(),
                dashed: arrow.starts_with("--"),
            });
        }
    }
    if actors.is_empty() || items.is_empty() {
        return None;
    }
    let gap = 156.0f32;
    let box_w = 112.0f32;
    let box_h = 34.0f32;
    let pad = 32.0f32;
    let title_h = if title.is_some() { 30.0 } else { 0.0 };
    let row_h = 46.0f32;
    // Notes and messages to oneself may go past the first and the last actor.
    let text_w = |text: &str, max: usize| text.chars().count().min(max) as f32 * 6.4;
    let note_w = |text: &str| (text_w(text, 28) + 18.0).max(114.0);
    let center = |idx: usize| idx as f32 * gap + gap * 0.5;
    let (mut from_x, mut to_x) = (0.0f32, actors.len() as f32 * gap);
    for item in &items {
        let (a, b) = match item {
            SeqItem::Message { from, to, text, .. } if from == to => {
                (center(*from), center(*from) + 48.0 + text_w(text, 34))
            }
            SeqItem::Message { .. } => continue,
            SeqItem::Note { from, to, side, text } => {
                let (xa, xb, w) = (center(*from), center(*to), note_w(text));
                match *side {
                    "left" => (xa - 8.0 - w, xa),
                    "right" => (xa, xa + 8.0 + w),
                    _ => ((xa + xb - w) * 0.5, (xa + xb + w) * 0.5),
                }
            }
        };
        (from_x, to_x) = (from_x.min(a), to_x.max(b));
    }
    let width = to_x - from_x + pad * 2.0;
    let top_y = pad + title_h;
    let lifeline_start = top_y + box_h;
    let lifeline_end = lifeline_start + items.len() as f32 * row_h + 24.0;
    let height = lifeline_end + box_h + pad;
    let cx_of = |idx: usize| pad - from_x + center(idx);
    let t = theme(dark);
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" font-family="{FONT}" font-size="12">"#
    );
    let _ = write!(
        svg,
        r#"<defs><marker id="sq" markerWidth="8" markerHeight="6" refX="7" refY="3" orient="auto"><polygon points="0 0, 8 3, 0 6" fill="{}"/></marker></defs>"#,
        t.accent
    );
    let _ = write!(
        svg,
        r#"<rect width="{width}" height="{height}" rx="8" fill="{}"/>"#,
        t.bg
    );
    if let Some(title) = title {
        let _ = write!(
            svg,
            r#"<text x="{}" y="{}" text-anchor="middle" fill="{}" font-size="15" font-weight="600">{}</text>"#,
            width * 0.5,
            pad + 12.0,
            t.fg,
            esc(&title)
        );
    }
    for (i, actor) in actors.iter().enumerate() {
        let cx = cx_of(i);
        let _ = write!(
            svg,
            r#"<line x1="{cx}" y1="{lifeline_start}" x2="{cx}" y2="{lifeline_end}" stroke="{}" stroke-dasharray="4 4" stroke-width="1.2"/>"#,
            t.stroke
        );
        for by in [top_y, lifeline_end] {
            let _ = write!(
                svg,
                r#"<rect x="{}" y="{by}" width="{box_w}" height="{box_h}" rx="5" fill="{}" stroke="{}" stroke-width="1.4"/>"#,
                cx - box_w * 0.5,
                t.surface,
                t.stroke
            );
            let _ = write!(
                svg,
                r#"<text x="{cx}" y="{}" text-anchor="middle" dominant-baseline="middle" fill="{}" font-weight="600">{}</text>"#,
                by + box_h * 0.5 + 0.5,
                t.fg,
                esc(&truncate_chars(actor, 16))
            );
        }
    }
    for (row, item) in items.iter().enumerate() {
        let y = lifeline_start + 26.0 + row as f32 * row_h;
        match item {
            SeqItem::Message {
                from,
                to,
                text,
                dashed,
            } => {
                let (x1, x2) = (cx_of(*from), cx_of(*to));
                let dash = if *dashed {
                    r#" stroke-dasharray="5 3""#
                } else {
                    ""
                };
                if from == to {
                    let _ = write!(
                        svg,
                        r#"<path d="M {x1} {y} L {} {y} L {} {} L {x1} {}" fill="none" stroke="{}" stroke-width="1.5"{dash} marker-end="url(#sq)"/>"#,
                        x1 + 38.0,
                        x1 + 38.0,
                        y + 20.0,
                        y + 20.0,
                        t.accent
                    );
                    let _ = write!(
                        svg,
                        r#"<text x="{}" y="{}" fill="{}" font-size="11">{}</text>"#,
                        x1 + 44.0,
                        y + 13.0,
                        t.fg,
                        esc(&truncate_chars(text, 34))
                    );
                } else {
                    let _ = write!(
                        svg,
                        r#"<line x1="{x1}" y1="{y}" x2="{x2}" y2="{y}" stroke="{}" stroke-width="1.5"{dash} marker-end="url(#sq)"/>"#,
                        t.accent
                    );
                    let _ = write!(
                        svg,
                        r#"<text x="{}" y="{}" text-anchor="middle" fill="{}" font-size="11">{}</text>"#,
                        (x1 + x2) * 0.5,
                        y - 6.0,
                        t.fg,
                        esc(&truncate_chars(text, 34))
                    );
                }
            }
            SeqItem::Note {
                from,
                to,
                side,
                text,
            } => {
                let (xa, xb) = (cx_of(*from), cx_of(*to));
                let (nx, nw) = match *side {
                    "left" => (xa - 8.0 - note_w(text), note_w(text)),
                    "right" => (xa + 8.0, note_w(text)),
                    _ => {
                        let w = ((xb - xa).abs() + 112.0).max(note_w(text));
                        ((xa + xb - w) * 0.5, w)
                    }
                };
                let _ = write!(
                    svg,
                    r#"<rect x="{nx}" y="{}" width="{nw}" height="24" rx="4" fill="{}" stroke="{}" stroke-width="1"/>"#,
                    y - 12.0,
                    if dark { "#3b3520" } else { "#fef3c7" },
                    if dark { "#d97706" } else { "#f59e0b" }
                );
                let _ = write!(
                    svg,
                    r#"<text x="{}" y="{}" text-anchor="middle" dominant-baseline="middle" fill="{}" font-size="11">{}</text>"#,
                    nx + nw * 0.5,
                    y + 0.5,
                    t.fg,
                    esc(&truncate_chars(text, 28))
                );
            }
        }
    }
    svg.push_str("</svg>");
    Some(svg)
}

// ---------------------------------------------------------------------------
// Vega-Lite / Vega (inline data.values subset)
// ---------------------------------------------------------------------------

fn render_vega_lite(source: &str, dark: bool) -> Option<String> {
    let spec: Value = serde_json::from_str(source).ok()?;
    // Never fetch remote URLs (`data.url`).
    if spec.pointer("/data/url").is_some() {
        return None;
    }
    let values = spec
        .pointer("/data/values")
        .and_then(Value::as_array)
        .filter(|arr| !arr.is_empty())?;
    let mark = match spec.get("mark") {
        Some(Value::String(s)) => s.as_str(),
        Some(Value::Object(map)) => map.get("type").and_then(Value::as_str)?,
        _ => return None,
    };
    if !matches!(mark, "bar" | "line" | "point" | "circle" | "area" | "arc" | "rule") {
        return None;
    }
    let title = spec.get("title").and_then(|v| match v {
        Value::String(s) => Some(s.as_str()),
        Value::Object(m) => m.get("text").and_then(Value::as_str),
        _ => None,
    });
    let width = spec
        .get("width")
        .and_then(Value::as_f64)
        .map_or(520.0f32, |w| (w as f32).clamp(240.0, 960.0));
    let height = spec
        .get("height")
        .and_then(Value::as_f64)
        .map_or(300.0f32, |h| (h as f32).clamp(180.0, 640.0));
    let t = theme(dark);
    if mark == "arc" {
        let theta_field = spec
            .pointer("/encoding/theta/field")
            .and_then(Value::as_str)?;
        let color_field = spec
            .pointer("/encoding/color/field")
            .and_then(Value::as_str);
        let slices: Vec<(String, f64)> = values
            .iter()
            .filter_map(|row| {
                let v = row.get(theta_field)?.as_f64()?.max(0.0);
                let k = color_field
                    .and_then(|f| row.get(f))
                    .map(|val| match val {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    })
                    .unwrap_or_default();
                Some((k, v))
            })
            .collect();
        let total: f64 = slices.iter().map(|(_, v)| *v).sum();
        if total <= 0.0 {
            return None;
        }
        return Some(render_pie(&slices, total, title, width, height, &t));
    }
    let x_field = spec.pointer("/encoding/x/field").and_then(Value::as_str)?;
    let y_field = spec.pointer("/encoding/y/field").and_then(Value::as_str)?;
    let color_field = spec
        .pointer("/encoding/color/field")
        .and_then(Value::as_str);
    let points: Vec<(String, f64, usize)> = {
        let mut color_map: HashMap<String, usize> = HashMap::new();
        values
            .iter()
            .filter_map(|row| {
                let x = match row.get(x_field)? {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                let y = row.get(y_field)?.as_f64()?;
                let s = color_field
                    .and_then(|f| row.get(f))
                    .map(|v| {
                        let key = match v {
                            Value::String(s) => s.clone(),
                            other => other.to_string(),
                        };
                        let next = color_map.len();
                        *color_map.entry(key).or_insert(next)
                    })
                    .unwrap_or(0);
                Some((x, y, s))
            })
            .collect()
    };
    if points.is_empty() {
        return None;
    }
    let y_max = points
        .iter()
        .map(|(_, y, _)| *y)
        .fold(0.0f64, f64::max)
        .max(1.0);
    let y_min = points
        .iter()
        .map(|(_, y, _)| *y)
        .fold(0.0f64, f64::min);
    let span = (y_max - y_min).max(1e-6);
    let left = 56.0f32;
    let right = 24.0f32;
    let top = if title.is_some() { 42.0f32 } else { 22.0f32 };
    let bottom = 44.0f32;
    let plot_w = width - left - right;
    let plot_h = height - top - bottom;
    let y_px = |v: f64| top + plot_h - ((v - y_min) / span) as f32 * plot_h;
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" font-family="{FONT}" font-size="11">"#
    );
    let _ = write!(
        svg,
        r#"<rect width="{width}" height="{height}" rx="8" fill="{}"/>"#,
        t.bg
    );
    if let Some(title) = title {
        let _ = write!(
            svg,
            r#"<text x="{}" y="24" text-anchor="middle" fill="{}" font-size="14" font-weight="600">{}</text>"#,
            width * 0.5,
            t.fg,
            esc(title)
        );
    }
    // Grid lines and Y ticks, with the decimals the steps need: 12.5 is not 12.
    let scale = 10f64.powi((3 - span.max(1e-6).log10().floor() as i32).max(0));
    for step in 0..=4 {
        let val = y_min + span * (step as f64 / 4.0);
        let y = y_px(val);
        let _ = write!(
            svg,
            r#"<line x1="{left}" y1="{y}" x2="{}" y2="{y}" stroke="{}" stroke-opacity="0.25"/>"#,
            left + plot_w,
            t.stroke
        );
        let _ = write!(
            svg,
            r#"<text x="{}" y="{}" text-anchor="end" dominant-baseline="middle" fill="{}">{}</text>"#,
            left - 8.0,
            y,
            t.muted,
            (val * scale).round() / scale
        );
    }
    let _ = write!(
        svg,
        r#"<line x1="{left}" y1="{}" x2="{}" y2="{}" stroke="{}"/>"#,
        top + plot_h,
        left + plot_w,
        top + plot_h,
        t.stroke
    );
    let n = points.len();
    let step_x = plot_w / n.max(1) as f32;
    let x_center = |i: usize| left + i as f32 * step_x + step_x * 0.5;
    let zero_y = y_px(y_min.max(0.0).min(y_max));
    match mark {
        "bar" => {
            let bw = (step_x * 0.68).max(4.0);
            for (i, (_, y, s)) in points.iter().enumerate() {
                let top_y = y_px(*y).min(zero_y);
                let bh = (y_px(*y) - zero_y).abs().max(1.0);
                let _ = write!(
                    svg,
                    r#"<rect x="{}" y="{top_y}" width="{bw}" height="{bh}" rx="2" fill="{}"/>"#,
                    x_center(i) - bw * 0.5,
                    SERIES[s % SERIES.len()]
                );
            }
        }
        "line" | "area" => {
            let mut d = String::new();
            for (i, (_, y, _)) in points.iter().enumerate() {
                let cmd = if i == 0 { "M" } else { "L" };
                let _ = write!(d, "{cmd} {} {} ", x_center(i), y_px(*y));
            }
            if mark == "area" {
                let _ = write!(
                    svg,
                    r#"<path d="{d} L {} {zero_y} L {} {zero_y} Z" fill="{}" fill-opacity="0.22"/>"#,
                    x_center(n - 1),
                    x_center(0),
                    SERIES[0]
                );
            }
            let _ = write!(
                svg,
                r#"<path d="{d}" fill="none" stroke="{}" stroke-width="2.2"/>"#,
                SERIES[0]
            );
            for (i, (_, y, s)) in points.iter().enumerate() {
                let _ = write!(
                    svg,
                    r#"<circle cx="{}" cy="{}" r="3.5" fill="{}"/>"#,
                    x_center(i),
                    y_px(*y),
                    SERIES[s % SERIES.len()]
                );
            }
        }
        "point" | "circle" => {
            for (i, (_, y, s)) in points.iter().enumerate() {
                let _ = write!(
                    svg,
                    r#"<circle cx="{}" cy="{}" r="5" fill="{}" fill-opacity="0.85"/>"#,
                    x_center(i),
                    y_px(*y),
                    SERIES[s % SERIES.len()]
                );
            }
        }
        "rule" => {
            for (i, (_, y, s)) in points.iter().enumerate() {
                let yy = y_px(*y);
                let _ = write!(
                    svg,
                    r#"<line x1="{left}" y1="{yy}" x2="{}" y2="{yy}" stroke="{}" stroke-width="1.6"/>"#,
                    left + plot_w,
                    SERIES[(s + i) % SERIES.len()]
                );
            }
        }
        _ => return None,
    }
    // X labels (thin out when dense).
    let every = (n / 10).max(1);
    for (i, (label, _, _)) in points.iter().enumerate().step_by(every) {
        let _ = write!(
            svg,
            r#"<text x="{}" y="{}" text-anchor="middle" fill="{}">{}</text>"#,
            x_center(i),
            top + plot_h + 18.0,
            t.muted,
            esc(&truncate_chars(label, 12))
        );
    }
    svg.push_str("</svg>");
    Some(svg)
}

fn render_pie(
    slices: &[(String, f64)],
    total: f64,
    title: Option<&str>,
    width: f32,
    height: f32,
    t: &Theme,
) -> String {
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" font-family="{FONT}" font-size="11">"#
    );
    let _ = write!(
        svg,
        r#"<rect width="{width}" height="{height}" rx="8" fill="{}"/>"#,
        t.bg
    );
    if let Some(title) = title {
        let _ = write!(
            svg,
            r#"<text x="{}" y="24" text-anchor="middle" fill="{}" font-size="14" font-weight="600">{}</text>"#,
            width * 0.5,
            t.fg,
            esc(title)
        );
    }
    let cx = width * 0.36;
    let cy = height * 0.54;
    let r = (width.min(height) * 0.34).max(40.0);
    let mut angle = -std::f64::consts::FRAC_PI_2;
    for (idx, (_, val)) in slices.iter().enumerate() {
        let sweep = (val / total) * std::f64::consts::TAU;
        let x1 = cx + (angle.cos() as f32) * r;
        let y1 = cy + (angle.sin() as f32) * r;
        let end = angle + sweep;
        let x2 = cx + (end.cos() as f32) * r;
        let y2 = cy + (end.sin() as f32) * r;
        let large = u8::from(sweep > std::f64::consts::PI);
        let _ = write!(
            svg,
            r#"<path d="M {cx} {cy} L {x1} {y1} A {r} {r} 0 {large} 1 {x2} {y2} Z" fill="{}" stroke="{}" stroke-width="1.2"/>"#,
            SERIES[idx % SERIES.len()],
            t.bg
        );
        angle = end;
    }
    let lx = width * 0.68;
    for (idx, (label, val)) in slices.iter().take(8).enumerate() {
        let ly = height * 0.24 + idx as f32 * 20.0;
        let _ = write!(
            svg,
            r#"<rect x="{lx}" y="{}" width="10" height="10" rx="2" fill="{}"/>"#,
            ly - 5.0,
            SERIES[idx % SERIES.len()]
        );
        let pct = (val / total) * 100.0;
        let _ = write!(
            svg,
            r#"<text x="{}" y="{ly}" dominant-baseline="middle" fill="{}">{} ({pct:.0}%)</text>"#,
            lx + 16.0,
            t.fg,
            esc(&truncate_chars(label, 14))
        );
    }
    svg.push_str("</svg>");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_flowchart_js() {
        let src = "st=>start: Start\nop=>operation: Process\ncond=>condition: Ok?\ne=>end: End\nst->op->cond\ncond(yes)->e\ncond(no)->op\n";
        let svg = render_extra_svg("flow", src, false).unwrap();
        assert!(svg.contains("<svg") && svg.contains("Start") && svg.contains("polygon"));
    }

    #[test]
    fn notes_stay_inside_the_sequence() {
        let source = "A->B: x\nNote right of B: a note longer than usual\nNote left of A: b";
        let svg = render_extra_svg("sequence", source, false).unwrap();
        let number = |text: &str, name: &str| -> f32 {
            let rest = text.split_once(&format!(" {name}=\"")).unwrap().1;
            rest.split('"').next().unwrap().parse().unwrap()
        };
        let width = number(&svg, "width");
        for note in svg.split("<rect").filter(|rect| rect.contains("height=\"24\"")) {
            let x = number(note, "x");
            assert!(x > 0. && x + number(note, "width") < width, "{note}");
        }
    }

    #[test]
    fn renders_js_sequence() {
        let src = "Title: Auth\nAlice->Bob: Hello\nNote right of Bob: Think\nBob-->>Alice: OK\n";
        let svg = render_extra_svg("sequence", src, true).unwrap();
        assert!(svg.contains("<svg") && svg.contains("Auth") && svg.contains("Alice") && svg.contains("Think"));
    }

    #[test]
    fn renders_vega_lite_and_refuses_remote_url() {
        let bar = r#"{"title":"Sales","data":{"values":[{"a":"Q1","b":10},{"a":"Q2","b":25}]},"mark":"bar","encoding":{"x":{"field":"a"},"y":{"field":"b"}}}"#;
        let svg = render_extra_svg("vega-lite", bar, false).unwrap();
        assert!(svg.contains("<svg") && svg.contains("Sales") && svg.contains("<rect"));

        let pie = r#"{"data":{"values":[{"k":"A","v":30},{"k":"B","v":70}]},"mark":"arc","encoding":{"theta":{"field":"v"},"color":{"field":"k"}}}"#;
        assert!(render_extra_svg("vega-lite", pie, false).unwrap().contains("<path"));

        let remote = r#"{"data":{"url":"https://example.com/data.json"},"mark":"bar","encoding":{"x":{"field":"a"},"y":{"field":"b"}}}"#;
        assert!(render_extra_svg("vega-lite", remote, false).is_none());
    }
}

//! The Rust port of `facade.ts`: values for the recording around `log_analysis`.
#![forbid(unsafe_code)]

#[path = "log_analysis.rs"]
mod log_analysis;

use serde_json::{Value, json};

/// Port of `timestamp` (`facade.ts:9`).
pub fn timestamp(line: String) -> Result<Option<Value>, String> {
    Ok(log_analysis::timestamp(&line).map(|span| json!({ "start": span.start, "end": span.end })))
}

/// Port of `level` (`facade.ts:13`).
pub fn level(line: String) -> Result<Option<Value>, String> {
    let found = log_analysis::level(&line);
    Ok(found.map(|(span, level)| json!({ "start": span.start, "end": span.end, "level": level })))
}

/// Port of `analyze` (`facade.ts:18`).
pub async fn analyze(text: String) -> Result<Value, String> {
    let log = log_analysis::analyze(&text);
    Ok(json!({ "head": log.head, "level": log.level, "counts": log.counts }))
}

/// Port of `filter` (`facade.ts:23`).
pub async fn filter(text: String, levels: Vec<f64>, query: String) -> Result<Value, String> {
    let log = log_analysis::analyze(&text);
    // A number that is no level filters everything out, as in a JavaScript `Set`.
    let exact = |level: &f64| {
        if (level.fract(), *level >= 0., *level < 255.) == (0., true, true) {
            *level as u8
        } else {
            255
        }
    };
    let levels = levels.iter().map(exact).collect();
    let (visible, occurrences) = log_analysis::filter(&log, &levels, &query);
    Ok(json!({ "visible": visible, "occurrences": occurrences }))
}

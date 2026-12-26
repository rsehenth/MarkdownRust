//! `perf <file> <runs>`: milliseconds of analysis and of one filter, without a language boundary.
#[path = "../../unit/rust/facade-rs/src/log_analysis.rs"]
#[allow(dead_code)]
mod log_analysis;
use std::time::Instant;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let text = std::fs::read_to_string(arguments.next().unwrap()).unwrap();
    let runs: usize = arguments.next().unwrap().parse().unwrap();
    for _ in 0..runs {
        let begin = Instant::now();
        let log = log_analysis::analyze(&text);
        let analyzed = begin.elapsed();
        let begin = Instant::now();
        let (visible, _) = log_analysis::filter(&log, &[3].into(), "request");
        println!("{:.2} {:.2} {} {:?}", analyzed.as_secs_f64() * 1e3, begin.elapsed().as_secs_f64() * 1e3, visible.len(), log.counts);
    }
}

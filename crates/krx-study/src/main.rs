//! krx-study — 너구리 trading rule event-study runner.
//!
//! Usage:
//!   cargo run --release -p krx-study -- \
//!     [--data-dir ~/hades/data] \
//!     [--corpus /Users/junhoyeo/trading-bot/corpus] \
//!     [--out /Users/junhoyeo/trading-bot/docs/research/event-studies]

use krx_study::{
    labels::load_labels,
    s_p1, s_p3_trail, s_p4, s_p5, s_p6, s_p9, s_p10, s_p11, s_p12, s_p13, s_seasonality,
    StudyHeadline, StudyPaths,
};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    let data_dir = parse_arg(&args, "--data-dir")
        .unwrap_or_else(|| {
            dirs_from_home("hades/data")
        });
    let corpus_dir = parse_arg(&args, "--corpus")
        .unwrap_or_else(|| {
            dirs_from_home("trading-bot/corpus")
        });
    let out_dir = parse_arg(&args, "--out")
        .unwrap_or_else(|| {
            dirs_from_home("trading-bot/docs/research/event-studies")
        });

    println!("krx-study starting");
    println!("  data_dir:   {}", data_dir.display());
    println!("  corpus_dir: {}", corpus_dir.display());
    println!("  out_dir:    {}", out_dir.display());

    std::fs::create_dir_all(&out_dir).expect("cannot create out_dir");

    let labels = load_labels(&corpus_dir).unwrap_or_else(|e| {
        eprintln!("Warning: could not load daily_labels.json: {e}");
        std::collections::HashMap::new()
    });

    let paths = StudyPaths::new(&data_dir, &corpus_dir, &out_dir);

    println!("\nRunning studies...");

    let mut headlines: Vec<StudyHeadline> = Vec::new();

    macro_rules! run_study {
        ($name:expr, $module:expr) => {{
            print!("  {} ... ", $name);
            let _ = std::io::Write::flush(&mut std::io::stdout());
            let h = $module;
            println!("{} (n={}, {})", h.verdict, h.n, h.primary_metric);
            headlines.push(h);
        }};
    }

    run_study!("P1 (all markets)", s_p1::run(&paths, &labels));
    run_study!("P4 first candle", s_p4::run(&paths, &labels));
    run_study!("P5 relative strength", s_p5::run(&paths, &labels));
    run_study!("P6 weekly failures", s_p6::run(&paths, &labels));
    run_study!("P9 breadth AUC", s_p9::run(&paths, &labels));
    run_study!("P10 ATH gap", s_p10::run(&paths, &labels));
    run_study!("P11 ETF spike", s_p11::run(&paths, &labels));
    run_study!("P12 crowding", s_p12::run(&paths, &labels));
    run_study!("P13 calendar", s_p13::run(&paths, &labels));
    run_study!("P3-trail", s_p3_trail::run(&paths, &labels));
    run_study!("Seasonality", s_seasonality::run(&paths, &labels));

    // Write summary.md
    write_summary(&out_dir, &headlines);
    println!("\nDone. Reports written to {}", out_dir.display());
}

fn parse_arg(args: &[String], flag: &str) -> Option<PathBuf> {
    for i in 0..args.len() {
        if args[i] == flag {
            if i + 1 < args.len() {
                return Some(expand_tilde(&args[i + 1]));
            }
        }
    }
    None
}

fn expand_tilde(s: &str) -> PathBuf {
    if s.starts_with("~/") {
        let home = std::env::var("HOME").unwrap_or_default();
        PathBuf::from(format!("{}/{}", home, &s[2..]))
    } else {
        PathBuf::from(s)
    }
}

fn dirs_from_home(suffix: &str) -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(format!("{}/{}", home, suffix))
}

fn write_summary(out_dir: &std::path::Path, headlines: &[StudyHeadline]) {
    let mut md = String::from(
        "# Event Studies — Summary\n\n\
         > Pre-registered criteria: trading-bot/docs/preregistration.md\n\n\
         | Study | n | Primary metric | Verdict | Criterion |\n\
         |---|---|---|---|---|\n",
    );

    for h in headlines {
        md.push_str(&format!(
            "| {} | {} | {} | **{}** | {} |\n",
            h.name, h.n, h.primary_metric, h.verdict, h.criterion
        ));
    }

    md.push_str("\n## Interpretation\n\n");
    md.push_str("- **VALIDATED**: direction correct, effect ≥ minimum, n ≥ minimum sample.\n");
    md.push_str("- **CONDITIONAL**: direction correct but effect weaker than minimum OR n too small. Usable as a feature, not a rule.\n");
    md.push_str("- **REJECTED**: direction wrong or ~zero effect. Goes in the report as \"anecdote, not edge\".\n");
    md.push_str("\nA REJECTED verdict does not get quietly dropped. Per preregistration.md: if P11 fails, it ships as a risk rule (asymmetric cost), labeled \"discipline rule, not statistical edge\".\n");

    let path = out_dir.join("summary.md");
    std::fs::write(&path, md).expect("cannot write summary.md");
    println!("\nSummary written to {}", path.display());
}

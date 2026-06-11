//! Episode replayer binary.
//!
//! Usage: cargo run -p krx-strategy --bin replay --release
//!
//! Output:
//!   - PASS/FAIL table to stdout
//!   - Markdown report to docs/research/episode-replay.md

use std::path::PathBuf;

use krx_strategy::replay::{render_markdown, run_replay};
use krx_strategy::StrategyConfig;

fn main() {
    let data_dir = PathBuf::from("/Users/junhoyeo/hades/data");
    let episodes_path =
        PathBuf::from("/Users/junhoyeo/trading-bot/packages/corpus-parser/episodes.json");
    let sector_map_path =
        PathBuf::from("/Users/junhoyeo/trading-bot/corpus/sector_map.json");
    let ewy_path = data_dir.join("overseas/EWY.parquet");
    let ewy_path = if ewy_path.exists() { Some(ewy_path) } else { None };

    let out_path =
        PathBuf::from("/Users/junhoyeo/trading-bot/docs/research/episode-replay.md");

    let cfg = StrategyConfig::default();

    eprintln!("Running episode replay...");
    let start = std::time::Instant::now();

    match run_replay(
        &episodes_path,
        &data_dir,
        &sector_map_path,
        ewy_path.as_deref(),
        &cfg,
    ) {
        Ok(results) => {
            let elapsed = start.elapsed();
            eprintln!("Replay completed in {:.1}s", elapsed.as_secs_f64());

            // Print table to stdout.
            let pass_count =
                results.iter().filter(|r| matches!(r.verdict, krx_strategy::replay::Verdict::Pass)).count();
            println!("\n=== Episode Replay Results ===");
            println!("{:3} {:<45} {:<20} {:<6}  Evidence", "#", "Episode", "Kind", "Result");
            println!("{}", "-".repeat(120));
            for (i, r) in results.iter().enumerate() {
                println!(
                    "{:3} {:<45} {:<20} {:<6}  {}",
                    i + 1,
                    truncate(&r.title, 45),
                    truncate(&r.kind, 20),
                    r.verdict,
                    truncate(&r.evidence, 60),
                );
            }
            println!("\nPass rate: {}/{}", pass_count, results.len());

            // Write markdown.
            let md = render_markdown(&results);
            match std::fs::write(&out_path, &md) {
                Ok(_) => println!("Report: {out_path:?}"),
                Err(e) => eprintln!("Write error: {e}"),
            }
        }
        Err(e) => {
            eprintln!("ERROR: {e}");
            std::process::exit(1);
        }
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        // Find the largest char boundary at or before max-1 bytes.
        let end = s
            .char_indices()
            .map(|(i, _)| i)
            .filter(|&i| i <= max.saturating_sub(1))
            .last()
            .unwrap_or(0);
        format!("{}…", &s[..end])
    }
}

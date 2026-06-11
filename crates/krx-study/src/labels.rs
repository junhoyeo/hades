//! Load and index daily S/A/B/C market labels from corpus/daily_labels.json.

use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Deserialize)]
struct LabelRecord {
    date: String,
    grade: String,
}

/// Map from YYYYMMDD integer to grade string ("S", "A", "B", "C").
pub type LabelMap = HashMap<i32, String>;

pub fn load_labels(corpus_dir: &Path) -> Result<LabelMap, String> {
    let path = corpus_dir.join("daily_labels.json");
    let data = std::fs::read_to_string(&path)
        .map_err(|e| format!("labels read {:?}: {e}", path))?;
    let records: Vec<LabelRecord> =
        serde_json::from_str(&data).map_err(|e| format!("labels parse: {e}"))?;
    let mut map = HashMap::new();
    for r in records {
        // date format: "YYYY-MM-DD"
        if let Ok(d) = parse_date(&r.date) {
            map.insert(d, r.grade);
        }
    }
    Ok(map)
}

fn parse_date(s: &str) -> Result<i32, ()> {
    // "YYYY-MM-DD" → YYYYMMDD
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() != 3 {
        return Err(());
    }
    let y: i32 = parts[0].parse().map_err(|_| ())?;
    let m: i32 = parts[1].parse().map_err(|_| ())?;
    let d: i32 = parts[2].parse().map_err(|_| ())?;
    Ok(y * 10000 + m * 100 + d)
}

/// Bucket for regime decomposition.
/// If the date has a label → use it ("S", "A", "B", "C").
/// Otherwise → year bucket ("2023", "2024", "2025", "2026").
pub fn regime_bucket(date: i32, labels: &LabelMap) -> String {
    if let Some(grade) = labels.get(&date) {
        grade.clone()
    } else {
        let year = date / 10000;
        year.to_string()
    }
}

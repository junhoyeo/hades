//! `SectorMap` — static sector taxonomy for P2/P6/P12 computations.
//!
//! Provenance: taxonomy extracted from dated trading records (너구리 weekly notes).
//!
//! # Caveat
//! This is a **v0 static mapping**: the sector assignments were read from a
//! single dated corpus snapshot and do not reflect the true point-in-time
//! composition (e.g. a stock entering a theme in 2025 will be missing from
//! pre-2025 history). PIT-accurate sector dating (extracting the week each
//! stock was added to each theme) is a known required refinement before
//! using P2/P12 for pre-2025 backtests.

use std::collections::BTreeMap;
use std::path::Path;

/// Sector → member symbols.  Loaded once; treated as read-only thereafter.
///
/// Backed by `BTreeMap` (not `HashMap`) for DETERMINISM: `sectors()` iterates
/// in sorted order and `reverse` resolves a multi-sector symbol to its
/// alphabetically-first sector stably. With `HashMap`, iteration order varied
/// run-to-run, which propagated into S3 candidate order and `sector_of` →
/// nondeterministic backtest fills under cash constraints.
#[derive(Clone, Debug, Default)]
pub struct SectorMap {
    /// sector name → list of symbol codes
    pub map: BTreeMap<String, Vec<String>>,
    /// symbol → first sector (lexicographically) it appears in
    pub(crate) reverse: BTreeMap<String, String>,
}

impl SectorMap {
    /// Build a `SectorMap` from an on-disk JSON file of the shape
    /// `{"SECTOR": ["symbol", ...], ...}`.
    pub fn from_json_file(path: &Path) -> Result<Self, String> {
        let data = std::fs::read_to_string(path)
            .map_err(|e| format!("sector_map read {path:?}: {e}"))?;
        // Parse into a BTreeMap so sector iteration is sorted/stable.
        let raw: BTreeMap<String, Vec<String>> =
            serde_json::from_str(&data)
                .map_err(|e| format!("sector_map parse {path:?}: {e}"))?;
        let mut reverse = BTreeMap::new();
        for (sector, syms) in &raw {
            for sym in syms {
                reverse.entry(sym.clone()).or_insert_with(|| sector.clone());
            }
        }
        Ok(Self { map: raw, reverse })
    }

    /// Returns the first sector this symbol belongs to, or `None`.
    pub fn sector_of(&self, symbol: &str) -> Option<&str> {
        self.reverse.get(symbol).map(|s| s.as_str())
    }

    /// All sectors.
    pub fn sectors(&self) -> impl Iterator<Item = &str> {
        self.map.keys().map(|s| s.as_str())
    }

    /// Members of a sector (empty slice if unknown).
    pub fn members(&self, sector: &str) -> &[String] {
        self.map.get(sector).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_tmp(json: &str) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(json.as_bytes()).unwrap();
        f
    }

    #[test]
    fn load_and_reverse_lookup() {
        let f = write_tmp(r#"{"방산":["000080","010140"],"이차전지":["006400","373220"]}"#);
        let sm = SectorMap::from_json_file(f.path()).unwrap();
        assert_eq!(sm.sector_of("000080"), Some("방산"));
        assert_eq!(sm.sector_of("006400"), Some("이차전지"));
        assert_eq!(sm.sector_of("ZZZZZZ"), None);
    }

    #[test]
    fn members_roundtrip() {
        let f = write_tmp(r#"{"원전":["082850","009540"]}"#);
        let sm = SectorMap::from_json_file(f.path()).unwrap();
        let mut m = sm.members("원전").to_vec();
        m.sort();
        assert_eq!(m, vec!["009540", "082850"]);
    }

    #[test]
    fn missing_file_is_error() {
        let r = SectorMap::from_json_file(Path::new("/tmp/__does_not_exist__.json"));
        assert!(r.is_err());
    }
}

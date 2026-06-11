//! Core types for the strategy layer — all serde-serializable (decision log JSON).

use serde::{Deserialize, Serialize};

// ─── Portfolio ────────────────────────────────────────────────────────────────

/// Trail line assigned to a position; governs the exit MA.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TrailLine {
    Sma5,
    Sma10,
    Sma20,
}

/// One open position.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Position {
    pub symbol: String,
    /// Number of shares held.
    pub shares: i64,
    /// Entry price (KRW per share).
    pub entry_price: i64,
    /// Entry date (YYYYMMDD).
    pub entry_date: i32,
    /// Trail line governing exit.
    pub trail: TrailLine,
    /// Theme/sector label (from sector_map).
    pub theme: Option<String>,
}

/// The full portfolio state.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Portfolio {
    /// Cash balance in KRW.
    pub cash: i64,
    pub positions: Vec<Position>,
    /// True when leveraged exposure (1.3×) is active.
    pub leverage_on: bool,
}

impl Portfolio {
    pub fn new(cash: i64) -> Self {
        Self { cash, positions: Vec::new(), leverage_on: false }
    }

    /// Equity = cash + mark-to-market value of all positions at the given
    /// close prices.  `price_of` returns the current close for a symbol.
    pub fn equity<F>(&self, price_of: F) -> i64
    where
        F: Fn(&str) -> Option<i64>,
    {
        let pos_value: i64 = self
            .positions
            .iter()
            .filter_map(|p| price_of(&p.symbol).map(|px| p.shares * px))
            .sum();
        self.cash + pos_value
    }

    /// Current weight of a position (0..1) relative to total equity.
    pub fn weight_of<F>(&self, symbol: &str, price_of: F) -> f64
    where
        F: Fn(&str) -> Option<i64>,
    {
        let eq = self.equity(&price_of) as f64;
        if eq <= 0.0 {
            return 0.0;
        }
        self.positions
            .iter()
            .find(|p| p.symbol == symbol)
            .and_then(|p| price_of(&p.symbol).map(|px| (p.shares * px) as f64 / eq))
            .unwrap_or(0.0)
    }
}

// ─── Regime ───────────────────────────────────────────────────────────────────

/// R1 market grade.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dial {
    S, // 최상; ~100% exposure + leverage gate
    A, // 양호; 100% no leverage
    B, // 경계; ≤50%
    C, // 회피; ≤10%
}

impl Dial {
    /// Maximum gross exposure as a fraction of equity (not counting leverage).
    pub fn exposure_cap(&self, leverage_on: bool) -> f64 {
        match self {
            Dial::S => {
                if leverage_on {
                    1.3
                } else {
                    1.0
                }
            }
            Dial::A => 1.0,
            Dial::B => 0.5,
            Dial::C => 0.1,
        }
    }
}

/// Reward archetype the market is currently paying.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Archetype {
    Breakout,  // P4 first-candle leaders
    Pullback,  // first touch of 10-day MA in uptrend
    Reversion, // 빈집 mean reversion
}

/// ETF spike record carried in regime state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EtfSpikeInfo {
    pub date: i32,
    pub ratio: f64,
}

/// Full regime state output by the dial computation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegimeState {
    pub dial: Dial,
    /// Effective gross exposure cap (accounts for leverage).
    pub exposure_cap: f64,
    /// Total turnover on the anchor date (KRW).
    pub turnover_total: i64,
    /// P9 breadth count (시총 5천억+ & +15%).
    pub breadth_count: usize,
    /// P6 weekly failure count.
    pub weekly_failures: usize,
    /// Most recent P11 spike, if any.
    pub etf_spike: Option<EtfSpikeInfo>,
    /// P13 upcoming risk windows.
    pub risk_windows: Vec<krx_signals::RiskWindow>,
    /// R2 reward archetype.
    pub reward_archetype: Archetype,
}

// ─── Actions & Candidates ─────────────────────────────────────────────────────

/// What to do with an existing or new position.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ActionKind {
    /// Exit the full position.
    Exit,
    /// Reduce to `to_weight` fraction of equity.
    Reduce { to_weight: f64 },
    /// Cut leveraged exposure (leverage_on = false).
    CutLeverage,
}

/// A portfolio action emitted by decide().
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Action {
    /// The symbol this action applies to (empty for CutLeverage).
    pub symbol: String,
    pub kind: ActionKind,
    /// Reason string in 너구리's lexicon.
    pub reason: String,
}

/// Entry plan for a new candidate.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EntryPlan {
    /// True = execute at T+1 open (standard). False = do not enter yet.
    pub at_next_open: bool,
}

/// A new buy candidate.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candidate {
    pub symbol: String,
    /// Composite score (for ranking).
    pub score: f64,
    /// Target weight of equity (0..1).
    pub weight: f64,
    pub entry: EntryPlan,
    pub stop: TrailLine,
    pub reasons: Vec<String>,
}

/// The full output of `decide()` for one trading day.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decision {
    pub date: i32,
    pub regime: RegimeState,
    /// Exit/reduce/cut-leverage actions on existing positions.
    pub actions: Vec<Action>,
    /// New buy candidates (entries to execute at T+1 open).
    pub candidates: Vec<Candidate>,
    /// Non-blocking diagnostic warnings.
    pub warnings: Vec<String>,
}

// ─── Strategy config ──────────────────────────────────────────────────────────

/// Bundled configuration for all strategy parameters.
#[derive(Clone, Debug)]
pub struct StrategyConfig {
    /// P10 top-N for S4 (default 30).
    pub p10_top_n: usize,
    /// P4 config for S1.
    pub p4: krx_signals::P4Config,
    /// P2 config.
    pub p2: krx_signals::P2Config,
    /// P9 config.
    pub p9: krx_signals::P9Config,
    /// P6 config.
    pub p6: krx_signals::P6Config,
    /// P13 horizon days.
    pub p13_horizon: i32,
    /// 20-day RS threshold for daily re-justification exit.
    pub rs_exit_threshold: f64,
    /// S2 theme age (sessions) after which stop tightens and entries blocked.
    pub theme_age_max: usize,
    /// S1 missed-leader cutoff: skip if close > base_high * this factor.
    pub missed_leader_mult: f64,
    /// S3 bottom quartile: sector 20d turnover share in bottom N% of 120d history.
    pub s3_bottom_quartile: f64,
}

impl Default for StrategyConfig {
    fn default() -> Self {
        Self {
            p10_top_n: 30,
            p4: krx_signals::P4Config::default(),
            p2: krx_signals::P2Config::default(),
            p9: krx_signals::P9Config::default(),
            p6: krx_signals::P6Config::default(),
            p13_horizon: 5,
            rs_exit_threshold: -0.10,
            theme_age_max: 40,
            missed_leader_mult: 1.25,
            s3_bottom_quartile: 0.25,
        }
    }
}

// ─── Aux inputs ───────────────────────────────────────────────────────────────

/// Optional auxiliary inputs bundled for decide().
pub struct Aux<'a> {
    /// Sector map for P2/P12/S1/S3 computations.
    pub sector_map: &'a krx_signals::SectorMap,
    /// EWY clamped series for P11 (None = unavailable / skip spike check).
    pub ewy_series: Option<&'a krx_view::series::ClampedSeries>,
    /// Calendar view for P13 risk windows.
    pub calendar: Option<&'a krx_view::calendar::CalendarView>,
}

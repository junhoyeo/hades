use sqlx::SqlitePool;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

use krx_backtest_core::strategy::{
    BacktestConfig, BacktestResult, DEFAULT_LOW_VOLATILITY_LOOKBACK,
    DEFAULT_MEAN_REVERSION_LOOKBACK, DEFAULT_RELATIVE_STRENGTH_LOOKBACK, EnsembleConfig,
    EntryMethod, FilterPreset, MarketFilter, RotationPeriod, SelectionMethod, StockFilter,
    TradeLog, WeightedMethod, calculate_momentum, calculate_volume_breakout, ensemble_select,
    execute_trade_detailed, filter_universe_extended, first_trading_day_in_range,
    generate_monthly_periods, generate_weekly_periods, get_entry_day, get_historical_data,
    last_trading_day_in_range, run_detailed_backtest, score_low_volatility, score_mean_reversion,
    select_top_n,
};
use krx_data::{
    DataProvider, ForeignFlowLoader, ForeignFlowParams, OHLCV, ParquetDataProvider, Symbol,
};
use krx_market::calendar::KrxCalendar;

use crate::routes::backtest::{BacktestRequest, EnsembleMethodConfig, SelectionConfig};
use crate::state::WsMessage;

pub struct BacktestService {
    db: SqlitePool,
    data_provider: Arc<RwLock<ParquetDataProvider>>,
    stock_names: Arc<HashMap<String, String>>,
    ws_sender: tokio::sync::broadcast::Sender<WsMessage>,
}

impl BacktestService {
    pub fn new(
        db: SqlitePool,
        data_provider: Arc<RwLock<ParquetDataProvider>>,
        stock_names: Arc<HashMap<String, String>>,
        ws_sender: tokio::sync::broadcast::Sender<WsMessage>,
    ) -> Self {
        Self {
            db,
            data_provider,
            stock_names,
            ws_sender,
        }
    }

    pub async fn run_backtest(&self, job_id: String, req: BacktestRequest) {
        self.send_progress(&job_id, "running", 0.05, "Starting backtest...");

        let _ = sqlx::query(
            "UPDATE backtest_jobs SET status = 'running', progress = 0.05 WHERE id = ?",
        )
        .bind(&job_id)
        .execute(&self.db)
        .await;

        self.send_progress(&job_id, "running", 0.1, "Loading OHLCV data...");

        let (start_date, end_date) = match Self::resolve_window(&req) {
            Ok(w) => w,
            Err(e) => {
                self.send_progress(&job_id, "failed", 0.0, &e);
                let _ = sqlx::query(
                    "UPDATE backtest_jobs SET status = 'failed', error_message = ? WHERE id = ?",
                )
                .bind(&e)
                .bind(&job_id)
                .execute(&self.db)
                .await;
                return;
            }
        };

        let all_data = match self.load_all_data(&req.market, start_date, end_date).await {
            Ok(data) => data,
            Err(e) => {
                self.send_progress(
                    &job_id,
                    "failed",
                    0.0,
                    &format!("Failed to load data: {}", e),
                );
                let _ = sqlx::query(
                    "UPDATE backtest_jobs SET status = 'failed', error_message = ? WHERE id = ?",
                )
                .bind(e.to_string())
                .bind(&job_id)
                .execute(&self.db)
                .await;
                return;
            }
        };

        let stock_count = all_data.len();
        tracing::info!("Loaded {} stocks for backtest job {}", stock_count, job_id);
        self.send_progress(
            &job_id,
            "running",
            0.3,
            &format!("Loaded {} stocks, running backtest...", stock_count),
        );

        let _ = sqlx::query("UPDATE backtest_jobs SET progress = 0.3 WHERE id = ?")
            .bind(&job_id)
            .execute(&self.db)
            .await;

        let config = match self.build_config(&req) {
            Ok(c) => c,
            Err(e) => {
                self.send_progress(
                    &job_id,
                    "failed",
                    0.0,
                    &format!("Invalid configuration: {}", e),
                );
                let _ = sqlx::query(
                    "UPDATE backtest_jobs SET status = 'failed', error_message = ? WHERE id = ?",
                )
                .bind(&e)
                .bind(&job_id)
                .execute(&self.db)
                .await;
                return;
            }
        };
        let universe: Vec<String> = all_data.keys().cloned().collect();

        let is_ensemble = self.is_ensemble_mode(&req);
        let ensemble_methods =
            if let Some(SelectionConfig::Ensemble { methods }) = &req.selection_config {
                Some(methods.clone())
            } else {
                None
            };

        if is_ensemble {
            self.send_progress(
                &job_id,
                "running",
                0.4,
                "Executing ensemble trading strategy...",
            );
        } else {
            self.send_progress(&job_id, "running", 0.4, "Executing trading strategy...");
        }

        let (result, trades) = if is_ensemble {
            let methods = match ensemble_methods.as_ref() {
                Some(m) => m,
                None => {
                    let err_msg = "Internal error: ensemble mode enabled but no methods configured";
                    tracing::error!("{}", err_msg);
                    self.send_progress(&job_id, "failed", 0.0, err_msg);
                    let _ = sqlx::query("UPDATE backtest_jobs SET status = 'failed', error_message = ? WHERE id = ?")
                        .bind(err_msg)
                        .bind(&job_id)
                        .execute(&self.db)
                        .await;
                    return;
                }
            };
            tracing::info!("Running ensemble backtest with {} methods", methods.len());
            match self.run_ensemble_backtest(&req, &universe, &all_data, methods) {
                Ok(r) => r,
                Err(e) => {
                    self.send_progress(
                        &job_id,
                        "failed",
                        0.0,
                        &format!("Ensemble configuration error: {}", e),
                    );
                    let _ = sqlx::query("UPDATE backtest_jobs SET status = 'failed', error_message = ? WHERE id = ?")
                        .bind(&e)
                        .bind(&job_id)
                        .execute(&self.db)
                        .await;
                    return;
                }
            }
        } else {
            run_detailed_backtest(&config, &universe, &all_data)
        };

        self.send_progress(
            &job_id,
            "running",
            0.7,
            "Calculating performance metrics...",
        );

        let _ = sqlx::query("UPDATE backtest_jobs SET progress = 0.7 WHERE id = ?")
            .bind(&job_id)
            .execute(&self.db)
            .await;

        let (win_rate, avg_win, avg_loss, best_trade, worst_trade) =
            self.calculate_metrics(&trades);

        self.send_progress(&job_id, "running", 0.85, "Saving results to database...");

        let _ = sqlx::query("UPDATE backtest_jobs SET progress = 0.85 WHERE id = ?")
            .bind(&job_id)
            .execute(&self.db)
            .await;

        let result_id = Uuid::new_v4().to_string();
        let strategy_name = if let Some(methods) = ensemble_methods.as_ref() {
            self.get_ensemble_strategy_name(&config, methods)
        } else {
            format!(
                "{}-{}-{}-{}-{}",
                config.market.name(),
                config.filter_preset.name(),
                config.rotation.name(),
                config.selection.name(),
                config.entry.name()
            )
        };

        let selection_method_name = if is_ensemble {
            "Ensemble".to_string()
        } else {
            config.selection.name().to_string()
        };

        let custom_filter_json = req
            .custom_filter
            .as_ref()
            .and_then(|f| serde_json::to_string(f).ok());
        let selection_config_json = req
            .selection_config
            .as_ref()
            .and_then(|c| serde_json::to_string(c).ok());

        let insert_result = sqlx::query(
            r#"INSERT INTO backtest_results (
                id, job_id, strategy_name, filter_preset, rotation_period, 
                selection_method, entry_method, market_filter, total_return, 
                win_rate, avg_win, avg_loss, max_win, max_loss, num_trades,
                sharpe_ratio, max_drawdown, final_value, custom_filter, selection_config
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(&result_id)
        .bind(&job_id)
        .bind(&strategy_name)
        .bind(config.filter_preset.name())
        .bind(config.rotation.name())
        .bind(&selection_method_name)
        .bind(config.entry.name())
        .bind(config.market.name())
        .bind(result.total_return)
        .bind(win_rate)
        .bind(avg_win)
        .bind(avg_loss)
        .bind(best_trade)
        .bind(worst_trade)
        .bind(result.num_trades as i32)
        .bind::<Option<f64>>(None)
        .bind::<Option<f64>>(None)
        .bind(result.final_value)
        .bind(&custom_filter_json)
        .bind(&selection_config_json)
        .execute(&self.db)
        .await;

        if let Err(e) = insert_result {
            tracing::error!("Failed to insert backtest result: {}", e);
            self.send_progress(
                &job_id,
                "failed",
                0.0,
                &format!("Failed to save results: {}", e),
            );
            let _ = sqlx::query(
                "UPDATE backtest_jobs SET status = 'failed', error_message = ? WHERE id = ?",
            )
            .bind(e.to_string())
            .bind(&job_id)
            .execute(&self.db)
            .await;
            return;
        }

        for trade in &trades {
            let pnl = trade.portfolio_after - trade.portfolio_before;
            let stock_name = self.stock_names.get(&trade.symbol).cloned();

            let _ = sqlx::query(
                r#"INSERT INTO trade_logs (
                    result_id, symbol, stock_name, period_label, signal,
                    entry_date, exit_date, entry_price, exit_price, 
                    shares, pnl, pnl_pct
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
            )
            .bind(&result_id)
            .bind(&trade.symbol)
            .bind(&stock_name)
            .bind(&trade.period_label)
            .bind(trade.momentum_or_volume_signal)
            .bind(trade.entry_date)
            .bind(trade.exit_date)
            .bind(trade.entry_price as f64)
            .bind(trade.exit_price as f64)
            .bind(trade.shares)
            .bind(pnl)
            .bind(trade.return_pct)
            .execute(&self.db)
            .await;
        }

        let _ = sqlx::query("UPDATE backtest_jobs SET status = 'completed', progress = 1.0, completed_at = datetime('now') WHERE id = ?")
            .bind(&job_id)
            .execute(&self.db)
            .await;

        self.send_progress(
            &job_id,
            "completed",
            1.0,
            &format!(
                "Backtest complete! Return: {:.2}%, {} trades",
                result.total_return, result.num_trades
            ),
        );

        tracing::info!(
            "Backtest job {} completed: {:.2}% return, {} trades, final_value: {}",
            job_id,
            result.total_return,
            result.num_trades,
            result.final_value
        );
    }

    /// Default backtest window start (YYYYMMDD) when the request omits one.
    const DEFAULT_START_DATE: i32 = 20240101;

    /// Resolves the data window for a request.
    ///
    /// The end date defaults to **today in KST**, not a hardcoded year-end. The old
    /// hardcoded `20251231` meant every backtest silently dropped anything newer,
    /// and `BacktestRequest` had no date fields so the caller could not tell.
    fn resolve_window(req: &BacktestRequest) -> Result<(i32, i32), String> {
        let start = req.start_date.unwrap_or(Self::DEFAULT_START_DATE);
        let end = req.end_date.unwrap_or_else(Self::today_kst_yyyymmdd);
        if start > end {
            return Err(format!(
                "start_date {} is after end_date {}",
                start, end
            ));
        }
        Ok((start, end))
    }

    /// Today in KST as YYYYMMDD. The KRX trading day is a KST calendar day, so a
    /// UTC "today" would roll over 9 hours late and miss the current session.
    fn today_kst_yyyymmdd() -> i32 {
        let kst = chrono::FixedOffset::east_opt(9 * 3600).expect("valid KST offset");
        chrono::Utc::now()
            .with_timezone(&kst)
            .format("%Y%m%d")
            .to_string()
            .parse()
            .expect("YYYYMMDD always parses as i32")
    }

    async fn load_all_data(
        &self,
        market: &str,
        start_date: i32,
        end_date: i32,
    ) -> Result<HashMap<String, Vec<OHLCV>>, String> {
        let mut all_data = HashMap::new();
        let mut provider = self.data_provider.write().await;

        let symbols_to_load: Vec<(String, String)> = self
            .stock_names
            .iter()
            .filter(|(symbol, _name)| {
                let is_kospi = symbol.starts_with('0');
                match market.to_lowercase().as_str() {
                    "kospi" => is_kospi,
                    "kosdaq" => !is_kospi,
                    _ => true,
                }
            })
            .map(|(s, n)| (s.clone(), n.clone()))
            .collect();

        let total_symbols = symbols_to_load.len();
        tracing::info!(
            "Loading {} symbols for market filter: {} (window {}..={})",
            total_symbols,
            market,
            start_date,
            end_date
        );

        for (symbol, _name) in symbols_to_load {
            let sym = Symbol::new(&symbol);

            if provider.load_symbol(&sym).await.is_ok()
                && let Ok(bars) = provider.get_ohlcv(&sym, start_date, end_date).await
                && !bars.is_empty()
            {
                all_data.insert(symbol, bars);
            }
        }

        if all_data.is_empty() {
            return Err("No data loaded for the specified market".to_string());
        }

        Ok(all_data)
    }

    fn build_config(&self, req: &BacktestRequest) -> Result<BacktestConfig, String> {
        let filter_preset = match req.filter_preset.to_lowercase().as_str() {
            "conservative" => FilterPreset::Conservative,
            "aggressive" => FilterPreset::Aggressive,
            _ => FilterPreset::Moderate,
        };

        let rotation = match req.rotation.to_lowercase().as_str() {
            "weekly" => RotationPeriod::Weekly,
            _ => RotationPeriod::Monthly,
        };

        let selection = self.resolve_selection_method(req)?;

        let entry = match req.entry.to_lowercase().as_str() {
            "gapdown" | "gap_down" => EntryMethod::GapDown,
            _ => EntryMethod::Day1,
        };

        let market = match req.market.to_lowercase().as_str() {
            "kospi" => MarketFilter::KospiOnly,
            "kosdaq" => MarketFilter::KosdaqOnly,
            _ => MarketFilter::All,
        };

        let mut config = BacktestConfig::new(filter_preset, rotation, selection, entry, market);

        if let Some(ref custom) = req.custom_filter
            && let Some(min_trading_value) = custom.min_avg_trading_value
        {
            config.min_avg_value_override = Some(min_trading_value);
        }

        Ok(config)
    }

    fn resolve_selection_method(&self, req: &BacktestRequest) -> Result<SelectionMethod, String> {
        if let Some(ref selection_config) = req.selection_config {
            match selection_config {
                SelectionConfig::Single { method } => self.string_to_selection_method(method),
                SelectionConfig::Ensemble { .. } => Ok(SelectionMethod::Momentum),
            }
        } else {
            self.string_to_selection_method(&req.selection)
        }
    }

    fn string_to_selection_method(&self, method: &str) -> Result<SelectionMethod, String> {
        match method.to_lowercase().as_str() {
            "momentum" => Ok(SelectionMethod::Momentum),
            "volume_breakout" | "volumebreakout" | "volume" => Ok(SelectionMethod::VolumeBreakout),
            "foreign_flow" | "foreignflow" => {
                Ok(SelectionMethod::ForeignFlow(ForeignFlowParams::default()))
            }
            "random" => Ok(SelectionMethod::Random),
            "mean_reversion" | "meanreversion" => Ok(SelectionMethod::MeanReversion {
                lookback: DEFAULT_MEAN_REVERSION_LOOKBACK,
            }),
            "relative_strength" | "relativestrength" => Ok(SelectionMethod::RelativeStrength {
                lookback: DEFAULT_RELATIVE_STRENGTH_LOOKBACK,
            }),
            "low_volatility" | "lowvolatility" => Ok(SelectionMethod::LowVolatility {
                lookback: DEFAULT_LOW_VOLATILITY_LOOKBACK,
            }),
            _ => Err(format!(
                "Unknown selection method: '{}'. Valid methods are: momentum, volume_breakout (or volume, volumebreakout), \
                foreign_flow (or foreignflow), random, mean_reversion (or meanreversion), relative_strength (or relativestrength), low_volatility (or lowvolatility)",
                method
            )),
        }
    }

    fn is_ensemble_mode(&self, req: &BacktestRequest) -> bool {
        matches!(
            &req.selection_config,
            Some(SelectionConfig::Ensemble { .. })
        )
    }

    fn build_ensemble_config(
        &self,
        methods: &[EnsembleMethodConfig],
    ) -> Result<EnsembleConfig, String> {
        let mut weighted_methods: Vec<WeightedMethod> = Vec::with_capacity(methods.len());
        for m in methods {
            let selection_method = self.string_to_selection_method(&m.method)?;
            weighted_methods.push(WeightedMethod::new(selection_method, m.weight));
        }

        let mut config = EnsembleConfig::new(weighted_methods);
        config.normalize();
        Ok(config)
    }

    fn calculate_method_scores(
        &self,
        candidates: &[String],
        selection_date: i32,
        lookback_days: usize,
        all_data: &HashMap<String, Vec<OHLCV>>,
        methods: &[EnsembleMethodConfig],
    ) -> HashMap<String, HashMap<String, f64>> {
        let mut method_scores: HashMap<String, HashMap<String, f64>> = HashMap::new();

        for method_config in methods {
            let method_name = method_config.method.to_lowercase();
            let mut scores: HashMap<String, f64> = HashMap::new();

            match method_name.as_str() {
                "momentum" => {
                    let all_scores: Vec<(String, f64)> = candidates
                        .iter()
                        .filter_map(|symbol| {
                            let hist = get_historical_data(all_data, symbol, selection_date);
                            calculate_momentum(&hist, lookback_days)
                                .map(|score| (symbol.clone(), score))
                        })
                        .collect();

                    if !all_scores.is_empty() {
                        let min = all_scores
                            .iter()
                            .map(|(_, s)| *s)
                            .fold(f64::INFINITY, f64::min);
                        let max = all_scores
                            .iter()
                            .map(|(_, s)| *s)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let range = max - min;

                        for (symbol, raw_score) in all_scores {
                            let normalized = if range > 0.0 {
                                ((raw_score - min) / range) * 100.0
                            } else {
                                50.0
                            };
                            scores.insert(symbol, normalized);
                        }
                    }
                }
                "volume_breakout" | "volumebreakout" | "volume" => {
                    let all_scores: Vec<(String, f64)> = candidates
                        .iter()
                        .filter_map(|symbol| {
                            let hist = get_historical_data(all_data, symbol, selection_date);
                            calculate_volume_breakout(&hist, lookback_days)
                                .map(|score| (symbol.clone(), score))
                        })
                        .collect();

                    if !all_scores.is_empty() {
                        let min = all_scores
                            .iter()
                            .map(|(_, s)| *s)
                            .fold(f64::INFINITY, f64::min);
                        let max = all_scores
                            .iter()
                            .map(|(_, s)| *s)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let range = max - min;

                        for (symbol, raw_score) in all_scores {
                            let normalized = if range > 0.0 {
                                ((raw_score - min) / range) * 100.0
                            } else {
                                50.0
                            };
                            scores.insert(symbol, normalized);
                        }
                    }
                }
                "foreign_flow" | "foreignflow" => {
                    let flow_scores = self.calculate_foreign_flow_scores(
                        candidates,
                        selection_date,
                        lookback_days,
                        all_data,
                    );
                    for (symbol, score) in flow_scores {
                        scores.insert(symbol, score);
                    }
                }
                "random" => {
                    for (i, symbol) in candidates.iter().enumerate() {
                        let pseudo_random = ((selection_date as usize + i * 7919) % 100) as f64;
                        scores.insert(symbol.clone(), pseudo_random);
                    }
                }
                "mean_reversion" | "meanreversion" => {
                    let all_scores: Vec<(String, f64)> = candidates
                        .iter()
                        .filter_map(|symbol| {
                            let hist = get_historical_data(all_data, symbol, selection_date);
                            score_mean_reversion(&hist, DEFAULT_MEAN_REVERSION_LOOKBACK)
                                .map(|score| (symbol.clone(), score))
                        })
                        .collect();

                    if !all_scores.is_empty() {
                        let min = all_scores
                            .iter()
                            .map(|(_, s)| *s)
                            .fold(f64::INFINITY, f64::min);
                        let max = all_scores
                            .iter()
                            .map(|(_, s)| *s)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let range = max - min;

                        for (symbol, raw_score) in all_scores {
                            let normalized = if range > 0.0 {
                                ((raw_score - min) / range) * 100.0
                            } else {
                                50.0
                            };
                            scores.insert(symbol, normalized);
                        }
                    }
                }
                "relative_strength" | "relativestrength" => {
                    let momentum_scores: Vec<(String, f64)> = candidates
                        .iter()
                        .filter_map(|symbol| {
                            let hist = get_historical_data(all_data, symbol, selection_date);
                            calculate_momentum(&hist, lookback_days)
                                .map(|score| (symbol.clone(), score))
                        })
                        .collect();

                    if !momentum_scores.is_empty() {
                        let benchmark = momentum_scores.iter().map(|(_, s)| *s).sum::<f64>()
                            / momentum_scores.len() as f64;
                        let rs_scores: Vec<(String, f64)> = momentum_scores
                            .into_iter()
                            .map(|(symbol, momentum)| (symbol, momentum - benchmark))
                            .collect();

                        let min = rs_scores
                            .iter()
                            .map(|(_, s)| *s)
                            .fold(f64::INFINITY, f64::min);
                        let max = rs_scores
                            .iter()
                            .map(|(_, s)| *s)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let range = max - min;

                        for (symbol, raw_score) in rs_scores {
                            let normalized = if range > 0.0 {
                                ((raw_score - min) / range) * 100.0
                            } else {
                                50.0
                            };
                            scores.insert(symbol, normalized);
                        }
                    }
                }
                "low_volatility" | "lowvolatility" => {
                    let all_scores: Vec<(String, f64)> = candidates
                        .iter()
                        .filter_map(|symbol| {
                            let hist = get_historical_data(all_data, symbol, selection_date);
                            score_low_volatility(&hist, DEFAULT_LOW_VOLATILITY_LOOKBACK)
                                .map(|score| (symbol.clone(), score))
                        })
                        .collect();

                    if !all_scores.is_empty() {
                        let min = all_scores
                            .iter()
                            .map(|(_, s)| *s)
                            .fold(f64::INFINITY, f64::min);
                        let max = all_scores
                            .iter()
                            .map(|(_, s)| *s)
                            .fold(f64::NEG_INFINITY, f64::max);
                        let range = max - min;

                        for (symbol, raw_score) in all_scores {
                            let normalized = if range > 0.0 {
                                ((raw_score - min) / range) * 100.0
                            } else {
                                50.0
                            };
                            scores.insert(symbol, normalized);
                        }
                    }
                }
                _ => {}
            }

            if !scores.is_empty() {
                method_scores.insert(method_name, scores);
            }
        }

        method_scores
    }

    fn run_ensemble_backtest(
        &self,
        req: &BacktestRequest,
        universe: &[String],
        all_data: &HashMap<String, Vec<OHLCV>>,
        ensemble_methods: &[EnsembleMethodConfig],
    ) -> Result<(BacktestResult, Vec<TradeLog>), String> {
        let calendar = KrxCalendar::load_2025();
        let config = self.build_config(req)?;
        let mut filter = StockFilter::from_preset(config.filter_preset);
        if let Some(min_val) = config.min_avg_value_override {
            filter.min_avg_value = min_val;
        }
        if let Some(ref custom) = req.custom_filter {
            if let Some(top_n) = custom.market_cap_top_n {
                filter.market_cap_top_n = Some(top_n as usize);
            }
            if let Some(min_months) = custom.min_listing_months {
                filter.min_listing_months = Some(min_months);
            }
        }
        let market_cap_dir = Path::new("./data/market_cap");
        let lookback_days = config.rotation.lookback_days();
        let ensemble_config = self.build_ensemble_config(ensemble_methods)?;

        let periods = match config.rotation {
            RotationPeriod::Weekly => generate_weekly_periods(),
            RotationPeriod::Monthly => generate_monthly_periods(),
        };

        let mut portfolio = config.initial_capital;
        let mut num_trades = 0;
        let mut total_stocks_passed = 0usize;
        let mut period_count = 0usize;
        let mut trade_logs: Vec<TradeLog> = Vec::new();

        for period in &periods {
            let selection_date =
                first_trading_day_in_range(&calendar, period.start_date, period.end_date);
            let end_date = last_trading_day_in_range(&calendar, period.start_date, period.end_date);

            let filtered = filter_universe_extended(
                universe,
                &filter,
                selection_date,
                all_data,
                Some(market_cap_dir),
            );
            let stocks_count = filtered.len();
            total_stocks_passed += stocks_count;
            period_count += 1;

            if filtered.is_empty() {
                continue;
            }

            let method_scores = self.calculate_method_scores(
                &filtered,
                selection_date,
                lookback_days,
                all_data,
                ensemble_methods,
            );

            let ensemble_results = ensemble_select(&filtered, &method_scores, &ensemble_config);
            let selected_symbols = select_top_n(ensemble_results.clone(), config.basket_size);
            let actual_k = selected_symbols.len();

            if actual_k == 0 {
                continue;
            }

            let capital_per_stock = portfolio / actual_k as i64;
            let mut period_end_value = 0i64;
            let mut period_trades = 0;

            let score_map: HashMap<String, f64> = ensemble_results.into_iter().collect();

            for symbol in &selected_symbols {
                let period_bars: Vec<OHLCV> = all_data
                    .get(symbol)
                    .map(|bars| {
                        bars.iter()
                            .filter(|b| b.date >= selection_date && b.date <= end_date)
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();

                if period_bars.is_empty() {
                    period_end_value += capital_per_stock;
                    continue;
                }

                let entry_idx = get_entry_day(config.entry, &period_bars);

                if let Some(exec) =
                    execute_trade_detailed(&period_bars, entry_idx, capital_per_stock)
                {
                    period_end_value += exec.new_value;
                    period_trades += 1;

                    let signal_value = score_map.get(symbol).copied().unwrap_or(0.0);

                    trade_logs.push(TradeLog {
                        period_label: period.label.clone(),
                        symbol: symbol.clone(),
                        momentum_or_volume_signal: signal_value,
                        entry_date: exec.entry_date,
                        entry_price: exec.entry_price,
                        exit_date: exec.exit_date,
                        exit_price: exec.exit_price,
                        shares: exec.shares,
                        return_pct: exec.return_pct,
                        portfolio_before: capital_per_stock,
                        portfolio_after: exec.new_value,
                        stocks_in_universe: stocks_count,
                    });
                } else {
                    period_end_value += capital_per_stock;
                }
            }

            portfolio = period_end_value;
            num_trades += period_trades;
        }

        let total_return = (portfolio as f64 / config.initial_capital as f64 - 1.0) * 100.0;
        let avg_stocks_passed = if period_count > 0 {
            total_stocks_passed as f64 / period_count as f64
        } else {
            0.0
        };

        let result = BacktestResult {
            filter_preset: config.filter_preset,
            rotation: config.rotation,
            selection: SelectionMethod::Momentum,
            entry: config.entry,
            total_return,
            final_value: portfolio,
            num_trades,
            avg_stocks_passed,
        };

        Ok((result, trade_logs))
    }

    fn get_ensemble_strategy_name(
        &self,
        config: &BacktestConfig,
        methods: &[EnsembleMethodConfig],
    ) -> String {
        let method_names: Vec<String> = methods
            .iter()
            .map(|m| format!("{}({:.0}%)", m.method, m.weight * 100.0))
            .collect();

        format!(
            "{}-{}-{}-Ensemble[{}]-{}",
            config.market.name(),
            config.filter_preset.name(),
            config.rotation.name(),
            method_names.join("+"),
            config.entry.name()
        )
    }

    fn calculate_foreign_flow_scores(
        &self,
        candidates: &[String],
        selection_date: i32,
        lookback_days: usize,
        all_data: &HashMap<String, Vec<OHLCV>>,
    ) -> HashMap<String, f64> {
        let mut scores = HashMap::new();

        let start_date = selection_date - (lookback_days as i32 * 2);
        let mut loader = ForeignFlowLoader::new("./data/foreign_flow");

        if let Ok(flow_data) = loader.load_date_range(start_date, selection_date)
            && !flow_data.is_empty()
        {
            let all_metrics = ForeignFlowLoader::calculate_all_flow_metrics(
                &flow_data,
                selection_date,
                lookback_days as u32,
            );

            let candidate_metrics: Vec<(String, i64)> = candidates
                .iter()
                .filter_map(|symbol| {
                    all_metrics
                        .get(symbol)
                        .map(|m| (symbol.clone(), m.total_net_buy_value))
                })
                .collect();

            if !candidate_metrics.is_empty() {
                let min_val = candidate_metrics.iter().map(|(_, v)| *v).min().unwrap_or(0);
                let max_val = candidate_metrics.iter().map(|(_, v)| *v).max().unwrap_or(0);
                let range = (max_val - min_val) as f64;

                for (symbol, value) in candidate_metrics {
                    let normalized = if range > 0.0 {
                        ((value - min_val) as f64 / range) * 100.0
                    } else {
                        50.0
                    };
                    scores.insert(symbol, normalized);
                }

                tracing::debug!(
                    "Foreign flow scoring: {} candidates scored from real data",
                    scores.len()
                );
                return scores;
            }
        }

        tracing::warn!(
            "Foreign flow data unavailable for date {}, using volume-momentum proxy",
            selection_date
        );

        let proxy_scores: Vec<(String, f64)> = candidates
            .iter()
            .filter_map(|symbol| {
                let hist = get_historical_data(all_data, symbol, selection_date);
                if hist.len() < lookback_days {
                    return None;
                }

                let volume_score = calculate_volume_breakout(&hist, lookback_days).unwrap_or(1.0);
                let momentum_score = calculate_momentum(&hist, lookback_days).unwrap_or(0.0);

                let combined = volume_score * (1.0 + momentum_score.max(0.0));
                Some((symbol.clone(), combined))
            })
            .collect();

        if !proxy_scores.is_empty() {
            let min_val = proxy_scores
                .iter()
                .map(|(_, v)| *v)
                .fold(f64::INFINITY, f64::min);
            let max_val = proxy_scores
                .iter()
                .map(|(_, v)| *v)
                .fold(f64::NEG_INFINITY, f64::max);
            let range = max_val - min_val;

            for (symbol, value) in proxy_scores {
                let normalized = if range > 0.0 {
                    ((value - min_val) / range) * 100.0
                } else {
                    50.0
                };
                scores.insert(symbol, normalized);
            }
        }

        scores
    }

    fn calculate_metrics(
        &self,
        trades: &[krx_backtest_core::strategy::TradeLog],
    ) -> (f64, f64, f64, f64, f64) {
        if trades.is_empty() {
            return (0.0, 0.0, 0.0, 0.0, 0.0);
        }

        let mut wins: Vec<f64> = Vec::new();
        let mut losses: Vec<f64> = Vec::new();

        for trade in trades {
            if trade.return_pct > 0.0 {
                wins.push(trade.return_pct);
            } else if trade.return_pct < 0.0 {
                losses.push(trade.return_pct);
            }
        }

        let win_rate = if !trades.is_empty() {
            wins.len() as f64 / trades.len() as f64 * 100.0
        } else {
            0.0
        };

        let avg_win = if !wins.is_empty() {
            wins.iter().sum::<f64>() / wins.len() as f64
        } else {
            0.0
        };

        let avg_loss = if !losses.is_empty() {
            losses.iter().sum::<f64>() / losses.len() as f64
        } else {
            0.0
        };

        let best_trade = trades
            .iter()
            .map(|t| t.return_pct)
            .fold(f64::NEG_INFINITY, f64::max);

        let worst_trade = trades
            .iter()
            .map(|t| t.return_pct)
            .fold(f64::INFINITY, f64::min);

        let best = if best_trade.is_finite() {
            best_trade
        } else {
            0.0
        };
        let worst = if worst_trade.is_finite() {
            worst_trade
        } else {
            0.0
        };

        (win_rate, avg_win, avg_loss, best, worst)
    }

    fn send_progress(&self, job_id: &str, status: &str, progress: f64, message: &str) {
        let msg_type = match status {
            "completed" => "complete",
            "failed" => "error",
            _ => "progress",
        };

        let payload = serde_json::json!({
            "job_id": job_id,
            "status": status,
            "progress": progress,
            "message": message,
        })
        .to_string();

        let msg = WsMessage {
            job_id: job_id.to_string(),
            msg_type: msg_type.to_string(),
            payload,
        };

        let _ = self.ws_sender.send(msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req_with_dates(start: Option<i32>, end: Option<i32>) -> BacktestRequest {
        BacktestRequest {
            market: "all".to_string(),
            filter_preset: "moderate".to_string(),
            rotation: "monthly".to_string(),
            selection: "momentum".to_string(),
            entry: "day1".to_string(),
            custom_filter: None,
            selection_config: None,
            start_date: start,
            end_date: end,
        }
    }

    /// 요청에 날짜가 없으면 끝은 **오늘**이어야 한다.
    ///
    /// 예전엔 `20251231` 이 하드코딩돼 있어서, 해가 바뀐 뒤로는 대시보드 백테스트가
    /// 최신 데이터를 통째로 빼고 돌았고 요청 구조체에 날짜 필드도 없어 호출자가
    /// 알 방법이 없었다. 이 테스트는 "고정 연말"로 되돌아가는 걸 막는다.
    #[test]
    fn window_default_end_is_today_not_a_frozen_date() {
        let (start, end) = BacktestService::resolve_window(&req_with_dates(None, None)).unwrap();
        assert_eq!(start, BacktestService::DEFAULT_START_DATE);
        assert_eq!(end, BacktestService::today_kst_yyyymmdd());
        assert!(
            end > 20251231,
            "기본 종료일이 아직 2025 년에 묶여 있다: {}",
            end
        );
    }

    #[test]
    fn window_honours_explicit_dates() {
        let (start, end) =
            BacktestService::resolve_window(&req_with_dates(Some(20200101), Some(20221231)))
                .unwrap();
        assert_eq!((start, end), (20200101, 20221231));
    }

    #[test]
    fn window_rejects_inverted_range() {
        let err = BacktestService::resolve_window(&req_with_dates(Some(20250101), Some(20240101)))
            .unwrap_err();
        assert!(err.contains("after"), "{}", err);
    }

    #[test]
    fn today_kst_is_a_plausible_yyyymmdd() {
        let d = BacktestService::today_kst_yyyymmdd();
        assert!((20200101..=21001231).contains(&d), "{}", d);
        let month = (d / 100) % 100;
        let day = d % 100;
        assert!((1..=12).contains(&month), "month {}", month);
        assert!((1..=31).contains(&day), "day {}", day);
    }

    #[test]
    fn test_calculate_metrics_empty() {
        let service = create_test_service();
        let (win_rate, avg_win, avg_loss, best, worst) = service.calculate_metrics(&[]);
        assert_eq!(win_rate, 0.0);
        assert_eq!(avg_win, 0.0);
        assert_eq!(avg_loss, 0.0);
        assert_eq!(best, 0.0);
        assert_eq!(worst, 0.0);
    }

    fn create_test_service() -> BacktestService {
        let (ws_sender, _) = tokio::sync::broadcast::channel(16);
        let data_provider = ParquetDataProvider::new("./data/ohlcv");

        BacktestService {
            db: create_test_pool(),
            data_provider: Arc::new(RwLock::new(data_provider)),
            stock_names: Arc::new(HashMap::new()),
            ws_sender,
        }
    }

    fn create_test_pool() -> SqlitePool {
        use std::str::FromStr;
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let options = sqlx::sqlite::SqliteConnectOptions::from_str("sqlite::memory:")
                .unwrap()
                .create_if_missing(true);
            SqlitePool::connect_with(options).await.unwrap()
        })
    }

    #[test]
    fn test_string_to_selection_method_valid() {
        let service = create_test_service();

        assert!(service.string_to_selection_method("momentum").is_ok());
        assert!(service.string_to_selection_method("MOMENTUM").is_ok());
        assert!(
            service
                .string_to_selection_method("volume_breakout")
                .is_ok()
        );
        assert!(service.string_to_selection_method("volumebreakout").is_ok());
        assert!(service.string_to_selection_method("volume").is_ok());
        assert!(service.string_to_selection_method("foreign_flow").is_ok());
        assert!(service.string_to_selection_method("foreignflow").is_ok());
        assert!(service.string_to_selection_method("random").is_ok());
        assert!(service.string_to_selection_method("mean_reversion").is_ok());
        assert!(service.string_to_selection_method("meanreversion").is_ok());
        assert!(
            service
                .string_to_selection_method("relative_strength")
                .is_ok()
        );
        assert!(
            service
                .string_to_selection_method("relativestrength")
                .is_ok()
        );
        assert!(service.string_to_selection_method("low_volatility").is_ok());
        assert!(service.string_to_selection_method("lowvolatility").is_ok());
    }

    #[test]
    fn test_string_to_selection_method_invalid() {
        let service = create_test_service();

        let result = service.string_to_selection_method("typo_method");
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("Unknown selection method"));
        assert!(err.contains("typo_method"));

        let result = service.string_to_selection_method("momemtum");
        assert!(result.is_err());

        let result = service.string_to_selection_method("invalid");
        assert!(result.is_err());

        let result = service.string_to_selection_method("");
        assert!(result.is_err());
    }
}

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use sqlx::SqlitePool;
use uuid::Uuid;

use krx_data::{ParquetDataProvider, DataProvider, Symbol, OHLCV};
use krx_backtest_core::strategy::{
    BacktestConfig, EntryMethod, FilterPreset, MarketFilter, 
    RotationPeriod, SelectionMethod, run_detailed_backtest,
};

use crate::routes::backtest::BacktestRequest;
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
        Self { db, data_provider, stock_names, ws_sender }
    }
    
    pub async fn run_backtest(&self, job_id: String, req: BacktestRequest) {
        self.send_progress(&job_id, "running", 0.05, "Starting backtest...");
        
        let _ = sqlx::query("UPDATE backtest_jobs SET status = 'running', progress = 0.05 WHERE id = ?")
            .bind(&job_id)
            .execute(&self.db)
            .await;
        
        self.send_progress(&job_id, "running", 0.1, "Loading OHLCV data...");
        
        let all_data = match self.load_all_data(&req.market).await {
            Ok(data) => data,
            Err(e) => {
                self.send_progress(&job_id, "failed", 0.0, &format!("Failed to load data: {}", e));
                let _ = sqlx::query("UPDATE backtest_jobs SET status = 'failed', error_message = ? WHERE id = ?")
                    .bind(e.to_string())
                    .bind(&job_id)
                    .execute(&self.db)
                    .await;
                return;
            }
        };
        
        let stock_count = all_data.len();
        tracing::info!("Loaded {} stocks for backtest job {}", stock_count, job_id);
        self.send_progress(&job_id, "running", 0.3, &format!("Loaded {} stocks, running backtest...", stock_count));
        
        let _ = sqlx::query("UPDATE backtest_jobs SET progress = 0.3 WHERE id = ?")
            .bind(&job_id)
            .execute(&self.db)
            .await;
        
        let config = self.build_config(&req);
        let universe: Vec<String> = all_data.keys().cloned().collect();
        
        self.send_progress(&job_id, "running", 0.4, "Executing trading strategy...");
        
        let (result, trades) = run_detailed_backtest(&config, &universe, &all_data);
        
        self.send_progress(&job_id, "running", 0.7, "Calculating performance metrics...");
        
        let _ = sqlx::query("UPDATE backtest_jobs SET progress = 0.7 WHERE id = ?")
            .bind(&job_id)
            .execute(&self.db)
            .await;
        
        let (win_rate, avg_win, avg_loss, best_trade, worst_trade) = self.calculate_metrics(&trades);
        
        self.send_progress(&job_id, "running", 0.85, "Saving results to database...");
        
        let _ = sqlx::query("UPDATE backtest_jobs SET progress = 0.85 WHERE id = ?")
            .bind(&job_id)
            .execute(&self.db)
            .await;
        
        let result_id = Uuid::new_v4().to_string();
        let strategy_name = format!(
            "{}-{}-{}-{}-{}",
            config.market.name(),
            config.filter_preset.name(),
            config.rotation.name(),
            config.selection.name(),
            config.entry.name()
        );
        
        let insert_result = sqlx::query(
            r#"INSERT INTO backtest_results (
                id, job_id, strategy_name, filter_preset, rotation_period, 
                selection_method, entry_method, market_filter, total_return, 
                win_rate, avg_win, avg_loss, max_win, max_loss, num_trades,
                sharpe_ratio, max_drawdown, final_value
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#
        )
        .bind(&result_id)
        .bind(&job_id)
        .bind(&strategy_name)
        .bind(config.filter_preset.name())
        .bind(config.rotation.name())
        .bind(config.selection.name())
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
        .execute(&self.db)
        .await;
        
        if let Err(e) = insert_result {
            tracing::error!("Failed to insert backtest result: {}", e);
            self.send_progress(&job_id, "failed", 0.0, &format!("Failed to save results: {}", e));
            let _ = sqlx::query("UPDATE backtest_jobs SET status = 'failed', error_message = ? WHERE id = ?")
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
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#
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
        
        self.send_progress(&job_id, "completed", 1.0, &format!(
            "Backtest complete! Return: {:.2}%, {} trades",
            result.total_return, result.num_trades
        ));
        
        tracing::info!(
            "Backtest job {} completed: {:.2}% return, {} trades, final_value: {}",
            job_id, result.total_return, result.num_trades, result.final_value
        );
    }
    
    async fn load_all_data(&self, market: &str) -> Result<HashMap<String, Vec<OHLCV>>, String> {
        let mut all_data = HashMap::new();
        let mut provider = self.data_provider.write().await;
        
        let symbols_to_load: Vec<(String, String)> = self.stock_names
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
        tracing::info!("Loading {} symbols for market filter: {}", total_symbols, market);
        
        for (symbol, _name) in symbols_to_load {
            let sym = Symbol::new(&symbol);
            
            if provider.load_symbol(&sym).await.is_ok() {
                if let Ok(bars) = provider.get_ohlcv(&sym, 20240101, 20251231).await {
                    if !bars.is_empty() {
                        all_data.insert(symbol, bars);
                    }
                }
            }
        }
        
        if all_data.is_empty() {
            return Err("No data loaded for the specified market".to_string());
        }
        
        Ok(all_data)
    }
    
    fn build_config(&self, req: &BacktestRequest) -> BacktestConfig {
        let filter_preset = match req.filter_preset.to_lowercase().as_str() {
            "conservative" => FilterPreset::Conservative,
            "aggressive" => FilterPreset::Aggressive,
            _ => FilterPreset::Moderate,
        };
        
        let rotation = match req.rotation.to_lowercase().as_str() {
            "weekly" => RotationPeriod::Weekly,
            _ => RotationPeriod::Monthly,
        };
        
        let selection = match req.selection.to_lowercase().as_str() {
            "volume_breakout" | "volumebreakout" | "volume" => SelectionMethod::VolumeBreakout,
            "random" => SelectionMethod::Random,
            _ => SelectionMethod::Momentum,
        };
        
        let entry = match req.entry.to_lowercase().as_str() {
            "gapdown" | "gap_down" => EntryMethod::GapDown,
            _ => EntryMethod::Day1,
        };
        
        let market = match req.market.to_lowercase().as_str() {
            "kospi" => MarketFilter::KospiOnly,
            "kosdaq" => MarketFilter::KosdaqOnly,
            _ => MarketFilter::All,
        };
        
        BacktestConfig::new(filter_preset, rotation, selection, entry, market)
    }
    
    fn calculate_metrics(&self, trades: &[krx_backtest_core::strategy::TradeLog]) -> (f64, f64, f64, f64, f64) {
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
        
        let best_trade = trades.iter()
            .map(|t| t.return_pct)
            .fold(f64::NEG_INFINITY, f64::max);
        
        let worst_trade = trades.iter()
            .map(|t| t.return_pct)
            .fold(f64::INFINITY, f64::min);
        
        let best = if best_trade.is_finite() { best_trade } else { 0.0 };
        let worst = if worst_trade.is_finite() { worst_trade } else { 0.0 };
        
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
        }).to_string();
        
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
}

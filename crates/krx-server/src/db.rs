//! Database setup and migrations for SQLite.
//!
//! Provides connection pooling and schema initialization for backtest storage.

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::path::Path;
use std::str::FromStr;

use crate::error::{AppError, AppResult};

async fn add_column_if_not_exists(pool: &SqlitePool, table: &str, column: &str, col_type: &str) {
    let sql = format!("ALTER TABLE {} ADD COLUMN {} {}", table, column, col_type);
    let _ = sqlx::query(&sql).execute(pool).await;
}

/// Creates a SQLite connection pool with optimized settings.
///
/// # Arguments
///
/// * `database_url` - SQLite connection string (e.g., "sqlite:./data/backtest.db")
///
/// # Returns
///
/// A configured SQLite connection pool.
///
/// # Errors
///
/// Returns an error if the database cannot be opened or created.
///
/// # Examples
///
/// ```ignore
/// use krx_server::db::create_pool;
///
/// let pool = create_pool("sqlite:./data/backtest.db").await?;
/// ```
pub async fn create_pool(database_url: &str) -> AppResult<SqlitePool> {
    // Ensure parent directory exists
    if let Some(path) = database_url.strip_prefix("sqlite:") {
        if let Some(parent) = Path::new(path).parent() {
            if !parent.exists() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    AppError::internal(format!("Failed to create database directory: {}", e))
                })?;
            }
        }
    }

    let options = SqliteConnectOptions::from_str(database_url)
        .map_err(|e| AppError::internal(format!("Invalid database URL: {}", e)))?
        .create_if_missing(true)
        // Enable WAL mode for better concurrent read performance
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        // Set busy timeout to avoid lock errors
        .busy_timeout(std::time::Duration::from_secs(30));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
        .map_err(|e| AppError::internal(format!("Failed to connect to database: {}", e)))?;

    Ok(pool)
}

/// Runs database migrations to create required tables.
///
/// Creates the following tables if they don't exist:
/// - `backtest_jobs`: Tracks backtest job status
/// - `backtest_results`: Stores completed backtest results
/// - `trade_logs`: Stores individual trade records
///
/// # Arguments
///
/// * `pool` - SQLite connection pool
///
/// # Errors
///
/// Returns an error if migrations fail.
pub async fn run_migrations(pool: &SqlitePool) -> AppResult<()> {
    // Create backtest_jobs table
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS backtest_jobs (
            id TEXT PRIMARY KEY,
            status TEXT NOT NULL DEFAULT 'pending',
            config TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now')),
            error_message TEXT
        )
        "#,
    )
    .execute(pool)
    .await?;

    // Create backtest_results table
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS backtest_results (
            id TEXT PRIMARY KEY,
            job_id TEXT NOT NULL,
            strategy_name TEXT NOT NULL,
            filter_preset TEXT NOT NULL,
            rotation_period TEXT NOT NULL,
            selection_method TEXT NOT NULL,
            entry_method TEXT NOT NULL,
            market_filter TEXT NOT NULL,
            total_return REAL NOT NULL,
            win_rate REAL NOT NULL,
            avg_win REAL NOT NULL,
            avg_loss REAL NOT NULL,
            max_win REAL NOT NULL,
            max_loss REAL NOT NULL,
            num_trades INTEGER NOT NULL,
            sharpe_ratio REAL,
            max_drawdown REAL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (job_id) REFERENCES backtest_jobs(id)
        )
        "#,
    )
    .execute(pool)
    .await?;

    // Create trade_logs table
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS trade_logs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            result_id TEXT NOT NULL,
            symbol TEXT NOT NULL,
            entry_date INTEGER NOT NULL,
            exit_date INTEGER NOT NULL,
            entry_price REAL NOT NULL,
            exit_price REAL NOT NULL,
            shares INTEGER NOT NULL,
            pnl REAL NOT NULL,
            pnl_pct REAL NOT NULL,
            FOREIGN KEY (result_id) REFERENCES backtest_results(id)
        )
        "#,
    )
    .execute(pool)
    .await?;

    // Create indexes for common queries
    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_results_job_id ON backtest_results(job_id);
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_results_total_return ON backtest_results(total_return DESC);
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_results_win_rate ON backtest_results(win_rate DESC);
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_trade_logs_result_id ON trade_logs(result_id);
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS stock_metrics (
            symbol TEXT PRIMARY KEY,
            market_cap INTEGER,
            shares_outstanding INTEGER,
            avg_trading_value_20d INTEGER,
            listing_date INTEGER,
            market_cap_rank INTEGER,
            updated_at TEXT DEFAULT CURRENT_TIMESTAMP
        )
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_stock_metrics_rank ON stock_metrics(market_cap_rank);
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_stock_metrics_trading_value ON stock_metrics(avg_trading_value_20d);
        "#,
    )
    .execute(pool)
    .await?;

    add_column_if_not_exists(pool, "backtest_results", "final_value", "INTEGER").await;
    add_column_if_not_exists(pool, "trade_logs", "period_label", "TEXT").await;
    add_column_if_not_exists(pool, "trade_logs", "stock_name", "TEXT").await;
    add_column_if_not_exists(pool, "trade_logs", "signal", "REAL").await;
    
    add_column_if_not_exists(pool, "backtest_jobs", "market", "TEXT").await;
    add_column_if_not_exists(pool, "backtest_jobs", "filter_preset", "TEXT").await;
    add_column_if_not_exists(pool, "backtest_jobs", "rotation", "TEXT").await;
    add_column_if_not_exists(pool, "backtest_jobs", "selection", "TEXT").await;
    add_column_if_not_exists(pool, "backtest_jobs", "entry", "TEXT").await;
    add_column_if_not_exists(pool, "backtest_jobs", "progress", "REAL DEFAULT 0").await;
    add_column_if_not_exists(pool, "backtest_jobs", "completed_at", "TEXT").await;

    add_column_if_not_exists(pool, "backtest_results", "custom_filter", "TEXT").await;
    add_column_if_not_exists(pool, "backtest_results", "selection_config", "TEXT").await;

    tracing::info!("Database migrations completed successfully");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_create_in_memory_pool() {
        let pool = create_pool("sqlite::memory:").await;
        assert!(pool.is_ok());
    }

    #[tokio::test]
    async fn test_run_migrations() {
        let pool = create_pool("sqlite::memory:").await.unwrap();
        let result = run_migrations(&pool).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_migrations_idempotent() {
        let pool = create_pool("sqlite::memory:").await.unwrap();
        
        // Run migrations twice - should not fail
        run_migrations(&pool).await.unwrap();
        run_migrations(&pool).await.unwrap();
    }

    #[tokio::test]
    async fn test_insert_and_query_job() {
        let pool = create_pool("sqlite::memory:").await.unwrap();
        run_migrations(&pool).await.unwrap();

        // Insert a job
        let job_id = "test-job-123";
        sqlx::query("INSERT INTO backtest_jobs (id, config) VALUES (?, ?)")
            .bind(job_id)
            .bind(r#"{"test": true}"#)
            .execute(&pool)
            .await
            .unwrap();

        // Query it back
        let row: (String, String) =
            sqlx::query_as("SELECT id, status FROM backtest_jobs WHERE id = ?")
                .bind(job_id)
                .fetch_one(&pool)
                .await
                .unwrap();

        assert_eq!(row.0, job_id);
        assert_eq!(row.1, "pending");
    }
}

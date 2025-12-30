pub mod backtest;
pub mod stocks;
pub mod strategies;

use axum::Router;
use crate::state::AppState;

pub fn create_router() -> Router<AppState> {
    Router::new()
        .merge(backtest::router())
        .merge(stocks::router())
        .merge(strategies::router())
}

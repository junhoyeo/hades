pub mod backtest;
pub mod signals;
pub mod stocks;
pub mod strategies;
pub mod technical;

use crate::state::AppState;
use axum::Router;

pub fn create_router() -> Router<AppState> {
    Router::new()
        .merge(backtest::router())
        .merge(signals::router())
        .merge(stocks::router())
        .merge(strategies::router())
        .merge(technical::router())
}

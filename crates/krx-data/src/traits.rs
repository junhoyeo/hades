//! Traits for data providers in the krx-data crate.

use async_trait::async_trait;

use crate::error::DataError;
use crate::ohlcv::OHLCV;
use crate::symbol::Symbol;

#[async_trait]
pub trait DataProvider: Send + Sync {
    async fn get_ohlcv(
        &self,
        symbol: &Symbol,
        start_date: i32,
        end_date: i32,
    ) -> Result<Vec<OHLCV>, DataError>;

    async fn list_symbols(&self) -> Result<Vec<Symbol>, DataError>;

    async fn has_symbol(&self, symbol: &Symbol) -> bool {
        self.list_symbols()
            .await
            .map(|symbols| symbols.contains(symbol))
            .unwrap_or(false)
    }

    fn name(&self) -> &str;
}

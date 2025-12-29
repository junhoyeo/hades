//! TossInvest API Client
//!
//! A Rust client for the TossInvest (토스증권) Korean securities trading platform.
//!
//! # Overview
//!
//! This crate provides:
//! - Type-safe API client for TossInvest
//! - Order placement and management
//! - Real-time price data
//! - Portfolio dashboard
//!
//! # API Endpoints
//!
//! - Trading API: `wts-cert-api-dc3.tossinvest.com`
//! - Info API: `wts-info-api-dc3.tossinvest.com`
//!
//! # Example
//!
//! ```rust,ignore
//! use tossinvest::Client;
//!
//! let client = Client::builder()
//!     .cookie("session_cookie")
//!     .build()?;
//! ```

pub mod client;
pub mod error;
pub mod services;
pub mod types;

// Re-export main types for convenience
pub use client::{Client, ClientBuilder};
pub use client::{DEFAULT_INFO_BASE_URL, DEFAULT_TRADING_BASE_URL};
pub use error::TossInvestError;

// Re-export commonly used types
pub use types::currency::{Currency, DualCurrency, Money, KRW, USD};
pub use types::order::{
    CancelRequest, CurrencyMode, OrderHistoryItem, OrderRequest, OrderResponse, OrderResult,
    OrderStatus, OrdersResponse, PagingParam, StockCode, TradeType,
};
pub use types::price::{Candle, Quote, QuotesResult, Tick};
pub use types::dashboard::{
    AssetSectionsRequest, AssetSectionsResult, Holding, MarketHoldings, Portfolio, Section,
    SectionData,
};

// Re-export services
pub use services::orders::OrderService;
pub use services::prices::PriceService;
pub use services::dashboard::DashboardService;

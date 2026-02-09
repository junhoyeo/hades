//! Order service for placing and managing orders

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use crate::client::Client;
use crate::error::TossInvestError;
use crate::types::order::{
    CancelPrepareRequest, CancelPrepareResult, CancelRequest, OrderHistoryQuery, OrderRequest,
    OrderResult, OrdersResponse, TradeType,
};

#[derive(Debug, Clone)]
pub struct OrderService {
    client: Client,
}

impl OrderService {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    pub async fn buy(&self, req: &OrderRequest) -> Result<OrderResult, TossInvestError> {
        let mut order = req.clone();
        order.trade_type = TradeType::Buy;
        self.create_order(&order).await
    }

    pub async fn sell(&self, req: &OrderRequest) -> Result<OrderResult, TossInvestError> {
        let mut order = req.clone();
        order.trade_type = TradeType::Sell;
        self.create_order(&order).await
    }

    async fn create_order(&self, req: &OrderRequest) -> Result<OrderResult, TossInvestError> {
        self.client
            .post_trading("/api/v2/wts/trading/order/create/direct", req)
            .await
    }

    pub async fn pending(
        &self,
        stock_code: Option<&str>,
        page: u32,
        size: u32,
    ) -> Result<OrdersResponse, TossInvestError> {
        let query = OrderHistoryQuery {
            stock_code: stock_code.map(String::from),
            number: if page == 0 { 1 } else { page },
            size: if size == 0 { 30 } else { size },
            market_division: None,
        };

        self.client
            .get_trading_with_query("/api/v1/trading/orders/histories/PENDING", &query)
            .await
    }

    pub async fn completed(
        &self,
        stock_code: Option<&str>,
        page: u32,
        size: u32,
    ) -> Result<OrdersResponse, TossInvestError> {
        let query = OrderHistoryQuery {
            stock_code: stock_code.map(String::from),
            number: if page == 0 { 1 } else { page },
            size: if size == 0 { 30 } else { size },
            market_division: None,
        };

        self.client
            .get_trading_with_query("/api/v1/trading/orders/histories/COMPLETED", &query)
            .await
    }

    pub async fn cancel(
        &self,
        order_date: &str,
        order_no: i64,
        req: &CancelRequest,
    ) -> Result<i32, TossInvestError> {
        let prepare_req = CancelPrepareRequest {
            stock_code: req.stock_code.clone(),
            trade_type: req.trade_type.clone(),
            quantity: req.quantity,
            is_after_market_order: req.is_after_market_order,
            is_reservation_order: req.is_reservation_order,
            with_order_key: true,
        };

        let prepare_path = format!(
            "/api/v2/wts/trading/order/cancel/prepare/{}/{}",
            order_date, order_no
        );
        let prepare_result: CancelPrepareResult = self
            .client
            .post_trading(&prepare_path, &prepare_req)
            .await?;

        let cancel_path = format!(
            "/api/v2/wts/trading/order/cancel/{}/{}",
            order_date, order_no
        );

        let mut headers = HeaderMap::new();
        headers.insert(
            HeaderName::from_static("x-order-key"),
            HeaderValue::from_str(&prepare_result.order_key)
                .map_err(|e| TossInvestError::Config(format!("Invalid order key header: {}", e)))?,
        );

        self.client
            .post_trading_with_headers(&cancel_path, req, headers)
            .await
    }
}

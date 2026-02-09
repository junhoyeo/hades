//! TossInvest API Client
//!
//! The main client for interacting with the TossInvest API.

use std::sync::Arc;
use std::time::Duration;

use reqwest::cookie::Jar;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::TossInvestError;
use crate::services::{DashboardService, OrderService, PriceService};

/// Default base URL for trading operations (orders, etc.)
pub const DEFAULT_TRADING_BASE_URL: &str = "https://wts-cert-api-dc3.tossinvest.com";

/// Default base URL for info operations (prices, dashboard, etc.)
pub const DEFAULT_INFO_BASE_URL: &str = "https://wts-info-api-dc3.tossinvest.com";

/// API response wrapper - all API responses are wrapped in `{"result": ...}`
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ApiResponse<T> {
    /// Successful response with result data
    Success { result: T },
    /// Error response from API
    Error { error: ApiErrorResponse },
}

/// API error response structure
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiErrorResponse {
    status_code: u16,
    code: String,
    message: String,
}

/// TossInvest API client
///
/// # Example
///
/// ```rust,ignore
/// use std::sync::Arc;
/// use reqwest::cookie::Jar;
/// use tossinvest::Client;
///
/// // Create a cookie jar with pre-authenticated cookies
/// let jar = Arc::new(Jar::default());
/// // Add your session cookies to the jar...
///
/// let client = Client::builder()
///     .with_cookie_jar(jar)
///     .build()?;
///
/// // Use the client to access services
/// let portfolio = client.dashboard().portfolio().await?;
/// ```
#[derive(Debug, Clone)]
pub struct Client {
    /// The underlying HTTP client
    http_client: reqwest::Client,
    /// Base URL for trading operations (orders, etc.)
    trading_base_url: String,
    /// Base URL for info operations (prices, dashboard, etc.)
    info_base_url: String,
}

impl Client {
    /// Create a new client builder
    pub fn builder() -> ClientBuilder {
        ClientBuilder::new()
    }

    /// Get the trading base URL
    pub fn trading_base_url(&self) -> &str {
        &self.trading_base_url
    }

    /// Get the info base URL
    pub fn info_base_url(&self) -> &str {
        &self.info_base_url
    }

    /// Get the order service
    pub fn orders(&self) -> OrderService {
        OrderService::new(self.clone())
    }

    /// Get the price service
    pub fn prices(&self) -> PriceService {
        PriceService::new(self.clone())
    }

    /// Get the dashboard service
    pub fn dashboard(&self) -> DashboardService {
        DashboardService::new(self.clone())
    }

    /// Internal: Make a GET request to the trading API
    #[allow(dead_code)]
    pub(crate) async fn get_trading<T>(&self, path: &str) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
    {
        self.get(&format!("{}{}", self.trading_base_url, path))
            .await
    }

    /// Internal: Make a GET request to the info API
    pub(crate) async fn get_info<T>(&self, path: &str) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
    {
        self.get(&format!("{}{}", self.info_base_url, path)).await
    }

    /// Internal: Make a POST request to the trading API
    pub(crate) async fn post_trading<T, R>(
        &self,
        path: &str,
        body: &R,
    ) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
        R: Serialize,
    {
        self.post(&format!("{}{}", self.trading_base_url, path), body)
            .await
    }

    /// Internal: Make a POST request to the trading API with custom headers
    pub(crate) async fn post_trading_with_headers<T, R>(
        &self,
        path: &str,
        body: &R,
        headers: reqwest::header::HeaderMap,
    ) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
        R: Serialize,
    {
        self.post_with_headers(&format!("{}{}", self.trading_base_url, path), body, headers)
            .await
    }

    /// Internal: Make a POST request to the info API
    #[allow(dead_code)]
    pub(crate) async fn post_info<T, R>(&self, path: &str, body: &R) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
        R: Serialize,
    {
        self.post(&format!("{}{}", self.info_base_url, path), body)
            .await
    }

    /// Internal: Make a GET request to a URL
    async fn get<T>(&self, url: &str) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
    {
        let response = self.http_client.get(url).send().await?;
        self.handle_response(response).await
    }

    async fn get_with_query<T, Q>(&self, url: &str, query: &Q) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
        Q: Serialize,
    {
        let response = self.http_client.get(url).query(query).send().await?;
        self.handle_response(response).await
    }

    pub(crate) async fn get_trading_with_query<T, Q>(
        &self,
        path: &str,
        query: &Q,
    ) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
        Q: Serialize,
    {
        self.get_with_query(&format!("{}{}", self.trading_base_url, path), query)
            .await
    }

    pub(crate) async fn get_info_with_query<T, Q>(
        &self,
        path: &str,
        query: &Q,
    ) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
        Q: Serialize,
    {
        self.get_with_query(&format!("{}{}", self.info_base_url, path), query)
            .await
    }

    /// Internal: Make a POST request to a URL with a JSON body
    async fn post<T, R>(&self, url: &str, body: &R) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
        R: Serialize,
    {
        let response = self.http_client.post(url).json(body).send().await?;
        self.handle_response(response).await
    }

    async fn post_with_headers<T, R>(
        &self,
        url: &str,
        body: &R,
        headers: reqwest::header::HeaderMap,
    ) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
        R: Serialize,
    {
        let response = self
            .http_client
            .post(url)
            .headers(headers)
            .json(body)
            .send()
            .await?;
        self.handle_response(response).await
    }

    /// Internal: Handle API response, unwrapping the result or returning error
    async fn handle_response<T>(&self, response: reqwest::Response) -> Result<T, TossInvestError>
    where
        T: DeserializeOwned,
    {
        let status = response.status();
        let body = response.text().await?;

        // Try to parse as API response
        let api_response: ApiResponse<T> = serde_json::from_str(&body)?;

        match api_response {
            ApiResponse::Success { result } => Ok(result),
            ApiResponse::Error { error } => Err(TossInvestError::Api {
                status_code: if status.as_u16() != 200 {
                    status.as_u16()
                } else {
                    error.status_code
                },
                code: error.code,
                message: error.message,
            }),
        }
    }
}

/// Builder for creating a TossInvest client
///
/// # Example
///
/// ```rust,ignore
/// use std::sync::Arc;
/// use reqwest::cookie::Jar;
/// use tossinvest::Client;
///
/// let jar = Arc::new(Jar::default());
///
/// let client = Client::builder()
///     .with_cookie_jar(jar)
///     .with_trading_base_url("https://custom-trading-api.example.com")
///     .with_info_base_url("https://custom-info-api.example.com")
///     .build()?;
/// ```
#[derive(Debug, Default)]
pub struct ClientBuilder {
    /// Cookie jar for authentication
    cookie_jar: Option<Arc<Jar>>,
    /// Custom trading base URL
    trading_base_url: Option<String>,
    /// Custom info base URL
    info_base_url: Option<String>,
}

impl ClientBuilder {
    /// Create a new client builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the cookie jar for authentication
    ///
    /// The cookie jar should contain the pre-authenticated session cookies
    /// from the browser. This is required for API access.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// use std::sync::Arc;
    /// use reqwest::cookie::Jar;
    ///
    /// let jar = Arc::new(Jar::default());
    /// // Add cookies to jar from browser session...
    ///
    /// let builder = Client::builder().with_cookie_jar(jar);
    /// ```
    pub fn with_cookie_jar(mut self, jar: Arc<Jar>) -> Self {
        self.cookie_jar = Some(jar);
        self
    }

    /// Set a custom trading base URL
    ///
    /// Default: `https://wts-cert-api-dc3.tossinvest.com`
    pub fn with_trading_base_url(mut self, url: impl Into<String>) -> Self {
        self.trading_base_url = Some(url.into());
        self
    }

    /// Set a custom info base URL
    ///
    /// Default: `https://wts-info-api-dc3.tossinvest.com`
    pub fn with_info_base_url(mut self, url: impl Into<String>) -> Self {
        self.info_base_url = Some(url.into());
        self
    }

    /// Build the client
    ///
    /// # Errors
    ///
    /// Returns `TossInvestError::Config` if the HTTP client cannot be created.
    pub fn build(self) -> Result<Client, TossInvestError> {
        let mut client_builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .user_agent("tossinvest-rs/0.1.0");

        if let Some(jar) = self.cookie_jar {
            client_builder = client_builder.cookie_provider(jar);
        }

        let http_client = client_builder
            .build()
            .map_err(|e| TossInvestError::Config(format!("Failed to create HTTP client: {}", e)))?;

        // Use provided URLs or defaults
        let trading_base_url = self
            .trading_base_url
            .unwrap_or_else(|| DEFAULT_TRADING_BASE_URL.to_string());
        let info_base_url = self
            .info_base_url
            .unwrap_or_else(|| DEFAULT_INFO_BASE_URL.to_string());

        Ok(Client {
            http_client,
            trading_base_url,
            info_base_url,
        })
    }
}

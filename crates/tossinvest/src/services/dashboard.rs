//! Dashboard service for portfolio and account information

use crate::client::Client;
use crate::error::TossInvestError;
use crate::types::dashboard::{AssetSectionsRequest, AssetSectionsResult};

/// Service for dashboard and portfolio operations
#[derive(Debug, Clone)]
pub struct DashboardService {
    client: Client,
}

impl DashboardService {
    /// Create a new dashboard service
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    /// Get all asset sections (portfolio data)
    ///
    /// This is the primary method for fetching portfolio information including:
    /// - Total principal (invested) amount
    /// - Current evaluated (market) value
    /// - Profit/loss amounts and rates
    /// - Holdings by market (KR/US)
    ///
    /// # Arguments
    ///
    /// * `types` - Types of sections to fetch (e.g., vec!["OVERVIEW".to_string()])
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let client = Client::builder().build()?;
    /// let result = client.dashboard().asset_sections_all(vec!["OVERVIEW".to_string()]).await?;
    ///
    /// for section in &result.sections {
    ///     println!("Section type: {}", section.section_type);
    ///     println!("Principal: {:?}", section.data.principal_amount);
    ///     println!("Evaluated: {:?}", section.data.evaluated_amount);
    ///     println!("P&L: {:?}", section.data.profit_loss_amount);
    /// }
    /// ```
    pub async fn asset_sections_all(
        &self,
        types: Vec<String>,
    ) -> Result<AssetSectionsResult, TossInvestError> {
        let request = AssetSectionsRequest::new(types);
        self.client
            .post_trading("/api/v1/dashboard/asset/sections/all", &request)
            .await
    }

    /// Get the OVERVIEW section (convenience method)
    ///
    /// This is a shorthand for `asset_sections_all(vec!["OVERVIEW".to_string()])`.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let result = client.dashboard().overview().await?;
    /// ```
    pub async fn overview(&self) -> Result<AssetSectionsResult, TossInvestError> {
        self.asset_sections_all(vec!["OVERVIEW".to_string()]).await
    }

}

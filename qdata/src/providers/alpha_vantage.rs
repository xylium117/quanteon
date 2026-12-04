//! Alpha Vantage provider (free tier: 5 requests/minute, requires API key).

use std::collections::HashMap;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{NaiveDate, Utc};
use reqwest::{
    header::{HeaderMap, HeaderValue, USER_AGENT},
    Client,
};
use serde_json::Value;

use crate::error::{DataError, Result};
use crate::providers::{DataProvider, ProviderCapability, ProviderConfig};
use crate::types::{AssetClass, Bar, Price, Quote, SymbolInfo, TimeRange, Timeframe, Volume};

/// Alpha Vantage API endpoint.
const ALPHA_VANTAGE_BASE_URL: &str = "https://www.alphavantage.co/query";

/// Alpha Vantage provider.
pub struct AlphaVantageProvider {
    api_key: String,
    client: Client,
}

impl AlphaVantageProvider {
    /// Create a new Alpha Vantage provider.
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config
            .api_key
            .clone()
            .ok_or_else(|| DataError::auth("alpha_vantage", "API key required"))?;

        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static("qdata/0.1"));

        let client = Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(config.timeout_seconds))
            .build()
            .map_err(|e| DataError::network(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self { api_key, client })
    }

    /// Convert our Timeframe to Alpha Vantage function/interval.
    fn timeframe_to_function(tf: Timeframe) -> Option<(&'static str, Option<&'static str>)> {
        match tf {
            Timeframe::Minute1 => Some(("TIME_SERIES_INTRADAY", Some("1min"))),
            Timeframe::Minute5 => Some(("TIME_SERIES_INTRADAY", Some("5min"))),
            Timeframe::Minute15 => Some(("TIME_SERIES_INTRADAY", Some("15min"))),
            Timeframe::Minute30 => Some(("TIME_SERIES_INTRADAY", Some("30min"))),
            Timeframe::Hour1 => Some(("TIME_SERIES_INTRADAY", Some("60min"))),
            Timeframe::Day1 => Some(("TIME_SERIES_DAILY", None)),
            Timeframe::Week1 => Some(("TIME_SERIES_WEEKLY", None)),
            Timeframe::Month1 => Some(("TIME_SERIES_MONTHLY", None)),
            _ => None,
        }
    }

    /// Normalize symbol for Alpha Vantage.
    fn normalize_symbol(symbol: &str) -> String {
        symbol.to_uppercase().replace("/", "").replace("-", "")
    }

    /// Build request parameters.
    fn build_params(
        &self,
        function: &str,
        symbol: &str,
        interval: Option<&str>,
    ) -> HashMap<String, String> {
        let mut params = HashMap::new();
        params.insert("function".to_string(), function.to_string());
        params.insert("symbol".to_string(), symbol.to_string());
        params.insert("apikey".to_string(), self.api_key.clone());
        params.insert("outputsize".to_string(), "compact".to_string()); // 100 data points
        params.insert("datatype".to_string(), "json".to_string());

        if let Some(intv) = interval {
            params.insert("interval".to_string(), intv.to_string());
        }

        params
    }

    /// Parse Alpha Vantage time series response to bars.
    fn parse_time_series(
        &self,
        symbol: &str,
        data: &Value,
        timeframe: Timeframe,
    ) -> Result<Vec<Bar>> {
        // Find the time series key (varies by function)
        let ts_key = data
            .as_object()
            .and_then(|obj| {
                obj.keys()
                    .find(|k| k.contains("Time Series") || k.contains("Time Series"))
            })
            .ok_or_else(|| DataError::parse("alpha_vantage", "No time series found in response"))?;

        let time_series = &data[ts_key];
        let mut bars = Vec::new();

        for (timestamp_str, values) in time_series.as_object().unwrap_or(&serde_json::Map::new()) {
            // Parse timestamp
            let timestamp = if timestamp_str.contains(' ') {
                // Intraday: "2024-01-15 14:30:00"
                NaiveDate::parse_from_str(&timestamp_str[..10], "%Y-%m-%d").and_then(|d| {
                    timestamp_str[11..]
                        .parse::<chrono::NaiveTime>()
                        .map(|t| d.and_time(t).and_utc())
                })
            } else {
                // Daily/weekly/monthly: "2024-01-15"
                NaiveDate::parse_from_str(timestamp_str, "%Y-%m-%d")
                    .map(|d| d.and_hms_opt(0, 0, 0).unwrap().and_utc())
            };

            let timestamp = timestamp.ok_or_else(|| {
                DataError::parse(
                    "alpha_vantage",
                    &format!("Invalid timestamp: {}", timestamp_str),
                )
            })?;

            // Parse OHLCV
            let open = Price::from_f64(
                values["1. open"]
                    .as_str()
                    .unwrap_or("0")
                    .parse()
                    .unwrap_or(0.0),
            );
            let high = Price::from_f64(
                values["2. high"]
                    .as_str()
                    .unwrap_or("0")
                    .parse()
                    .unwrap_or(0.0),
            );
            let low = Price::from_f64(
                values["3. low"]
                    .as_str()
                    .unwrap_or("0")
                    .parse()
                    .unwrap_or(0.0),
            );
            let close = Price::from_f64(
                values["4. close"]
                    .as_str()
                    .unwrap_or("0")
                    .parse()
                    .unwrap_or(0.0),
            );
            let volume = Volume::from_f64(
                values["5. volume"]
                    .as_str()
                    .unwrap_or("0")
                    .parse()
                    .unwrap_or(0.0),
            );

            // Skip zero bars
            if close.is_zero() {
                continue;
            }

            bars.push(Bar::new(
                symbol.to_string(),
                "ALPHA_VANTAGE".to_string(),
                timeframe,
                timestamp,
                open,
                high,
                low,
                close,
                volume,
            ));
        }

        // Sort by timestamp (Alpha Vantage returns newest first)
        bars.sort_by_key(|b| b.timestamp);
        Ok(bars)
    }

    /// Parse Alpha Vantage quote response.
    fn parse_quote(&self, symbol: &str, data: &Value) -> Result<Quote> {
        let global = &data["Global Quote"];

        let price: f64 = global["05. price"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);
        let change: f64 = global["09. change"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);

        // Alpha Vantage doesn't provide bid/ask directly, use price as mid
        let bid = price - change.abs() * 0.0001; // Approximate
        let ask = price + change.abs() * 0.0001;

        Ok(Quote::new(
            symbol.to_string(),
            "ALPHA_VANTAGE".to_string(),
            Utc::now(),
            Price::from_f64(bid.max(0.0)),
            Volume::from_f64(0.0),
            Price::from_f64(ask),
            Volume::from_f64(0.0),
        ))
    }
}

#[async_trait]
impl DataProvider for AlphaVantageProvider {
    fn name(&self) -> &str {
        "alpha_vantage"
    }

    fn capabilities(&self) -> Vec<ProviderCapability> {
        vec![
            ProviderCapability::RestHistorical,
            ProviderCapability::RestRealtime,
            ProviderCapability::RequiresAuth,
            ProviderCapability::Equities,
            ProviderCapability::Etf,
            ProviderCapability::Forex,
            ProviderCapability::Crypto,
            ProviderCapability::Fundamentals,
        ]
    }

    fn supports_symbol(&self, symbol: &str) -> bool {
        !symbol.is_empty() && symbol.len() <= 20
    }

    fn supports_timeframe(&self, timeframe: Timeframe) -> bool {
        Self::timeframe_to_function(timeframe).is_some()
    }

    fn supports_asset_class(&self, asset_class: AssetClass) -> bool {
        matches!(
            asset_class,
            AssetClass::Equity | AssetClass::Etf | AssetClass::Forex | AssetClass::Crypto
        )
    }

    async fn health_check(&self) -> crate::providers::ProviderHealth {
        match self.get_quote("AAPL").await {
            Ok(_) => crate::providers::ProviderHealth::Healthy,
            Err(e) if e.to_string().contains("rate limit") => {
                crate::providers::ProviderHealth::Degraded
            }
            Err(_) => crate::providers::ProviderHealth::Unhealthy,
        }
    }

    async fn get_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        range: &TimeRange,
        limit: Option<usize>,
    ) -> Result<Vec<Bar>> {
        let (function, interval) = Self::timeframe_to_function(timeframe).ok_or_else(|| {
            DataError::unsupported("alpha_vantage", &format!("Timeframe {:?}", timeframe))
        })?;

        let av_symbol = Self::normalize_symbol(symbol);
        let params = self.build_params(function, &av_symbol, interval);

        let response = self
            .client
            .get(ALPHA_VANTAGE_BASE_URL)
            .query(&params)
            .send()
            .await
            .map_err(|e| DataError::from(e))?;
        let status = response.status();

        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Alpha Vantage error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(|e| DataError::from(e))?;

        // Check for error messages
        if let Some(error) = data["Error Message"].as_str() {
            return Err(DataError::provider("alpha_vantage", error));
        }
        if let Some(note) = data["Note"].as_str() {
            if note.contains("rate limit") || note.contains("API call frequency") {
                return Err(DataError::rate_limit("alpha_vantage", 5, "minute"));
            }
        }

        let mut bars = self.parse_time_series(symbol, &data, timeframe)?;

        // Filter by time range
        bars.retain(|b| range.contains(b.timestamp));

        // Apply limit
        if let Some(l) = limit {
            bars.truncate(l);
        }

        Ok(bars)
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        let av_symbol = Self::normalize_symbol(symbol);
        let params = self.build_params("GLOBAL_QUOTE", &av_symbol, None);

        let response = self
            .client
            .get(ALPHA_VANTAGE_BASE_URL)
            .query(&params)
            .send()
            .await
            .map_err(|e| DataError::from(e))?;
        let status = response.status();

        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Alpha Vantage quote error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(|e| DataError::from(e))?;

        if let Some(error) = data["Error Message"].as_str() {
            return Err(DataError::provider("alpha_vantage", error));
        }
        if let Some(note) = data["Note"].as_str() {
            if note.contains("rate limit") {
                return Err(DataError::rate_limit("alpha_vantage", 5, "minute"));
            }
        }

        self.parse_quote(symbol, &data)
    }

    async fn get_trades(&self, _symbol: &str, _limit: usize) -> Result<Vec<crate::types::Tick>> {
        Err(DataError::unsupported("alpha_vantage", "get_trades"))
    }

    async fn get_order_book(
        &self,
        _symbol: &str,
        _depth: usize,
    ) -> Result<crate::types::OrderBook> {
        Err(DataError::unsupported("alpha_vantage", "get_order_book"))
    }

    async fn search_symbols(&self, query: &str) -> Result<Vec<SymbolInfo>> {
        let params = self.build_params("SYMBOL_SEARCH", query, None);

        let response = self
            .client
            .get(ALPHA_VANTAGE_BASE_URL)
            .query(&params)
            .send()
            .await
            .map_err(|e| DataError::from(e))?;
        let status = response.status();

        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Alpha Vantage search error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(|e| DataError::from(e))?;

        let matches = data["bestMatches"]
            .as_array()
            .ok_or_else(|| DataError::parse("alpha_vantage", "Invalid search response"))?;

        let mut results = Vec::new();
        for match_data in matches {
            let symbol = match_data["1. symbol"].as_str().unwrap_or("");
            let name = match_data["2. name"].as_str().unwrap_or("");
            let asset_type = match_data["3. type"].as_str().unwrap_or("");

            let asset_class = match asset_type {
                "Equity" => AssetClass::Equity,
                "ETF" => AssetClass::Etf,
                "Forex" => AssetClass::Forex,
                "Crypto" => AssetClass::Crypto,
                _ => AssetClass::Other,
            };

            results.push(SymbolInfo {
                symbol: symbol.to_string(),
                exchange: "ALPHA_VANTAGE".to_string(),
                name: Some(name.to_string()),
                asset_class,
                base_currency: None,
                quote_currency: None,
                tick_size: None,
                lot_size: None,
                max_order_size: None,
                trading_hours: None,
                active: true,
                contract_type: None,
                expiration: None,
                strike: None,
                option_type: None,
                underlying: None,
            });
        }

        Ok(results)
    }

    async fn get_symbol_info(&self, symbol: &str) -> Result<SymbolInfo> {
        let results = self.search_symbols(symbol).await?;
        results
            .into_iter()
            .find(|s| s.symbol.eq_ignore_ascii_case(symbol))
            .ok_or_else(|| DataError::invalid_symbol("alpha_vantage", symbol, "Symbol not found"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Timeframe;

    #[tokio::test]
    #[ignore = "requires network and API key"]
    async fn test_alpha_vantage_get_bars() {
        let config = ProviderConfig {
            api_key: Some(std::env::var("ALPHA_VANTAGE_KEY").unwrap_or_default()),
            ..Default::default()
        };
        if config.api_key.as_deref().unwrap_or("").is_empty() {
            return;
        }
        let provider = AlphaVantageProvider::new(config).unwrap();
        let bars = provider
            .get_bars(
                "AAPL",
                Timeframe::Day1,
                &crate::types::TimeRange::last_days(30),
                Some(10),
            )
            .await
            .unwrap();
        assert!(!bars.is_empty());
    }

    #[test]
    fn test_symbol_normalization() {
        assert_eq!(AlphaVantageProvider::normalize_symbol("AAPL"), "AAPL");
        assert_eq!(AlphaVantageProvider::normalize_symbol("BTC-USD"), "BTCUSD");
    }

    #[test]
    fn test_timeframe_mapping() {
        assert_eq!(
            AlphaVantageProvider::timeframe_to_function(Timeframe::Minute1),
            Some(("TIME_SERIES_INTRADAY", Some("1min")))
        );
        assert_eq!(
            AlphaVantageProvider::timeframe_to_function(Timeframe::Day1),
            Some(("TIME_SERIES_DAILY", None))
        );
        assert_eq!(
            AlphaVantageProvider::timeframe_to_function(Timeframe::Week1),
            Some(("TIME_SERIES_WEEKLY", None))
        );
    }
}

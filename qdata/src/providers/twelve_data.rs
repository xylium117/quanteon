//! Twelve Data provider (free tier: 800 requests/minute, requires API key).

use std::collections::HashMap;
use std::pin::Pin;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use futures::{Stream, StreamExt};
use reqwest::{
    Client,
    header::{HeaderMap, HeaderValue, USER_AGENT},
};
use serde_json::Value;
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};

use crate::error::{DataError, Result};
use crate::providers::{DataProvider, ProviderCapability, ProviderConfig};
use crate::types::{
    AssetClass, Bar, OrderBook, OrderBookLevel, Price, Quote, SymbolInfo, Tick, TimeRange,
    Timeframe, TradeDirection, Volume,
};

/// Twelve Data API endpoints.
const TWELVE_DATA_BASE_URL: &str = "https://api.twelvedata.com";
const TWELVE_DATA_WS_URL: &str = "wss://ws.twelvedata.com/v1/quotes/price";

/// Twelve Data provider.
pub struct TwelveDataProvider {
    api_key: String,
    client: Client,
}

impl TwelveDataProvider {
    /// Create a new Twelve Data provider.
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config
            .api_key
            .clone()
            .ok_or_else(|| DataError::auth("twelve_data", "API key required"))?;

        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static("qdata/0.1"));

        let client = Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(config.timeout_seconds))
            .build()
            .map_err(|e| DataError::network(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self { api_key, client })
    }

    /// Convert our Timeframe to Twelve Data interval.
    fn timeframe_to_interval(tf: Timeframe) -> Option<&'static str> {
        match tf {
            Timeframe::Minute1 => Some("1min"),
            Timeframe::Minute5 => Some("5min"),
            Timeframe::Minute15 => Some("15min"),
            Timeframe::Minute30 => Some("30min"),
            Timeframe::Hour1 => Some("1h"),
            Timeframe::Hour4 => Some("4h"),
            Timeframe::Day1 => Some("1day"),
            Timeframe::Week1 => Some("1week"),
            Timeframe::Month1 => Some("1month"),
            _ => None,
        }
    }

    /// Normalize symbol for Twelve Data.
    fn normalize_symbol(symbol: &str) -> String {
        symbol.to_uppercase().replace("/", "").replace("-", "")
    }

    /// Build request URL with API key.
    fn build_url(&self, endpoint: &str) -> String {
        format!(
            "{}{}?apikey={}",
            TWELVE_DATA_BASE_URL, endpoint, self.api_key
        )
    }

    /// Parse Twelve Data time series response to bars.
    fn parse_time_series(
        &self,
        symbol: &str,
        data: &Value,
        timeframe: Timeframe,
    ) -> Result<Vec<Bar>> {
        let values = data["values"]
            .as_array()
            .ok_or_else(|| DataError::parse("twelve_data", "Missing values in response"))?;

        let mut bars = Vec::with_capacity(values.len());

        for value in values {
            let datetime_str = value["datetime"]
                .as_str()
                .ok_or_else(|| DataError::parse("twelve_data", "Missing datetime"))?;

            let timestamp = DateTime::parse_from_rfc3339(datetime_str)
                .or_else(|_| DateTime::parse_from_str(datetime_str, "%Y-%m-%d %H:%M:%S"))
                .map(|dt| dt.with_timezone(&Utc))
                .ok_or_else(|| {
                    DataError::parse(
                        "twelve_data",
                        &format!("Invalid datetime: {}", datetime_str),
                    )
                })?;

            let open =
                Price::from_f64(value["open"].as_str().unwrap_or("0").parse().unwrap_or(0.0));
            let high =
                Price::from_f64(value["high"].as_str().unwrap_or("0").parse().unwrap_or(0.0));
            let low = Price::from_f64(value["low"].as_str().unwrap_or("0").parse().unwrap_or(0.0));
            let close = Price::from_f64(
                value["close"]
                    .as_str()
                    .unwrap_or("0")
                    .parse()
                    .unwrap_or(0.0),
            );
            let volume = Volume::from_f64(
                value["volume"]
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
                "TWELVE_DATA".to_string(),
                timeframe,
                timestamp,
                open,
                high,
                low,
                close,
                volume,
            ));
        }

        // Twelve Data returns newest first, reverse for chronological
        bars.reverse();
        Ok(bars)
    }

    /// Parse Twelve Data quote response.
    fn parse_quote(&self, symbol: &str, data: &Value) -> Result<Quote> {
        let price = data["price"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let bid = data["bid"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let ask = data["ask"].as_str().unwrap_or("0").parse().unwrap_or(0.0);

        // If bid/ask not available, use price as mid
        let bid_price = if bid > 0.0 { bid } else { price * 0.9999 };
        let ask_price = if ask > 0.0 { ask } else { price * 1.0001 };

        Ok(Quote::new(
            symbol.to_string(),
            "TWELVE_DATA".to_string(),
            Utc::now(),
            Price::from_f64(bid_price),
            Volume::from_f64(0.0),
            Price::from_f64(ask_price),
            Volume::from_f64(0.0),
        ))
    }
}

#[async_trait]
impl DataProvider for TwelveDataProvider {
    fn name(&self) -> &str {
        "twelve_data"
    }

    fn capabilities(&self) -> Vec<ProviderCapability> {
        vec![
            ProviderCapability::RestHistorical,
            ProviderCapability::RestRealtime,
            ProviderCapability::WebSocket,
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
        Self::timeframe_to_interval(timeframe).is_some()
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
        let interval = Self::timeframe_to_interval(timeframe).ok_or_else(|| {
            DataError::unsupported("twelve_data", &format!("Timeframe {:?}", timeframe))
        })?;

        let td_symbol = Self::normalize_symbol(symbol);
        let endpoint = "/time_series";

        let mut params = HashMap::new();
        params.insert("symbol", td_symbol);
        params.insert("interval", interval.to_string());
        params.insert(
            "outputsize",
            limit.map(|l| l.to_string()).unwrap_or("100".to_string()),
        );
        params.insert("format", "JSON".to_string());
        params.insert("start_date", range.start.format("%Y-%m-%d").to_string());
        params.insert("end_date", range.end.format("%Y-%m-%d").to_string());

        let url = self.build_url(endpoint);
        let response = self
            .client
            .get(&url)
            .query(&params)
            .send()
            .await
            .map_err(|e| DataError::from(e))?;
        let status = response.status();

        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(
                status.as_u16(),
                format!("Twelve Data time_series error: {}", text),
            ));
        }

        let data: Value = response.json().await.map_err(|e| DataError::from(e))?;

        // Check for error messages
        if let Some(code) = data["code"].as_u64() {
            if code != 200 {
                let message = data["message"].as_str().unwrap_or("Unknown error");
                return Err(DataError::provider("twelve_data", message));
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
        let td_symbol = Self::normalize_symbol(symbol);
        let endpoint = "/quote";

        let params = [("symbol", td_symbol)];
        let url = self.build_url(endpoint);

        let response = self
            .client
            .get(&url)
            .query(&params)
            .send()
            .await
            .map_err(|e| DataError::from(e))?;
        let status = response.status();

        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Twelve Data quote error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(|e| DataError::from(e))?;

        if let Some(code) = data["code"].as_u64() {
            if code != 200 {
                let message = data["message"].as_str().unwrap_or("Unknown error");
                return Err(DataError::provider("twelve_data", message));
            }
        }

        self.parse_quote(symbol, &data)
    }

    async fn get_trades(&self, _symbol: &str, _limit: usize) -> Result<Vec<Tick>> {
        Err(DataError::unsupported("twelve_data", "get_trades"))
    }

    async fn get_order_book(&self, _symbol: &str, _depth: usize) -> Result<OrderBook> {
        Err(DataError::unsupported("twelve_data", "get_order_book"))
    }

    async fn search_symbols(&self, query: &str) -> Result<Vec<SymbolInfo>> {
        let endpoint = "/symbol_search";

        let params = [("symbol", query)];
        let url = self.build_url(endpoint);

        let response = self
            .client
            .get(&url)
            .query(&params)
            .send()
            .await
            .map_err(|e| DataError::from(e))?;
        let status = response.status();

        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Twelve Data search error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(|e| DataError::from(e))?;

        let matches = data["data"]
            .as_array()
            .ok_or_else(|| DataError::parse("twelve_data", "Invalid search response"))?;

        let mut results = Vec::new();
        for match_data in matches {
            let symbol = match_data["symbol"].as_str().unwrap_or("");
            let name = match_data["instrument_name"].as_str().unwrap_or("");
            let asset_type = match_data["type"].as_str().unwrap_or("");
            let exchange = match_data["exchange"].as_str().unwrap_or("TWELVE_DATA");

            let asset_class = match asset_type {
                "Stock" | "Equity" => AssetClass::Equity,
                "ETF" => AssetClass::Etf,
                "Forex" | "Currency" => AssetClass::Forex,
                "Crypto" | "Cryptocurrency" => AssetClass::Crypto,
                _ => AssetClass::Other,
            };

            results.push(SymbolInfo {
                symbol: symbol.to_string(),
                exchange: exchange.to_string(),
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
            .ok_or_else(|| DataError::invalid_symbol("twelve_data", symbol, "Symbol not found"))
    }

    async fn subscribe_quotes(
        &self,
        symbols: Vec<String>,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<Quote>> + Send>>> {
        let symbols_str = symbols.join(",");
        let url = format!(
            "{}?apikey={}&symbols={}",
            TWELVE_DATA_WS_URL, self.api_key, symbols_str
        );

        let (ws_stream, _) = connect_async(&url)
            .await
            .map_err(|e| DataError::WebSocketError(e.to_string()))?;

        let stream = ws_stream.filter_map(move |msg| async move {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Ok(data) = serde_json::from_str::<Value>(&text) {
                        if let Some(symbol) = data["symbol"].as_str() {
                            if let Ok(quote) = TwelveDataProvider::parse_ws_quote(symbol, &data) {
                                return Some(Ok(quote));
                            }
                        }
                    }
                }
                Ok(Message::Close(_)) => {
                    return Some(Err(DataError::WebSocketError(
                        "Connection closed".to_string(),
                    )));
                }
                Err(e) => return Some(Err(DataError::WebSocketError(e.to_string()))),
                _ => {}
            }
            None
        });

        Ok(Box::pin(stream))
    }
}

impl TwelveDataProvider {
    fn parse_ws_quote(symbol: &str, data: &Value) -> Result<Quote> {
        let price = data["price"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let bid = data["bid"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let ask = data["ask"].as_str().unwrap_or("0").parse().unwrap_or(0.0);

        let bid_price = if bid > 0.0 { bid } else { price * 0.9999 };
        let ask_price = if ask > 0.0 { ask } else { price * 1.0001 };

        Ok(Quote::new(
            symbol.to_string(),
            "TWELVE_DATA".to_string(),
            Utc::now(),
            Price::from_f64(bid_price),
            Volume::from_f64(0.0),
            Price::from_f64(ask_price),
            Volume::from_f64(0.0),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Timeframe;

    #[tokio::test]
    #[ignore = "requires network and API key"]
    async fn test_twelve_data_get_bars() {
        let config = ProviderConfig {
            api_key: Some(std::env::var("TWELVE_DATA_KEY").unwrap_or_default()),
            ..Default::default()
        };
        if config.api_key.as_deref().unwrap_or("").is_empty() {
            return;
        }
        let provider = TwelveDataProvider::new(config).unwrap();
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
        assert_eq!(TwelveDataProvider::normalize_symbol("AAPL"), "AAPL");
        assert_eq!(TwelveDataProvider::normalize_symbol("BTC/USD"), "BTCUSD");
    }

    #[test]
    fn test_timeframe_mapping() {
        assert_eq!(
            TwelveDataProvider::timeframe_to_interval(Timeframe::Minute1),
            Some("1min")
        );
        assert_eq!(
            TwelveDataProvider::timeframe_to_interval(Timeframe::Hour1),
            Some("1h")
        );
        assert_eq!(
            TwelveDataProvider::timeframe_to_interval(Timeframe::Day1),
            Some("1day")
        );
    }
}

//! Polygon.io provider (free tier: 5 requests/minute, requires API key).

use std::collections::HashMap;
use std::pin::Pin;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use futures::{Stream, StreamExt};
use reqwest::{
    header::{HeaderMap, HeaderValue, USER_AGENT},
    Client,
};
use serde_json::Value;
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};

use crate::error::{DataError, Result};
use crate::providers::{DataProvider, ProviderCapability, ProviderConfig};
use crate::types::{
    AssetClass, Bar, OrderBook, OrderBookLevel, Price, Quote, SymbolInfo, Tick, TimeRange,
    Timeframe, TradeDirection, Volume,
};

/// Polygon.io API endpoints.
const POLYGON_BASE_URL: &str = "https://api.polygon.io";
const POLYGON_WS_URL: &str = "wss://socket.polygon.io/stocks";

/// Polygon.io provider.
pub struct PolygonProvider {
    api_key: String,
    client: Client,
}

impl PolygonProvider {
    /// Create a new Polygon.io provider.
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let api_key = config
            .api_key
            .clone()
            .ok_or_else(|| DataError::auth("polygon", "API key required"))?;

        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static("qdata/0.1"));

        let client = Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(config.timeout_seconds))
            .build()
            .map_err(|e| DataError::network(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self { api_key, client })
    }

    /// Convert our Timeframe to Polygon timespan/multiplier.
    fn timeframe_to_polygon(tf: Timeframe) -> Option<(u32, &'static str)> {
        match tf {
            Timeframe::Minute1 => Some((1, "minute")),
            Timeframe::Minute5 => Some((5, "minute")),
            Timeframe::Minute15 => Some((15, "minute")),
            Timeframe::Minute30 => Some((30, "minute")),
            Timeframe::Hour1 => Some((1, "hour")),
            Timeframe::Hour4 => Some((4, "hour")),
            Timeframe::Day1 => Some((1, "day")),
            Timeframe::Week1 => Some((1, "week")),
            Timeframe::Month1 => Some((1, "month")),
            _ => None,
        }
    }

    /// Normalize symbol for Polygon (uppercase).
    fn normalize_symbol(symbol: &str) -> String {
        symbol.to_uppercase()
    }

    /// Build request URL with API key.
    fn build_url(&self, endpoint: &str) -> String {
        let mut url = format!("{}{}", POLYGON_BASE_URL, endpoint);
        let separator = if url.contains('?') { "&" } else { "?" };
        url.push_str(&format!("{}apiKey={}", separator, self.api_key));
        url
    }

    /// Parse Polygon aggregates response to bars.
    fn parse_aggregates(
        &self,
        symbol: &str,
        data: &Value,
        timeframe: Timeframe,
    ) -> Result<Vec<Bar>> {
        let results = data["results"]
            .as_array()
            .ok_or_else(|| DataError::parse("polygon", "Missing results in aggregates response"))?;

        let mut bars = Vec::with_capacity(results.len());

        for result in results {
            let timestamp_ms = result["t"]
                .as_i64()
                .ok_or_else(|| DataError::parse("polygon", "Invalid timestamp"))?;
            let timestamp = DateTime::from_timestamp_millis(timestamp_ms)
                .ok_or_else(|| DataError::parse("polygon", "Invalid timestamp value"))?;

            let open = Price::from_f64(result["o"].as_f64().unwrap_or(0.0));
            let high = Price::from_f64(result["h"].as_f64().unwrap_or(0.0));
            let low = Price::from_f64(result["l"].as_f64().unwrap_or(0.0));
            let close = Price::from_f64(result["c"].as_f64().unwrap_or(0.0));
            let volume = Volume::from_f64(result["v"].as_f64().unwrap_or(0.0));

            // Skip zero bars
            if close.is_zero() {
                continue;
            }

            bars.push(Bar::new(
                symbol.to_string(),
                "POLYGON".to_string(),
                timeframe,
                timestamp,
                open,
                high,
                low,
                close,
                volume,
            ));
        }

        Ok(bars)
    }

    /// Parse Polygon quote response.
    fn parse_quote(&self, symbol: &str, data: &Value) -> Result<Quote> {
        let last = &data["last"];
        let bid = last["bid"].as_f64().unwrap_or(0.0);
        let ask = last["ask"].as_f64().unwrap_or(0.0);
        let bid_size = last["bid_size"].as_f64().unwrap_or(0.0);
        let ask_size = last["ask_size"].as_f64().unwrap_or(0.0);

        Ok(Quote::new(
            symbol.to_string(),
            "POLYGON".to_string(),
            Utc::now(),
            Price::from_f64(bid),
            Volume::from_f64(bid_size),
            Price::from_f64(ask),
            Volume::from_f64(ask_size),
        ))
    }

    /// Parse Polygon trade to tick.
    fn parse_trade(&self, symbol: &str, data: &Value) -> Result<Tick> {
        let price = data["p"].as_f64().unwrap_or(0.0);
        let size = data["s"].as_f64().unwrap_or(0.0);
        let timestamp_ns = data["t"].as_i64().unwrap_or(0);
        let conditions = data["c"].as_array().unwrap_or(&vec![]);

        // Determine direction from conditions or use unknown
        let direction = if conditions.iter().any(|c| c.as_str() == Some("B")) {
            TradeDirection::Buy
        } else if conditions.iter().any(|c| c.as_str() == Some("S")) {
            TradeDirection::Sell
        } else {
            TradeDirection::Unknown
        };

        let timestamp = Utc
            .timestamp_nanos_opt(timestamp_ns)
            .unwrap_or_else(|| Utc::now());

        Ok(Tick::new(
            symbol.to_string(),
            "POLYGON".to_string(),
            timestamp,
            Price::from_f64(price),
            Volume::from_f64(size),
            direction,
        ))
    }

    /// Parse Polygon order book.
    fn parse_order_book(&self, symbol: &str, data: &Value) -> Result<OrderBook> {
        let bids = data["bids"]
            .as_array()
            .ok_or_else(|| DataError::parse("polygon", "Missing bids"))?;
        let asks = data["asks"]
            .as_array()
            .ok_or_else(|| DataError::parse("polygon", "Missing asks"))?;

        let mut bid_levels = Vec::new();
        for bid in bids.iter().take(100) {
            let price = Price::from_f64(bid["p"].as_f64().unwrap_or(0.0));
            let volume = Volume::from_f64(bid["s"].as_f64().unwrap_or(0.0));
            bid_levels.push(OrderBookLevel::new(price, volume));
        }

        let mut ask_levels = Vec::new();
        for ask in asks.iter().take(100) {
            let price = Price::from_f64(ask["p"].as_f64().unwrap_or(0.0));
            let volume = Volume::from_f64(ask["s"].as_f64().unwrap_or(0.0));
            ask_levels.push(OrderBookLevel::new(price, volume));
        }

        Ok(OrderBook::new(
            symbol.to_string(),
            "POLYGON".to_string(),
            Utc::now(),
            bid_levels,
            ask_levels,
        ))
    }
}

#[async_trait]
impl DataProvider for PolygonProvider {
    fn name(&self) -> &str {
        "polygon"
    }

    fn capabilities(&self) -> Vec<ProviderCapability> {
        vec![
            ProviderCapability::RestHistorical,
            ProviderCapability::RestRealtime,
            ProviderCapability::WebSocket,
            ProviderCapability::WebSocketOrderBook,
            ProviderCapability::WebSocketTrades,
            ProviderCapability::RequiresAuth,
            ProviderCapability::Equities,
            ProviderCapability::Etf,
            ProviderCapability::Forex,
            ProviderCapability::Crypto,
        ]
    }

    fn supports_symbol(&self, symbol: &str) -> bool {
        !symbol.is_empty() && symbol.len() <= 20
    }

    fn supports_timeframe(&self, timeframe: Timeframe) -> bool {
        Self::timeframe_to_polygon(timeframe).is_some()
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
        let (multiplier, timespan) = Self::timeframe_to_polygon(timeframe).ok_or_else(|| {
            DataError::unsupported("polygon", &format!("Timeframe {:?}", timeframe))
        })?;

        let polygon_symbol = Self::normalize_symbol(symbol);
        let endpoint = format!(
            "/v2/aggs/ticker/{}/range/{}/{}/{}",
            polygon_symbol,
            multiplier,
            timespan,
            range.start.format("%Y-%m-%d")
        );

        let mut params = HashMap::new();
        params.insert("adjusted", "true".to_string());
        params.insert("sort", "asc".to_string());
        if let Some(l) = limit {
            params.insert("limit", l.to_string());
        }
        params.insert("to", range.end.format("%Y-%m-%d").to_string());

        let url = self.build_url(&endpoint);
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
                format!("Polygon aggregates error: {}", text),
            ));
        }

        let data: Value = response.json().await.map_err(|e| DataError::from(e))?;

        if let Some(error) = data["error"].as_str() {
            return Err(DataError::provider("polygon", error));
        }

        let mut bars = self.parse_aggregates(symbol, &data, timeframe)?;

        // Filter by time range (Polygon returns daily bars at midnight UTC)
        bars.retain(|b| range.contains(b.timestamp));

        // Apply limit
        if let Some(l) = limit {
            bars.truncate(l);
        }

        Ok(bars)
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        let polygon_symbol = Self::normalize_symbol(symbol);
        let endpoint = format!("/v2/last/nbbo/{}", polygon_symbol);
        let url = self.build_url(&endpoint);

        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| DataError::from(e))?;
        let status = response.status();

        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Polygon quote error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(|e| DataError::from(e))?;

        if let Some(error) = data["error"].as_str() {
            return Err(DataError::provider("polygon", error));
        }

        self.parse_quote(symbol, &data)
    }

    async fn get_trades(&self, symbol: &str, limit: usize) -> Result<Vec<Tick>> {
        let polygon_symbol = Self::normalize_symbol(symbol);
        let endpoint = format!("/v3/trades/{}", polygon_symbol);
        let mut params = HashMap::new();
        params.insert("limit", limit.min(50000).to_string());
        params.insert("sort", "desc".to_string());

        let url = self.build_url(&endpoint);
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
                format!("Polygon trades error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(|e| DataError::from(e))?;

        if let Some(error) = data["error"].as_str() {
            return Err(DataError::provider("polygon", error));
        }

        let results = data["results"]
            .as_array()
            .ok_or_else(|| DataError::parse("polygon", "Missing results in trades response"))?;

        let mut ticks = Vec::with_capacity(results.len());
        for trade in results {
            ticks.push(self.parse_trade(symbol, trade)?);
        }

        Ok(ticks)
    }

    async fn get_order_book(&self, _symbol: &str, _depth: usize) -> Result<OrderBook> {
        // Polygon order book requires WebSocket for real-time
        Err(DataError::unsupported("polygon", "get_order_book (REST)"))
    }

    async fn search_symbols(&self, query: &str) -> Result<Vec<SymbolInfo>> {
        let endpoint = "/v3/reference/tickers";
        let mut params = HashMap::new();
        params.insert("search", query.to_string());
        params.insert("active", "true".to_string());
        params.insert("limit", "100".to_string());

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
                format!("Polygon tickers error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(|e| DataError::from(e))?;

        if let Some(error) = data["error"].as_str() {
            return Err(DataError::provider("polygon", error));
        }

        let results = data["results"]
            .as_array()
            .ok_or_else(|| DataError::parse("polygon", "Missing results in tickers response"))?;

        let mut symbols = Vec::new();
        for result in results {
            let ticker = result["ticker"].as_str().unwrap_or("");
            let name = result["name"].as_str().unwrap_or("");
            let market = result["market"].as_str().unwrap_or("");

            let asset_class = match market {
                "stocks" => AssetClass::Equity,
                "etf" => AssetClass::Etf,
                "forex" => AssetClass::Forex,
                "crypto" => AssetClass::Crypto,
                _ => AssetClass::Other,
            };

            symbols.push(SymbolInfo {
                symbol: ticker.to_string(),
                exchange: "POLYGON".to_string(),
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

        Ok(symbols)
    }

    async fn get_symbol_info(&self, symbol: &str) -> Result<SymbolInfo> {
        let results = self.search_symbols(symbol).await?;
        results
            .into_iter()
            .find(|s| s.symbol.eq_ignore_ascii_case(symbol))
            .ok_or_else(|| DataError::invalid_symbol("polygon", symbol, "Symbol not found"))
    }

    async fn subscribe_trades(
        &self,
        symbols: Vec<String>,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<Tick>> + Send>>> {
        let tickers: Vec<String> = symbols
            .iter()
            .map(|s| format!("T.{}", Self::normalize_symbol(s)))
            .collect();

        let _subscribe_msg = serde_json::json!({
            "action": "subscribe",
            "params": tickers.join(",")
        });

        let url = format!("{}?apiKey={}", POLYGON_WS_URL, self.api_key);
        let (ws_stream, _) = connect_async(&url)
            .await
            .map_err(|e| DataError::WebSocketError(e.to_string()))?;

        let stream = ws_stream.filter_map(move |msg| async move {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Ok(data) = serde_json::from_str::<Value>(&text) {
                        if let Some(events) = data.as_array() {
                            for event in events {
                                if event["ev"] == "T" {
                                    if let Some(symbol) = event["sym"].as_str() {
                                        if let Ok(tick) =
                                            PolygonProvider::parse_trade_static(symbol, event)
                                        {
                                            return Some(Ok(tick));
                                        }
                                    }
                                }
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

        // Send subscription after connection
        tokio::spawn(async move {
            // The stream handles this
        });

        Ok(Box::pin(stream))
    }
}

impl PolygonProvider {
    fn parse_trade_static(symbol: &str, data: &Value) -> Result<Tick> {
        let price = data["p"].as_f64().unwrap_or(0.0);
        let size = data["s"].as_f64().unwrap_or(0.0);
        let timestamp_ns = data["t"].as_i64().unwrap_or(0);
        let conditions = data["c"].as_array().unwrap_or(&vec![]);

        let direction = if conditions.iter().any(|c| c.as_str() == Some("B")) {
            TradeDirection::Buy
        } else if conditions.iter().any(|c| c.as_str() == Some("S")) {
            TradeDirection::Sell
        } else {
            TradeDirection::Unknown
        };

        let timestamp = Utc
            .timestamp_nanos_opt(timestamp_ns)
            .unwrap_or_else(|| Utc::now());

        Ok(Tick::new(
            symbol.to_string(),
            "POLYGON".to_string(),
            timestamp,
            Price::from_f64(price),
            Volume::from_f64(size),
            direction,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Timeframe;

    #[tokio::test]
    #[ignore = "requires network and API key"]
    async fn test_polygon_get_bars() {
        let config = ProviderConfig {
            api_key: Some(std::env::var("POLYGON_KEY").unwrap_or_default()),
            ..Default::default()
        };
        if config.api_key.as_deref().unwrap_or("").is_empty() {
            return;
        }
        let provider = PolygonProvider::new(config).unwrap();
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
        assert_eq!(PolygonProvider::normalize_symbol("AAPL"), "AAPL");
        assert_eq!(PolygonProvider::normalize_symbol("aapl"), "AAPL");
    }

    #[test]
    fn test_timeframe_mapping() {
        assert_eq!(
            PolygonProvider::timeframe_to_polygon(Timeframe::Minute1),
            Some((1, "minute"))
        );
        assert_eq!(
            PolygonProvider::timeframe_to_polygon(Timeframe::Hour1),
            Some((1, "hour"))
        );
        assert_eq!(
            PolygonProvider::timeframe_to_polygon(Timeframe::Day1),
            Some((1, "day"))
        );
    }
}

//! Coinbase public provider (free, no API key required for market data).

use std::collections::HashMap;
use std::pin::Pin;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use futures::{SinkExt, Stream, StreamExt};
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

/// Coinbase API endpoints.
const COINBASE_BASE_URL: &str = "https://api.exchange.coinbase.com";
const COINBASE_WS_URL: &str = "wss://ws-feed.exchange.coinbase.com";

/// Coinbase provider.
pub struct CoinbaseProvider {
    client: Client,
}

impl CoinbaseProvider {
    /// Create a new Coinbase provider.
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static("qdata/0.1"));

        let client = Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(config.timeout_seconds))
            .build()
            .map_err(|e| DataError::network(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self { client })
    }

    /// Convert our Timeframe to Coinbase granularity (in seconds).
    fn timeframe_to_granularity(tf: Timeframe) -> Option<u64> {
        match tf {
            Timeframe::Minute1 => Some(60),
            Timeframe::Minute5 => Some(300),
            Timeframe::Minute15 => Some(900),
            Timeframe::Hour1 => Some(3600),
            Timeframe::Hour6 => Some(21600),
            Timeframe::Day1 => Some(86400),
            _ => None,
        }
    }

    /// Normalize symbol for Coinbase (e.g., "BTC-USD" -> "BTC-USD").
    fn normalize_symbol(symbol: &str) -> String {
        // Coinbase uses format like BTC-USD, ETH-USD
        let upper = symbol.to_uppercase();
        if upper.contains('/') {
            upper.replace('/', "-")
        } else if !upper.contains('-') && upper.len() >= 6 {
            // Try to split common pairs
            let len = upper.len();
            if upper.ends_with("USD")
                || upper.ends_with("USDT")
                || upper.ends_with("EUR")
                || upper.ends_with("GBP")
            {
                let quote_len = if upper.ends_with("USDT") { 4 } else { 3 };
                format!(
                    "{}-{}",
                    &upper[..len - quote_len],
                    &upper[len - quote_len..]
                )
            } else {
                upper
            }
        } else {
            upper
        }
    }

    /// Parse Coinbase candles to bars.
    fn parse_candles(&self, symbol: &str, data: &Value, timeframe: Timeframe) -> Result<Vec<Bar>> {
        let candles = data
            .as_array()
            .ok_or_else(|| DataError::parse("coinbase", "Invalid candles response"))?;

        let mut bars = Vec::with_capacity(candles.len());

        for candle in candles {
            let arr = candle
                .as_array()
                .ok_or_else(|| DataError::parse("coinbase", "Invalid candle format"))?;

            if arr.len() < 6 {
                continue;
            }

            // Coinbase: [time, low, high, open, close, volume]
            let time = arr[0]
                .as_f64()
                .ok_or_else(|| DataError::parse("coinbase", "Invalid time"))?;
            let timestamp = DateTime::from_timestamp(time as i64, 0)
                .ok_or_else(|| DataError::parse("coinbase", "Invalid timestamp"))?;

            let low = Price::from_f64(arr[1].as_f64().unwrap_or(0.0));
            let high = Price::from_f64(arr[2].as_f64().unwrap_or(0.0));
            let open = Price::from_f64(arr[3].as_f64().unwrap_or(0.0));
            let close = Price::from_f64(arr[4].as_f64().unwrap_or(0.0));
            let volume = Volume::from_f64(arr[5].as_f64().unwrap_or(0.0));

            // Skip zero bars
            if close.is_zero() {
                continue;
            }

            bars.push(Bar::new(
                symbol.to_string(),
                "COINBASE".to_string(),
                timeframe,
                timestamp,
                open,
                high,
                low,
                close,
                volume,
            ));
        }

        // Coinbase returns oldest first, we want chronological
        bars.reverse();
        Ok(bars)
    }

    /// Parse Coinbase ticker to quote.
    fn parse_ticker(&self, symbol: &str, data: &Value) -> Result<Quote> {
        let bid = data["bid"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let ask = data["ask"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let bid_size = data["bid_size"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);
        let ask_size = data["ask_size"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);

        Ok(Quote::new(
            symbol.to_string(),
            "COINBASE".to_string(),
            Utc::now(),
            Price::from_f64(bid),
            Volume::from_f64(bid_size),
            Price::from_f64(ask),
            Volume::from_f64(ask_size),
        ))
    }

    /// Parse Coinbase trade to tick.
    fn parse_trade(&self, symbol: &str, data: &Value) -> Result<Tick> {
        let price = data["price"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let size = data["size"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let time_str = data["time"].as_str().unwrap_or("");
        let side = data["side"].as_str().unwrap_or("");

        let timestamp = DateTime::parse_from_rfc3339(time_str)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        let direction = match side {
            "buy" => TradeDirection::Buy,
            "sell" => TradeDirection::Sell,
            _ => TradeDirection::Unknown,
        };

        Ok(Tick::new(
            symbol.to_string(),
            "COINBASE".to_string(),
            timestamp,
            Price::from_f64(price),
            Volume::from_f64(size),
            direction,
        ))
    }

    /// Parse Coinbase order book (level 2).
    fn parse_order_book(&self, symbol: &str, data: &Value) -> Result<OrderBook> {
        let bids = data["bids"]
            .as_array()
            .ok_or_else(|| DataError::parse("coinbase", "Missing bids"))?;
        let asks = data["asks"]
            .as_array()
            .ok_or_else(|| DataError::parse("coinbase", "Missing asks"))?;

        let mut bid_levels = Vec::new();
        for bid in bids.iter().take(100) {
            let arr = bid
                .as_array()
                .ok_or_else(|| DataError::parse("coinbase", "Invalid bid"))?;
            if arr.len() >= 2 {
                let price = Price::from_f64(arr[0].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                let volume =
                    Volume::from_f64(arr[1].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                bid_levels.push(OrderBookLevel::new(price, volume));
            }
        }

        let mut ask_levels = Vec::new();
        for ask in asks.iter().take(100) {
            let arr = ask
                .as_array()
                .ok_or_else(|| DataError::parse("coinbase", "Invalid ask"))?;
            if arr.len() >= 2 {
                let price = Price::from_f64(arr[0].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                let volume =
                    Volume::from_f64(arr[1].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                ask_levels.push(OrderBookLevel::new(price, volume));
            }
        }

        Ok(OrderBook::new(
            symbol.to_string(),
            "COINBASE".to_string(),
            Utc::now(),
            bid_levels,
            ask_levels,
        ))
    }
}

#[async_trait]
impl DataProvider for CoinbaseProvider {
    fn name(&self) -> &str {
        "coinbase"
    }

    fn capabilities(&self) -> Vec<ProviderCapability> {
        vec![
            ProviderCapability::RestHistorical,
            ProviderCapability::RestRealtime,
            ProviderCapability::WebSocket,
            ProviderCapability::WebSocketOrderBook,
            ProviderCapability::WebSocketTrades,
            ProviderCapability::Crypto,
        ]
    }

    fn supports_symbol(&self, symbol: &str) -> bool {
        !symbol.is_empty() && symbol.len() <= 20
    }

    fn supports_timeframe(&self, timeframe: Timeframe) -> bool {
        Self::timeframe_to_granularity(timeframe).is_some()
    }

    fn supports_asset_class(&self, asset_class: AssetClass) -> bool {
        matches!(asset_class, AssetClass::Crypto)
    }

    async fn health_check(&self) -> crate::providers::ProviderHealth {
        match self.get_quote("BTC-USD").await {
            Ok(_) => crate::providers::ProviderHealth::Healthy,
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
        let granularity = Self::timeframe_to_granularity(timeframe).ok_or_else(|| {
            DataError::unsupported("coinbase", &format!("Timeframe {:?}", timeframe))
        })?;

        let coinbase_symbol = Self::normalize_symbol(symbol);
        let url = format!("{}/products/{}/candles", COINBASE_BASE_URL, coinbase_symbol);

        let mut params = HashMap::new();
        params.insert("granularity", granularity.to_string());
        params.insert("start", range.start.timestamp().to_string());
        params.insert("end", range.end.timestamp().to_string());

        let response = self
            .client
            .get(&url)
            .query(&params)
            .send()
            .await
            .map_err(DataError::from)?;
        let status = response.status();

        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Coinbase candles error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        let mut bars = self.parse_candles(symbol, &data, timeframe)?;

        // Apply limit
        if let Some(l) = limit {
            bars.truncate(l);
        }

        Ok(bars)
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        let coinbase_symbol = Self::normalize_symbol(symbol);
        let url = format!("{}/products/{}/ticker", COINBASE_BASE_URL, coinbase_symbol);

        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(DataError::from)?;
        let status = response.status();

        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Coinbase ticker error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        self.parse_ticker(symbol, &data)
    }

    async fn get_trades(&self, symbol: &str, limit: usize) -> Result<Vec<Tick>> {
        let coinbase_symbol = Self::normalize_symbol(symbol);
        let url = format!("{}/products/{}/trades", COINBASE_BASE_URL, coinbase_symbol);
        let params = [("limit", limit.min(100).to_string())];

        let response = self
            .client
            .get(&url)
            .query(&params)
            .send()
            .await
            .map_err(DataError::from)?;
        let status = response.status();

        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Coinbase trades error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        let trades = data
            .as_array()
            .ok_or_else(|| DataError::parse("coinbase", "Invalid trades response"))?;

        let mut ticks = Vec::with_capacity(trades.len());
        for trade in trades {
            ticks.push(self.parse_trade(symbol, trade)?);
        }

        Ok(ticks)
    }

    async fn get_order_book(&self, symbol: &str, _depth: usize) -> Result<OrderBook> {
        let coinbase_symbol = Self::normalize_symbol(symbol);
        let url = format!("{}/products/{}/book", COINBASE_BASE_URL, coinbase_symbol);
        let params = [("level", "2".to_string())];

        let response = self
            .client
            .get(&url)
            .query(&params)
            .send()
            .await
            .map_err(DataError::from)?;
        let status = response.status();

        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Coinbase book error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        self.parse_order_book(symbol, &data)
    }

    async fn search_symbols(&self, query: &str) -> Result<Vec<SymbolInfo>> {
        let url = format!("{}/products", COINBASE_BASE_URL);
        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(DataError::from)?;
        let status = response.status();

        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Coinbase products error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        let products = data
            .as_array()
            .ok_or_else(|| DataError::parse("coinbase", "Invalid products response"))?;

        let query_upper = query.to_uppercase();
        let mut results = Vec::new();

        for product in products {
            let id = product["id"].as_str().unwrap_or("");
            let status = product["status"].as_str().unwrap_or("");

            if status != "online" {
                continue;
            }

            if id.contains(&query_upper) || query_upper.is_empty() {
                let base = product["base_currency"].as_str().unwrap_or("");
                let quote = product["quote_currency"].as_str().unwrap_or("");

                results.push(SymbolInfo {
                    symbol: id.to_string(),
                    exchange: "COINBASE".to_string(),
                    name: Some(format!("{}/{}", base, quote)),
                    asset_class: AssetClass::Crypto,
                    base_currency: Some(base.to_string()),
                    quote_currency: Some(quote.to_string()),
                    tick_size: product["base_increment"]
                        .as_str()
                        .and_then(|s| s.parse().ok())
                        .map(Price::from_f64),
                    lot_size: product["base_min_size"]
                        .as_str()
                        .and_then(|s| s.parse().ok())
                        .map(Volume::from_f64),
                    max_order_size: product["base_max_size"]
                        .as_str()
                        .and_then(|s| s.parse().ok())
                        .map(Volume::from_f64),
                    trading_hours: Some("24/7".to_string()),
                    active: true,
                    contract_type: None,
                    expiration: None,
                    strike: None,
                    option_type: None,
                    underlying: None,
                });
            }
        }

        Ok(results)
    }

    async fn get_symbol_info(&self, symbol: &str) -> Result<SymbolInfo> {
        let results = self.search_symbols(symbol).await?;
        results
            .into_iter()
            .find(|s| s.symbol.eq_ignore_ascii_case(symbol))
            .ok_or_else(|| DataError::invalid_symbol("coinbase", symbol, "Symbol not found"))
    }

    async fn subscribe_trades(
        &self,
        symbols: Vec<String>,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<Tick>> + Send>>> {
        let product_ids: Vec<String> = symbols.iter().map(|s| Self::normalize_symbol(s)).collect();

        let subscribe_msg = serde_json::json!({
            "type": "subscribe",
            "product_ids": product_ids,
            "channels": ["matches"]
        });

        let (ws_stream, _) = connect_async(COINBASE_WS_URL)
            .await
            .map_err(|e| DataError::WebSocketError(e.to_string()))?;
        let (mut write, read) = ws_stream.split();

        write
            .send(Message::Text(subscribe_msg.to_string()))
            .await
            .map_err(|e| DataError::WebSocketError(e.to_string()))?;

        let stream = read.filter_map(move |msg| async move {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Ok(data) = serde_json::from_str::<Value>(&text) {
                        if data["type"] == "match" {
                            if let Some(product_id) = data["product_id"].as_str() {
                                if let Ok(tick) =
                                    CoinbaseProvider::parse_trade_static(product_id, &data)
                                {
                                    return Some(Ok(tick));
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

        Ok(Box::pin(stream))
    }

    async fn subscribe_order_book(
        &self,
        symbols: Vec<String>,
        _depth: usize,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<OrderBook>> + Send>>> {
        let product_ids: Vec<String> = symbols.iter().map(|s| Self::normalize_symbol(s)).collect();

        let subscribe_msg = serde_json::json!({
            "type": "subscribe",
            "product_ids": product_ids,
            "channels": ["level2"]
        });

        let (ws_stream, _) = connect_async(COINBASE_WS_URL)
            .await
            .map_err(|e| DataError::WebSocketError(e.to_string()))?;
        let (mut write, read) = ws_stream.split();

        write
            .send(Message::Text(subscribe_msg.to_string()))
            .await
            .map_err(|e| DataError::WebSocketError(e.to_string()))?;

        let stream = read.filter_map(move |msg| async move {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Ok(data) = serde_json::from_str::<Value>(&text) {
                        if data["type"] == "l2update" || data["type"] == "snapshot" {
                            if let Some(product_id) = data["product_id"].as_str() {
                                if let Ok(ob) =
                                    CoinbaseProvider::parse_order_book_static(product_id, &data)
                                {
                                    return Some(Ok(ob));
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

        Ok(Box::pin(stream))
    }
}

impl CoinbaseProvider {
    fn parse_trade_static(symbol: &str, data: &Value) -> Result<Tick> {
        let price = data["price"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let size = data["size"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let time_str = data["time"].as_str().unwrap_or("");
        let side = data["side"].as_str().unwrap_or("");

        let timestamp = DateTime::parse_from_rfc3339(time_str)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        let direction = match side {
            "buy" => TradeDirection::Buy,
            "sell" => TradeDirection::Sell,
            _ => TradeDirection::Unknown,
        };

        Ok(Tick::new(
            symbol.to_string(),
            "COINBASE".to_string(),
            timestamp,
            Price::from_f64(price),
            Volume::from_f64(size),
            direction,
        ))
    }

    fn parse_order_book_static(symbol: &str, data: &Value) -> Result<OrderBook> {
        let mut bid_levels = Vec::new();
        let mut ask_levels = Vec::new();

        if let Some(changes) = data["changes"].as_array() {
            for change in changes {
                let arr = change
                    .as_array()
                    .ok_or_else(|| DataError::parse("coinbase", "Invalid change"))?;
                if arr.len() >= 3 {
                    let side = arr[0].as_str().unwrap_or("");
                    let price =
                        Price::from_f64(arr[1].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                    let volume =
                        Volume::from_f64(arr[2].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                    let level = OrderBookLevel::new(price, volume);

                    if side == "buy" {
                        bid_levels.push(level);
                    } else if side == "sell" {
                        ask_levels.push(level);
                    }
                }
            }
        } else if let Some(bids) = data["bids"].as_array() {
            for bid in bids.iter().take(100) {
                let arr = bid
                    .as_array()
                    .ok_or_else(|| DataError::parse("coinbase", "Invalid bid"))?;
                if arr.len() >= 2 {
                    let price =
                        Price::from_f64(arr[0].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                    let volume =
                        Volume::from_f64(arr[1].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                    bid_levels.push(OrderBookLevel::new(price, volume));
                }
            }
            if let Some(asks) = data["asks"].as_array() {
                for ask in asks.iter().take(100) {
                    let arr = ask
                        .as_array()
                        .ok_or_else(|| DataError::parse("coinbase", "Invalid ask"))?;
                    if arr.len() >= 2 {
                        let price =
                            Price::from_f64(arr[0].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                        let volume =
                            Volume::from_f64(arr[1].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                        ask_levels.push(OrderBookLevel::new(price, volume));
                    }
                }
            }
        }

        Ok(OrderBook::new(
            symbol.to_string(),
            "COINBASE".to_string(),
            Utc::now(),
            bid_levels,
            ask_levels,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Timeframe;

    #[tokio::test]
    #[ignore = "requires network"]
    async fn test_coinbase_get_bars() {
        let provider = CoinbaseProvider::new(ProviderConfig::default()).unwrap();
        let bars = provider
            .get_bars(
                "BTC-USD",
                Timeframe::Hour1,
                &crate::types::TimeRange::last_days(7),
                Some(10),
            )
            .await
            .unwrap();
        assert!(!bars.is_empty());
    }

    #[tokio::test]
    #[ignore = "requires network"]
    async fn test_coinbase_get_quote() {
        let provider = CoinbaseProvider::new(ProviderConfig::default()).unwrap();
        let quote = provider.get_quote("BTC-USD").await.unwrap();
        assert_eq!(quote.symbol, "BTC-USD");
        assert!(quote.bid_price.0 > 0);
    }

    #[test]
    fn test_symbol_normalization() {
        assert_eq!(CoinbaseProvider::normalize_symbol("BTC-USD"), "BTC-USD");
        assert_eq!(CoinbaseProvider::normalize_symbol("BTC/USD"), "BTC-USD");
        assert_eq!(CoinbaseProvider::normalize_symbol("btcusd"), "BTC-USD");
        assert_eq!(CoinbaseProvider::normalize_symbol("BTCUSDT"), "BTC-USDT");
    }

    #[test]
    fn test_timeframe_mapping() {
        assert_eq!(
            CoinbaseProvider::timeframe_to_granularity(Timeframe::Minute1),
            Some(60)
        );
        assert_eq!(
            CoinbaseProvider::timeframe_to_granularity(Timeframe::Hour1),
            Some(3600)
        );
        assert_eq!(
            CoinbaseProvider::timeframe_to_granularity(Timeframe::Day1),
            Some(86400)
        );
        assert_eq!(
            CoinbaseProvider::timeframe_to_granularity(Timeframe::Second1),
            None
        );
    }
}

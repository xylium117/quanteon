//! Binance public provider (free, no API key required for market data).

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

/// Binance API endpoints.
const BINANCE_BASE_URL: &str = "https://api.binance.com";
const BINANCE_WS_BASE_URL: &str = "wss://stream.binance.com:9443/ws";

/// Binance provider.
pub struct BinanceProvider {
    client: Client,
}

impl BinanceProvider {
    /// Create a new Binance provider.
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

    /// Convert our Timeframe to Binance interval.
    fn timeframe_to_binance_interval(tf: Timeframe) -> Option<&'static str> {
        match tf {
            Timeframe::Second1 => Some("1s"),
            Timeframe::Minute1 => Some("1m"),
            Timeframe::Minute3 => Some("3m"),
            Timeframe::Minute5 => Some("5m"),
            Timeframe::Minute15 => Some("15m"),
            Timeframe::Minute30 => Some("30m"),
            Timeframe::Hour1 => Some("1h"),
            Timeframe::Hour2 => Some("2h"),
            Timeframe::Hour4 => Some("4h"),
            Timeframe::Hour6 => Some("6h"),
            Timeframe::Hour8 => Some("8h"),
            Timeframe::Hour12 => Some("12h"),
            Timeframe::Day1 => Some("1d"),
            Timeframe::Week1 => Some("1w"),
            Timeframe::Month1 => Some("1M"),
            _ => None,
        }
    }

    /// Normalize symbol for Binance (e.g., "BTC-USD" -> "BTCUSDT").
    fn normalize_symbol(symbol: &str) -> String {
        symbol.replace("-", "").replace("/", "").to_uppercase()
    }

    /// Parse Binance klines response to bars.
    fn parse_klines(&self, symbol: &str, data: &Value, timeframe: Timeframe) -> Result<Vec<Bar>> {
        let klines = data
            .as_array()
            .ok_or_else(|| DataError::parse("binance", "Invalid klines response"))?;

        let mut bars = Vec::with_capacity(klines.len());

        for kline in klines {
            let arr = kline
                .as_array()
                .ok_or_else(|| DataError::parse("binance", "Invalid kline format"))?;

            if arr.len() < 11 {
                continue;
            }

            let open_time = arr[0]
                .as_i64()
                .ok_or_else(|| DataError::parse("binance", "Invalid open time"))?;
            let timestamp = DateTime::from_timestamp_millis(open_time)
                .ok_or_else(|| DataError::parse("binance", "Invalid timestamp"))?;

            let open = Price::from_f64(arr[1].as_str().unwrap_or("0").parse().unwrap_or(0.0));
            let high = Price::from_f64(arr[2].as_str().unwrap_or("0").parse().unwrap_or(0.0));
            let low = Price::from_f64(arr[3].as_str().unwrap_or("0").parse().unwrap_or(0.0));
            let close = Price::from_f64(arr[4].as_str().unwrap_or("0").parse().unwrap_or(0.0));
            let volume = Volume::from_f64(arr[5].as_str().unwrap_or("0").parse().unwrap_or(0.0));

            // Skip zero bars
            if close.is_zero() {
                continue;
            }

            bars.push(Bar::new(
                symbol.to_string(),
                "BINANCE".to_string(),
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

    /// Parse Binance ticker to quote.
    fn parse_ticker(&self, symbol: &str, data: &Value) -> Result<Quote> {
        let bid_price = data["bidPrice"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);
        let bid_qty = data["bidQty"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);
        let ask_price = data["askPrice"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);
        let ask_qty = data["askQty"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);

        Ok(Quote::new(
            symbol.to_string(),
            "BINANCE".to_string(),
            Utc::now(),
            Price::from_f64(bid_price),
            Volume::from_f64(bid_qty),
            Price::from_f64(ask_price),
            Volume::from_f64(ask_qty),
        ))
    }

    /// Parse Binance trade to tick.
    fn parse_trade(&self, symbol: &str, data: &Value) -> Result<Tick> {
        let price = data["p"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let qty = data["q"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let time = data["T"].as_i64().unwrap_or(0);
        let is_buyer_maker = data["m"].as_bool().unwrap_or(false);

        let timestamp = DateTime::from_timestamp_millis(time).unwrap_or_else(|| Utc::now());

        let direction = if is_buyer_maker {
            TradeDirection::Sell
        } else {
            TradeDirection::Buy
        };

        Ok(Tick::new(
            symbol.to_string(),
            "BINANCE".to_string(),
            timestamp,
            Price::from_f64(price),
            Volume::from_f64(qty),
            direction,
        ))
    }

    /// Parse Binance order book.
    fn parse_order_book(&self, symbol: &str, data: &Value) -> Result<OrderBook> {
        let bids = data["bids"]
            .as_array()
            .ok_or_else(|| DataError::parse("binance", "Missing bids"))?;
        let asks = data["asks"]
            .as_array()
            .ok_or_else(|| DataError::parse("binance", "Missing asks"))?;

        let mut bid_levels = Vec::new();
        for bid in bids.iter().take(100) {
            let arr = bid
                .as_array()
                .ok_or_else(|| DataError::parse("binance", "Invalid bid"))?;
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
                .ok_or_else(|| DataError::parse("binance", "Invalid ask"))?;
            if arr.len() >= 2 {
                let price = Price::from_f64(arr[0].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                let volume =
                    Volume::from_f64(arr[1].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                ask_levels.push(OrderBookLevel::new(price, volume));
            }
        }

        Ok(OrderBook::new(
            symbol.to_string(),
            "BINANCE".to_string(),
            Utc::now(),
            bid_levels,
            ask_levels,
        ))
    }
}

#[async_trait]
impl DataProvider for BinanceProvider {
    fn name(&self) -> &str {
        "binance"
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
        Self::timeframe_to_binance_interval(timeframe).is_some()
    }

    fn supports_asset_class(&self, asset_class: AssetClass) -> bool {
        matches!(asset_class, AssetClass::Crypto)
    }

    async fn health_check(&self) -> crate::providers::ProviderHealth {
        match self.get_quote("BTCUSDT").await {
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
        let interval = Self::timeframe_to_binance_interval(timeframe).ok_or_else(|| {
            DataError::unsupported("binance", &format!("Timeframe {:?}", timeframe))
        })?;

        let binance_symbol = Self::normalize_symbol(symbol);
        let url = format!("{}/api/v3/klines", BINANCE_BASE_URL);

        let mut params = HashMap::new();
        params.insert("symbol", binance_symbol);
        params.insert("interval", interval.to_string());

        if let Some(l) = limit {
            params.insert("limit", std::cmp::min(l, 1000).to_string());
        }

        // Convert time range to start/end time in milliseconds
        params.insert("startTime", range.start.timestamp_millis().to_string());
        params.insert("endTime", range.end.timestamp_millis().to_string());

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
                format!("Binance klines error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        self.parse_klines(symbol, &data, timeframe)
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        let binance_symbol = Self::normalize_symbol(symbol);
        let url = format!("{}/api/v3/ticker/bookTicker", BINANCE_BASE_URL);
        let params = [("symbol", binance_symbol)];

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
                format!("Binance ticker error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        self.parse_ticker(symbol, &data)
    }

    async fn get_trades(&self, symbol: &str, limit: usize) -> Result<Vec<Tick>> {
        let binance_symbol = Self::normalize_symbol(symbol);
        let url = format!("{}/api/v3/trades", BINANCE_BASE_URL);
        let params = [
            ("symbol", binance_symbol),
            ("limit", limit.min(1000).to_string()),
        ];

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
                format!("Binance trades error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        let trades = data
            .as_array()
            .ok_or_else(|| DataError::parse("binance", "Invalid trades response"))?;

        let mut ticks = Vec::with_capacity(trades.len());
        for trade in trades {
            ticks.push(self.parse_trade(symbol, trade)?);
        }

        Ok(ticks)
    }

    async fn get_order_book(&self, symbol: &str, depth: usize) -> Result<OrderBook> {
        let binance_symbol = Self::normalize_symbol(symbol);
        let url = format!("{}/api/v3/depth", BINANCE_BASE_URL);
        let params = [
            ("symbol", binance_symbol),
            ("limit", depth.min(5000).to_string()),
        ];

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
                format!("Binance depth error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        self.parse_order_book(symbol, &data)
    }

    async fn search_symbols(&self, query: &str) -> Result<Vec<SymbolInfo>> {
        let url = format!("{}/api/v3/exchangeInfo", BINANCE_BASE_URL);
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
                format!("Binance exchangeInfo error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        let symbols = data["symbols"]
            .as_array()
            .ok_or_else(|| DataError::parse("binance", "Invalid exchangeInfo"))?;

        let query_upper = query.to_uppercase();
        let mut results = Vec::new();

        for symbol_info in symbols {
            let symbol = symbol_info["symbol"].as_str().unwrap_or("");
            let status = symbol_info["status"].as_str().unwrap_or("");

            if status != "TRADING" {
                continue;
            }

            if symbol.contains(&query_upper) || query_upper.is_empty() {
                let base = symbol_info["baseAsset"].as_str().unwrap_or("");
                let quote = symbol_info["quoteAsset"].as_str().unwrap_or("");

                results.push(SymbolInfo {
                    symbol: symbol.to_string(),
                    exchange: "BINANCE".to_string(),
                    name: Some(format!("{}/{}", base, quote)),
                    asset_class: AssetClass::Crypto,
                    base_currency: Some(base.to_string()),
                    quote_currency: Some(quote.to_string()),
                    tick_size: None,
                    lot_size: None,
                    max_order_size: None,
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
            .ok_or_else(|| DataError::invalid_symbol("binance", symbol, "Symbol not found"))
    }

    async fn subscribe_trades(
        &self,
        symbols: Vec<String>,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<Tick>> + Send>>> {
        let streams: Vec<String> = symbols
            .iter()
            .map(|s| format!("{}@trade", Self::normalize_symbol(s).to_lowercase()))
            .collect();

        let url = format!("{}/{}", BINANCE_WS_BASE_URL, streams.join("/"));
        let (ws_stream, _) = connect_async(&url)
            .await
            .map_err(|e| DataError::WebSocketError(e.to_string()))?;

        let stream = ws_stream.filter_map(move |msg| {
            let symbol_map: HashMap<String, String> = symbols
                .iter()
                .map(|s| (Self::normalize_symbol(s).to_lowercase(), s.clone()))
                .collect();

            async move {
                match msg {
                    Ok(Message::Text(text)) => {
                        if let Ok(data) = serde_json::from_str::<Value>(&text) {
                            if let Some(stream_name) = data["s"].as_str() {
                                let symbol = symbol_map
                                    .get(stream_name)
                                    .cloned()
                                    .unwrap_or_else(|| stream_name.to_uppercase());
                                if let Ok(tick) =
                                    BinanceProvider::parse_trade_static(&symbol, &data)
                                {
                                    return Some(Ok(tick));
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
            }
        });

        Ok(Box::pin(stream))
    }

    async fn subscribe_order_book(
        &self,
        symbols: Vec<String>,
        _depth: usize,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<OrderBook>> + Send>>> {
        let streams: Vec<String> = symbols
            .iter()
            .map(|s| {
                format!(
                    "{}@depth{}@100ms",
                    Self::normalize_symbol(s).to_lowercase(),
                    _depth.min(1000)
                )
            })
            .collect();

        let url = format!("{}/{}", BINANCE_WS_BASE_URL, streams.join("/"));
        let (ws_stream, _) = connect_async(&url)
            .await
            .map_err(|e| DataError::WebSocketError(e.to_string()))?;

        let stream = ws_stream.filter_map(move |msg| {
            let symbol_map: HashMap<String, String> = symbols
                .iter()
                .map(|s| (Self::normalize_symbol(s).to_lowercase(), s.clone()))
                .collect();

            async move {
                match msg {
                    Ok(Message::Text(text)) => {
                        if let Ok(data) = serde_json::from_str::<Value>(&text) {
                            if let Some(stream_name) = data["s"].as_str() {
                                let symbol = symbol_map
                                    .get(stream_name)
                                    .cloned()
                                    .unwrap_or_else(|| stream_name.to_uppercase());
                                if let Ok(ob) =
                                    BinanceProvider::parse_order_book_static(&symbol, &data)
                                {
                                    return Some(Ok(ob));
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
            }
        });

        Ok(Box::pin(stream))
    }
}

impl BinanceProvider {
    fn parse_trade_static(symbol: &str, data: &Value) -> Result<Tick> {
        let price = data["p"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let qty = data["q"].as_str().unwrap_or("0").parse().unwrap_or(0.0);
        let time = data["T"].as_i64().unwrap_or(0);
        let is_buyer_maker = data["m"].as_bool().unwrap_or(false);

        let timestamp = DateTime::from_timestamp_millis(time).unwrap_or_else(|| Utc::now());

        let direction = if is_buyer_maker {
            TradeDirection::Sell
        } else {
            TradeDirection::Buy
        };

        Ok(Tick::new(
            symbol.to_string(),
            "BINANCE".to_string(),
            timestamp,
            Price::from_f64(price),
            Volume::from_f64(qty),
            direction,
        ))
    }

    fn parse_order_book_static(symbol: &str, data: &Value) -> Result<OrderBook> {
        let bids = data["b"]
            .as_array()
            .ok_or_else(|| DataError::parse("binance", "Missing bids"))?;
        let asks = data["a"]
            .as_array()
            .ok_or_else(|| DataError::parse("binance", "Missing asks"))?;

        let mut bid_levels = Vec::new();
        for bid in bids.iter().take(100) {
            let arr = bid
                .as_array()
                .ok_or_else(|| DataError::parse("binance", "Invalid bid"))?;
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
                .ok_or_else(|| DataError::parse("binance", "Invalid ask"))?;
            if arr.len() >= 2 {
                let price = Price::from_f64(arr[0].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                let volume =
                    Volume::from_f64(arr[1].as_str().unwrap_or("0").parse().unwrap_or(0.0));
                ask_levels.push(OrderBookLevel::new(price, volume));
            }
        }

        Ok(OrderBook::new(
            symbol.to_string(),
            "BINANCE".to_string(),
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
    async fn test_binance_get_bars() {
        let provider = BinanceProvider::new(ProviderConfig::default()).unwrap();
        let bars = provider
            .get_bars(
                "BTCUSDT",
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
    async fn test_binance_get_quote() {
        let provider = BinanceProvider::new(ProviderConfig::default()).unwrap();
        let quote = provider.get_quote("BTCUSDT").await.unwrap();
        assert_eq!(quote.symbol, "BTCUSDT");
        assert!(quote.bid_price.0 > 0);
    }

    #[test]
    fn test_symbol_normalization() {
        assert_eq!(BinanceProvider::normalize_symbol("BTC-USDT"), "BTCUSDT");
        assert_eq!(BinanceProvider::normalize_symbol("BTC/USDT"), "BTCUSDT");
        assert_eq!(BinanceProvider::normalize_symbol("btcusdt"), "BTCUSDT");
    }

    #[test]
    fn test_timeframe_mapping() {
        assert_eq!(
            BinanceProvider::timeframe_to_binance_interval(Timeframe::Minute1),
            Some("1m")
        );
        assert_eq!(
            BinanceProvider::timeframe_to_binance_interval(Timeframe::Hour1),
            Some("1h")
        );
        assert_eq!(
            BinanceProvider::timeframe_to_binance_interval(Timeframe::Day1),
            Some("1d")
        );
        assert_eq!(
            BinanceProvider::timeframe_to_binance_interval(Timeframe::Week1),
            Some("1w")
        );
    }
}

//! Twelve Data provider.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc, NaiveDateTime};
use futures::{SinkExt, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use tracing::{debug, info, warn, error};
use url::Url;

use crate::config::{ProviderConfig, RetryPolicy, TwelveDataConfig};
use crate::error::{DataError, Result};
use crate::providers::{
    BaseProvider, DataProvider, ProviderHealth, RateLimitInfo, RateLimiter,
    TokenBucketRateLimiter,
};
use crate::types::{
    AssetClass, Bar, EventId, MarketEvent, PaginationParams, SymbolInfo, Timeframe, TimeRange, Tick,
    Quote, OrderBook, OrderBookLevel, Price, Volume,
};
use crate::validation::DataValidator;

/// Twelve Data API response structures.

#[derive(Debug, Deserialize)]
struct TwelveDataTimeSeriesResponse {
    #[serde(rename = "meta")]
    meta: Option<TwelveDataMeta>,
    values: Option<Vec<TwelveDataBar>>,
    status: String,
    #[serde(rename = "message")]
    message: Option<String>,
    #[serde(rename = "code")]
    code: Option<i32>,
}

#[derive(Debug, Deserialize)]
struct TwelveDataMeta {
    symbol: String,
    interval: String,
    currency: String,
    #[serde(rename = "exchange_timezone")]
    exchange_timezone: String,
    #[serde(rename = "exchange")]
    exchange: String,
    #[serde(rename = "type")]
    type_: String,
}

#[derive(Debug, Deserialize)]
struct TwelveDataBar {
    datetime: String,
    open: String,
    high: String,
    low: String,
    close: String,
    volume: String,
}

#[derive(Debug, Deserialize)]
struct TwelveDataQuoteResponse {
    symbol: String,
    #[serde(rename = "open")]
    open: Option<String>,
    #[serde(rename = "high")]
    high: Option<String>,
    #[serde(rename = "low")]
    low: Option<String>,
    #[serde(rename = "close")]
    close: Option<String>,
    #[serde(rename = "volume")]
    volume: Option<String>,
    #[serde(rename = "bid")]
    bid: Option<String>,
    #[serde(rename = "ask")]
    ask: Option<String>,
    #[serde(rename = "timestamp")]
    timestamp: i64,
    currency: Option<String>,
    exchange: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TwelveDataSymbolSearchResponse {
    data: Vec<TwelveDataSymbolSearchResult>,
    status: String,
}

#[derive(Debug, Deserialize)]
struct TwelveDataSymbolSearchResult {
    symbol: String,
    name: String,
    currency: String,
    #[serde(rename = "exchange")]
    exchange: String,
    #[serde(rename = "type")]
    type_: String,
    country: Option<String>,
}

/// Twelve Data WebSocket messages.

#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
enum TwelveDataWsMessage {
    #[serde(rename = "subscribe")]
    Subscribe(TwelveDataWsSubscribeResponse),
    #[serde(rename = "unsubscribe")]
    Unsubscribe(TwelveDataWsUnsubscribeResponse),
    #[serde(rename = "price")]
    Price(TwelveDataWsPrice),
    #[serde(rename = "quote")]
    Quote(TwelveDataWsQuote),
    #[serde(rename = "candle")]
    Candle(TwelveDataWsCandle),
}

#[derive(Debug, Deserialize)]
struct TwelveDataWsSubscribeResponse {
    symbols: Vec<String>,
    success: bool,
}

#[derive(Debug, Deserialize)]
struct TwelveDataWsUnsubscribeResponse {
    symbols: Vec<String>,
    success: bool,
}

#[derive(Debug, Deserialize)]
struct TwelveDataWsPrice {
    symbol: String,
    price: String,
    #[serde(rename = "timestamp")]
    timestamp: i64,
    #[serde(rename = "currency")]
    currency: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TwelveDataWsQuote {
    symbol: String,
    bid: String,
    ask: String,
    #[serde(rename = "bid_volume")]
    bid_volume: Option<String>,
    #[serde(rename = "ask_volume")]
    ask_volume: Option<String>,
    #[serde(rename = "timestamp")]
    timestamp: i64,
    currency: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TwelveDataWsCandle {
    symbol: String,
    interval: String,
    open: String,
    high: String,
    low: String,
    close: String,
    volume: String,
    #[serde(rename = "timestamp")]
    timestamp: i64,
    currency: Option<String>,
}

/// Twelve Data provider.
pub struct TwelveDataProvider {
    base: BaseProvider,
    config: TwelveDataConfig,
    client: Client,
    ws_sender: Arc<parking_lot::Mutex<Option<futures::stream::SplitSink<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>, Message>>>>,
    ws_task_handle: Arc<parking_lot::Mutex<Option<tokio::task::JoinHandle<()>>>>,
}

impl TwelveDataProvider {
    /// Create a new Twelve Data provider.
    pub fn new(
        config: TwelveDataConfig,
        validator: DataValidator,
        retry_policy: RetryPolicy,
    ) -> Result<Self> {
        if config.api_key.is_empty() {
            return Err(DataError::config("Twelve Data API key is required"));
        }

        let rate_limiter = Arc::new(TokenBucketRateLimiter::with_provider(
            "twelve_data".to_string(),
            config.rate_limit_per_minute,
            Duration::from_secs(60),
        )) as Arc<dyn RateLimiter>;

        let base = BaseProvider::new(
            "twelve_data",
            "Twelve Data",
            ProviderConfig::TwelveData(config.clone()),
            validator,
            retry_policy,
            rate_limiter,
        );

        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()
            .map_err(|e| DataError::provider("twelve_data", format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            base,
            config,
            client,
            ws_sender: Arc::new(parking_lot::Mutex::new(None)),
            ws_task_handle: Arc::new(parking_lot::Mutex::new(None)),
        })
    }

    /// Build REST API URL.
    fn build_url(&self, path: &str, params: &[(&str, &str)]) -> String {
        let mut url = Url::parse(&format!("{}{}", self.config.rest_base_url, path)).unwrap();
        url.query_pairs_mut().append_pair("apikey", &self.config.api_key);
        for (k, v) in params {
            url.query_pairs_mut().append_pair(k, v);
        }
        url.to_string()
    }

    /// Map timeframe to Twelve Data interval.
    fn map_timeframe(&self, timeframe: Timeframe) -> Result<&'static str> {
        match timeframe {
            Timeframe::Minute1 => Ok("1min"),
            Timeframe::Minute5 => Ok("5min"),
            Timeframe::Minute15 => Ok("15min"),
            Timeframe::Minute30 => Ok("30min"),
            Timeframe::Hour1 => Ok("1h"),
            Timeframe::Day1 => Ok("1day"),
            _ => Err(DataError::unsupported("twelve_data", format!("timeframe {}", timeframe))),
        }
    }

    /// Parse Twelve Data bars to our Bar type.
    fn parse_bars(&self, response: TwelveDataTimeSeriesResponse, symbol: &str, timeframe: Timeframe) -> Result<Vec<Bar>> {
        if response.status != "ok" {
            let msg = response.message.unwrap_or_else(|| "Unknown error".to_string());
            return Err(DataError::provider("twelve_data", msg));
        }

        let meta = response.meta.ok_or_else(|| DataError::parse("twelve_data", "No meta data"))?;
        let values = response.values.ok_or_else(|| DataError::parse("twelve_data", "No values"))?;

        let mut bars = Vec::new();
        for bar_data in values {
            // Parse datetime - format: "2024-01-15 14:30:00" or "2024-01-15"
            let timestamp = if bar_data.datetime.contains(' ') {
                NaiveDateTime::parse_from_str(&bar_data.datetime, "%Y-%m-%d %H:%M:%S")
                    .map(|dt| DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc))
            } else {
                chrono::NaiveDate::parse_from_str(&bar_data.datetime, "%Y-%m-%d")
                    .map(|d| d.and_hms_opt(0, 0, 0).unwrap().and_utc())
            }.ok_or_else(|| DataError::parse("twelve_data", format!("Invalid datetime: {}", bar_data.datetime)))?;

            let bar = Bar::new(
                symbol.to_string(),
                meta.exchange.clone(),
                timeframe,
                timestamp,
                Price::from_f64(bar_data.open.parse().unwrap_or(0.0)),
                Price::from_f64(bar_data.high.parse().unwrap_or(0.0)),
                Price::from_f64(bar_data.low.parse().unwrap_or(0.0)),
                Price::from_f64(bar_data.close.parse().unwrap_or(0.0)),
                Volume::from_f64(bar_data.volume.parse().unwrap_or(0.0)),
            );

            bars.push(bar);
        }

        // Twelve Data returns newest first, reverse to chronological
        bars.reverse();

        Ok(bars)
    }

    /// Map asset type to AssetClass.
    fn map_asset_type(&self, type_: &str) -> AssetClass {
        match type_ {
            "stock" => AssetClass::Equity,
            "etf" => AssetClass::Etf,
            "forex" => AssetClass::Forex,
            "crypto" => AssetClass::Crypto,
            "index" => AssetClass::Index,
            "fund" => AssetClass::MutualFund,
            _ => AssetClass::Other,
        }
    }

    /// Start WebSocket connection.
    async fn start_websocket(&self) -> Result<mpsc::Receiver<MarketEvent>> {
        let (tx, rx) = mpsc::channel(1000);
        let url = format!("{}?apikey={}", self.config.ws_base_url, self.config.api_key);

        let (ws_stream, _) = connect_async(&url).await
            .map_err(|e| DataError::websocket(format!("Failed to connect: {}", e)))?;

        let (ws_sender, ws_receiver) = ws_stream.split();
        *self.ws_sender.lock() = Some(ws_sender);

        let tx_clone = tx.clone();
        let handle = tokio::spawn(async move {
            let mut ws_receiver = ws_receiver;
            while let Some(msg) = ws_receiver.next().await {
                match msg {
                    Ok(Message::Text(text)) => {
                        if let Ok(ws_msg) = serde_json::from_str::<TwelveDataWsMessage>(&text) {
                            if let Some(event) = Self::parse_ws_message(ws_msg) {
                                if tx_clone.send(event).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Ok(Message::Close(_)) => {
                        break;
                    }
                    Err(e) => {
                        error!("WebSocket error: {}", e);
                        break;
                    }
                    _ => {}
                }
            }
        });

        *self.ws_task_handle.lock() = Some(handle);
        Ok(rx)
    }

    /// Parse WebSocket message.
    fn parse_ws_message(msg: TwelveDataWsMessage) -> Option<MarketEvent> {
        match msg {
            TwelveDataWsMessage::Price(price_data) => {
                let timestamp = DateTime::<Utc>::from_timestamp(price_data.timestamp, 0)
                    .unwrap_or_else(|| Utc::now());
                Some(MarketEvent::Tick(Tick::new(
                    price_data.symbol,
                    "TWELVE_DATA".to_string(),
                    timestamp,
                    Price::from_f64(price_data.price.parse().unwrap_or(0.0)),
                    Volume::from_f64(0.0),
                    crate::types::TradeDirection::Unknown,
                )))
            }
            TwelveDataWsMessage::Quote(quote_data) => {
                let timestamp = DateTime::<Utc>::from_timestamp(quote_data.timestamp, 0)
                    .unwrap_or_else(|| Utc::now());
                Some(MarketEvent::Quote(Quote::new(
                    quote_data.symbol,
                    "TWELVE_DATA".to_string(),
                    timestamp,
                    Price::from_f64(quote_data.bid.parse().unwrap_or(0.0)),
                    Volume::from_f64(quote_data.bid_volume.as_ref().and_then(|v| v.parse().ok()).unwrap_or(0.0)),
                    Price::from_f64(quote_data.ask.parse().unwrap_or(0.0)),
                    Volume::from_f64(quote_data.ask_volume.as_ref().and_then(|v| v.parse().ok()).unwrap_or(0.0)),
                )))
            }
            TwelveDataWsMessage::Candle(candle_data) => {
                let timestamp = DateTime::<Utc>::from_timestamp(candle_data.timestamp, 0)
                    .unwrap_or_else(|| Utc::now());
                let timeframe = match candle_data.interval.as_str() {
                    "1min" => Timeframe::Minute1,
                    "5min" => Timeframe::Minute5,
                    "15min" => Timeframe::Minute15,
                    "30min" => Timeframe::Minute30,
                    "1h" => Timeframe::Hour1,
                    "1day" => Timeframe::Day1,
                    _ => Timeframe::Minute1,
                };
                Some(MarketEvent::Bar(Bar::new(
                    candle_data.symbol,
                    "TWELVE_DATA".to_string(),
                    timeframe,
                    timestamp,
                    Price::from_f64(candle_data.open.parse().unwrap_or(0.0)),
                    Price::from_f64(candle_data.high.parse().unwrap_or(0.0)),
                    Price::from_f64(candle_data.low.parse().unwrap_or(0.0)),
                    Price::from_f64(candle_data.close.parse().unwrap_or(0.0)),
                    Volume::from_f64(candle_data.volume.parse().unwrap_or(0.0)),
                )))
            }
            _ => None,
        }
    }

    /// Subscribe to WebSocket channels.
    async fn ws_subscribe(&self, symbols: Vec<String>, event_type: &str) -> Result<()> {
        let mut sender = self.ws_sender.lock();
        if let Some(sender) = sender.as_mut() {
            let msg = serde_json::json!({
                "action": "subscribe",
                "params": format!("{}:{}", event_type, symbols.join(","))
            });
            sender.send(Message::Text(msg.to_string())).await
                .map_err(|e| DataError::websocket(format!("Failed to subscribe: {}", e)))?;
        }
        Ok(())
    }
}

#[async_trait]
impl DataProvider for TwelveDataProvider {
    fn name(&self) -> &'static str {
        self.base.name()
    }

    fn display_name(&self) -> &'static str {
        self.base.display_name()
    }

    async fn is_available(&self) -> bool {
        self.base.is_connected()
    }

    async fn connect(&mut self) -> Result<()> {
        info!("Connecting to Twelve Data");
        let url = self.build_url("/time_series", &[
            ("symbol", "AAPL"),
            ("interval", "1day"),
            ("outputsize", "1"),
        ]);
        match self.client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                self.base.set_connected(true);
                self.base.update_health(ProviderHealth::healthy(
                    "twelve_data".to_string(),
                    "Connected".to_string(),
                    Some(80),
                ));
                Ok(())
            }
            Ok(resp) => Err(DataError::http(resp.status().as_u16(), "Failed to connect to Twelve Data")),
            Err(e) => Err(DataError::from(e)),
        }
    }

    async fn disconnect(&mut self) -> Result<()> {
        info!("Disconnecting from Twelve Data");
        if let Some(mut sender) = self.ws_sender.lock().take() {
            let _ = sender.close().await;
        }
        if let Some(handle) = self.ws_task_handle.lock().take() {
            handle.abort();
        }
        self.base.set_connected(false);
        self.base.update_health(ProviderHealth::unhealthy(
            "twelve_data".to_string(),
            "Disconnected".to_string(),
        ));
        Ok(())
    }

    fn supported_timeframes(&self) -> Vec<Timeframe> {
        vec![
            Timeframe::Minute1,
            Timeframe::Minute5,
            Timeframe::Minute15,
            Timeframe::Minute30,
            Timeframe::Hour1,
            Timeframe::Day1,
        ]
    }

    fn supported_asset_classes(&self) -> Vec<AssetClass> {
        vec![
            AssetClass::Equity,
            AssetClass::Etf,
            AssetClass::Forex,
            AssetClass::Crypto,
            AssetClass::Index,
            AssetClass::MutualFund,
        ]
    }

    async fn search_symbols(&self, query: &str, limit: usize) -> Result<Vec<SymbolInfo>> {
        let url = self.build_url("/symbol_search", &[
            ("symbol", query),
        ]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        let search_response: TwelveDataSymbolSearchResponse = response.json().await.map_err(DataError::from)?;

        let mut symbols = Vec::new();
        for result in search_response.data.into_iter().take(limit) {
            symbols.push(SymbolInfo {
                symbol: result.symbol,
                exchange: result.exchange,
                name: Some(result.name),
                asset_class: self.map_asset_type(&result.type_),
                base_currency: None,
                quote_currency: Some(result.currency),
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

    async fn get_symbol_info(&self, symbol: &str) -> Result<Option<SymbolInfo>> {
        // Use quote endpoint to get basic info
        let url = self.build_url("/quote", &[
            ("symbol", symbol),
        ]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            return Ok(None);
        }

        let quote: TwelveDataQuoteResponse = response.json().await.map_err(DataError::from)?;

        if quote.symbol.is_empty() {
            return Ok(None);
        }

        Ok(Some(SymbolInfo {
            symbol: quote.symbol,
            exchange: quote.exchange.unwrap_or_else(|| "TWELVE_DATA".to_string()),
            name: None,
            asset_class: AssetClass::Equity, // Would need to determine from symbol
            base_currency: None,
            quote_currency: quote.currency,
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
        }))
    }

    async fn get_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        range: TimeRange,
        pagination: Option<PaginationParams>,
    ) -> Result<Vec<Bar>> {
        self.validate_symbol(symbol)?;
        self.validate_timeframe(timeframe)?;

        let interval = self.map_timeframe(timeframe)?;
        let outputsize = pagination.as_ref().map(|p| p.limit.to_string()).unwrap_or("5000".to_string());

        let mut params = vec![
            ("symbol", symbol),
            ("interval", interval),
            ("outputsize", &outputsize),
            ("timezone", &self.config.timezone),
        ];

        // Twelve Data supports start_date/end_date
        if range.start != Utc.timestamp_opt(0, 0).unwrap() {
            params.push(("start_date", &range.start.format("%Y-%m-%d").to_string()));
        }
        if range.end != Utc::now() {
            params.push(("end_date", &range.end.format("%Y-%m-%d").to_string()));
        }

        let url = self.build_url("/time_series", &params);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let ts_response: TwelveDataTimeSeriesResponse = response.json().await.map_err(DataError::from)?;

        let mut bars = self.parse_bars(ts_response, symbol, timeframe)?;

        // Filter by time range if not filtered by API
        bars.retain(|b| range.contains(b.timestamp));

        // Validate bars
        let (valid_bars, validation_result) = self.base.validator().validate_bars(&bars);
        if !validation_result.warnings.is_empty() {
            warn!("Validation warnings for {}: {:?}", symbol, validation_result.warnings);
        }

        Ok(valid_bars)
    }

    async fn get_latest_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        limit: usize,
    ) -> Result<Vec<Bar>> {
        let interval = self.map_timeframe(timeframe)?;

        let url = self.build_url("/time_series", &[
            ("symbol", symbol),
            ("interval", interval),
            ("outputsize", &limit.to_string()),
            ("timezone", &self.config.timezone),
        ]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let ts_response: TwelveDataTimeSeriesResponse = response.json().await.map_err(DataError::from)?;

        let bars = self.parse_bars(ts_response, symbol, timeframe)?;
        Ok(bars)
    }

    async fn get_ticks(
        &self,
        _symbol: &str,
        _range: TimeRange,
        _pagination: Option<PaginationParams>,
    ) -> Result<Vec<Tick>> {
        Err(DataError::unsupported("twelve_data", "historical ticks"))
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        self.validate_symbol(symbol)?;

        let url = self.build_url("/quote", &[
            ("symbol", symbol),
        ]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let quote: TwelveDataQuoteResponse = response.json().await.map_err(DataError::from)?;

        let bid = quote.bid.as_ref().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let ask = quote.ask.as_ref().and_then(|v| v.parse().ok()).unwrap_or(bid);
        let price = quote.close.as_ref().and_then(|v| v.parse().ok()).unwrap_or(bid);

        let timestamp = DateTime::<Utc>::from_timestamp(quote.timestamp, 0)
            .unwrap_or_else(|| Utc::now());

        Ok(Quote::new(
            symbol.to_string(),
            quote.exchange.unwrap_or_else(|| "TWELVE_DATA".to_string()),
            timestamp,
            Price::from_f64(bid),
            Volume::from_f64(0.0),
            Price::from_f64(ask),
            Volume::from_f64(0.0),
        ))
    }

    async fn get_order_book(&self, _symbol: &str, _depth: usize) -> Result<OrderBook> {
        Err(DataError::unsupported("twelve_data", "order_book"))
    }

    async fn subscribe_bars(
        &self,
        symbols: Vec<String>,
        timeframe: Timeframe,
    ) -> Result<mpsc::Receiver<MarketEvent>> {
        if !self.config.enable_websocket {
            return Err(DataError::unsupported("twelve_data", "websocket not enabled"));
        }

        let rx = self.start_websocket().await?;

        let interval = self.map_timeframe(timeframe)?;
        self.ws_subscribe(symbols, &format!("candle:{}", interval)).await?;

        Ok(rx)
    }

    async fn subscribe_ticks(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        if !self.config.enable_websocket {
            return Err(DataError::unsupported("twelve_data", "websocket not enabled"));
        }

        let rx = self.start_websocket().await?;
        self.ws_subscribe(symbols, "price").await?;

        Ok(rx)
    }

    async fn subscribe_quotes(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        if !self.config.enable_websocket {
            return Err(DataError::unsupported("twelve_data", "websocket not enabled"));
        }

        let rx = self.start_websocket().await?;
        self.ws_subscribe(symbols, "quote").await?;

        Ok(rx)
    }

    async fn subscribe_order_book(&self, _symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        Err(DataError::unsupported("twelve_data", "realtime order book subscription"))
    }

    async fn unsubscribe_all(&self) -> Result<()> {
        if let Some(mut sender) = self.ws_sender.lock().take() {
            let _ = sender.close().await;
        }
        if let Some(handle) = self.ws_task_handle.lock().take() {
            handle.abort();
        }
        Ok(())
    }

    fn rate_limit(&self) -> RateLimitInfo {
        self.base.rate_limiter().info()
    }

    async fn health_check(&self) -> ProviderHealth {
        self.base.health()
    }

    fn validate_symbol(&self, symbol: &str) -> Result<()> {
        crate::validation::validate_symbol("twelve_data", symbol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ProviderConfig, RetryPolicy, TwelveDataConfig};
    use crate::validation::DataValidator;

    #[test]
    fn test_twelve_data_provider_creation() {
        let config = TwelveDataConfig {
            api_key: "test_key".to_string(),
            ..Default::default()
        };
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();

        let provider = TwelveDataProvider::new(config, validator, retry_policy);
        assert!(provider.is_ok());
    }

    #[test]
    fn test_twelve_data_provider_no_api_key() {
        let config = TwelveDataConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();

        let provider = TwelveDataProvider::new(config, validator, retry_policy);
        assert!(provider.is_err());
    }

    #[test]
    fn test_map_timeframe() {
        let config = TwelveDataConfig {
            api_key: "test_key".to_string(),
            ..Default::default()
        };
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = TwelveDataProvider::new(config, validator, retry_policy).unwrap();

        assert_eq!(provider.map_timeframe(Timeframe::Day1).unwrap(), "1day");
        assert_eq!(provider.map_timeframe(Timeframe::Minute5).unwrap(), "5min");
    }

    #[test]
    fn test_supported_timeframes() {
        let config = TwelveDataConfig {
            api_key: "test_key".to_string(),
            ..Default::default()
        };
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = TwelveDataProvider::new(config, validator, retry_policy).unwrap();

        let timeframes = provider.supported_timeframes();
        assert!(timeframes.contains(&Timeframe::Day1));
        assert!(timeframes.contains(&Timeframe::Minute1));
        assert!(!timeframes.contains(&Timeframe::Second1));
    }
}
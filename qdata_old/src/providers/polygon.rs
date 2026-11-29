//! Polygon.io data provider.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use futures::{SinkExt, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use tracing::{debug, info, warn, error};
use url::Url;

use crate::config::{ProviderConfig, RetryPolicy, PolygonConfig};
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

/// Polygon.io API response structures.

#[derive(Debug, Deserialize)]
struct PolygonAggsResponse {
    #[serde(rename = "ticker")]
    ticker: String,
    #[serde(rename = "queryCount")]
    query_count: i32,
    #[serde(rename = "resultsCount")]
    results_count: i32,
    #[serde(rename = "adjusted")]
    adjusted: bool,
    results: Option<Vec<PolygonAgg>>,
    status: String,
    #[serde(rename = "next_url")]
    next_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PolygonAgg {
    #[serde(rename = "o")]
    open: f64,
    #[serde(rename = "h")]
    high: f64,
    #[serde(rename = "l")]
    low: f64,
    #[serde(rename = "c")]
    close: f64,
    #[serde(rename = "v")]
    volume: f64,
    #[serde(rename = "vw")]
    vwap: Option<f64>,
    #[serde(rename = "t")]
    timestamp: i64, // milliseconds since epoch
    #[serde(rename = "n")]
    transactions: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct PolygonQuoteResponse {
    #[serde(rename = "lastQuote")]
    last_quote: Option<PolygonQuote>,
    status: String,
}

#[derive(Debug, Deserialize)]
struct PolygonQuote {
    #[serde(rename = "P")]
    ask_price: f64,
    #[serde(rename = "p")]
    bid_price: f64,
    #[serde(rename = "S")]
    ask_size: f64,
    #[serde(rename = "s")]
    bid_size: f64,
    #[serde(rename = "T")]
    timestamp: i64,
}

#[derive(Debug, Deserialize)]
struct PolygonTickerResponse {
    results: Vec<PolygonTicker>,
    status: String,
}

#[derive(Debug, Deserialize)]
struct PolygonTicker {
    ticker: String,
    name: String,
    market: String,
    locale: String,
    primary_exchange: String,
    #[serde(rename = "type")]
    type_: String,
    active: bool,
    currency_name: Option<String>,
    #[serde(rename = "lastUpdatedUtc")]
    last_updated_utc: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PolygonConditionResponse {
    results: Vec<PolygonCondition>,
}

#[derive(Debug, Deserialize)]
struct PolygonCondition {
    id: i32,
    name: String,
    #[serde(rename = "type")]
    type_: String,
    update_rules: Option<Vec<String>>,
}

/// Polygon.io WebSocket messages.

#[derive(Debug, Deserialize)]
#[serde(tag = "ev", rename_all = "lowercase")]
enum PolygonWsMessage {
    #[serde(rename = "status")]
    Status(PolygonWsStatus),
    #[serde(rename = "A")]
    Agg(PolygonWsAgg),
    #[serde(rename = "T")]
    Trade(PolygonWsTrade),
    #[serde(rename = "Q")]
    Quote(PolygonWsQuote),
    #[serde(rename = "LULD")]
    LULD(PolygonWsLULD),
}

#[derive(Debug, Deserialize)]
struct PolygonWsStatus {
    status: String,
    message: String,
}

#[derive(Debug, Deserialize)]
struct PolygonWsAgg {
    #[serde(rename = "sym")]
    symbol: String,
    #[serde(rename = "o")]
    open: f64,
    #[serde(rename = "h")]
    high: f64,
    #[serde(rename = "l")]
    low: f64,
    #[serde(rename = "c")]
    close: f64,
    #[serde(rename = "v")]
    volume: f64,
    #[serde(rename = "vw")]
    vwap: Option<f64>,
    #[serde(rename = "t")]
    start_timestamp: i64,
    #[serde(rename = "n")]
    transactions: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct PolygonWsTrade {
    #[serde(rename = "sym")]
    symbol: String,
    #[serde(rename = "p")]
    price: f64,
    #[serde(rename = "s")]
    size: f64,
    #[serde(rename = "t")]
    timestamp: i64,
    #[serde(rename = "c")]
    conditions: Option<Vec<i32>>,
    #[serde(rename = "i")]
    trade_id: Option<String>,
    #[serde(rename = "x")]
    exchange: Option<i32>,
}

#[derive(Debug, Deserialize)]
struct PolygonWsQuote {
    #[serde(rename = "sym")]
    symbol: String,
    #[serde(rename = "ap")]
    ask_price: f64,
    #[serde(rename = "bp")]
    bid_price: f64,
    #[serde(rename = "as")]
    ask_size: f64,
    #[serde(rename = "bs")]
    bid_size: f64,
    #[serde(rename = "t")]
    timestamp: i64,
}

#[derive(Debug, Deserialize)]
struct PolygonWsLULD {
    #[serde(rename = "sym")]
    symbol: String,
    #[serde(rename = "h")]
    high_limit_price: f64,
    #[serde(rename = "l")]
    low_limit_price: f64,
    #[serde(rename = "t")]
    timestamp: i64,
}

/// Polygon.io provider.
pub struct PolygonProvider {
    base: BaseProvider,
    config: PolygonConfig,
    client: Client,
    ws_sender: Arc<parking_lot::Mutex<Option<futures::stream::SplitSink<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>, Message>>>>,
    ws_task_handle: Arc<parking_lot::Mutex<Option<tokio::task::JoinHandle<()>>>>,
}

impl PolygonProvider {
    /// Create a new Polygon.io provider.
    pub fn new(
        config: PolygonConfig,
        validator: DataValidator,
        retry_policy: RetryPolicy,
    ) -> Result<Self> {
        if config.api_key.is_empty() {
            return Err(DataError::config("Polygon.io API key is required"));
        }

        let rate_limiter = Arc::new(TokenBucketRateLimiter::with_provider(
            "polygon".to_string(),
            config.rate_limit_per_minute,
            Duration::from_secs(60),
        )) as Arc<dyn RateLimiter>;

        let base = BaseProvider::new(
            "polygon",
            "Polygon.io",
            ProviderConfig::Polygon(config.clone()),
            validator,
            retry_policy,
            rate_limiter,
        );

        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()
            .map_err(|e| DataError::provider("polygon", format!("Failed to create HTTP client: {}", e)))?;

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
        url.query_pairs_mut().append_pair("apiKey", &self.config.api_key);
        for (k, v) in params {
            url.query_pairs_mut().append_pair(k, v);
        }
        url.to_string()
    }

    /// Map timeframe to Polygon timespan.
    fn map_timeframe(&self, timeframe: Timeframe) -> Result<(&'static str, &'static str)> {
        match timeframe {
            Timeframe::Second1 => Ok(("second", "1")),
            Timeframe::Minute1 => Ok(("minute", "1")),
            Timeframe::Minute5 => Ok(("minute", "5")),
            Timeframe::Minute15 => Ok(("minute", "15")),
            Timeframe::Hour1 => Ok(("hour", "1")),
            Timeframe::Day1 => Ok(("day", "1")),
            _ => Err(DataError::unsupported("polygon", format!("timeframe {}", timeframe))),
        }
    }

    /// Parse Polygon aggregates to bars.
    fn parse_aggs(&self, response: PolygonAggsResponse, symbol: &str, timeframe: Timeframe) -> Result<Vec<Bar>> {
        if response.status != "OK" {
            return Err(DataError::provider("polygon", format!("API error: {}", response.status)));
        }

        let results = response.results.ok_or_else(|| DataError::parse("polygon", "No results"))?;

        let mut bars = Vec::new();
        for agg in results {
            let timestamp = DateTime::<Utc>::from_timestamp_millis(agg.timestamp)
                .ok_or_else(|| DataError::parse("polygon", "Invalid timestamp"))?;

            let bar = Bar::new(
                symbol.to_string(),
                "POLYGON".to_string(),
                timeframe,
                timestamp,
                Price::from_f64(agg.open),
                Price::from_f64(agg.high),
                Price::from_f64(agg.low),
                Price::from_f64(agg.close),
                Volume::from_f64(agg.volume),
            );

            bars.push(bar);
        }

        Ok(bars)
    }

    /// Start WebSocket connection.
    async fn start_websocket(&self) -> Result<mpsc::Receiver<MarketEvent>> {
        let (tx, rx) = mpsc::channel(1000);
        let url = format!("{}/stocks?apiKey={}", self.config.ws_base_url, self.config.api_key);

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
                        if let Ok(ws_msg) = serde_json::from_str::<PolygonWsMessage>(&text) {
                            if let Some(event) = Self::parse_ws_message(ws_msg) {
                                if tx_clone.send(event).await.is_err() {
                                    break; // Receiver dropped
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

    /// Parse WebSocket message to MarketEvent.
    fn parse_ws_message(msg: PolygonWsMessage) -> Option<MarketEvent> {
        match msg {
            PolygonWsMessage::Agg(agg) => {
                let timestamp = DateTime::<Utc>::from_timestamp_millis(agg.start_timestamp)?;
                Some(MarketEvent::Bar(Bar::new(
                    agg.symbol,
                    "POLYGON".to_string(),
                    Timeframe::Minute1, // Would need to track actual timeframe
                    timestamp,
                    Price::from_f64(agg.open),
                    Price::from_f64(agg.high),
                    Price::from_f64(agg.low),
                    Price::from_f64(agg.close),
                    Volume::from_f64(agg.volume),
                )))
            }
            PolygonWsMessage::Trade(trade) => {
                let timestamp = DateTime::<Utc>::from_timestamp_millis(trade.timestamp)?;
                Some(MarketEvent::Tick(Tick::new(
                    trade.symbol,
                    "POLYGON".to_string(),
                    timestamp,
                    Price::from_f64(trade.price),
                    Volume::from_f64(trade.size),
                    crate::types::TradeDirection::Unknown, // Would need condition mapping
                )))
            }
            PolygonWsMessage::Quote(quote) => {
                let timestamp = DateTime::<Utc>::from_timestamp_millis(quote.timestamp)?;
                Some(MarketEvent::Quote(Quote::new(
                    quote.symbol,
                    "POLYGON".to_string(),
                    timestamp,
                    Price::from_f64(quote.bid_price),
                    Volume::from_f64(quote.bid_size),
                    Price::from_f64(quote.ask_price),
                    Volume::from_f64(quote.ask_size),
                )))
            }
            _ => None,
        }
    }

    /// Subscribe to WebSocket channels.
    async fn ws_subscribe(&self, channels: Vec<String>) -> Result<()> {
        let mut sender = self.ws_sender.lock();
        if let Some(sender) = sender.as_mut() {
            let msg = serde_json::json!({
                "action": "subscribe",
                "params": channels.join(",")
            });
            sender.send(Message::Text(msg.to_string())).await
                .map_err(|e| DataError::websocket(format!("Failed to subscribe: {}", e)))?;
        }
        Ok(())
    }
}

#[async_trait]
impl DataProvider for PolygonProvider {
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
        info!("Connecting to Polygon.io");
        // Test REST API
        let url = self.build_url("/v3/reference/tickers", &[("limit", "1")]);
        match self.client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                self.base.set_connected(true);
                self.base.update_health(ProviderHealth::healthy(
                    "polygon".to_string(),
                    "Connected".to_string(),
                    Some(50),
                ));
                Ok(())
            }
            Ok(resp) => Err(DataError::http(resp.status().as_u16(), "Failed to connect to Polygon.io")),
            Err(e) => Err(DataError::from(e)),
        }
    }

    async fn disconnect(&mut self) -> Result<()> {
        info!("Disconnecting from Polygon.io");
        // Close WebSocket
        if let Some(mut sender) = self.ws_sender.lock().take() {
            let _ = sender.close().await;
        }
        if let Some(handle) = self.ws_task_handle.lock().take() {
            handle.abort();
        }
        self.base.set_connected(false);
        self.base.update_health(ProviderHealth::unhealthy(
            "polygon".to_string(),
            "Disconnected".to_string(),
        ));
        Ok(())
    }

    fn supported_timeframes(&self) -> Vec<Timeframe> {
        vec![
            Timeframe::Second1,
            Timeframe::Minute1,
            Timeframe::Minute5,
            Timeframe::Minute15,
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
            AssetClass::Futures,
            AssetClass::Options,
        ]
    }

    async fn search_symbols(&self, query: &str, limit: usize) -> Result<Vec<SymbolInfo>> {
        let url = self.build_url("/v3/reference/tickers", &[
            ("search", query),
            ("active", "true"),
            ("limit", &limit.to_string()),
        ]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        let ticker_response: PolygonTickerResponse = response.json().await.map_err(DataError::from)?;

        let mut symbols = Vec::new();
        for ticker in ticker_response.results {
            let asset_class = match ticker.type_.as_str() {
                "CS" => AssetClass::Equity,
                "ETF" | "ETV" | "ETN" => AssetClass::Etf,
                "CURRENCY" => AssetClass::Forex,
                "CRYPTO" => AssetClass::Crypto,
                "INDEX" => AssetClass::Index,
                "FUTURES" => AssetClass::Futures,
                "OPTION" => AssetClass::Options,
                _ => AssetClass::Other,
            };

            symbols.push(SymbolInfo {
                symbol: ticker.ticker,
                exchange: ticker.primary_exchange,
                name: Some(ticker.name),
                asset_class,
                base_currency: None,
                quote_currency: ticker.currency_name,
                tick_size: None,
                lot_size: None,
                max_order_size: None,
                trading_hours: None,
                active: ticker.active,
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
        let url = self.build_url(&format!("/v3/reference/tickers/{}", symbol), &[]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            return Ok(None);
        }

        let ticker_response: PolygonTickerResponse = response.json().await.map_err(DataError::from)?;

        if let Some(ticker) = ticker_response.results.into_iter().next() {
            let asset_class = match ticker.type_.as_str() {
                "CS" => AssetClass::Equity,
                "ETF" | "ETV" | "ETN" => AssetClass::Etf,
                "CURRENCY" => AssetClass::Forex,
                "CRYPTO" => AssetClass::Crypto,
                "INDEX" => AssetClass::Index,
                "FUTURES" => AssetClass::Futures,
                "OPTION" => AssetClass::Options,
                _ => AssetClass::Other,
            };

            Ok(Some(SymbolInfo {
                symbol: ticker.ticker,
                exchange: ticker.primary_exchange,
                name: Some(ticker.name),
                asset_class,
                base_currency: None,
                quote_currency: ticker.currency_name,
                tick_size: None,
                lot_size: None,
                max_order_size: None,
                trading_hours: None,
                active: ticker.active,
                contract_type: None,
                expiration: None,
                strike: None,
                option_type: None,
                underlying: None,
            }))
        } else {
            Ok(None)
        }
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

        let (timespan, multiplier) = self.map_timeframe(timeframe)?;

        let mut params = vec![
            ("timespan", timespan),
            ("multiplier", multiplier),
            ("from", &range.start.format("%Y-%m-%d").to_string()),
            ("to", &range.end.format("%Y-%m-%d").to_string()),
            ("adjusted", "true"),
            ("sort", "asc"),
            ("limit", &pagination.as_ref().map(|p| p.limit.to_string()).unwrap_or("50000".to_string())),
        ];

        let url = self.build_url(&format!("/v2/aggs/ticker/{}/range/{}/{}/{}", symbol, multiplier, timespan, range.start.format("%Y-%m-%d")), &params);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let aggs_response: PolygonAggsResponse = response.json().await.map_err(DataError::from)?;

        let mut bars = self.parse_aggs(aggs_response, symbol, timeframe)?;

        // Handle pagination via next_url
        if let Some(next_url) = aggs_response.next_url {
            // For simplicity, we just log pagination availability
            debug!("Polygon pagination available for {}: {}", symbol, next_url);
        }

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
        let (timespan, multiplier) = self.map_timeframe(timeframe)?;

        let url = self.build_url(&format!("/v2/aggs/ticker/{}/range/{}/{}/latest", symbol, multiplier, timespan), &[
            ("limit", &limit.to_string()),
            ("adjusted", "true"),
        ]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let aggs_response: PolygonAggsResponse = response.json().await.map_err(DataError::from)?;

        let bars = self.parse_aggs(aggs_response, symbol, timeframe)?;
        Ok(bars)
    }

    async fn get_ticks(
        &self,
        symbol: &str,
        range: TimeRange,
        pagination: Option<PaginationParams>,
    ) -> Result<Vec<Tick>> {
        self.validate_symbol(symbol)?;

        let mut params = vec![
            ("from", &range.start.format("%Y-%m-%d").to_string()),
            ("to", &range.end.format("%Y-%m-%d").to_string()),
            ("sort", "asc"),
            ("limit", &pagination.as_ref().map(|p| p.limit.to_string()).unwrap_or("50000".to_string())),
        ];

        let url = self.build_url(&format!("/v3/trades/{}", symbol), &params);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        // Parse trades response (simplified)
        let data: serde_json::Value = response.json().await.map_err(DataError::from)?;
        let mut ticks = Vec::new();

        if let Some(results) = data.get("results").and_then(|r| r.as_array()) {
            for trade in results {
                if let (Some(price), Some(size), Some(timestamp)) = (
                    trade.get("p").and_then(|v| v.as_f64()),
                    trade.get("s").and_then(|v| v.as_f64()),
                    trade.get("t").and_then(|v| v.as_i64()),
                ) {
                    let ts = DateTime::<Utc>::from_timestamp_millis(timestamp)
                        .ok_or_else(|| DataError::parse("polygon", "Invalid timestamp"))?;
                    ticks.push(Tick::new(
                        symbol.to_string(),
                        "POLYGON".to_string(),
                        ts,
                        Price::from_f64(price),
                        Volume::from_f64(size),
                        crate::types::TradeDirection::Unknown,
                    ));
                }
            }
        }

        Ok(ticks)
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        self.validate_symbol(symbol)?;

        let url = self.build_url(&format!("/v2/last/nbbo/{}", symbol), &[]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let quote_response: PolygonQuoteResponse = response.json().await.map_err(DataError::from)?;

        if let Some(quote) = quote_response.last_quote {
            let timestamp = DateTime::<Utc>::from_timestamp_millis(quote.timestamp)
                .unwrap_or_else(|| Utc::now());

            return Ok(Quote::new(
                symbol.to_string(),
                "POLYGON".to_string(),
                timestamp,
                Price::from_f64(quote.bid_price),
                Volume::from_f64(quote.bid_size),
                Price::from_f64(quote.ask_price),
                Volume::from_f64(quote.ask_size),
            ));
        }

        Err(DataError::parse("polygon", "No quote data"))
    }

    async fn get_order_book(&self, symbol: &str, depth: usize) -> Result<OrderBook> {
        self.validate_symbol(symbol)?;

        let url = self.build_url(&format!("/v3/snapshot/{}", symbol), &[]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        // Parse order book (simplified - would need full implementation)
        let data: serde_json::Value = response.json().await.map_err(DataError::from)?;

        let mut bids = Vec::new();
        let mut asks = Vec::new();

        // This is a placeholder - actual implementation would parse the full order book
        // from Polygon's snapshot or level 2 data endpoints

        Ok(OrderBook::new(
            symbol.to_string(),
            "POLYGON".to_string(),
            Utc::now(),
            bids,
            asks,
        ))
    }

    async fn subscribe_bars(
        &self,
        symbols: Vec<String>,
        _timeframe: Timeframe,
    ) -> Result<mpsc::Receiver<MarketEvent>> {
        if !self.config.enable_websocket {
            return Err(DataError::unsupported("polygon", "websocket not enabled"));
        }

        let rx = self.start_websocket().await?;

        let channels: Vec<String> = symbols.iter()
            .map(|s| format!("A.{}", s))
            .collect();
        self.ws_subscribe(channels).await?;

        Ok(rx)
    }

    async fn subscribe_ticks(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        if !self.config.enable_websocket {
            return Err(DataError::unsupported("polygon", "websocket not enabled"));
        }

        let rx = self.start_websocket().await?;

        let channels: Vec<String> = symbols.iter()
            .map(|s| format!("T.{}", s))
            .collect();
        self.ws_subscribe(channels).await?;

        Ok(rx)
    }

    async fn subscribe_quotes(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        if !self.config.enable_websocket {
            return Err(DataError::unsupported("polygon", "websocket not enabled"));
        }

        let rx = self.start_websocket().await?;

        let channels: Vec<String> = symbols.iter()
            .map(|s| format!("Q.{}", s))
            .collect();
        self.ws_subscribe(channels).await?;

        Ok(rx)
    }

    async fn subscribe_order_book(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        if !self.config.enable_websocket {
            return Err(DataError::unsupported("polygon", "websocket not enabled"));
        }

        let rx = self.start_websocket().await?;

        let channels: Vec<String> = symbols.iter()
            .map(|s| format!("L2.{}", s))
            .collect();
        self.ws_subscribe(channels).await?;

        Ok(rx)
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
        crate::validation::validate_symbol("polygon", symbol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ProviderConfig, RetryPolicy, PolygonConfig};
    use crate::validation::DataValidator;

    #[test]
    fn test_polygon_provider_creation() {
        let config = PolygonConfig {
            api_key: "test_key".to_string(),
            ..Default::default()
        };
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();

        let provider = PolygonProvider::new(config, validator, retry_policy);
        assert!(provider.is_ok());
    }

    #[test]
    fn test_polygon_provider_no_api_key() {
        let config = PolygonConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();

        let provider = PolygonProvider::new(config, validator, retry_policy);
        assert!(provider.is_err());
    }

    #[test]
    fn test_map_timeframe() {
        let config = PolygonConfig {
            api_key: "test_key".to_string(),
            ..Default::default()
        };
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = PolygonProvider::new(config, validator, retry_policy).unwrap();

        assert_eq!(provider.map_timeframe(Timeframe::Day1).unwrap(), ("day", "1"));
        assert_eq!(provider.map_timeframe(Timeframe::Minute5).unwrap(), ("minute", "5"));
    }

    #[test]
    fn test_supported_timeframes() {
        let config = PolygonConfig {
            api_key: "test_key".to_string(),
            ..Default::default()
        };
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = PolygonProvider::new(config, validator, retry_policy).unwrap();

        let timeframes = provider.supported_timeframes();
        assert!(timeframes.contains(&Timeframe::Day1));
        assert!(timeframes.contains(&Timeframe::Minute1));
        assert!(timeframes.contains(&Timeframe::Second1));
    }
}
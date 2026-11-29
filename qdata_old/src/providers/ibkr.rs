//! Interactive Brokers (IBKR) data provider.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::{debug, info, warn, error};
use url::Url;

use crate::config::{ProviderConfig, RetryPolicy, IbkrConfig};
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

/// IBKR API response structures (using IBKR Client Portal Web API).

#[derive(Debug, Deserialize)]
struct IbkrContractResponse {
    contracts: Vec<IbkrContract>,
}

#[derive(Debug, Deserialize)]
struct IbkrContract {
    conid: i64,
    symbol: String,
    #[serde(rename = "secType")]
    sec_type: String,
    exchange: String,
    currency: String,
    name: String,
    #[serde(rename = "lastTradingDay")]
    last_trading_day: Option<String>,
    #[serde(rename = "strike")]
    strike: Option<f64>,
    #[serde(rename = "right")]
    right: Option<String>, // C/P for options
    #[serde(rename = "multiplier")]
    multiplier: Option<String>,
}

#[derive(Debug, Deserialize)]
struct IbkrMarketDataResponse {
    #[serde(rename = "conid")]
    conid: i64,
    #[serde(rename = "price")]
    price: Option<f64>,
    #[serde(rename = "bid")]
    bid: Option<f64>,
    #[serde(rename = "ask")]
    ask: Option<f64>,
    #[serde(rename = "size")]
    size: Option<f64>,
    #[serde(rename = "bidSize")]
    bid_size: Option<f64>,
    #[serde(rename = "askSize")]
    ask_size: Option<f64>,
    #[serde(rename = "high")]
    high: Option<f64>,
    #[serde(rename = "low")]
    low: Option<f64>,
    #[serde(rename = "volume")]
    volume: Option<f64>,
    #[serde(rename = "lastTradingDay")]
    last_trading_day: Option<String>,
}

#[derive(Debug, Deserialize)]
struct IbkrHistoryResponse {
    data: Vec<IbkrHistoryBar>,
}

#[derive(Debug, Deserialize)]
struct IbkrHistoryBar {
    t: i64, // Unix timestamp in seconds
    o: f64,
    h: f64,
    l: f64,
    c: f64,
    v: f64,
    #[serde(rename = "vw")]
    vwap: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct IbkrSearchResponse {
    results: Vec<IbkrSearchResult>,
}

#[derive(Debug, Deserialize)]
struct IbkrSearchResult {
    conid: i64,
    symbol: String,
    #[serde(rename = "secType")]
    sec_type: String,
    exchange: String,
    currency: String,
    name: String,
}

/// IBKR WebSocket messages for market data.

#[derive(Debug, Deserialize)]
#[serde(tag = "topic", rename_all = "lowercase")]
enum IbkrWsMessage {
    #[serde(rename = "system")]
    System(IbkrWsSystem),
    #[serde(rename = "md")]
    MarketData(IbkrWsMarketData),
}

#[derive(Debug, Deserialize)]
struct IbkrWsSystem {
    message: String,
}

#[derive(Debug, Deserialize)]
struct IbkrWsMarketData {
    conid: i64,
    #[serde(rename = "price")]
    price: Option<f64>,
    #[serde(rename = "bid")]
    bid: Option<f64>,
    #[serde(rename = "ask")]
    ask: Option<f64>,
    #[serde(rename = "size")]
    size: Option<f64>,
    #[serde(rename = "high")]
    high: Option<f64>,
    #[serde(rename = "low")]
    low: Option<f64>,
    #[serde(rename = "volume")]
    volume: Option<f64>,
    #[serde(rename = "timestamp")]
    timestamp: Option<i64>,
}

/// IBKR provider.
pub struct IbkrProvider {
    base: BaseProvider,
    config: IbkrConfig,
    client: Client,
    session_token: Arc<parking_lot::Mutex<Option<String>>>,
    ws_sender: Arc<parking_lot::Mutex<Option<futures::stream::SplitSink<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>, tokio_tungstenite::tungstenite::protocol::Message>>>>,
    ws_task_handle: Arc<parking_lot::Mutex<Option<tokio::task::JoinHandle<()>>>>,
    conid_cache: Arc<parking_lot::RwLock<HashMap<String, i64>>>,
}

impl IbkrProvider {
    /// Create a new IBKR provider.
    pub fn new(
        config: IbkrConfig,
        validator: DataValidator,
        retry_policy: RetryPolicy,
    ) -> Result<Self> {
        let rate_limiter = Arc::new(TokenBucketRateLimiter::with_provider(
            "ibkr".to_string(),
            1000, // IBKR doesn't have a strict public rate limit
            Duration::from_secs(60),
        )) as Arc<dyn RateLimiter>;

        let base = BaseProvider::new(
            "ibkr",
            "Interactive Brokers",
            ProviderConfig::Ibkr(config.clone()),
            validator,
            retry_policy,
            rate_limiter,
        );

        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .danger_accept_invalid_certs(true) // IBKR uses self-signed certs in paper trading
            .build()
            .map_err(|e| DataError::provider("ibkr", format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            base,
            config,
            client,
            session_token: Arc::new(parking_lot::Mutex::new(None)),
            ws_sender: Arc::new(parking_lot::Mutex::new(None)),
            ws_task_handle: Arc::new(parking_lot::Mutex::new(None)),
            conid_cache: Arc::new(parking_lot::RwLock::new(HashMap::new())),
        })
    }

    /// Build API URL.
    fn build_url(&self, path: &str) -> String {
        let scheme = if self.config.port == 7496 { "https" } else { "https" };
        format!("{}://{}:{}{}", scheme, self.config.host, self.config.port, path)
    }

    /// Authenticate with IBKR.
    async fn authenticate(&self) -> Result<String> {
        // Check if we have a valid session
        if let Some(token) = self.session_token.lock().clone() {
            // Validate session
            let url = self.build_url("/v1/api/iserver/auth/status");
            let resp = self.client.get(&url)
                .header("Cookie", format!("api_session={}", token))
                .send().await;

            if let Ok(r) = resp {
                if r.status().is_success() {
                    return Ok(token);
                }
            }
        }

        // Need to re-authenticate
        // IBKR uses a complex authentication flow with SSO
        // For paper trading, we can use the simpler approach
        let url = self.build_url("/v1/api/iserver/auth/ssologin");
        let resp = self.client.post(&url).send().await
            .map_err(DataError::from)?;

        if !resp.status().is_success() {
            return Err(DataError::auth("ibkr", "Authentication failed"));
        }

        // Extract session cookie
        let cookies = resp.headers().get_all("set-cookie");
        let session_token = cookies.iter()
            .find_map(|c| c.to_str().ok())
            .and_then(|c| {
                c.split(';').next()
                    .and_then(|s| s.strip_prefix("api_session="))
                    .map(|s| s.to_string())
            })
            .ok_or_else(|| DataError::auth("ibkr", "No session cookie received"))?;

        *self.session_token.lock() = Some(session_token.clone());
        Ok(session_token)
    }

    /// Get conid for a symbol (with caching).
    async fn get_conid(&self, symbol: &str) -> Result<i64> {
        // Check cache first
        if let Some(conid) = self.conid_cache.read().get(symbol) {
            return Ok(*conid);
        }

        // Search for contract
        let url = self.build_url(&format!("/v1/api/iserver/secdef/search?symbol={}", symbol));
        let token = self.authenticate().await?;

        let response = self.base.with_retry(|| async {
            self.client.get(&url)
                .header("Cookie", format!("api_session={}", token))
                .send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            return Err(DataError::invalid_symbol("ibkr", symbol, "Contract not found"));
        }

        let search_response: IbkrSearchResponse = response.json().await.map_err(DataError::from)?;

        if let Some(result) = search_response.results.into_iter().next() {
            let conid = result.conid;
            self.conid_cache.write().insert(symbol.to_string(), conid);
            return Ok(conid);
        }

        Err(DataError::invalid_symbol("ibkr", symbol, "Contract not found"))
    }

    /// Map IBKR secType to AssetClass.
    fn map_sec_type(&self, sec_type: &str) -> AssetClass {
        match sec_type {
            "STK" => AssetClass::Equity,
            "ETF" => AssetClass::Etf,
            "CASH" => AssetClass::Forex,
            "CRYPTO" => AssetClass::Crypto,
            "FUT" => AssetClass::Futures,
            "OPT" => AssetClass::Options,
            "IND" => AssetClass::Index,
            "BOND" => AssetClass::Bond,
            _ => AssetClass::Other,
        }
    }

    /// Map timeframe to IBKR bar size and period.
    fn map_timeframe(&self, timeframe: Timeframe) -> Result<(&'static str, &'static str)> {
        match timeframe {
            Timeframe::Second1 => Ok(("1 sec", "1 D")),
            Timeframe::Second5 => Ok(("5 secs", "1 D")),
            Timeframe::Second15 => Ok(("15 secs", "1 D")),
            Timeframe::Second30 => Ok(("30 secs", "1 D")),
            Timeframe::Minute1 => Ok(("1 min", "1 D")),
            Timeframe::Minute2 => Ok(("2 mins", "1 D")),
            Timeframe::Minute3 => Ok(("3 mins", "1 D")),
            Timeframe::Minute5 => Ok(("5 mins", "1 D")),
            Timeframe::Minute10 => Ok(("10 mins", "1 D")),
            Timeframe::Minute15 => Ok(("15 mins", "1 D")),
            Timeframe::Minute30 => Ok(("30 mins", "1 D")),
            Timeframe::Hour1 => Ok(("1 hour", "1 W")),
            Timeframe::Hour2 => Ok(("2 hours", "1 W")),
            Timeframe::Hour4 => Ok(("4 hours", "1 W")),
            Timeframe::Day1 => Ok(("1 day", "1 Y")),
            Timeframe::Week1 => Ok(("1 week", "5 Y")),
            Timeframe::Month1 => Ok(("1 month", "10 Y")),
            _ => Err(DataError::unsupported("ibkr", format!("timeframe {}", timeframe))),
        }
    }

    /// Parse IBKR history bars to our Bar type.
    fn parse_history_bars(&self, response: IbkrHistoryResponse, symbol: &str, timeframe: Timeframe, exchange: &str) -> Result<Vec<Bar>> {
        let mut bars = Vec::new();

        for bar_data in response.data {
            let timestamp = DateTime::<Utc>::from_timestamp(bar_data.t, 0)
                .ok_or_else(|| DataError::parse("ibkr", "Invalid timestamp"))?;

            let bar = Bar::new(
                symbol.to_string(),
                exchange.to_string(),
                timeframe,
                timestamp,
                Price::from_f64(bar_data.o),
                Price::from_f64(bar_data.h),
                Price::from_f64(bar_data.l),
                Price::from_f64(bar_data.c),
                Volume::from_f64(bar_data.v),
            );

            bars.push(bar);
        }

        Ok(bars)
    }

    /// Start WebSocket connection for market data.
    async fn start_websocket(&self) -> Result<mpsc::Receiver<MarketEvent>> {
        let (tx, rx) = mpsc::channel(1000);
        let url = self.build_url("/v1/api/ws");

        let (ws_stream, _) = tokio_tungstenite::connect_async(&url).await
            .map_err(|e| DataError::websocket(format!("Failed to connect: {}", e)))?;

        let (ws_sender, ws_receiver) = ws_stream.split();
        *self.ws_sender.lock() = Some(ws_sender);

        let tx_clone = tx.clone();
        let handle = tokio::spawn(async move {
            let mut ws_receiver = ws_receiver;
            while let Some(msg) = ws_receiver.next().await {
                match msg {
                    Ok(tokio_tungstenite::tungstenite::protocol::Message::Text(text)) => {
                        if let Ok(ws_msg) = serde_json::from_str::<IbkrWsMessage>(&text) {
                            if let Some(event) = Self::parse_ws_message(ws_msg) {
                                if tx_clone.send(event).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Ok(tokio_tungstenite::tungstenite::protocol::Message::Close(_)) => {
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
    fn parse_ws_message(msg: IbkrWsMessage) -> Option<MarketEvent> {
        match msg {
            IbkrWsMessage::MarketData(data) => {
                if let Some(price) = data.price {
                    let timestamp = data.timestamp
                        .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0))
                        .unwrap_or_else(|| Utc::now());

                    // This is a simplified version - real implementation would track
                    // which conid maps to which symbol and timeframe
                    return Some(MarketEvent::Quote(Quote::new(
                        format!("CONID_{}", data.conid),
                        "IBKR".to_string(),
                        timestamp,
                        Price::from_f64(data.bid.unwrap_or(price)),
                        Volume::from_f64(data.bid_size.unwrap_or(0.0)),
                        Price::from_f64(data.ask.unwrap_or(price)),
                        Volume::from_f64(data.ask_size.unwrap_or(0.0)),
                    )));
                }
            }
            _ => {}
        }
        None
    }

    /// Subscribe to market data via WebSocket.
    async fn ws_subscribe_market_data(&self, conids: Vec<i64>) -> Result<()> {
        let mut sender = self.ws_sender.lock();
        if let Some(sender) = sender.as_mut() {
            for conid in conids {
                let msg = serde_json::json!({
                    "topic": "md",
                    "conid": conid,
                    "fields": ["price", "bid", "ask", "size", "high", "low", "volume"]
                });
                sender.send(tokio_tungstenite::tungstenite::protocol::Message::Text(msg.to_string())).await
                    .map_err(|e| DataError::websocket(format!("Failed to subscribe: {}", e)))?;
            }
        }
        Ok(())
    }
}

#[async_trait]
impl DataProvider for IbkrProvider {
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
        info!("Connecting to Interactive Brokers");
        // Authenticate
        let _ = self.authenticate().await?;
        self.base.set_connected(true);
        self.base.update_health(ProviderHealth::healthy(
            "ibkr".to_string(),
            "Connected".to_string(),
            Some(100),
        ));
        Ok(())
    }

    async fn disconnect(&mut self) -> Result<()> {
        info!("Disconnecting from Interactive Brokers");
        if let Some(mut sender) = self.ws_sender.lock().take() {
            let _ = sender.close().await;
        }
        if let Some(handle) = self.ws_task_handle.lock().take() {
            handle.abort();
        }
        *self.session_token.lock() = None;
        self.base.set_connected(false);
        self.base.update_health(ProviderHealth::unhealthy(
            "ibkr".to_string(),
            "Disconnected".to_string(),
        ));
        Ok(())
    }

    fn supported_timeframes(&self) -> Vec<Timeframe> {
        vec![
            Timeframe::Second1,
            Timeframe::Second5,
            Timeframe::Second15,
            Timeframe::Second30,
            Timeframe::Minute1,
            Timeframe::Minute2,
            Timeframe::Minute3,
            Timeframe::Minute5,
            Timeframe::Minute10,
            Timeframe::Minute15,
            Timeframe::Minute30,
            Timeframe::Hour1,
            Timeframe::Hour2,
            Timeframe::Hour4,
            Timeframe::Day1,
            Timeframe::Week1,
            Timeframe::Month1,
        ]
    }

    fn supported_asset_classes(&self) -> Vec<AssetClass> {
        vec![
            AssetClass::Equity,
            AssetClass::Etf,
            AssetClass::Forex,
            AssetClass::Crypto,
            AssetClass::Futures,
            AssetClass::Options,
            AssetClass::Bond,
            AssetClass::Index,
        ]
    }

    async fn search_symbols(&self, query: &str, limit: usize) -> Result<Vec<SymbolInfo>> {
        let url = self.build_url(&format!("/v1/api/iserver/secdef/search?symbol={}", query));
        let token = self.authenticate().await?;

        let response = self.base.with_retry(|| async {
            self.client.get(&url)
                .header("Cookie", format!("api_session={}", token))
                .send().await.map_err(DataError::from)
        }).await?;

        let search_response: IbkrSearchResponse = response.json().await.map_err(DataError::from)?;

        let mut symbols = Vec::new();
        for result in search_response.results.into_iter().take(limit) {
            symbols.push(SymbolInfo {
                symbol: result.symbol,
                exchange: result.exchange,
                name: Some(result.name),
                asset_class: self.map_sec_type(&result.sec_type),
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
        let conid = self.get_conid(symbol).await?;

        let url = self.build_url(&format!("/v1/api/iserver/contract/{}/info", conid));
        let token = self.authenticate().await?;

        let response = self.base.with_retry(|| async {
            self.client.get(&url)
                .header("Cookie", format!("api_session={}", token))
                .send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            return Ok(None);
        }

        let contract: IbkrContract = response.json().await.map_err(DataError::from)?;

        let mut contract_type = None;
        let mut expiration = None;
        let mut strike = None;
        let mut option_type = None;
        let mut underlying = None;

        if contract.sec_type == "OPT" {
            contract_type = Some(crate::types::ContractType::Call); // Would need to check right field
            if let Some(strike_val) = contract.strike {
                strike = Some(Price::from_f64(strike_val));
            }
            if let Some(right) = contract.right {
                option_type = if right == "C" {
                    Some(crate::types::OptionType::American)
                } else {
                    Some(crate::types::OptionType::American)
                };
            }
            if let Some(last_trading_day) = contract.last_trading_day {
                if let Ok(dt) = chrono::NaiveDate::parse_from_str(&last_trading_day, "%Y%m%d") {
                    expiration = Some(dt.and_hms_opt(0, 0, 0).unwrap().and_utc());
                }
            }
        } else if contract.sec_type == "FUT" {
            contract_type = Some(crate::types::ContractType::Futures);
            if let Some(last_trading_day) = contract.last_trading_day {
                if let Ok(dt) = chrono::NaiveDate::parse_from_str(&last_trading_day, "%Y%m%d") {
                    expiration = Some(dt.and_hms_opt(0, 0, 0).unwrap().and_utc());
                }
            }
        }

        Ok(Some(SymbolInfo {
            symbol: contract.symbol,
            exchange: contract.exchange,
            name: Some(contract.name),
            asset_class: self.map_sec_type(&contract.sec_type),
            base_currency: None,
            quote_currency: Some(contract.currency),
            tick_size: None,
            lot_size: None,
            max_order_size: None,
            trading_hours: None,
            active: true,
            contract_type,
            expiration,
            strike,
            option_type,
            underlying,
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

        let conid = self.get_conid(symbol).await?;
        let (bar_size, period) = self.map_timeframe(timeframe)?;

        let mut params = vec![
            ("conid", &conid.to_string()),
            ("bar", bar_size),
            ("period", period),
            ("outsideRth", "true"),
        ];

        // Add start/end if needed (IBKR uses period/bar instead)
        // For specific date ranges, we might need to use different endpoint

        let url = self.build_url("/v1/api/iserver/marketdata/history");
        let token = self.authenticate().await?;

        let response = self.base.with_retry(|| async {
            self.client.post(&url)
                .header("Cookie", format!("api_session={}", token))
                .form(&params)
                .send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let history_response: IbkrHistoryResponse = response.json().await.map_err(DataError::from)?;

        let mut bars = self.parse_history_bars(history_response, symbol, timeframe, "IBKR")?;

        // Filter by time range
        bars.retain(|b| range.contains(b.timestamp));

        // Apply pagination
        if let Some(p) = pagination {
            let start = p.offset as usize;
            let end = (start + p.limit as usize).min(bars.len());
            bars = bars[start..end].to_vec();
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
        let end = Utc::now();
        let (bar_size, period) = self.map_timeframe(timeframe)?;

        // IBKR period determines how much data we get
        let range = match timeframe {
            Timeframe::Day1 => TimeRange::last_days((limit * 2) as i64),
            Timeframe::Hour1 => TimeRange::last_hours((limit * 2) as i64),
            _ => TimeRange::last_minutes((limit * 2) as i64),
        };

        let mut bars = self.get_bars(symbol, timeframe, range, Some(PaginationParams::new(limit as u32))).await?;
        bars.reverse();
        bars.truncate(limit);
        bars.reverse();
        Ok(bars)
    }

    async fn get_ticks(
        &self,
        symbol: &str,
        range: TimeRange,
        pagination: Option<PaginationParams>,
    ) -> Result<Vec<Tick>> {
        self.validate_symbol(symbol)?;
        // IBKR doesn't provide historical ticks easily via REST
        // Would need to use market data subscription
        Err(DataError::unsupported("ibkr", "historical ticks"))
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        self.validate_symbol(symbol)?;

        let conid = self.get_conid(symbol).await?;
        let url = self.build_url(&format!("/v1/api/iserver/marketdata/snapshot?conids={}", conid));
        let token = self.authenticate().await?;

        let response = self.base.with_retry(|| async {
            self.client.get(&url)
                .header("Cookie", format!("api_session={}", token))
                .send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let snapshots: Vec<IbkrMarketDataResponse> = response.json().await.map_err(DataError::from)?;

        if let Some(snapshot) = snapshots.into_iter().next() {
            let price = snapshot.price.unwrap_or(snapshot.bid.unwrap_or(snapshot.ask.unwrap_or(0.0)));
            let bid = snapshot.bid.unwrap_or(price);
            let ask = snapshot.ask.unwrap_or(price);
            let bid_size = snapshot.bid_size.unwrap_or(0.0);
            let ask_size = snapshot.ask_size.unwrap_or(0.0);

            return Ok(Quote::new(
                symbol.to_string(),
                "IBKR".to_string(),
                Utc::now(),
                Price::from_f64(bid),
                Volume::from_f64(bid_size),
                Price::from_f64(ask),
                Volume::from_f64(ask_size),
            ));
        }

        Err(DataError::parse("ibkr", "No quote data"))
    }

    async fn get_order_book(&self, _symbol: &str, _depth: usize) -> Result<OrderBook> {
        Err(DataError::unsupported("ibkr", "order_book"))
    }

    async fn subscribe_bars(
        &self,
        symbols: Vec<String>,
        _timeframe: Timeframe,
    ) -> Result<mpsc::Receiver<MarketEvent>> {
        let rx = self.start_websocket().await?;

        let mut conids = Vec::new();
        for symbol in symbols {
            conids.push(self.get_conid(&symbol).await?);
        }
        self.ws_subscribe_market_data(conids).await?;

        Ok(rx)
    }

    async fn subscribe_ticks(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        // IBKR market data subscription provides tick-by-tick
        self.subscribe_bars(symbols, Timeframe::Second1).await
    }

    async fn subscribe_quotes(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        self.subscribe_bars(symbols, Timeframe::Second1).await
    }

    async fn subscribe_order_book(&self, _symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        Err(DataError::unsupported("ibkr", "realtime order book subscription"))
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
        crate::validation::validate_symbol("ibkr", symbol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ProviderConfig, RetryPolicy, IbkrConfig};
    use crate::validation::DataValidator;

    #[test]
    fn test_ibkr_provider_creation() {
        let config = IbkrConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();

        let provider = IbkrProvider::new(config, validator, retry_policy);
        assert!(provider.is_ok());
    }

    #[test]
    fn test_map_timeframe() {
        let config = IbkrConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = IbkrProvider::new(config, validator, retry_policy).unwrap();

        assert_eq!(provider.map_timeframe(Timeframe::Day1).unwrap(), ("1 day", "1 Y"));
        assert_eq!(provider.map_timeframe(Timeframe::Minute5).unwrap(), ("5 mins", "1 D"));
    }

    #[test]
    fn test_supported_timeframes() {
        let config = IbkrConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = IbkrProvider::new(config, validator, retry_policy).unwrap();

        let timeframes = provider.supported_timeframes();
        assert!(timeframes.contains(&Timeframe::Day1));
        assert!(timeframes.contains(&Timeframe::Second1));
        assert!(timeframes.contains(&Timeframe::Month1));
    }
}
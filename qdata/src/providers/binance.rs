//! Binance data provider.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use futures::{SinkExt, StreamExt};
use hmac::{Hmac, Mac};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use tracing::{debug, info, warn, error};
use url::Url;

use crate::config::{ProviderConfig, RetryPolicy, BinanceConfig, BinanceMarketType};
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

/// Binance API response structures.

#[derive(Debug, Deserialize)]
struct BinanceKlineResponse {
    #[serde(flatten)]
    klines: Vec<Vec<serde_json::Value>>,
}

#[derive(Debug, Deserialize)]
struct BinanceKline {
    #[serde(rename = "t")]
    open_time: i64,
    #[serde(rename = "o")]
    open: String,
    #[serde(rename = "h")]
    high: String,
    #[serde(rename = "l")]
    low: String,
    #[serde(rename = "c")]
    close: String,
    #[serde(rename = "v")]
    volume: String,
    #[serde(rename = "T")]
    close_time: i64,
    #[serde(rename = "q")]
    quote_volume: String,
    #[serde(rename = "n")]
    trades: i64,
    #[serde(rename = "V")]
    taker_buy_base_volume: String,
    #[serde(rename = "Q")]
    taker_buy_quote_volume: String,
}

#[derive(Debug, Deserialize)]
struct BinanceTicker24hr {
    #[serde(rename = "symbol")]
    symbol: String,
    #[serde(rename = "priceChange")]
    price_change: String,
    #[serde(rename = "priceChangePercent")]
    price_change_percent: String,
    #[serde(rename = "weightedAvgPrice")]
    weighted_avg_price: String,
    #[serde(rename = "prevClosePrice")]
    prev_close_price: String,
    #[serde(rename = "lastPrice")]
    last_price: String,
    #[serde(rename = "lastQty")]
    last_qty: String,
    #[serde(rename = "bidPrice")]
    bid_price: String,
    #[serde(rename = "bidQty")]
    bid_qty: String,
    #[serde(rename = "askPrice")]
    ask_price: String,
    #[serde(rename = "askQty")]
    ask_qty: String,
    #[serde(rename = "openPrice")]
    open_price: String,
    #[serde(rename = "highPrice")]
    high_price: String,
    #[serde(rename = "lowPrice")]
    low_price: String,
    #[serde(rename = "volume")]
    volume: String,
    #[serde(rename = "quoteVolume")]
    quote_volume: String,
    #[serde(rename = "openTime")]
    open_time: i64,
    #[serde(rename = "closeTime")]
    close_time: i64,
    #[serde(rename = "firstId")]
    first_id: i64,
    #[serde(rename = "lastId")]
    last_id: i64,
    #[serde(rename = "count")]
    count: i64,
}

#[derive(Debug, Deserialize)]
struct BinanceExchangeInfo {
    #[serde(rename = "timezone")]
    timezone: String,
    #[serde(rename = "serverTime")]
    server_time: i64,
    #[serde(rename = "rateLimits")]
    rate_limits: Vec<BinanceRateLimit>,
    #[serde(rename = "exchangeFilters")]
    exchange_filters: Vec<serde_json::Value>,
    symbols: Vec<BinanceSymbolInfo>,
}

#[derive(Debug, Deserialize)]
struct BinanceRateLimit {
    #[serde(rename = "rateLimitType")]
    rate_limit_type: String,
    interval: String,
    intervalNum: i64,
    limit: i64,
}

#[derive(Debug, Deserialize)]
struct BinanceSymbolInfo {
    symbol: String,
    status: String,
    baseAsset: String,
    baseAssetPrecision: i32,
    quoteAsset: String,
    quotePrecision: i32,
    quoteAssetPrecision: i32,
    baseCommissionPrecision: i32,
    quoteCommissionPrecision: i32,
    #[serde(rename = "orderTypes")]
    order_types: Vec<String>,
    icebergAllowed: bool,
    ocoAllowed: bool,
    quoteOrderQtyMarketAllowed: bool,
    allowTrailingStop: bool,
    cancelReplaceAllowed: bool,
    #[serde(rename = "isSpotTradingAllowed")]
    is_spot_trading_allowed: bool,
    #[serde(rename = "isMarginTradingAllowed")]
    is_margin_trading_allowed: bool,
    filters: Vec<BinanceFilter>,
    permissions: Vec<String>,
    #[serde(rename = "defaultSelfTradePreventionMode")]
    default_self_trade_prevention_mode: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "filterType")]
enum BinanceFilter {
    #[serde(rename = "PRICE_FILTER")]
    PriceFilter { minPrice: String, maxPrice: String, tickSize: String },
    #[serde(rename = "LOT_SIZE")]
    LotSize { minQty: String, maxQty: String, stepSize: String },
    #[serde(rename = "MARKET_LOT_SIZE")]
    MarketLotSize { minQty: String, maxQty: String, stepSize: String },
    #[serde(rename = "MAX_NUM_ORDERS")]
    MaxNumOrders { limit: i32 },
    #[serde(rename = "MAX_NUM_ALGO_ORDERS")]
    MaxNumAlgoOrders { limit: i32 },
    #[serde(rename = "MIN_NOTIONAL")]
    MinNotional { minNotional: String, applyToMarket: bool, avgPriceMins: i32 },
    #[serde(rename = "PERCENT_PRICE")]
    PercentPrice { multiplierUp: String, multiplierDown: String, avgPriceMins: i32 },
    #[serde(other)]
    Other(serde_json::Value),
}

#[derive(Debug, Deserialize)]
struct BinanceDepthResponse {
    #[serde(rename = "lastUpdateId")]
    last_update_id: i64,
    bids: Vec<Vec<String>>,
    asks: Vec<Vec<String>>,
}

/// Binance WebSocket messages.

#[derive(Debug, Deserialize)]
#[serde(tag = "e", rename_all = "lowercase")]
enum BinanceWsMessage {
    #[serde(rename = "kline")]
    Kline(BinanceWsKline),
    #[serde(rename = "trade")]
    Trade(BinanceWsTrade),
    #[serde(rename = "depthUpdate")]
    DepthUpdate(BinanceWsDepthUpdate),
    #[serde(rename = "24hrTicker")]
    Ticker24hr(BinanceWsTicker24hr),
    #[serde(rename = "bookTicker")]
    BookTicker(BinanceWsBookTicker),
    #[serde(rename = "aggTrade")]
    AggTrade(BinanceWsAggTrade),
}

#[derive(Debug, Deserialize)]
struct BinanceWsKline {
    #[serde(rename = "E")]
    event_time: i64,
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "k")]
    kline: BinanceWsKlineData,
}

#[derive(Debug, Deserialize)]
struct BinanceWsKlineData {
    #[serde(rename = "t")]
    start_time: i64,
    #[serde(rename = "T")]
    end_time: i64,
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "i")]
    interval: String,
    #[serde(rename = "f")]
    first_trade_id: i64,
    #[serde(rename = "L")]
    last_trade_id: i64,
    #[serde(rename = "o")]
    open: String,
    #[serde(rename = "c")]
    close: String,
    #[serde(rename = "h")]
    high: String,
    #[serde(rename = "l")]
    low: String,
    #[serde(rename = "v")]
    volume: String,
    #[serde(rename = "n")]
    trades: i64,
    #[serde(rename = "x")]
    closed: bool,
    #[serde(rename = "q")]
    quote_volume: String,
    #[serde(rename = "V")]
    taker_buy_base_volume: String,
    #[serde(rename = "Q")]
    taker_buy_quote_volume: String,
}

#[derive(Debug, Deserialize)]
struct BinanceWsTrade {
    #[serde(rename = "E")]
    event_time: i64,
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "t")]
    trade_id: i64,
    #[serde(rename = "p")]
    price: String,
    #[serde(rename = "q")]
    qty: String,
    #[serde(rename = "b")]
    buyer_order_id: i64,
    #[serde(rename = "a")]
    seller_order_id: i64,
    #[serde(rename = "T")]
    trade_time: i64,
    #[serde(rename = "m")]
    is_buyer_maker: bool,
    #[serde(rename = "M")]
    ignore: bool,
}

#[derive(Debug, Deserialize)]
struct BinanceWsDepthUpdate {
    #[serde(rename = "E")]
    event_time: i64,
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "U")]
    first_update_id: i64,
    #[serde(rename = "u")]
    final_update_id: i64,
    #[serde(rename = "b")]
    bids: Vec<Vec<String>>,
    #[serde(rename = "a")]
    asks: Vec<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct BinanceWsTicker24hr {
    #[serde(rename = "E")]
    event_time: i64,
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "p")]
    price_change: String,
    #[serde(rename = "P")]
    price_change_percent: String,
    #[serde(rename = "w")]
    weighted_avg_price: String,
    #[serde(rename = "x")]
    prev_close_price: String,
    #[serde(rename = "c")]
    last_price: String,
    #[serde(rename = "Q")]
    last_qty: String,
    #[serde(rename = "b")]
    bid_price: String,
    #[serde(rename = "B")]
    bid_qty: String,
    #[serde(rename = "a")]
    ask_price: String,
    #[serde(rename = "A")]
    ask_qty: String,
    #[serde(rename = "o")]
    open_price: String,
    #[serde(rename = "h")]
    high_price: String,
    #[serde(rename = "l")]
    low_price: String,
    #[serde(rename = "v")]
    volume: String,
    #[serde(rename = "q")]
    quote_volume: String,
    #[serde(rename = "O")]
    open_time: i64,
    #[serde(rename = "C")]
    close_time: i64,
    #[serde(rename = "F")]
    first_id: i64,
    #[serde(rename = "L")]
    last_id: i64,
    #[serde(rename = "n")]
    count: i64,
}

#[derive(Debug, Deserialize)]
struct BinanceWsBookTicker {
    #[serde(rename = "u")]
    update_id: i64,
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "b")]
    bid_price: String,
    #[serde(rename = "B")]
    bid_qty: String,
    #[serde(rename = "a")]
    ask_price: String,
    #[serde(rename = "A")]
    ask_qty: String,
}

#[derive(Debug, Deserialize)]
struct BinanceWsAggTrade {
    #[serde(rename = "E")]
    event_time: i64,
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "a")]
    agg_trade_id: i64,
    #[serde(rename = "p")]
    price: String,
    #[serde(rename = "q")]
    qty: String,
    #[serde(rename = "f")]
    first_trade_id: i64,
    #[serde(rename = "l")]
    last_trade_id: i64,
    #[serde(rename = "T")]
    trade_time: i64,
    #[serde(rename = "m")]
    is_buyer_maker: bool,
    #[serde(rename = "M")]
    ignore: bool,
}

/// Binance provider.
pub struct BinanceProvider {
    base: BaseProvider,
    config: BinanceConfig,
    client: Client,
    ws_sender: Arc<parking_lot::Mutex<Option<futures::stream::SplitSink<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>, Message>>>>,
    ws_task_handle: Arc<parking_lot::Mutex<Option<tokio::task::JoinHandle<()>>>>,
    depth_cache: Arc<parking_lot::RwLock<HashMap<String, OrderBook>>>,
}

impl BinanceProvider {
    /// Create a new Binance provider.
    pub fn new(
        config: BinanceConfig,
        validator: DataValidator,
        retry_policy: RetryPolicy,
    ) -> Result<Self> {
        let rate_limiter = Arc::new(TokenBucketRateLimiter::with_provider(
            "binance".to_string(),
            config.rate_limit_weight_per_minute,
            Duration::from_secs(60),
        )) as Arc<dyn RateLimiter>;

        let base = BaseProvider::new(
            "binance",
            "Binance",
            ProviderConfig::Binance(config.clone()),
            validator,
            retry_policy,
            rate_limiter,
        );

        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()
            .map_err(|e| DataError::provider("binance", format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            base,
            config,
            client,
            ws_sender: Arc::new(parking_lot::Mutex::new(None)),
            ws_task_handle: Arc::new(parking_lot::Mutex::new(None)),
            depth_cache: Arc::new(parking_lot::RwLock::new(HashMap::new())),
        })
    }

    /// Get the base URL for the current market type.
    fn get_rest_base_url(&self) -> &str {
        match self.config.default_market_type {
            BinanceMarketType::Spot => &self.config.spot_base_url,
            BinanceMarketType::FuturesUsdt | BinanceMarketType::FuturesCoin => &self.config.futures_base_url,
            BinanceMarketType::Options => &self.config.futures_base_url, // Options use futures API
        }
    }

    /// Get the WebSocket base URL for the current market type.
    fn get_ws_base_url(&self) -> &str {
        match self.config.default_market_type {
            BinanceMarketType::Spot => &self.config.spot_ws_base_url,
            BinanceMarketType::FuturesUsdt | BinanceMarketType::FuturesCoin | BinanceMarketType::Options => &self.config.futures_ws_base_url,
        }
    }

    /// Build REST API URL.
    fn build_url(&self, path: &str, params: &[(&str, &str)]) -> String {
        let mut url = Url::parse(&format!("{}{}", self.get_rest_base_url(), path)).unwrap();
        for (k, v) in params {
            url.query_pairs_mut().append_pair(k, v);
        }
        url.to_string()
    }

    /// Build signed URL for authenticated endpoints.
    fn build_signed_url(&self, path: &str, params: &[(&str, &str)]) -> Result<String> {
        let mut url = Url::parse(&format!("{}{}", self.get_rest_base_url(), path)).unwrap();

        for (k, v) in params {
            url.query_pairs_mut().append_pair(k, v);
        }

        // Add timestamp
        let timestamp = Utc::now().timestamp_millis();
        url.query_pairs_mut().append_pair("timestamp", &timestamp.to_string());

        // Create signature
        let query = url.query().unwrap_or("");
        let api_secret = self.config.api_secret.as_ref()
            .ok_or_else(|| DataError::auth("binance", "API secret required for signed requests"))?;

        let mut mac = Hmac::<Sha256>::new_from_slice(api_secret.as_bytes())
            .map_err(|e| DataError::internal(format!("HMAC error: {}", e)))?;
        mac.update(query.as_bytes());
        let signature = hex::encode(mac.finalize().into_bytes());

        url.query_pairs_mut().append_pair("signature", &signature);

        Ok(url.to_string())
    }

    /// Map timeframe to Binance interval.
    fn map_timeframe(&self, timeframe: Timeframe) -> Result<&'static str> {
        match timeframe {
            Timeframe::Second1 => Ok("1s"),
            Timeframe::Minute1 => Ok("1m"),
            Timeframe::Minute3 => Ok("3m"),
            Timeframe::Minute5 => Ok("5m"),
            Timeframe::Minute15 => Ok("15m"),
            Timeframe::Minute30 => Ok("30m"),
            Timeframe::Hour1 => Ok("1h"),
            Timeframe::Hour2 => Ok("2h"),
            Timeframe::Hour4 => Ok("4h"),
            Timeframe::Hour6 => Ok("6h"),
            Timeframe::Hour8 => Ok("8h"),
            Timeframe::Hour12 => Ok("12h"),
            Timeframe::Day1 => Ok("1d"),
            Timeframe::Week1 => Ok("1w"),
            Timeframe::Month1 => Ok("1M"),
            _ => Err(DataError::unsupported("binance", format!("timeframe {}", timeframe))),
        }
    }

    /// Parse Binance klines to bars.
    fn parse_klines(&self, klines: Vec<Vec<serde_json::Value>>, symbol: &str, timeframe: Timeframe) -> Result<Vec<Bar>> {
        let mut bars = Vec::new();

        for kline in klines {
            if kline.len() < 11 {
                continue;
            }

            let open_time = kline[0].as_i64().unwrap_or(0);
            let open = kline[1].as_str().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
            let high = kline[2].as_str().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
            let low = kline[3].as_str().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
            let close = kline[4].as_str().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
            let volume = kline[5].as_str().unwrap_or("0").parse::<f64>().unwrap_or(0.0);

            let timestamp = DateTime::<Utc>::from_timestamp_millis(open_time)
                .ok_or_else(|| DataError::parse("binance", "Invalid timestamp"))?;

            let bar = Bar::new(
                symbol.to_string(),
                "BINANCE".to_string(),
                timeframe,
                timestamp,
                Price::from_f64(open),
                Price::from_f64(high),
                Price::from_f64(low),
                Price::from_f64(close),
                Volume::from_f64(volume),
            );

            bars.push(bar);
        }

        Ok(bars)
    }

    /// Map Binance symbol status to asset class.
    fn map_symbol_status(&self, status: &str, permissions: &[String]) -> AssetClass {
        if permissions.contains(&"LEVERAGED".to_string()) {
            return AssetClass::Futures;
        }
        if status == "TRADING" {
            // Check if it's a futures symbol (contains _ or ends with numbers for quarterly)
            // For now, assume spot
            AssetClass::Crypto
        } else {
            AssetClass::Other
        }
    }

    /// Start WebSocket connection.
    async fn start_websocket(&self) -> Result<mpsc::Receiver<MarketEvent>> {
        let (tx, rx) = mpsc::channel(1000);
        let url = format!("{}/ws", self.get_ws_base_url());

        let (ws_stream, _) = connect_async(&url).await
            .map_err(|e| DataError::websocket(format!("Failed to connect: {}", e)))?;

        let (ws_sender, ws_receiver) = ws_stream.split();
        *self.ws_sender.lock() = Some(ws_sender);

        let tx_clone = tx.clone();
        let depth_cache = self.depth_cache.clone();
        let handle = tokio::spawn(async move {
            let mut ws_receiver = ws_receiver;
            while let Some(msg) = ws_receiver.next().await {
                match msg {
                    Ok(Message::Text(text)) => {
                        if let Ok(ws_msg) = serde_json::from_str::<BinanceWsMessage>(&text) {
                            if let Some(event) = Self::parse_ws_message(ws_msg, &depth_cache) {
                                if tx_clone.send(event).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Ok(Message::Binary(bin)) => {
                        // Handle compressed messages if needed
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
    fn parse_ws_message(msg: BinanceWsMessage, depth_cache: &Arc<parking_lot::RwLock<HashMap<String, OrderBook>>>) -> Option<MarketEvent> {
        match msg {
            BinanceWsMessage::Kline(kline_data) => {
                if !kline_data.kline.closed {
                    return None; // Only emit closed klines
                }
                let timestamp = DateTime::<Utc>::from_timestamp_millis(kline_data.kline.start_time)
                    .unwrap_or_else(|| Utc::now());
                let timeframe = match kline_data.kline.interval.as_str() {
                    "1s" => Timeframe::Second1,
                    "1m" => Timeframe::Minute1,
                    "3m" => Timeframe::Minute3,
                    "5m" => Timeframe::Minute5,
                    "15m" => Timeframe::Minute15,
                    "30m" => Timeframe::Minute30,
                    "1h" => Timeframe::Hour1,
                    "2h" => Timeframe::Hour2,
                    "4h" => Timeframe::Hour4,
                    "6h" => Timeframe::Hour6,
                    "8h" => Timeframe::Hour8,
                    "12h" => Timeframe::Hour12,
                    "1d" => Timeframe::Day1,
                    "1w" => Timeframe::Week1,
                    "1M" => Timeframe::Month1,
                    _ => Timeframe::Minute1,
                };
                Some(MarketEvent::Bar(Bar::new(
                    kline_data.symbol,
                    "BINANCE".to_string(),
                    timeframe,
                    timestamp,
                    Price::from_f64(kline_data.kline.open.parse().unwrap_or(0.0)),
                    Price::from_f64(kline_data.kline.high.parse().unwrap_or(0.0)),
                    Price::from_f64(kline_data.kline.low.parse().unwrap_or(0.0)),
                    Price::from_f64(kline_data.kline.close.parse().unwrap_or(0.0)),
                    Volume::from_f64(kline_data.kline.volume.parse().unwrap_or(0.0)),
                )))
            }
            BinanceWsMessage::Trade(trade) => {
                let timestamp = DateTime::<Utc>::from_timestamp_millis(trade.trade_time)
                    .unwrap_or_else(|| Utc::now());
                Some(MarketEvent::Tick(Tick::new(
                    trade.symbol,
                    "BINANCE".to_string(),
                    timestamp,
                    Price::from_f64(trade.price.parse().unwrap_or(0.0)),
                    Volume::from_f64(trade.qty.parse().unwrap_or(0.0)),
                    if trade.is_buyer_maker {
                        crate::types::TradeDirection::Sell
                    } else {
                        crate::types::TradeDirection::Buy
                    },
                )))
            }
            BinanceWsMessage::AggTrade(trade) => {
                let timestamp = DateTime::<Utc>::from_timestamp_millis(trade.trade_time)
                    .unwrap_or_else(|| Utc::now());
                Some(MarketEvent::Tick(Tick::new(
                    trade.symbol,
                    "BINANCE".to_string(),
                    timestamp,
                    Price::from_f64(trade.price.parse().unwrap_or(0.0)),
                    Volume::from_f64(trade.qty.parse().unwrap_or(0.0)),
                    if trade.is_buyer_maker {
                        crate::types::TradeDirection::Sell
                    } else {
                        crate::types::TradeDirection::Buy
                    },
                )))
            }
            BinanceWsMessage::BookTicker(ticker) => {
                let timestamp = Utc::now();
                Some(MarketEvent::Quote(Quote::new(
                    ticker.symbol,
                    "BINANCE".to_string(),
                    timestamp,
                    Price::from_f64(ticker.bid_price.parse().unwrap_or(0.0)),
                    Volume::from_f64(ticker.bid_qty.parse().unwrap_or(0.0)),
                    Price::from_f64(ticker.ask_price.parse().unwrap_or(0.0)),
                    Volume::from_f64(ticker.ask_qty.parse().unwrap_or(0.0)),
                )))
            }
            BinanceWsMessage::DepthUpdate(update) => {
                let timestamp = DateTime::<Utc>::from_timestamp_millis(update.event_time)
                    .unwrap_or_else(|| Utc::now());

                // Update depth cache
                let mut bids = Vec::new();
                for bid in update.bids {
                    if bid.len() >= 2 {
                        let price = bid[0].parse::<f64>().unwrap_or(0.0);
                        let qty = bid[1].parse::<f64>().unwrap_or(0.0);
                        if price > 0.0 && qty > 0.0 {
                            bids.push(OrderBookLevel::new(Price::from_f64(price), Volume::from_f64(qty)));
                        }
                    }
                }

                let mut asks = Vec::new();
                for ask in update.asks {
                    if ask.len() >= 2 {
                        let price = ask[0].parse::<f64>().unwrap_or(0.0);
                        let qty = ask[1].parse::<f64>().unwrap_or(0.0);
                        if price > 0.0 && qty > 0.0 {
                            asks.push(OrderBookLevel::new(Price::from_f64(price), Volume::from_f64(qty)));
                        }
                    }
                }

                // Sort bids descending, asks ascending
                bids.sort_by(|a, b| b.price.cmp(&a.price));
                asks.sort_by(|a, b| a.price.cmp(&b.price));

                let order_book = OrderBook::new(
                    update.symbol.clone(),
                    "BINANCE".to_string(),
                    timestamp,
                    bids,
                    asks,
                );

                // Update cache
                depth_cache.write().insert(update.symbol.clone(), order_book.clone());

                Some(MarketEvent::OrderBook(order_book))
            }
            BinanceWsMessage::Ticker24hr(_) => {
                // Could emit quote or ticker update
                None
            }
        }
    }

    /// Subscribe to WebSocket streams.
    async fn ws_subscribe(&self, streams: Vec<String>) -> Result<()> {
        let mut sender = self.ws_sender.lock();
        if let Some(sender) = sender.as_mut() {
            let msg = serde_json::json!({
                "method": "SUBSCRIBE",
                "params": streams,
                "id": 1
            });
            sender.send(Message::Text(msg.to_string())).await
                .map_err(|e| DataError::websocket(format!("Failed to subscribe: {}", e)))?;
        }
        Ok(())
    }

    /// Get depth snapshot and initialize cache.
    async fn init_depth_cache(&self, symbol: &str, depth: usize) -> Result<OrderBook> {
        let url = self.build_url("/api/v3/depth", &[
            ("symbol", symbol),
            ("limit", &depth.to_string()),
        ]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let depth_response: BinanceDepthResponse = response.json().await.map_err(DataError::from)?;

        let mut bids = Vec::new();
        for bid in depth_response.bids {
            if bid.len() >= 2 {
                let price = bid[0].parse::<f64>().unwrap_or(0.0);
                let qty = bid[1].parse::<f64>().unwrap_or(0.0);
                if price > 0.0 && qty > 0.0 {
                    bids.push(OrderBookLevel::new(Price::from_f64(price), Volume::from_f64(qty)));
                }
            }
        }

        let mut asks = Vec::new();
        for ask in depth_response.asks {
            if ask.len() >= 2 {
                let price = ask[0].parse::<f64>().unwrap_or(0.0);
                let qty = ask[1].parse::<f64>().unwrap_or(0.0);
                if price > 0.0 && qty > 0.0 {
                    asks.push(OrderBookLevel::new(Price::from_f64(price), Volume::from_f64(qty)));
                }
            }
        }

        let order_book = OrderBook::new(
            symbol.to_string(),
            "BINANCE".to_string(),
            Utc::now(),
            bids,
            asks,
        );

        self.depth_cache.write().insert(symbol.to_string(), order_book.clone());
        Ok(order_book)
    }
}

#[async_trait]
impl DataProvider for BinanceProvider {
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
        info!("Connecting to Binance");
        // Test REST API with ping
        let url = self.build_url("/api/v3/ping", &[]);
        match self.client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                self.base.set_connected(true);
                self.base.update_health(ProviderHealth::healthy(
                    "binance".to_string(),
                    "Connected".to_string(),
                    Some(30),
                ));
                Ok(())
            }
            Ok(resp) => Err(DataError::http(resp.status().as_u16(), "Failed to connect to Binance")),
            Err(e) => Err(DataError::from(e)),
        }
    }

    async fn disconnect(&mut self) -> Result<()> {
        info!("Disconnecting from Binance");
        if let Some(mut sender) = self.ws_sender.lock().take() {
            let _ = sender.close().await;
        }
        if let Some(handle) = self.ws_task_handle.lock().take() {
            handle.abort();
        }
        self.base.set_connected(false);
        self.base.update_health(ProviderHealth::unhealthy(
            "binance".to_string(),
            "Disconnected".to_string(),
        ));
        Ok(())
    }

    fn supported_timeframes(&self) -> Vec<Timeframe> {
        vec![
            Timeframe::Second1,
            Timeframe::Minute1,
            Timeframe::Minute3,
            Timeframe::Minute5,
            Timeframe::Minute15,
            Timeframe::Minute30,
            Timeframe::Hour1,
            Timeframe::Hour2,
            Timeframe::Hour4,
            Timeframe::Hour6,
            Timeframe::Hour8,
            Timeframe::Hour12,
            Timeframe::Day1,
            Timeframe::Week1,
            Timeframe::Month1,
        ]
    }

    fn supported_asset_classes(&self) -> Vec<AssetClass> {
        vec![
            AssetClass::Crypto,
            AssetClass::Futures,
            AssetClass::Options,
        ]
    }

    async fn search_symbols(&self, query: &str, limit: usize) -> Result<Vec<SymbolInfo>> {
        let url = self.build_url("/api/v3/exchangeInfo", &[]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        let exchange_info: BinanceExchangeInfo = response.json().await.map_err(DataError::from)?;

        let mut symbols = Vec::new();
        let query_upper = query.to_uppercase();

        for symbol_info in exchange_info.symbols {
            if !symbol_info.is_spot_trading_allowed && symbol_info.status != "TRADING" {
                continue;
            }

            if !symbol_info.symbol.contains(&query_upper) && !symbol_info.baseAsset.contains(&query_upper) {
                continue;
            }

            // Find price filter for tick size
            let tick_size = symbol_info.filters.iter().find_map(|f| {
                if let BinanceFilter::PriceFilter { tickSize, .. } = f {
                    Some(Price::from_f64(tickSize.parse().unwrap_or(0.0)))
                } else {
                    None
                }
            });

            // Find lot size filter for min qty
            let lot_size = symbol_info.filters.iter().find_map(|f| {
                if let BinanceFilter::LotSize { stepSize, .. } = f {
                    Some(Volume::from_f64(stepSize.parse().unwrap_or(0.0)))
                } else {
                    None
                }
            });

            // Find max qty
            let max_order_size = symbol_info.filters.iter().find_map(|f| {
                if let BinanceFilter::LotSize { maxQty, .. } = f {
                    Some(Volume::from_f64(maxQty.parse().unwrap_or(0.0)))
                } else {
                    None
                }
            });

            symbols.push(SymbolInfo {
                symbol: symbol_info.symbol.clone(),
                exchange: "BINANCE".to_string(),
                name: Some(format!("{} / {}", symbol_info.baseAsset, symbol_info.quoteAsset)),
                asset_class: self.map_symbol_status(&symbol_info.status, &symbol_info.permissions),
                base_currency: Some(symbol_info.baseAsset),
                quote_currency: Some(symbol_info.quoteAsset),
                tick_size,
                lot_size,
                max_order_size,
                trading_hours: Some("24/7".to_string()),
                active: symbol_info.status == "TRADING",
                contract_type: None,
                expiration: None,
                strike: None,
                option_type: None,
                underlying: None,
            });

            if symbols.len() >= limit {
                break;
            }
        }

        Ok(symbols)
    }

    async fn get_symbol_info(&self, symbol: &str) -> Result<Option<SymbolInfo>> {
        let url = self.build_url("/api/v3/exchangeInfo", &[("symbol", symbol)]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            return Ok(None);
        }

        let exchange_info: BinanceExchangeInfo = response.json().await.map_err(DataError::from)?;

        if let Some(symbol_info) = exchange_info.symbols.into_iter().next() {
            let tick_size = symbol_info.filters.iter().find_map(|f| {
                if let BinanceFilter::PriceFilter { tickSize, .. } = f {
                    Some(Price::from_f64(tickSize.parse().unwrap_or(0.0)))
                } else {
                    None
                }
            });

            let lot_size = symbol_info.filters.iter().find_map(|f| {
                if let BinanceFilter::LotSize { stepSize, .. } = f {
                    Some(Volume::from_f64(stepSize.parse().unwrap_or(0.0)))
                } else {
                    None
                }
            });

            let max_order_size = symbol_info.filters.iter().find_map(|f| {
                if let BinanceFilter::LotSize { maxQty, .. } = f {
                    Some(Volume::from_f64(maxQty.parse().unwrap_or(0.0)))
                } else {
                    None
                }
            });

            Ok(Some(SymbolInfo {
                symbol: symbol_info.symbol,
                exchange: "BINANCE".to_string(),
                name: Some(format!("{} / {}", symbol_info.baseAsset, symbol_info.quoteAsset)),
                asset_class: self.map_symbol_status(&symbol_info.status, &symbol_info.permissions),
                base_currency: Some(symbol_info.baseAsset),
                quote_currency: Some(symbol_info.quoteAsset),
                tick_size,
                lot_size,
                max_order_size,
                trading_hours: Some("24/7".to_string()),
                active: symbol_info.status == "TRADING",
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

        let interval = self.map_timeframe(timeframe)?;
        let limit = pagination.as_ref().map(|p| p.limit.to_string()).unwrap_or("1000".to_string());

        let mut params = vec![
            ("symbol", symbol),
            ("interval", interval),
            ("limit", &limit),
        ];

        // Add time range
        params.push(("startTime", &range.start.timestamp_millis().to_string()));
        params.push(("endTime", &range.end.timestamp_millis().to_string()));

        let url = self.build_url("/api/v3/klines", &params);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let klines: Vec<Vec<serde_json::Value>> = response.json().await.map_err(DataError::from)?;

        let mut bars = self.parse_klines(klines, symbol, timeframe)?;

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
        self.validate_symbol(symbol)?;
        self.validate_timeframe(timeframe)?;

        let interval = self.map_timeframe(timeframe)?;

        let url = self.build_url("/api/v3/klines", &[
            ("symbol", symbol),
            ("interval", interval),
            ("limit", &limit.to_string()),
        ]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let klines: Vec<Vec<serde_json::Value>> = response.json().await.map_err(DataError::from)?;

        let bars = self.parse_klines(klines, symbol, timeframe)?;
        Ok(bars)
    }

    async fn get_ticks(
        &self,
        symbol: &str,
        range: TimeRange,
        pagination: Option<PaginationParams>,
    ) -> Result<Vec<Tick>> {
        self.validate_symbol(symbol)?;

        let limit = pagination.as_ref().map(|p| p.limit.to_string()).unwrap_or("1000".to_string());

        let url = self.build_url("/api/v3/aggTrades", &[
            ("symbol", symbol),
            ("startTime", &range.start.timestamp_millis().to_string()),
            ("endTime", &range.end.timestamp_millis().to_string()),
            ("limit", &limit),
        ]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let trades: Vec<BinanceWsAggTrade> = response.json().await.map_err(DataError::from)?;

        let mut ticks = Vec::new();
        for trade in trades {
            let timestamp = DateTime::<Utc>::from_timestamp_millis(trade.trade_time)
                .unwrap_or_else(|| Utc::now());
            ticks.push(Tick::new(
                symbol.to_string(),
                "BINANCE".to_string(),
                timestamp,
                Price::from_f64(trade.price.parse().unwrap_or(0.0)),
                Volume::from_f64(trade.qty.parse().unwrap_or(0.0)),
                if trade.is_buyer_maker {
                    crate::types::TradeDirection::Sell
                } else {
                    crate::types::TradeDirection::Buy
                },
            ));
        }

        Ok(ticks)
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        self.validate_symbol(symbol)?;

        let url = self.build_url("/api/v3/ticker/bookTicker", &[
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

        let ticker: BinanceWsBookTicker = response.json().await.map_err(DataError::from)?;

        Ok(Quote::new(
            symbol.to_string(),
            "BINANCE".to_string(),
            Utc::now(),
            Price::from_f64(ticker.bid_price.parse().unwrap_or(0.0)),
            Volume::from_f64(ticker.bid_qty.parse().unwrap_or(0.0)),
            Price::from_f64(ticker.ask_price.parse().unwrap_or(0.0)),
            Volume::from_f64(ticker.ask_qty.parse().unwrap_or(0.0)),
        ))
    }

    async fn get_order_book(&self, symbol: &str, depth: usize) -> Result<OrderBook> {
        self.validate_symbol(symbol)?;

        // Try to get from cache first
        if let Some(cached) = self.depth_cache.read().get(symbol) {
            // Return cached with limited depth
            let mut bids = cached.bids.clone();
            let mut asks = cached.asks.clone();
            bids.truncate(depth);
            asks.truncate(depth);
            return Ok(OrderBook::new(
                symbol.to_string(),
                "BINANCE".to_string(),
                Utc::now(),
                bids,
                asks,
            ));
        }

        // Fetch fresh snapshot
        self.init_depth_cache(symbol, depth).await
    }

    async fn subscribe_bars(
        &self,
        symbols: Vec<String>,
        timeframe: Timeframe,
    ) -> Result<mpsc::Receiver<MarketEvent>> {
        if !self.config.enable_websocket {
            return Err(DataError::unsupported("binance", "websocket not enabled"));
        }

        let rx = self.start_websocket().await?;

        let interval = self.map_timeframe(timeframe)?;
        let streams: Vec<String> = symbols.iter()
            .map(|s| format!("{}@kline_{}", s.to_lowercase(), interval))
            .collect();
        self.ws_subscribe(streams).await?;

        Ok(rx)
    }

    async fn subscribe_ticks(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        if !self.config.enable_websocket {
            return Err(DataError::unsupported("binance", "websocket not enabled"));
        }

        let rx = self.start_websocket().await?;

        let streams: Vec<String> = symbols.iter()
            .map(|s| format!("{}@trade", s.to_lowercase()))
            .collect();
        self.ws_subscribe(streams).await?;

        Ok(rx)
    }

    async fn subscribe_quotes(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        if !self.config.enable_websocket {
            return Err(DataError::unsupported("binance", "websocket not enabled"));
        }

        let rx = self.start_websocket().await?;

        let streams: Vec<String> = symbols.iter()
            .map(|s| format!("{}@bookTicker", s.to_lowercase()))
            .collect();
        self.ws_subscribe(streams).await?;

        Ok(rx)
    }

    async fn subscribe_order_book(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        if !self.config.enable_websocket {
            return Err(DataError::unsupported("binance", "websocket not enabled"));
        }

        let rx = self.start_websocket().await?;

        // Initialize depth cache for each symbol
        for symbol in &symbols {
            let _ = self.init_depth_cache(symbol, 100).await;
        }

        let streams: Vec<String> = symbols.iter()
            .map(|s| format!("{}@depth@100ms", s.to_lowercase()))
            .collect();
        self.ws_subscribe(streams).await?;

        Ok(rx)
    }

    async fn unsubscribe_all(&self) -> Result<()> {
        if let Some(mut sender) = self.ws_sender.lock().take() {
            let msg = serde_json::json!({
                "method": "UNSUBSCRIBE",
                "params": [],
                "id": 2
            });
            let _ = sender.send(Message::Text(msg.to_string())).await;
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
        crate::validation::validate_symbol("binance", symbol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ProviderConfig, RetryPolicy, BinanceConfig};
    use crate::validation::DataValidator;

    #[test]
    fn test_binance_provider_creation() {
        let config = BinanceConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();

        let provider = BinanceProvider::new(config, validator, retry_policy);
        assert!(provider.is_ok());
    }

    #[test]
    fn test_map_timeframe() {
        let config = BinanceConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = BinanceProvider::new(config, validator, retry_policy).unwrap();

        assert_eq!(provider.map_timeframe(Timeframe::Day1).unwrap(), "1d");
        assert_eq!(provider.map_timeframe(Timeframe::Minute5).unwrap(), "5m");
        assert_eq!(provider.map_timeframe(Timeframe::Hour1).unwrap(), "1h");
    }

    #[test]
    fn test_supported_timeframes() {
        let config = BinanceConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = BinanceProvider::new(config, validator, retry_policy).unwrap();

        let timeframes = provider.supported_timeframes();
        assert!(timeframes.contains(&Timeframe::Day1));
        assert!(timeframes.contains(&Timeframe::Minute1));
        assert!(timeframes.contains(&Timeframe::Second1));
    }
}
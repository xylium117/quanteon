//! Alpha Vantage data provider.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc, NaiveDate, NaiveDateTime};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::{debug, info, warn};
use url::Url;

use crate::config::{ProviderConfig, RetryPolicy, AlphaVantageConfig};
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

/// Alpha Vantage API response structures.

#[derive(Debug, Deserialize)]
struct AlphaVantageTimeSeriesResponse {
    #[serde(rename = "Meta Data")]
    meta_data: Option<AlphaVantageMeta>,
    #[serde(flatten)]
    time_series: HashMap<String, HashMap<String, String>>,
    #[serde(rename = "Error Message")]
    error_message: Option<String>,
    #[serde(rename = "Note")]
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AlphaVantageMeta {
    #[serde(rename = "1. Information")]
    information: String,
    #[serde(rename = "2. Symbol")]
    symbol: String,
    #[serde(rename = "3. Last Refreshed")]
    last_refreshed: String,
    #[serde(rename = "4. Interval")]
    interval: Option<String>,
    #[serde(rename = "5. Output Size")]
    output_size: String,
    #[serde(rename = "6. Time Zone")]
    time_zone: String,
}

#[derive(Debug, Deserialize)]
struct AlphaVantageGlobalQuoteResponse {
    #[serde(rename = "Global Quote")]
    global_quote: AlphaVantageGlobalQuote,
}

#[derive(Debug, Deserialize)]
struct AlphaVantageGlobalQuote {
    #[serde(rename = "01. symbol")]
    symbol: String,
    #[serde(rename = "02. open")]
    open: String,
    #[serde(rename = "03. high")]
    high: String,
    #[serde(rename = "04. low")]
    low: String,
    #[serde(rename = "05. price")]
    price: String,
    #[serde(rename = "06. volume")]
    volume: String,
    #[serde(rename = "07. latest trading day")]
    latest_trading_day: String,
    #[serde(rename = "08. previous close")]
    previous_close: String,
    #[serde(rename = "09. change")]
    change: String,
    #[serde(rename = "10. change percent")]
    change_percent: String,
}

#[derive(Debug, Deserialize)]
struct AlphaVantageSearchResponse {
    #[serde(rename = "bestMatches")]
    best_matches: Vec<AlphaVantageSearchMatch>,
}

#[derive(Debug, Deserialize)]
struct AlphaVantageSearchMatch {
    #[serde(rename = "1. symbol")]
    symbol: String,
    #[serde(rename = "2. name")]
    name: String,
    #[serde(rename = "3. type")]
    asset_type: String,
    #[serde(rename = "4. region")]
    region: String,
    #[serde(rename = "5. marketOpen")]
    market_open: String,
    #[serde(rename = "6. marketClose")]
    market_close: String,
    #[serde(rename = "7. timezone")]
    timezone: String,
    #[serde(rename = "8. currency")]
    currency: String,
    #[serde(rename = "9. matchScore")]
    match_score: String,
}

/// Alpha Vantage provider.
pub struct AlphaVantageProvider {
    base: BaseProvider,
    config: AlphaVantageConfig,
    client: Client,
}

impl AlphaVantageProvider {
    /// Create a new Alpha Vantage provider.
    pub fn new(
        config: AlphaVantageConfig,
        validator: DataValidator,
        retry_policy: RetryPolicy,
    ) -> Result<Self> {
        if config.api_key.is_empty() {
            return Err(DataError::config("Alpha Vantage API key is required"));
        }

        let rate_limit = if config.premium {
            config.premium_rate_limit_per_minute
        } else {
            config.free_rate_limit_per_minute
        };

        let rate_limiter = Arc::new(TokenBucketRateLimiter::with_provider(
            "alpha_vantage".to_string(),
            rate_limit,
            Duration::from_secs(60),
        )) as Arc<dyn RateLimiter>;

        let base = BaseProvider::new(
            "alpha_vantage",
            "Alpha Vantage",
            ProviderConfig::AlphaVantage(config.clone()),
            validator,
            retry_policy,
            rate_limiter,
        );

        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()
            .map_err(|e| DataError::provider("alpha_vantage", format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            base,
            config,
            client,
        })
    }

    /// Build API URL.
    fn build_url(&self, function: &str, params: &[(&str, &str)]) -> String {
        let mut url = Url::parse(&self.config.base_url).unwrap();
        url.query_pairs_mut()
            .append_pair("function", function)
            .append_pair("apikey", &self.config.api_key)
            .append_pair("datatype", "json");

        for (k, v) in params {
            url.query_pairs_mut().append_pair(k, v);
        }

        url.to_string()
    }

    /// Map timeframe to Alpha Vantage function and interval.
    fn map_timeframe(&self, timeframe: Timeframe) -> Result<(&'static str, Option<&'static str>)> {
        match timeframe {
            Timeframe::Minute1 => Ok(("TIME_SERIES_INTRADAY", Some("1min"))),
            Timeframe::Minute5 => Ok(("TIME_SERIES_INTRADAY", Some("5min"))),
            Timeframe::Minute15 => Ok(("TIME_SERIES_INTRADAY", Some("15min"))),
            Timeframe::Minute30 => Ok(("TIME_SERIES_INTRADAY", Some("30min"))),
            Timeframe::Hour1 => Ok(("TIME_SERIES_INTRADAY", Some("60min"))),
            Timeframe::Day1 => Ok(("TIME_SERIES_DAILY", None)),
            Timeframe::Week1 => Ok(("TIME_SERIES_WEEKLY", None)),
            Timeframe::Month1 => Ok(("TIME_SERIES_MONTHLY", None)),
            _ => Err(DataError::unsupported("alpha_vantage", format!("timeframe {}", timeframe))),
        }
    }

    /// Parse time series response to bars.
    fn parse_time_series(
        &self,
        response: AlphaVantageTimeSeriesResponse,
        symbol: &str,
        timeframe: Timeframe,
    ) -> Result<Vec<Bar>> {
        if let Some(error) = response.error_message {
            return Err(DataError::provider("alpha_vantage", error));
        }

        if let Some(note) = response.note {
            if note.contains("rate limit") || note.contains("API call frequency") {
                return Err(DataError::rate_limit("alpha_vantage", 5, "minute".to_string()));
            }
        }

        let meta = response.meta_data.ok_or_else(|| DataError::parse("alpha_vantage", "No meta data"))?;

        // Determine the time series key
        let time_series_key = response.time_series.keys().next()
            .ok_or_else(|| DataError::parse("alpha_vantage", "No time series data"))?;

        let time_series = response.time_series.get(time_series_key)
            .ok_or_else(|| DataError::parse("alpha_vantage", "Empty time series"))?;

        let mut bars = Vec::new();

        for (timestamp_str, values) in time_series {
            // Parse timestamp
            let timestamp = self.parse_timestamp(&timestamp_str, timeframe)?;

            // Parse OHLCV
            let open = values.get("1. open").or_else(|| values.get("open"))
                .and_then(|v| v.parse::<f64>().ok());
            let high = values.get("2. high").or_else(|| values.get("high"))
                .and_then(|v| v.parse::<f64>().ok());
            let low = values.get("3. low").or_else(|| values.get("low"))
                .and_then(|v| v.parse::<f64>().ok());
            let close = values.get("4. close").or_else(|| values.get("close"))
                .and_then(|v| v.parse::<f64>().ok());
            let volume = values.get("5. volume").or_else(|| values.get("volume"))
                .and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);

            let (open, high, low, close) = match (open, high, low, close) {
                (Some(o), Some(h), Some(l), Some(c)) => (o, h, l, c),
                _ => continue,
            };

            let bar = Bar::new(
                symbol.to_string(),
                meta.symbol.split('.').nth(1).unwrap_or("UNKNOWN").to_string(),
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

        // Sort by timestamp (Alpha Vantage returns newest first)
        bars.sort_by_key(|b| b.timestamp);

        Ok(bars)
    }

    /// Parse timestamp string based on timeframe.
    fn parse_timestamp(&self, ts: &str, timeframe: Timeframe) -> Result<DateTime<Utc>> {
        // Try different formats
        if timeframe.is_intraday() {
            // Intraday: "2024-01-15 14:30:00"
            if let Ok(dt) = NaiveDateTime::parse_from_str(ts, "%Y-%m-%d %H:%M:%S") {
                return Ok(DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc));
            }
            // Alternative: "2024-01-15 14:30"
            if let Ok(dt) = NaiveDateTime::parse_from_str(ts, "%Y-%m-%d %H:%M") {
                return Ok(DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc));
            }
        } else {
            // Daily/weekly/monthly: "2024-01-15"
            if let Ok(d) = NaiveDate::parse_from_str(ts, "%Y-%m-%d") {
                return Ok(d.and_hms_opt(0, 0, 0).unwrap().and_utc());
            }
        }

        Err(DataError::parse("alpha_vantage", format!("Invalid timestamp: {}", ts)))
    }

    /// Map asset type to AssetClass.
    fn map_asset_type(&self, asset_type: &str) -> AssetClass {
        match asset_type {
            "Equity" => AssetClass::Equity,
            "ETF" => AssetClass::Etf,
            "Currency" => AssetClass::Forex,
            "Cryptocurrency" => AssetClass::Crypto,
            _ => AssetClass::Other,
        }
    }
}

#[async_trait]
impl DataProvider for AlphaVantageProvider {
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
        info!("Connecting to Alpha Vantage");
        // Test with a simple quote request
        let url = self.build_url("GLOBAL_QUOTE", &[("symbol", "AAPL")]);
        match self.client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                let data: AlphaVantageGlobalQuoteResponse = resp.json().await.map_err(DataError::from)?;
                if data.global_quote.symbol.is_empty() {
                    return Err(DataError::provider("alpha_vantage", "Invalid API key or no data"));
                }
                self.base.set_connected(true);
                self.base.update_health(ProviderHealth::healthy(
                    "alpha_vantage".to_string(),
                    "Connected".to_string(),
                    Some(100),
                ));
                Ok(())
            }
            Ok(resp) => Err(DataError::http(resp.status().as_u16(), "Failed to connect to Alpha Vantage")),
            Err(e) => Err(DataError::from(e)),
        }
    }

    async fn disconnect(&mut self) -> Result<()> {
        info!("Disconnecting from Alpha Vantage");
        self.base.set_connected(false);
        self.base.update_health(ProviderHealth::unhealthy(
            "alpha_vantage".to_string(),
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
        ]
    }

    async fn search_symbols(&self, query: &str, limit: usize) -> Result<Vec<SymbolInfo>> {
        let url = self.build_url("SYMBOL_SEARCH", &[("keywords", query)]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        let search_response: AlphaVantageSearchResponse = response.json().await.map_err(DataError::from)?;

        let mut symbols = Vec::new();
        for match_item in search_response.best_matches.into_iter().take(limit) {
            symbols.push(SymbolInfo {
                symbol: match_item.symbol,
                exchange: match_item.region,
                name: Some(match_item.name),
                asset_class: self.map_asset_type(&match_item.asset_type),
                base_currency: None,
                quote_currency: Some(match_item.currency),
                tick_size: None,
                lot_size: None,
                max_order_size: None,
                trading_hours: Some(format!("{} - {}", match_item.market_open, match_item.market_close)),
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
        let url = self.build_url("GLOBAL_QUOTE", &[("symbol", symbol)]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            return Ok(None);
        }

        let quote_response: AlphaVantageGlobalQuoteResponse = response.json().await.map_err(DataError::from)?;

        if quote_response.global_quote.symbol.is_empty() {
            return Ok(None);
        }

        // Alpha Vantage doesn't provide detailed symbol info in quote
        // Use search to get more info
        let search_results = self.search_symbols(symbol, 1).await?;
        if let Some(info) = search_results.into_iter().next() {
            return Ok(Some(info));
        }

        Ok(Some(SymbolInfo {
            symbol: quote_response.global_quote.symbol,
            exchange: "UNKNOWN".to_string(),
            name: None,
            asset_class: AssetClass::Equity,
            base_currency: None,
            quote_currency: Some("USD".to_string()),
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

        let (function, interval) = self.map_timeframe(timeframe)?;

        let mut params = vec![
            ("symbol", symbol),
            ("outputsize", &self.config.output_size),
        ];

        if let Some(interval) = interval {
            params.push(("interval", interval));
        }

        // Alpha Vantage doesn't support date range directly, we get all and filter
        let url = self.build_url(function, &params);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let ts_response: AlphaVantageTimeSeriesResponse = response.json().await.map_err(DataError::from)?;

        let mut bars = self.parse_time_series(ts_response, symbol, timeframe)?;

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
        // Alpha Vantage returns newest first, so we can just get and take
        let end = Utc::now();
        let start = end - chrono::Duration::days(365 * 2); // Get 2 years to be safe
        let range = TimeRange::new(start, end)?;
        let mut bars = self.get_bars(symbol, timeframe, range, None).await?;
        bars.reverse(); // Newest first
        bars.truncate(limit);
        bars.reverse(); // Back to chronological
        Ok(bars)
    }

    async fn get_ticks(
        &self,
        _symbol: &str,
        _range: TimeRange,
        _pagination: Option<PaginationParams>,
    ) -> Result<Vec<Tick>> {
        Err(DataError::unsupported("alpha_vantage", "ticks"))
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        self.validate_symbol(symbol)?;

        let url = self.build_url("GLOBAL_QUOTE", &[("symbol", symbol)]);

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let quote_response: AlphaVantageGlobalQuoteResponse = response.json().await.map_err(DataError::from)?;

        let quote = quote_response.global_quote;
        let price = quote.price.parse::<f64>().map_err(|_| DataError::parse("alpha_vantage", "Invalid price"))?;
        let volume = quote.volume.parse::<f64>().map_err(|_| DataError::parse("alpha_vantage", "Invalid volume"))?;

        // Alpha Vantage doesn't provide bid/ask
        let mid_price = Price::from_f64(price);
        let spread = mid_price.to_f64() * 0.0001;
        let bid_price = Price::from_f64(mid_price.to_f64() - spread / 2.0);
        let ask_price = Price::from_f64(mid_price.to_f64() + spread / 2.0);

        Ok(Quote::new(
            symbol.to_string(),
            "ALPHA_VANTAGE".to_string(),
            Utc::now(),
            bid_price,
            Volume::from_f64(volume),
            ask_price,
            Volume::from_f64(volume),
        ))
    }

    async fn get_order_book(&self, _symbol: &str, _depth: usize) -> Result<OrderBook> {
        Err(DataError::unsupported("alpha_vantage", "order_book"))
    }

    async fn subscribe_bars(
        &self,
        _symbols: Vec<String>,
        _timeframe: Timeframe,
    ) -> Result<mpsc::Receiver<MarketEvent>> {
        Err(DataError::unsupported("alpha_vantage", "realtime bars subscription"))
    }

    async fn subscribe_ticks(&self, _symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        Err(DataError::unsupported("alpha_vantage", "realtime ticks subscription"))
    }

    async fn subscribe_quotes(&self, _symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        Err(DataError::unsupported("alpha_vantage", "realtime quotes subscription"))
    }

    async fn subscribe_order_book(&self, _symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        Err(DataError::unsupported("alpha_vantage", "realtime order book subscription"))
    }

    async fn unsubscribe_all(&self) -> Result<()> {
        Ok(())
    }

    fn rate_limit(&self) -> RateLimitInfo {
        self.base.rate_limiter().info()
    }

    async fn health_check(&self) -> ProviderHealth {
        self.base.health()
    }

    fn validate_symbol(&self, symbol: &str) -> Result<()> {
        crate::validation::validate_symbol("alpha_vantage", symbol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ProviderConfig, RetryPolicy, AlphaVantageConfig};
    use crate::validation::DataValidator;

    #[test]
    fn test_alpha_vantage_provider_creation() {
        let config = AlphaVantageConfig {
            api_key: "test_key".to_string(),
            ..Default::default()
        };
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();

        let provider = AlphaVantageProvider::new(config, validator, retry_policy);
        assert!(provider.is_ok());
    }

    #[test]
    fn test_alpha_vantage_provider_no_api_key() {
        let config = AlphaVantageConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();

        let provider = AlphaVantageProvider::new(config, validator, retry_policy);
        assert!(provider.is_err());
    }

    #[test]
    fn test_map_timeframe() {
        let config = AlphaVantageConfig {
            api_key: "test_key".to_string(),
            ..Default::default()
        };
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = AlphaVantageProvider::new(config, validator, retry_policy).unwrap();

        assert_eq!(provider.map_timeframe(Timeframe::Day1).unwrap(), ("TIME_SERIES_DAILY", None));
        assert_eq!(provider.map_timeframe(Timeframe::Minute5).unwrap(), ("TIME_SERIES_INTRADAY", Some("5min")));
    }

    #[test]
    fn test_supported_timeframes() {
        let config = AlphaVantageConfig {
            api_key: "test_key".to_string(),
            ..Default::default()
        };
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = AlphaVantageProvider::new(config, validator, retry_policy).unwrap();

        let timeframes = provider.supported_timeframes();
        assert!(timeframes.contains(&Timeframe::Day1));
        assert!(timeframes.contains(&Timeframe::Minute5));
        assert!(!timeframes.contains(&Timeframe::Second1));
    }
}
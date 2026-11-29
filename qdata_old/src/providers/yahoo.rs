//! Yahoo Finance data provider.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc, TimeZone, Timelike};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::{debug, info, warn};
use url::Url;

use crate::config::{ProviderConfig, RetryPolicy, YahooConfig};
use crate::error::{DataError, Result};
use crate::providers::{
    BaseProvider, DataProvider, ProviderCapabilities, ProviderHealth, RateLimitInfo, RateLimiter,
    TokenBucketRateLimiter,
};
use crate::types::{
    AssetClass, Bar, EventId, MarketEvent, PaginationParams, SymbolInfo, Timeframe, TimeRange, Tick,
    Quote, OrderBook, OrderBookLevel, Price, Volume,
};
use crate::validation::DataValidator;

/// Yahoo Finance API response structures.

#[derive(Debug, Deserialize)]
struct YahooChartResponse {
    chart: YahooChart,
}

#[derive(Debug, Deserialize)]
struct YahooChart {
    result: Option<Vec<YahooChartResult>>,
    error: Option<YahooError>,
}

#[derive(Debug, Deserialize)]
struct YahooChartResult {
    meta: YahooMeta,
    timestamp: Option<Vec<i64>>,
    indicators: YahooIndicators,
}

#[derive(Debug, Deserialize)]
struct YahooMeta {
    symbol: String,
    #[serde(rename = "exchangeName")]
    exchange_name: String,
    #[serde(rename = "instrumentType")]
    instrument_type: String,
    #[serde(rename = "regularMarketPrice")]
    regular_market_price: Option<f64>,
    #[serde(rename = "chartPreviousClose")]
    chart_previous_close: Option<f64>,
    timezone: String,
    #[serde(rename = "gmtoffset")]
    gmt_offset: i32,
    #[serde(rename = "currentTradingPeriod")]
    current_trading_period: Option<YahooTradingPeriod>,
    #[serde(rename = "validRanges")]
    valid_ranges: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct YahooTradingPeriod {
    pre: Option<YahooSession>,
    regular: Option<YahooSession>,
    post: Option<YahooSession>,
}

#[derive(Debug, Deserialize)]
struct YahooSession {
    start: i64,
    end: i64,
}

#[derive(Debug, Deserialize)]
struct YahooIndicators {
    quote: Vec<YahooQuote>,
    #[serde(rename = "adjclose")]
    adj_close: Option<Vec<YahooAdjClose>>,
}

#[derive(Debug, Deserialize)]
struct YahooQuote {
    open: Vec<Option<f64>>,
    high: Vec<Option<f64>>,
    low: Vec<Option<f64>>,
    close: Vec<Option<f64>>,
    volume: Vec<Option<f64>>,
}

#[derive(Debug, Deserialize)]
struct YahooAdjClose {
    adjclose: Vec<Option<f64>>,
}

#[derive(Debug, Deserialize)]
struct YahooError {
    code: String,
    description: String,
}

/// Yahoo Finance search response.
#[derive(Debug, Deserialize)]
struct YahooSearchResponse {
    quotes: Vec<YahooSearchQuote>,
}

#[derive(Debug, Deserialize)]
struct YahooSearchQuote {
    symbol: String,
    #[serde(rename = "shortname")]
    short_name: Option<String>,
    #[serde(rename = "longname")]
    long_name: Option<String>,
    #[serde(rename = "exchDisp")]
    exchange: String,
    #[serde(rename = "typeDisp")]
    type_display: String,
    #[serde(rename = "quoteType")]
    quote_type: String,
}

/// Yahoo Finance provider.
pub struct YahooProvider {
    base: BaseProvider,
    config: YahooConfig,
    client: Client,
}

impl YahooProvider {
    /// Create a new Yahoo Finance provider.
    pub fn new(
        config: YahooConfig,
        validator: DataValidator,
        retry_policy: RetryPolicy,
    ) -> Result<Self> {
        let rate_limiter = Arc::new(TokenBucketRateLimiter::with_provider(
            "yahoo".to_string(),
            config.rate_limit_per_minute,
            Duration::from_secs(60),
        )) as Arc<dyn RateLimiter>;

        let base = BaseProvider::new(
            "yahoo",
            "Yahoo Finance",
            ProviderConfig::Yahoo(config.clone()),
            validator,
            retry_policy,
            rate_limiter,
        );

        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .user_agent(&config.user_agent)
            .build()
            .map_err(|e| DataError::provider("yahoo", format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            base,
            config,
            client,
        })
    }

    /// Build chart URL.
    fn build_chart_url(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        range: &TimeRange,
    ) -> Result<String> {
        let mut url = Url::parse(&format!("{}/v8/finance/chart/{}", self.config.base_url, symbol))
            .map_err(|e| DataError::provider("yahoo", format!("Invalid URL: {}", e)))?;

        // Map timeframe to Yahoo interval
        let interval = match timeframe {
            Timeframe::Minute1 => "1m",
            Timeframe::Minute2 => "2m",
            Timeframe::Minute5 => "5m",
            Timeframe::Minute15 => "15m",
            Timeframe::Minute30 => "30m",
            Timeframe::Hour1 => "1h",
            Timeframe::Day1 => "1d",
            Timeframe::Week1 => "1wk",
            Timeframe::Month1 => "1mo",
            _ => return Err(DataError::unsupported("yahoo", format!("timeframe {}", timeframe))),
        };

        url.query_pairs_mut()
            .append_pair("interval", interval)
            .append_pair("period1", &range.start.timestamp().to_string())
            .append_pair("period2", &range.end.timestamp().to_string())
            .append_pair("includePrePost", &self.config.include_pre_post.to_string());

        if self.config.auto_adjust {
            url.query_pairs_mut().append_pair("adjust", "true");
        }

        Ok(url.to_string())
    }

    /// Parse chart response to bars.
    fn parse_chart_response(
        &self,
        response: YahooChartResponse,
        symbol: &str,
        timeframe: Timeframe,
    ) -> Result<Vec<Bar>> {
        let result = response
            .chart
            .result
            .and_then(|r| r.into_iter().next())
            .ok_or_else(|| DataError::parse("yahoo", "No chart data in response"))?;

        if let Some(error) = response.chart.error {
            return Err(DataError::provider("yahoo", error.description));
        }

        let meta = result.meta;
        let timestamps = result.timestamp.ok_or_else(|| DataError::parse("yahoo", "No timestamps"))?;
        let quote = result.indicators.quote.into_iter().next()
            .ok_or_else(|| DataError::parse("yahoo", "No quote data"))?;

        let adj_close = result.indicators.adj_close.and_then(|a| a.into_iter().next());

        let mut bars = Vec::new();

        for (i, &ts) in timestamps.iter().enumerate() {
            let open = quote.open.get(i).and_then(|v| *v);
            let high = quote.high.get(i).and_then(|v| *v);
            let low = quote.low.get(i).and_then(|v| *v);
            let close = quote.close.get(i).and_then(|v| *v);
            let volume = quote.volume.get(i).and_then(|v| *v).unwrap_or(0.0);

            // Skip if any OHLC is missing
            let (open, high, low, close) = match (open, high, low, close) {
                (Some(o), Some(h), Some(l), Some(c)) => (o, h, l, c),
                _ => continue,
            };

            // Use adjusted close if available
            let close = adj_close.as_ref()
                .and_then(|a| a.adjclose.get(i))
                .and_then(|v| *v)
                .unwrap_or(close);

            let timestamp = Utc.timestamp_opt(ts, 0).single()
                .ok_or_else(|| DataError::parse("yahoo", "Invalid timestamp"))?;

            let bar = Bar::new(
                symbol.to_string(),
                meta.exchange_name.clone(),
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
}

#[async_trait]
impl DataProvider for YahooProvider {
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
        info!("Connecting to Yahoo Finance");
        // Yahoo doesn't require explicit connection, but we can test with a simple request
        let test_url = format!("{}/v8/finance/chart/AAPL?interval=1d&period1=0&period2=1", self.config.base_url);
        match self.client.get(&test_url).send().await {
            Ok(resp) if resp.status().is_success() => {
                self.base.set_connected(true);
                self.base.update_health(ProviderHealth::healthy(
                    "yahoo".to_string(),
                    "Connected".to_string(),
                    Some(50),
                ));
                Ok(())
            }
            Ok(resp) => {
                Err(DataError::http(resp.status().as_u16(), "Failed to connect to Yahoo Finance"))
            }
            Err(e) => Err(DataError::from(e)),
        }
    }

    async fn disconnect(&mut self) -> Result<()> {
        info!("Disconnecting from Yahoo Finance");
        self.base.set_connected(false);
        self.base.update_health(ProviderHealth::unhealthy(
            "yahoo".to_string(),
            "Disconnected".to_string(),
        ));
        Ok(())
    }

    fn supported_timeframes(&self) -> Vec<Timeframe> {
        vec![
            Timeframe::Minute1,
            Timeframe::Minute2,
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
            AssetClass::Crypto,
            AssetClass::Forex,
            AssetClass::Index,
            AssetClass::Futures,
        ]
    }

    async fn search_symbols(&self, query: &str, limit: usize) -> Result<Vec<SymbolInfo>> {
        let url = format!(
            "{}/v1/finance/search?q={}&quotesCount={}&newsCount=0",
            self.config.base_url,
            urlencoding::encode(query),
            limit
        );

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        let search_response: YahooSearchResponse = response.json().await.map_err(DataError::from)?;

        let mut symbols = Vec::new();
        for quote in search_response.quotes.into_iter().take(limit) {
            let asset_class = match quote.quote_type.as_str() {
                "EQUITY" => AssetClass::Equity,
                "ETF" => AssetClass::Etf,
                "CRYPTOCURRENCY" => AssetClass::Crypto,
                "CURRENCY" => AssetClass::Forex,
                "INDEX" => AssetClass::Index,
                "FUTURE" => AssetClass::Futures,
                _ => AssetClass::Other,
            };

            symbols.push(SymbolInfo {
                symbol: quote.symbol,
                exchange: quote.exchange,
                name: quote.long_name.or(quote.short_name),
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

    async fn get_symbol_info(&self, symbol: &str) -> Result<Option<SymbolInfo>> {
        let url = format!(
            "{}/v8/finance/chart/{}?interval=1d&period1=0&period2=1",
            self.config.base_url, symbol
        );

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            return Ok(None);
        }

        let chart_response: YahooChartResponse = response.json().await.map_err(DataError::from)?;

        let result = chart_response.chart.result.and_then(|r| r.into_iter().next());

        if let Some(result) = result {
            let meta = result.meta;
            let asset_class = match meta.instrument_type.as_str() {
                "EQUITY" => AssetClass::Equity,
                "ETF" => AssetClass::Etf,
                "CRYPTOCURRENCY" => AssetClass::Crypto,
                "CURRENCY" => AssetClass::Forex,
                "INDEX" => AssetClass::Index,
                "FUTURE" => AssetClass::Futures,
                _ => AssetClass::Other,
            };

            Ok(Some(SymbolInfo {
                symbol: meta.symbol,
                exchange: meta.exchange_name,
                name: None,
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

        let url = self.build_chart_url(symbol, timeframe, &range)?;

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let chart_response: YahooChartResponse = response.json().await.map_err(DataError::from)?;

        let mut bars = self.parse_chart_response(chart_response, symbol, timeframe)?;

        // Apply pagination
        if let Some(p) = pagination {
            let start = p.offset as usize;
            let end = (start + p.limit as usize).min(bars.len());
            bars = bars[start..end].to_vec();
        }

        // Validate bars
        let (valid_bars, validation_result) = self.base.validator().validate_bars(&bars);
        if !validation_result.errors.is_empty() {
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
        let seconds_per_bar = timeframe.as_seconds().unwrap_or(60) as i64;
        let start = end - chrono::Duration::seconds(seconds_per_bar * limit as i64 * 2); // Extra buffer
        let range = TimeRange::new(start, end)?;
        self.get_bars(symbol, timeframe, range, Some(PaginationParams::new(limit as u32))).await
    }

    async fn get_ticks(
        &self,
        _symbol: &str,
        _range: TimeRange,
        _pagination: Option<PaginationParams>,
    ) -> Result<Vec<Tick>> {
        Err(DataError::unsupported("yahoo", "ticks"))
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        self.validate_symbol(symbol)?;

        let url = format!(
            "{}/v8/finance/chart/{}?interval=1m&period1=0&period2=1",
            self.config.base_url, symbol
        );

        let response = self.base.with_retry(|| async {
            self.client.get(&url).send().await.map_err(DataError::from)
        }).await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            return Err(DataError::http(status, text));
        }

        let chart_response: YahooChartResponse = response.json().await.map_err(DataError::from)?;

        let result = chart_response.chart.result.and_then(|r| r.into_iter().next())
            .ok_or_else(|| DataError::parse("yahoo", "No quote data"))?;

        let meta = result.meta;
        let quote_data = result.indicators.quote.into_iter().next()
            .ok_or_else(|| DataError::parse("yahoo", "No quote indicators"))?;

        let latest_idx = quote_data.close.len().saturating_sub(1);
        let price = quote_data.close.get(latest_idx).and_then(|v| *v)
            .ok_or_else(|| DataError::parse("yahoo", "No current price"))?;
        let volume = quote_data.volume.get(latest_idx).and_then(|v| *v).unwrap_or(0.0);

        // Yahoo doesn't provide bid/ask directly, use last price as mid
        let mid_price = Price::from_f64(price);
        let spread = mid_price.to_f64() * 0.0001; // 1 basis point estimate
        let bid_price = Price::from_f64(mid_price.to_f64() - spread / 2.0);
        let ask_price = Price::from_f64(mid_price.to_f64() + spread / 2.0);

        Ok(Quote::new(
            symbol.to_string(),
            meta.exchange_name,
            Utc::now(),
            bid_price,
            Volume::from_f64(volume),
            ask_price,
            Volume::from_f64(volume),
        ))
    }

    async fn get_order_book(&self, _symbol: &str, _depth: usize) -> Result<OrderBook> {
        Err(DataError::unsupported("yahoo", "order_book"))
    }

    async fn subscribe_bars(
        &self,
        _symbols: Vec<String>,
        _timeframe: Timeframe,
    ) -> Result<mpsc::Receiver<MarketEvent>> {
        Err(DataError::unsupported("yahoo", "realtime bars subscription"))
    }

    async fn subscribe_ticks(&self, _symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        Err(DataError::unsupported("yahoo", "realtime ticks subscription"))
    }

    async fn subscribe_quotes(&self, _symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        Err(DataError::unsupported("yahoo", "realtime quotes subscription"))
    }

    async fn subscribe_order_book(&self, _symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>> {
        Err(DataError::unsupported("yahoo", "realtime order book subscription"))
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
        crate::validation::validate_symbol("yahoo", symbol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ProviderConfig, RetryPolicy, YahooConfig};
    use crate::validation::DataValidator;

    #[test]
    fn test_yahoo_provider_creation() {
        let config = YahooConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();

        let provider = YahooProvider::new(config, validator, retry_policy);
        assert!(provider.is_ok());
    }

    #[test]
    fn test_build_chart_url() {
        let config = YahooConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = YahooProvider::new(config, validator, retry_policy).unwrap();

        let range = TimeRange::last_days(1);
        let url = provider.build_chart_url("AAPL", Timeframe::Day1, &range).unwrap();
        assert!(url.contains("AAPL"));
        assert!(url.contains("interval=1d"));
    }

    #[test]
    fn test_supported_timeframes() {
        let config = YahooConfig::default();
        let validator = DataValidator::default();
        let retry_policy = RetryPolicy::default();
        let provider = YahooProvider::new(config, validator, retry_policy).unwrap();

        let timeframes = provider.supported_timeframes();
        assert!(timeframes.contains(&Timeframe::Day1));
        assert!(timeframes.contains(&Timeframe::Minute1));
        assert!(!timeframes.contains(&Timeframe::Second1));
    }
}
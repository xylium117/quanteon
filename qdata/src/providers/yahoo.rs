//! Yahoo Finance provider (free, no API key required).

use std::collections::HashMap;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::{
    Client,
    header::{HeaderMap, HeaderValue, USER_AGENT},
};
use serde_json::Value;

use crate::error::{DataError, Result};
use crate::providers::{DataProvider, ProviderCapability, ProviderConfig};
use crate::types::{
    AssetClass, Bar, OrderBook, Price, Quote, SymbolInfo, Tick, TimeRange, Timeframe, Volume,
};

/// Yahoo Finance API endpoints.
const YAHOO_CHART_URL: &str = "https://query1.finance.yahoo.com/v8/finance/chart";
const YAHOO_QUOTE_URL: &str = "https://query1.finance.yahoo.com/v7/finance/quote";
const YAHOO_SEARCH_URL: &str = "https://query1.finance.yahoo.com/v1/finance/search";

/// Yahoo Finance provider.
pub struct YahooProvider {
    client: Client,
}

impl YahooProvider {
    /// Create a new Yahoo Finance provider.
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static("Mozilla/5.0 (compatible; qdata/0.1)"),
        );

        let client = Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(config.timeout_seconds))
            .build()
            .map_err(|e| DataError::network(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self { client })
    }

    /// Convert Yahoo interval to our Timeframe.
    fn timeframe_to_yahoo_interval(tf: Timeframe) -> Option<&'static str> {
        match tf {
            Timeframe::Minute1 => Some("1m"),
            Timeframe::Minute2 => Some("2m"),
            Timeframe::Minute5 => Some("5m"),
            Timeframe::Minute15 => Some("15m"),
            Timeframe::Minute30 => Some("30m"),
            Timeframe::Hour1 => Some("60m"),
            Timeframe::Hour2 => None,
            Timeframe::Hour4 => None,
            Timeframe::Day1 => Some("1d"),
            Timeframe::Week1 => Some("1wk"),
            Timeframe::Month1 => Some("1mo"),
            _ => None,
        }
    }

    /// Convert Yahoo range to our TimeRange.
    fn timeframe_to_yahoo_range(tf: Timeframe) -> &'static str {
        match tf {
            Timeframe::Minute1
            | Timeframe::Minute2
            | Timeframe::Minute5
            | Timeframe::Minute15
            | Timeframe::Minute30
            | Timeframe::Hour1 => "1d",
            Timeframe::Hour2 | Timeframe::Hour4 => "5d",
            Timeframe::Day1 => "1mo",
            Timeframe::Week1 => "3mo",
            Timeframe::Month1 => "1y",
            _ => "1d",
        }
    }

    /// Parse Yahoo chart response to bars.
    fn parse_chart_response(
        &self,
        symbol: &str,
        data: &Value,
        timeframe: Timeframe,
    ) -> Result<Vec<Bar>> {
        let result = data["chart"]["result"]
            .as_array()
            .and_then(|arr| arr.first())
            .ok_or_else(|| DataError::parse("yahoo", "Invalid chart response structure"))?;

        let timestamps = result["timestamp"]
            .as_array()
            .ok_or_else(|| DataError::parse("yahoo", "Missing timestamps"))?;

        let quote = result["indicators"]["quote"]
            .as_array()
            .and_then(|arr| arr.first())
            .ok_or_else(|| DataError::parse("yahoo", "Missing quote indicators"))?;

        let opens = quote["open"]
            .as_array()
            .ok_or_else(|| DataError::parse("yahoo", "Missing opens"))?;
        let highs = quote["high"]
            .as_array()
            .ok_or_else(|| DataError::parse("yahoo", "Missing highs"))?;
        let lows = quote["low"]
            .as_array()
            .ok_or_else(|| DataError::parse("yahoo", "Missing lows"))?;
        let closes = quote["close"]
            .as_array()
            .ok_or_else(|| DataError::parse("yahoo", "Missing closes"))?;
        let volumes = quote["volume"]
            .as_array()
            .ok_or_else(|| DataError::parse("yahoo", "Missing volumes"))?;

        let mut bars = Vec::with_capacity(timestamps.len());

        for i in 0..timestamps.len() {
            let ts = timestamps[i]
                .as_i64()
                .ok_or_else(|| DataError::parse("yahoo", "Invalid timestamp"))?;
            let timestamp = DateTime::from_timestamp(ts, 0)
                .ok_or_else(|| DataError::parse("yahoo", "Invalid timestamp value"))?;

            // Skip null values
            let open = match opens[i].as_f64() {
                Some(v) if v > 0.0 => Price::from_f64(v),
                _ => continue,
            };
            let high = match highs[i].as_f64() {
                Some(v) if v > 0.0 => Price::from_f64(v),
                _ => continue,
            };
            let low = match lows[i].as_f64() {
                Some(v) if v > 0.0 => Price::from_f64(v),
                _ => continue,
            };
            let close = match closes[i].as_f64() {
                Some(v) if v > 0.0 => Price::from_f64(v),
                _ => continue,
            };
            let volume = match volumes[i].as_f64() {
                Some(v) if v >= 0.0 => Volume::from_f64(v),
                _ => Volume::from_f64(0.0),
            };

            bars.push(Bar::new(
                symbol.to_string(),
                "YAHOO".to_string(),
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

    /// Parse Yahoo quote response.
    fn parse_quote_response(&self, symbol: &str, data: &Value) -> Result<Quote> {
        let result = data["quoteResponse"]["result"]
            .as_array()
            .and_then(|arr| arr.first())
            .ok_or_else(|| DataError::parse("yahoo", "Invalid quote response"))?;

        let bid = result["bid"].as_f64().unwrap_or(0.0);
        let ask = result["ask"].as_f64().unwrap_or(0.0);
        let bid_size = result["bidSize"].as_f64().unwrap_or(0.0);
        let ask_size = result["askSize"].as_f64().unwrap_or(0.0);

        Ok(Quote::new(
            symbol.to_string(),
            "YAHOO".to_string(),
            Utc::now(),
            Price::from_f64(bid),
            Volume::from_f64(bid_size),
            Price::from_f64(ask),
            Volume::from_f64(ask_size),
        ))
    }

    /// Parse Yahoo search response.
    fn parse_search_response(&self, data: &Value) -> Result<Vec<SymbolInfo>> {
        let quotes = data["quotes"]
            .as_array()
            .ok_or_else(|| DataError::parse("yahoo", "Invalid search response"))?;

        let mut results = Vec::new();
        for quote in quotes {
            let symbol = quote["symbol"].as_str().unwrap_or("").to_string();
            if symbol.is_empty() {
                continue;
            }

            let exchange = quote["exchange"].as_str().unwrap_or("YAHOO").to_string();
            let name = quote["longname"]
                .as_str()
                .or(quote["shortname"].as_str())
                .map(|s| s.to_string());

            let asset_class = match quote["quoteType"].as_str() {
                Some("EQUITY") => AssetClass::Equity,
                Some("ETF") => AssetClass::Etf,
                Some("CRYPTOCURRENCY") => AssetClass::Crypto,
                Some("CURRENCY") => AssetClass::Forex,
                Some("FUTURE") => AssetClass::Futures,
                Some("OPTION") => AssetClass::Options,
                _ => AssetClass::Other,
            };

            results.push(SymbolInfo {
                symbol,
                exchange,
                name,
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
}

#[async_trait]
impl DataProvider for YahooProvider {
    fn name(&self) -> &str {
        "yahoo"
    }

    fn capabilities(&self) -> Vec<ProviderCapability> {
        vec![
            ProviderCapability::RestHistorical,
            ProviderCapability::RestRealtime,
            ProviderCapability::Equities,
            ProviderCapability::Etf,
            ProviderCapability::Crypto,
            ProviderCapability::Forex,
        ]
    }

    fn supports_symbol(&self, symbol: &str) -> bool {
        // Yahoo supports most symbols
        !symbol.is_empty() && symbol.len() <= 50
    }

    fn supports_timeframe(&self, timeframe: Timeframe) -> bool {
        Self::timeframe_to_yahoo_interval(timeframe).is_some()
    }

    fn supports_asset_class(&self, asset_class: AssetClass) -> bool {
        matches!(
            asset_class,
            AssetClass::Equity
                | AssetClass::Etf
                | AssetClass::Crypto
                | AssetClass::Forex
                | AssetClass::Futures
                | AssetClass::Options
        )
    }

    async fn health_check(&self) -> crate::providers::ProviderHealth {
        match self.get_quote("AAPL").await {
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
        let interval = Self::timeframe_to_yahoo_interval(timeframe).ok_or_else(|| {
            DataError::unsupported("yahoo", &format!("Timeframe {:?}", timeframe))
        })?;

        let yahoo_range = Self::timeframe_to_yahoo_range(timeframe);

        let url = format!("{}/{}/chart", YAHOO_CHART_URL, symbol);
        let mut params = HashMap::new();
        params.insert("interval", interval.to_string());
        params.insert("range", yahoo_range.to_string());
        if let Some(l) = limit {
            params.insert("limit", l.to_string());
        }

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
                format!("Yahoo API error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;

        let mut bars = self.parse_chart_response(symbol, &data, timeframe)?;

        // Filter by time range
        bars.retain(|b| range.contains(b.timestamp));

        // Apply limit
        if let Some(l) = limit {
            bars.truncate(l);
        }

        Ok(bars)
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        let url = format!("{}/{}", YAHOO_QUOTE_URL, symbol);
        let params = [("symbols", symbol)];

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
                format!("Yahoo quote error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        self.parse_quote_response(symbol, &data)
    }

    async fn get_trades(&self, _symbol: &str, _limit: usize) -> Result<Vec<Tick>> {
        // Yahoo doesn't provide trade-level data via free API
        Err(DataError::unsupported("yahoo", "get_trades"))
    }

    async fn get_order_book(&self, _symbol: &str, _depth: usize) -> Result<OrderBook> {
        // Yahoo doesn't provide order book via free API
        Err(DataError::unsupported("yahoo", "get_order_book"))
    }

    async fn search_symbols(&self, query: &str) -> Result<Vec<SymbolInfo>> {
        let url = YAHOO_SEARCH_URL;
        let params = [("q", query), ("quotesCount", "50"), ("newsCount", "0")];

        let response = self
            .client
            .get(url)
            .query(&params)
            .send()
            .await
            .map_err(DataError::from)?;

        let status = response.status();
        if !status.is_success() {
            return Err(DataError::http(
                status.as_u16(),
                format!("Yahoo search error: {}", status),
            ));
        }

        let data: Value = response.json().await.map_err(DataError::from)?;
        self.parse_search_response(&data)
    }

    async fn get_symbol_info(&self, symbol: &str) -> Result<SymbolInfo> {
        let results = self.search_symbols(symbol).await?;
        results
            .into_iter()
            .find(|s| s.symbol.eq_ignore_ascii_case(symbol))
            .ok_or_else(|| DataError::invalid_symbol("yahoo", symbol, "Symbol not found"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Timeframe;

    #[tokio::test]
    #[ignore = "requires network"]
    async fn test_yahoo_get_bars() {
        let provider = YahooProvider::new(ProviderConfig::default()).unwrap();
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
        assert_eq!(bars[0].symbol, "AAPL");
    }

    #[tokio::test]
    #[ignore = "requires network"]
    async fn test_yahoo_get_quote() {
        let provider = YahooProvider::new(ProviderConfig::default()).unwrap();
        let quote = provider.get_quote("AAPL").await.unwrap();
        assert_eq!(quote.symbol, "AAPL");
        assert!(quote.bid_price.0 > 0);
    }

    #[tokio::test]
    #[ignore = "requires network"]
    async fn test_yahoo_search() {
        let provider = YahooProvider::new(ProviderConfig::default()).unwrap();
        let results = provider.search_symbols("AAPL").await.unwrap();
        assert!(!results.is_empty());
    }

    #[test]
    fn test_timeframe_mapping() {
        assert_eq!(
            YahooProvider::timeframe_to_yahoo_interval(Timeframe::Minute1),
            Some("1m")
        );
        assert_eq!(
            YahooProvider::timeframe_to_yahoo_interval(Timeframe::Day1),
            Some("1d")
        );
        assert_eq!(
            YahooProvider::timeframe_to_yahoo_interval(Timeframe::Week1),
            Some("1wk")
        );
        assert_eq!(
            YahooProvider::timeframe_to_yahoo_interval(Timeframe::Month1),
            Some("1mo")
        );
        assert_eq!(
            YahooProvider::timeframe_to_yahoo_interval(Timeframe::Second1),
            None
        );
    }
}

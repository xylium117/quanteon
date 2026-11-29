//! Data validation for market data.

use chrono::{DateTime, Utc, Duration};
use crate::types::{Bar, Tick, Quote, OrderBook, Timeframe, DataQuality, Price, Volume};
use crate::error::DataError;
use crate::config::ValidationConfig;

/// Validation result.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationResult {
    /// Whether the data passed validation.
    pub valid: bool,
    /// Validation errors.
    pub errors: Vec<String>,
    /// Validation warnings.
    pub warnings: Vec<String>,
}

impl ValidationResult {
    /// Create a successful validation result.
    pub fn success() -> Self {
        Self {
            valid: true,
            errors: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// Create a failed validation result.
    pub fn failure(errors: Vec<String>) -> Self {
        Self {
            valid: false,
            errors,
            warnings: Vec::new(),
        }
    }

    /// Add an error.
    pub fn add_error(&mut self, error: String) {
        self.valid = false;
        self.errors.push(error);
    }

    /// Add a warning.
    pub fn add_warning(&mut self, warning: String) {
        self.warnings.push(warning);
    }

    /// Merge another validation result.
    pub fn merge(&mut self, other: ValidationResult) {
        self.valid = self.valid && other.valid;
        self.errors.extend(other.errors);
        self.warnings.extend(other.warnings);
    }
}

/// Data validator for market data.
pub struct DataValidator {
    config: ValidationConfig,
}

impl DataValidator {
    /// Create a new validator with the given configuration.
    pub fn new(config: ValidationConfig) -> Self {
        Self { config }
    }

    /// Create a validator with default configuration.
    pub fn default() -> Self {
        Self::new(ValidationConfig::default())
    }

    /// Validate a single bar.
    pub fn validate_bar(&self, bar: &Bar, prev_bar: Option<&Bar>) -> ValidationResult {
        let mut result = ValidationResult::success();

        if !self.config.enabled {
            return result;
        }

        // OHLC validation
        if self.config.check_ohlc {
            self.validate_ohlc(bar, &mut result);
        }

        // Volume validation
        if let Some(min_vol) = self.config.min_volume {
            if bar.volume.to_f64() < min_vol {
                result.add_warning(format!(
                    "Volume {:.8} below minimum {:.8}",
                    bar.volume.to_f64(),
                    min_vol
                ));
            }
        }

        // Price change validation
        if let Some(prev) = prev_bar {
            self.validate_price_change(bar, prev, &mut result);
        }

        // Gap detection
        if self.config.check_gaps {
            if let Some(prev) = prev_bar {
                self.validate_gap(bar, prev, &mut result);
            }
        }

        // Outlier detection
        if self.config.check_outliers {
            if let Some(prev) = prev_bar {
                self.validate_outliers(bar, prev, &mut result);
            }
        }

        result
    }

    /// Validate a batch of bars.
    pub fn validate_bars(&self, bars: &[Bar]) -> (Vec<Bar>, ValidationResult) {
        let mut result = ValidationResult::success();
        let mut valid_bars = Vec::new();

        if bars.is_empty() {
            return (valid_bars, result);
        }

        let mut prev_bar: Option<&Bar> = None;

        for bar in bars {
            let bar_result = self.validate_bar(bar, prev_bar);
            result.merge(bar_result);

            if result.valid || result.errors.is_empty() {
                // Only add if no hard errors (warnings are OK)
                let has_errors = result.errors.iter().any(|e| !e.starts_with("WARNING"));
                if !has_errors {
                    valid_bars.push(bar.clone());
                }
            }

            prev_bar = Some(bar);
        }

        (valid_bars, result)
    }

    /// Validate a tick.
    pub fn validate_tick(&self, tick: &Tick, prev_tick: Option<&Tick>) -> ValidationResult {
        let mut result = ValidationResult::success();

        if !self.config.enabled {
            return result;
        }

        // Basic price/volume validation
        if tick.price.0 <= 0 {
            result.add_error("Tick price must be positive".to_string());
        }

        if tick.volume.0 < 0 {
            result.add_error("Tick volume cannot be negative".to_string());
        }

        // Price change validation
        if let Some(prev) = prev_tick {
            let change_ratio = ((tick.price.0 as f64 - prev.price.0 as f64) / prev.price.0 as f64).abs();
            if change_ratio > self.config.max_price_change {
                result.add_warning(format!(
                    "Large price change detected: {:.2}% (max: {:.2}%)",
                    change_ratio * 100.0,
                    self.config.max_price_change * 100.0
                ));
            }
        }

        result
    }

    /// Validate a quote.
    pub fn validate_quote(&self, quote: &Quote) -> ValidationResult {
        let mut result = ValidationResult::success();

        if !self.config.enabled {
            return result;
        }

        // Bid/ask validation
        if quote.bid_price.0 <= 0 {
            result.add_error("Bid price must be positive".to_string());
        }

        if quote.ask_price.0 <= 0 {
            result.add_error("Ask price must be positive".to_string());
        }

        if quote.ask_price <= quote.bid_price {
            result.add_error("Ask price must be greater than bid price".to_string());
        }

        if quote.bid_volume.0 < 0 || quote.ask_volume.0 < 0 {
            result.add_error("Quote volumes cannot be negative".to_string());
        }

        // Spread validation
        let spread_bps = quote.spread_bps();
        if spread_bps > 1000.0 { // 10% spread
            result.add_warning(format!("Wide spread detected: {:.2} bps", spread_bps));
        }

        result
    }

    /// Validate an order book.
    pub fn validate_order_book(&self, book: &OrderBook) -> ValidationResult {
        let mut result = ValidationResult::success();

        if !self.config.enabled {
            return result;
        }

        // Validate bid levels (should be descending)
        for i in 1..book.bids.len() {
            if book.bids[i].price >= book.bids[i - 1].price {
                result.add_error(format!(
                    "Bid levels not sorted descending at index {}",
                    i
                ));
            }
            if book.bids[i].volume.0 < 0 {
                result.add_error(format!("Negative volume at bid level {}", i));
            }
        }

        // Validate ask levels (should be ascending)
        for i in 1..book.asks.len() {
            if book.asks[i].price <= book.asks[i - 1].price {
                result.add_error(format!(
                    "Ask levels not sorted ascending at index {}",
                    i
                ));
            }
            if book.asks[i].volume.0 < 0 {
                result.add_error(format!("Negative volume at ask level {}", i));
            }
        }

        // Cross check
        if let (Some(best_bid), Some(best_ask)) = (book.best_bid(), book.best_ask()) {
            if best_ask <= best_bid {
                result.add_error("Crossed market: best ask <= best bid".to_string());
            }
        }

        result
    }

    /// Check for gaps in a time series.
    pub fn detect_gaps(&self, bars: &[Bar], timeframe: Timeframe) -> Vec<GapInfo> {
        let mut gaps = Vec::new();

        if bars.len() < 2 {
            return gaps;
        }

        let expected_interval = timeframe.as_seconds().unwrap_or(60) as i64;
        let max_gap = (expected_interval as f64 * self.config.max_gap_multiplier) as i64;

        for i in 1..bars.len() {
            let diff = (bars[i].timestamp - bars[i - 1].timestamp).num_seconds();
            if diff > max_gap {
                gaps.push(GapInfo {
                    start: bars[i - 1].timestamp,
                    end: bars[i].timestamp,
                    expected_interval_secs: expected_interval,
                    actual_interval_secs: diff,
                    missing_bars: (diff / expected_interval).saturating_sub(1) as u64,
                });
            }
        }

        gaps
    }

    /// Calculate data quality metrics.
    pub fn calculate_quality(&self, bars: &[Bar], timeframe: Timeframe) -> DataQuality {
        let mut quality = DataQuality::default();
        quality.total_records = bars.len() as u64;

        if bars.is_empty() {
            quality.calculate_score();
            return quality;
        }

        quality.first_timestamp = Some(bars.first().unwrap().timestamp);
        quality.last_timestamp = Some(bars.last().unwrap().timestamp);

        let mut valid_count = 0;
        let mut invalid_count = 0;
        let mut prev_timestamp: Option<DateTime<Utc>> = None;

        for (i, bar) in bars.iter().enumerate() {
            // Check OHLC validity
            let ohlc_valid = bar.high >= bar.open
                && bar.high >= bar.close
                && bar.low <= bar.open
                && bar.low <= bar.close;

            // Check volume
            let volume_valid = bar.volume.0 >= 0;

            // Check timestamp ordering
            let time_valid = prev_timestamp.map_or(true, |prev| bar.timestamp > prev);

            if ohlc_valid && volume_valid && time_valid {
                valid_count += 1;
            } else {
                invalid_count += 1;
                if !ohlc_valid {
                    // Could add more detailed tracking here
                }
                if !time_valid {
                    quality.out_of_order_records += 1;
                }
            }

            // Check for gaps
            if let Some(prev) = prev_timestamp {
                let expected_interval = timeframe.as_seconds().unwrap_or(60) as i64;
                let max_gap = (expected_interval as f64 * self.config.max_gap_multiplier) as i64;
                let diff = (bar.timestamp - prev).num_seconds();
                if diff > max_gap {
                    quality.missing_records += (diff / expected_interval).saturating_sub(1) as u64;
                }
            }

            prev_timestamp = Some(bar.timestamp);
        }

        // Check for duplicates (same timestamp)
        let mut seen_timestamps = std::collections::HashSet::new();
        for bar in bars {
            if !seen_timestamps.insert(bar.timestamp) {
                quality.duplicate_records += 1;
            }
        }

        quality.valid_records = valid_count;
        quality.invalid_records = invalid_count;
        quality.calculate_score();

        quality
    }

    // Private validation methods

    fn validate_ohlc(&self, bar: &Bar, result: &mut ValidationResult) {
        if bar.high < bar.open {
            result.add_error(format!(
                "High ({}) < Open ({})",
                bar.high, bar.open
            ));
        }
        if bar.high < bar.close {
            result.add_error(format!(
                "High ({}) < Close ({})",
                bar.high, bar.close
            ));
        }
        if bar.low > bar.open {
            result.add_error(format!(
                "Low ({}) > Open ({})",
                bar.low, bar.open
            ));
        }
        if bar.low > bar.close {
            result.add_error(format!(
                "Low ({}) > Close ({})",
                bar.low, bar.close
            ));
        }
    }

    fn validate_price_change(&self, bar: &Bar, prev: &Bar, result: &mut ValidationResult) {
        let prev_close = prev.close.to_f64();
        let curr_open = bar.open.to_f64();
        let curr_close = bar.close.to_f64();

        if prev_close > 0.0 {
            let open_change = ((curr_open - prev_close) / prev_close).abs();
            let close_change = ((curr_close - prev_close) / prev_close).abs();

            if open_change > self.config.max_price_change {
                result.add_warning(format!(
                    "Large open price change: {:.2}% (prev_close: {}, open: {})",
                    open_change * 100.0,
                    prev_close,
                    curr_open
                ));
            }

            if close_change > self.config.max_price_change {
                result.add_warning(format!(
                    "Large close price change: {:.2}% (prev_close: {}, close: {})",
                    close_change * 100.0,
                    prev_close,
                    curr_close
                ));
            }
        }
    }

    fn validate_gap(&self, bar: &Bar, prev: &Bar, result: &mut ValidationResult) {
        let expected_interval = bar.timeframe.as_seconds().unwrap_or(60) as i64;
        let max_gap = (expected_interval as f64 * self.config.max_gap_multiplier) as i64;
        let diff = (bar.timestamp - prev.timestamp).num_seconds();

        if diff > max_gap {
            result.add_warning(format!(
                "Time gap detected: {}s (expected ~{}s, max allowed: {}s)",
                diff, expected_interval, max_gap
            ));
        }
    }

    fn validate_outliers(&self, bar: &Bar, prev: &Bar, result: &mut ValidationResult) {
        // Simple outlier detection using price deviation from previous close
        let prev_close = prev.close.to_f64();
        let curr_high = bar.high.to_f64();
        let curr_low = bar.low.to_f64();

        if prev_close > 0.0 {
            let high_dev = ((curr_high - prev_close) / prev_close).abs();
            let low_dev = ((curr_low - prev_close) / prev_close).abs();

            if high_dev > self.config.outlier_threshold / 100.0 {
                result.add_warning(format!(
                    "Potential outlier: High deviates {:.2}% from prev close",
                    high_dev * 100.0
                ));
            }

            if low_dev > self.config.outlier_threshold / 100.0 {
                result.add_warning(format!(
                    "Potential outlier: Low deviates {:.2}% from prev close",
                    low_dev * 100.0
                ));
            }
        }
    }
}

/// Information about a detected gap.
#[derive(Debug, Clone, PartialEq)]
pub struct GapInfo {
    /// Gap start timestamp.
    pub start: DateTime<Utc>,
    /// Gap end timestamp.
    pub end: DateTime<Utc>,
    /// Expected interval in seconds.
    pub expected_interval_secs: i64,
    /// Actual interval in seconds.
    pub actual_interval_secs: i64,
    /// Estimated number of missing bars.
    pub missing_bars: u64,
}

impl GapInfo {
    /// Get gap duration.
    pub fn duration(&self) -> Duration {
        self.end - self.start
    }

    /// Get gap severity (0.0 - 1.0).
    pub fn severity(&self) -> f64 {
        if self.expected_interval_secs == 0 {
            return 0.0;
        }
        (self.actual_interval_secs as f64 / self.expected_interval_secs as f64).min(10.0) / 10.0
    }
}

/// Validate symbol format for a provider.
pub fn validate_symbol(provider: &str, symbol: &str) -> Result<(), DataError> {
    if symbol.is_empty() {
        return Err(DataError::validation("Symbol cannot be empty"));
    }

    match provider {
        "yahoo" => {
            // Yahoo allows: AAPL, AAPL.US, BTC-USD, etc.
            if symbol.len() > 20 {
                return Err(DataError::invalid_symbol(provider, symbol, "Symbol too long"));
            }
        }
        "alpha_vantage" => {
            // Alpha Vantage: AAPL, IBM, etc.
            if symbol.len() > 10 {
                return Err(DataError::invalid_symbol(provider, symbol, "Symbol too long"));
            }
        }
        "polygon" => {
            // Polygon: AAPL, C:EURUSD, X:BTCUSD, etc.
            if symbol.len() > 20 {
                return Err(DataError::invalid_symbol(provider, symbol, "Symbol too long"));
            }
        }
        "binance" => {
            // Binance: BTCUSDT, ETHUSDT, etc. (uppercase, no separator)
            if !symbol.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err(DataError::invalid_symbol(provider, symbol, "Symbol must be alphanumeric"));
            }
            if symbol.len() > 20 {
                return Err(DataError::invalid_symbol(provider, symbol, "Symbol too long"));
            }
        }
        "coinbase" => {
            // Coinbase: BTC-USD, ETH-USD, etc.
            if !symbol.contains('-') {
                return Err(DataError::invalid_symbol(provider, symbol, "Symbol must contain '-' separator"));
            }
        }
        "twelve_data" => {
            // Twelve Data: AAPL, EUR/USD, BTC/USD, etc.
            if symbol.len() > 20 {
                return Err(DataError::invalid_symbol(provider, symbol, "Symbol too long"));
            }
        }
        "ibkr" => {
            // IBKR uses contract details, symbol validation is more complex
            if symbol.len() > 30 {
                return Err(DataError::invalid_symbol(provider, symbol, "Symbol too long"));
            }
        }
        _ => {
            // Generic validation
            if symbol.len() > 50 {
                return Err(DataError::invalid_symbol(provider, symbol, "Symbol too long"));
            }
        }
    }

    Ok(())
}

/// Validate timeframe is supported by provider.
pub fn validate_timeframe(provider: &str, timeframe: Timeframe) -> Result<(), DataError> {
    let supported = match provider {
        "yahoo" => matches!(
            timeframe,
            Timeframe::Minute1
                | Timeframe::Minute2
                | Timeframe::Minute5
                | Timeframe::Minute15
                | Timeframe::Minute30
                | Timeframe::Hour1
                | Timeframe::Day1
                | Timeframe::Week1
                | Timeframe::Month1
        ),
        "alpha_vantage" => matches!(
            timeframe,
            Timeframe::Minute1
                | Timeframe::Minute5
                | Timeframe::Minute15
                | Timeframe::Minute30
                | Timeframe::Hour1
                | Timeframe::Day1
                | Timeframe::Week1
                | Timeframe::Month1
        ),
        "polygon" => matches!(
            timeframe,
            Timeframe::Second1
                | Timeframe::Minute1
                | Timeframe::Minute5
                | Timeframe::Minute15
                | Timeframe::Hour1
                | Timeframe::Day1
        ),
        "binance" => matches!(
            timeframe,
            Timeframe::Second1
                | Timeframe::Minute1
                | Timeframe::Minute3
                | Timeframe::Minute5
                | Timeframe::Minute15
                | Timeframe::Minute30
                | Timeframe::Hour1
                | Timeframe::Hour2
                | Timeframe::Hour4
                | Timeframe::Hour6
                | Timeframe::Hour8
                | Timeframe::Hour12
                | Timeframe::Day1
                | Timeframe::Week1
                | Timeframe::Month1
        ),
        "coinbase" => matches!(
            timeframe,
            Timeframe::Minute1
                | Timeframe::Minute5
                | Timeframe::Minute15
                | Timeframe::Hour1
                | Timeframe::Hour6
                | Timeframe::Day1
        ),
        "twelve_data" => matches!(
            timeframe,
            Timeframe::Minute1
                | Timeframe::Minute5
                | Timeframe::Minute15
                | Timeframe::Minute30
                | Timeframe::Hour1
                | Timeframe::Day1
        ),
        "ibkr" => {
            // IBKR supports many timeframes via bar data requests
            true
        }
        "mock" => true,
        _ => true,
    };

    if !supported {
        return Err(DataError::unsupported(provider, format!("timeframe {}", timeframe)));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn test_validator_creation() {
        let validator = DataValidator::default();
        assert!(validator.config.enabled);
    }

    #[test]
    fn test_validate_valid_bar() {
        let validator = DataValidator::default();
        let bar = Bar::new(
            "AAPL".to_string(),
            "NASDAQ".to_string(),
            Timeframe::Minute1,
            Utc::now(),
            Price::from_f64(100.0),
            Price::from_f64(105.0),
            Price::from_f64(95.0),
            Price::from_f64(102.0),
            Volume::from_f64(1000.0),
        );
        let result = validator.validate_bar(&bar, None);
        assert!(result.valid);
    }

    #[test]
    fn test_validate_invalid_ohlc() {
        let validator = DataValidator::default();
        let bar = Bar::new(
            "AAPL".to_string(),
            "NASDAQ".to_string(),
            Timeframe::Minute1,
            Utc::now(),
            Price::from_f64(100.0),
            Price::from_f64(95.0), // High < Open
            Price::from_f64(95.0),
            Price::from_f64(102.0),
            Volume::from_f64(1000.0),
        );
        let result = validator.validate_bar(&bar, None);
        assert!(!result.valid);
        assert!(result.errors.iter().any(|e| e.contains("High") && e.contains("Open")));
    }

    #[test]
    fn test_validate_quote() {
        let validator = DataValidator::default();
        let quote = Quote::new(
            "AAPL".to_string(),
            "NASDAQ".to_string(),
            Utc::now(),
            Price::from_f64(100.0),
            Volume::from_f64(100.0),
            Price::from_f64(100.05),
            Volume::from_f64(100.0),
        );
        let result = validator.validate_quote(&quote);
        assert!(result.valid);
    }

    #[test]
    fn test_validate_crossed_quote() {
        let validator = DataValidator::default();
        let quote = Quote::new(
            "AAPL".to_string(),
            "NASDAQ".to_string(),
            Utc::now(),
            Price::from_f64(100.05),
            Volume::from_f64(100.0),
            Price::from_f64(100.0), // Ask < Bid
            Volume::from_f64(100.0),
        );
        let result = validator.validate_quote(&quote);
        assert!(!result.valid);
        assert!(result.errors.iter().any(|e| e.contains("greater than bid")));
    }

    #[test]
    fn test_detect_gaps() {
        let validator = DataValidator::default();
        let now = Utc::now();
        let bars = vec![
            Bar::new("AAPL".to_string(), "NASDAQ".to_string(), Timeframe::Minute1, now, Price::from_f64(100.0), Price::from_f64(101.0), Price::from_f64(99.0), Price::from_f64(100.5), Volume::from_f64(1000.0)),
            Bar::new("AAPL".to_string(), "NASDAQ".to_string(), Timeframe::Minute1, now + chrono::Duration::minutes(5), Price::from_f64(100.5), Price::from_f64(101.5), Price::from_f64(100.0), Price::from_f64(101.0), Volume::from_f64(1000.0)), // 5 min gap
        ];
        let gaps = validator.detect_gaps(&bars, Timeframe::Minute1);
        assert_eq!(gaps.len(), 1);
        assert_eq!(gaps[0].missing_bars, 3); // 5 min gap - 1 expected = 4 missing, but we count between
    }

    #[test]
    fn test_validate_symbol() {
        assert!(validate_symbol("yahoo", "AAPL").is_ok());
        assert!(validate_symbol("yahoo", "BTC-USD").is_ok());
        assert!(validate_symbol("binance", "BTCUSDT").is_ok());
        assert!(validate_symbol("coinbase", "BTC-USD").is_ok());
        assert!(validate_symbol("coinbase", "BTCUSD").is_err());
        assert!(validate_symbol("yahoo", "").is_err());
    }

    #[test]
    fn test_validate_timeframe() {
        assert!(validate_timeframe("yahoo", Timeframe::Day1).is_ok());
        assert!(validate_timeframe("yahoo", Timeframe::Second1).is_err());
        assert!(validate_timeframe("polygon", Timeframe::Second1).is_ok());
        assert!(validate_timeframe("binance", Timeframe::Month1).is_ok());
    }

    #[test]
    fn test_gap_severity() {
        let gap = GapInfo {
            start: Utc::now(),
            end: Utc::now() + chrono::Duration::seconds(300),
            expected_interval_secs: 60,
            actual_interval_secs: 300,
            missing_bars: 4,
        };
        assert!((gap.severity() - 0.5).abs() < 0.01);
    }
}
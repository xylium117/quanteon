//! Data validation for market data.

use chrono::Duration;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::error::{DataError, Result};
use crate::types::{Bar, DataQuality, TimeRange, Timeframe};

/// Configuration for data validation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationConfig {
    /// Enable OHLC consistency checks.
    pub check_ohlc: bool,
    /// Enable gap detection.
    pub check_gaps: bool,
    /// Enable outlier detection.
    pub check_outliers: bool,
    /// Enable duplicate detection.
    pub check_duplicates: bool,
    /// Enable timestamp ordering checks.
    pub check_ordering: bool,
    /// Maximum allowed gap as multiple of timeframe (e.g., 2.0 = 2x timeframe).
    pub max_gap_multiplier: f64,
    /// Outlier detection method.
    pub outlier_method: OutlierMethod,
    /// IQR multiplier for outlier detection (default 1.5).
    pub iqr_multiplier: f64,
    /// Z-score threshold for outlier detection (default 3.0).
    pub zscore_threshold: f64,
    /// Minimum data quality score to accept (0.0 - 1.0).
    pub min_quality_score: f64,
}

impl Default for ValidationConfig {
    fn default() -> Self {
        Self {
            check_ohlc: true,
            check_gaps: true,
            check_outliers: true,
            check_duplicates: true,
            check_ordering: true,
            max_gap_multiplier: 2.0,
            outlier_method: OutlierMethod::IQR,
            iqr_multiplier: 1.5,
            zscore_threshold: 3.0,
            min_quality_score: 0.95,
        }
    }
}

/// Outlier detection method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutlierMethod {
    /// Interquartile range method.
    IQR,
    /// Z-score method.
    ZScore,
    /// Modified Z-score (using median/MAD).
    ModifiedZScore,
}

/// Data validator for market data.
pub struct DataValidator {
    config: ValidationConfig,
}

impl DataValidator {
    /// Create a new validator with default config.
    pub fn new() -> Self {
        Self {
            config: ValidationConfig::default(),
        }
    }

    /// Create a new validator with custom config.
    pub fn with_config(config: ValidationConfig) -> Self {
        Self { config }
    }

    /// Validate a slice of bars.
    pub fn validate_bars(
        &self,
        bars: &[Bar],
        symbol: &str,
        timeframe: Timeframe,
    ) -> Result<DataQuality> {
        let mut quality = DataQuality {
            total_records: bars.len() as u64,
            ..Default::default()
        };

        if bars.is_empty() {
            quality.calculate_score();
            return Ok(quality);
        }

        // Track invalid indices to avoid double counting
        let mut invalid_indices = std::collections::HashSet::new();

        // Check duplicates FIRST (before ordering) because a duplicate at the end
        // will have an earlier timestamp than the previous bar, triggering false
        // out-of-order detection.
        if self.config.check_duplicates {
            self.check_duplicates(bars, &mut quality, &mut invalid_indices)?;
        }

        // Check ordering
        if self.config.check_ordering {
            self.check_ordering(bars, &mut quality, &mut invalid_indices)?;
        }

        // Check OHLC consistency
        if self.config.check_ohlc {
            self.check_ohlc(bars, &mut quality, &mut invalid_indices)?;
        }

        // Check gaps
        if self.config.check_gaps {
            self.check_gaps(bars, timeframe, &mut quality, &mut invalid_indices)?;
        }

        // Check outliers
        if self.config.check_outliers {
            self.check_outliers(bars, &mut quality, &mut invalid_indices)?;
        }

        // Set valid records = total - invalid
        quality.valid_records = quality
            .total_records
            .saturating_sub(quality.invalid_records);

        // Set timestamps
        quality.first_timestamp = Some(bars.first().unwrap().timestamp);
        quality.last_timestamp = Some(bars.last().unwrap().timestamp);

        quality.calculate_score();

        if !quality.is_acceptable(self.config.min_quality_score) {
            return Err(DataError::ValidationError(format!(
                "Data quality {:.2}% below threshold {:.2}% for {}",
                quality.quality_score * 100.0,
                self.config.min_quality_score * 100.0,
                symbol
            )));
        }

        Ok(quality)
    }

    /// Validate a slice of ticks.
    pub fn validate_ticks(
        &self,
        ticks: &[crate::types::Tick],
        symbol: &str,
    ) -> Result<DataQuality> {
        let mut quality = DataQuality {
            total_records: ticks.len() as u64,
            ..Default::default()
        };

        if ticks.is_empty() {
            quality.calculate_score();
            return Ok(quality);
        }

        if self.config.check_ordering {
            self.check_tick_ordering(ticks, &mut quality)?;
        }

        if self.config.check_duplicates {
            self.check_tick_duplicates(ticks, &mut quality)?;
        }

        if self.config.check_outliers {
            self.check_tick_outliers(ticks, &mut quality)?;
        }

        quality.first_timestamp = Some(ticks.first().unwrap().timestamp);
        quality.last_timestamp = Some(ticks.last().unwrap().timestamp);

        quality.calculate_score();

        if !quality.is_acceptable(self.config.min_quality_score) {
            return Err(DataError::ValidationError(format!(
                "Tick data quality {:.2}% below threshold {:.2}% for {}",
                quality.quality_score * 100.0,
                self.config.min_quality_score * 100.0,
                symbol
            )));
        }

        Ok(quality)
    }

    /// Validate quotes.
    pub fn validate_quotes(
        &self,
        quotes: &[crate::types::Quote],
        _symbol: &str,
    ) -> Result<DataQuality> {
        let mut quality = DataQuality {
            total_records: quotes.len() as u64,
            ..Default::default()
        };

        if quotes.is_empty() {
            quality.calculate_score();
            return Ok(quality);
        }

        if self.config.check_ordering {
            self.check_quote_ordering(quotes, &mut quality)?;
        }

        if self.config.check_duplicates {
            self.check_quote_duplicates(quotes, &mut quality)?;
        }

        // Validate bid/ask spread
        for quote in quotes {
            if quote.ask_price <= quote.bid_price {
                quality.invalid_records += 1;
            } else {
                quality.valid_records += 1;
            }
        }

        quality.first_timestamp = Some(quotes.first().unwrap().timestamp);
        quality.last_timestamp = Some(quotes.last().unwrap().timestamp);

        quality.calculate_score();
        Ok(quality)
    }

    /// Filter valid bars from a slice.
    pub fn filter_valid_bars(&self, bars: &[Bar]) -> Vec<Bar> {
        bars.iter()
            .filter(|b| self.is_valid_bar(b))
            .cloned()
            .collect()
    }

    /// Check if a single bar is valid.
    pub fn is_valid_bar(&self, bar: &Bar) -> bool {
        if self.config.check_ohlc && !bar.is_valid() {
            return false;
        }
        if bar.volume.0 < 0 {
            return false;
        }
        true
    }

    // Private validation methods

    fn check_ordering(
        &self,
        bars: &[Bar],
        quality: &mut DataQuality,
        invalid_indices: &mut std::collections::HashSet<usize>,
    ) -> Result<()> {
        for i in 1..bars.len() {
            if bars[i].timestamp <= bars[i - 1].timestamp
                && invalid_indices.insert(i) {
                    quality.out_of_order_records += 1;
                    quality.invalid_records += 1;
                }
        }
        Ok(())
    }

    fn check_tick_ordering(
        &self,
        ticks: &[crate::types::Tick],
        quality: &mut DataQuality,
    ) -> Result<()> {
        for i in 1..ticks.len() {
            if ticks[i].timestamp <= ticks[i - 1].timestamp {
                quality.out_of_order_records += 1;
                quality.invalid_records += 1;
            } else {
                quality.valid_records += 1;
            }
        }
        if ticks.len() == 1 {
            quality.valid_records = 1;
        }
        Ok(())
    }

    fn check_quote_ordering(
        &self,
        quotes: &[crate::types::Quote],
        quality: &mut DataQuality,
    ) -> Result<()> {
        for i in 1..quotes.len() {
            if quotes[i].timestamp <= quotes[i - 1].timestamp {
                quality.out_of_order_records += 1;
                quality.invalid_records += 1;
            } else {
                quality.valid_records += 1;
            }
        }
        if quotes.len() == 1 {
            quality.valid_records = 1;
        }
        Ok(())
    }

    fn check_duplicates(
        &self,
        bars: &[Bar],
        quality: &mut DataQuality,
        invalid_indices: &mut std::collections::HashSet<usize>,
    ) -> Result<()> {
        let mut seen = HashMap::new();
        for (i, bar) in bars.iter().enumerate() {
            let key = (bar.timestamp, bar.symbol.clone());
            if let std::collections::hash_map::Entry::Vacant(e) = seen.entry(key) {
                e.insert(true);
            } else {
                if invalid_indices.insert(i) {
                    quality.duplicate_records += 1;
                    quality.invalid_records += 1;
                }
            }
        }
        Ok(())
    }

    fn check_tick_duplicates(
        &self,
        ticks: &[crate::types::Tick],
        quality: &mut DataQuality,
    ) -> Result<()> {
        let mut seen = HashMap::new();
        for tick in ticks {
            let key = (tick.timestamp, tick.price, tick.volume);
            if let std::collections::hash_map::Entry::Vacant(e) = seen.entry(key) {
                e.insert(true);
            } else {
                quality.duplicate_records += 1;
                quality.invalid_records += 1;
            }
        }
        Ok(())
    }

    fn check_quote_duplicates(
        &self,
        quotes: &[crate::types::Quote],
        quality: &mut DataQuality,
    ) -> Result<()> {
        let mut seen = HashMap::new();
        for quote in quotes {
            let key = (quote.timestamp, quote.bid_price, quote.ask_price);
            if let std::collections::hash_map::Entry::Vacant(e) = seen.entry(key) {
                e.insert(true);
            } else {
                quality.duplicate_records += 1;
                quality.invalid_records += 1;
            }
        }
        Ok(())
    }

    fn check_ohlc(
        &self,
        bars: &[Bar],
        quality: &mut DataQuality,
        invalid_indices: &mut std::collections::HashSet<usize>,
    ) -> Result<()> {
        for (i, bar) in bars.iter().enumerate() {
            if !bar.is_valid()
                && invalid_indices.insert(i) {
                    quality.invalid_records += 1;
                }
        }
        Ok(())
    }

    fn check_gaps(
        &self,
        bars: &[Bar],
        timeframe: Timeframe,
        quality: &mut DataQuality,
        invalid_indices: &mut std::collections::HashSet<usize>,
    ) -> Result<()> {
        let expected_interval = match timeframe.as_seconds() {
            Some(s) => Duration::seconds(s as i64),
            None => return Ok(()), // Tick data has no fixed interval
        };

        let max_gap = Duration::seconds(
            (expected_interval.num_seconds() as f64 * self.config.max_gap_multiplier) as i64,
        );

        for i in 1..bars.len() {
            let gap = bars[i].timestamp - bars[i - 1].timestamp;
            if gap > max_gap
                && invalid_indices.insert(i) {
                    quality.missing_records += 1;
                    quality.invalid_records += 1;
                }
        }
        Ok(())
    }

    fn check_outliers(
        &self,
        bars: &[Bar],
        quality: &mut DataQuality,
        invalid_indices: &mut std::collections::HashSet<usize>,
    ) -> Result<()> {
        let prices: Vec<f64> = bars.iter().map(|b| b.close.to_f64()).collect();
        if prices.len() < 4 {
            return Ok(());
        }

        let outliers = match self.config.outlier_method {
            OutlierMethod::IQR => detect_outliers_iqr(&prices, self.config.iqr_multiplier),
            OutlierMethod::ZScore => detect_outliers_zscore(&prices, self.config.zscore_threshold),
            OutlierMethod::ModifiedZScore => {
                detect_outliers_modified_zscore(&prices, self.config.zscore_threshold)
            }
        };

        for (i, &is_outlier) in outliers.iter().enumerate() {
            if is_outlier
                && invalid_indices.insert(i) {
                    quality.invalid_records += 1;
                }
        }
        Ok(())
    }

    fn check_tick_outliers(
        &self,
        ticks: &[crate::types::Tick],
        quality: &mut DataQuality,
    ) -> Result<()> {
        let prices: Vec<f64> = ticks.iter().map(|t| t.price.to_f64()).collect();
        if prices.len() < 4 {
            quality.valid_records += prices.len() as u64;
            return Ok(());
        }

        let outliers = match self.config.outlier_method {
            OutlierMethod::IQR => detect_outliers_iqr(&prices, self.config.iqr_multiplier),
            OutlierMethod::ZScore => detect_outliers_zscore(&prices, self.config.zscore_threshold),
            OutlierMethod::ModifiedZScore => {
                detect_outliers_modified_zscore(&prices, self.config.zscore_threshold)
            }
        };

        for &is_outlier in outliers.iter() {
            if is_outlier {
                quality.invalid_records += 1;
            } else {
                quality.valid_records += 1;
            }
        }
        Ok(())
    }
}

impl Default for DataValidator {
    fn default() -> Self {
        Self::new()
    }
}

/// Detect outliers using IQR method.
fn detect_outliers_iqr(values: &[f64], multiplier: f64) -> Vec<bool> {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let n = sorted.len();
    let q1_idx = n / 4;
    let q3_idx = 3 * n / 4;

    let q1 = sorted[q1_idx];
    let q3 = sorted[q3_idx];
    let iqr = q3 - q1;

    let lower_bound = q1 - multiplier * iqr;
    let upper_bound = q3 + multiplier * iqr;

    values
        .iter()
        .map(|&v| v < lower_bound || v > upper_bound)
        .collect()
}

/// Detect outliers using Z-score method.
fn detect_outliers_zscore(values: &[f64], threshold: f64) -> Vec<bool> {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let variance = values.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64;
    let std_dev = variance.sqrt();

    if std_dev == 0.0 {
        return vec![false; values.len()];
    }

    values
        .iter()
        .map(|&v| ((v - mean) / std_dev).abs() > threshold)
        .collect()
}

/// Detect outliers using Modified Z-score (median/MAD).
fn detect_outliers_modified_zscore(values: &[f64], threshold: f64) -> Vec<bool> {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let median = if sorted.len().is_multiple_of(2) {
        (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
    } else {
        sorted[sorted.len() / 2]
    };

    let deviations: Vec<f64> = values.iter().map(|&v| (v - median).abs()).collect();
    let mut sorted_dev = deviations.clone();
    sorted_dev.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let mad = if sorted_dev.len().is_multiple_of(2) {
        (sorted_dev[sorted_dev.len() / 2 - 1] + sorted_dev[sorted_dev.len() / 2]) / 2.0
    } else {
        sorted_dev[sorted_dev.len() / 2]
    };

    if mad == 0.0 {
        return vec![false; values.len()];
    }

    // 0.6745 is the constant for normal distribution
    values
        .iter()
        .map(|&v| 0.6745 * (v - median).abs() / mad > threshold)
        .collect()
}

/// Validate time range consistency.
pub fn validate_time_range(range: &TimeRange) -> Result<()> {
    if range.start >= range.end {
        return Err(DataError::InvalidTimeRange(
            "Start time must be before end time".to_string(),
        ));
    }
    Ok(())
}

/// Validate symbol format for a provider.
pub fn validate_symbol(symbol: &str, provider: &str) -> Result<()> {
    if symbol.is_empty() {
        return Err(DataError::invalid_symbol(
            provider,
            symbol,
            "Symbol cannot be empty",
        ));
    }

    // Basic validation - providers may have stricter rules
    if symbol.len() > 50 {
        return Err(DataError::invalid_symbol(
            provider,
            symbol,
            "Symbol too long",
        ));
    }

    // Check for valid characters (alphanumeric, dots, dashes, colons for crypto pairs)
    if !symbol
        .chars()
        .all(|c| c.is_alphanumeric() || c == '.' || c == '-' || c == '/' || c == ':')
    {
        return Err(DataError::invalid_symbol(
            provider,
            symbol,
            "Symbol contains invalid characters",
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Bar, Price, Timeframe, Volume};
    use chrono::{Duration, Utc};

    fn create_test_bars(count: usize, base_price: f64) -> Vec<Bar> {
        let mut bars = Vec::with_capacity(count);
        let mut timestamp = Utc::now() - Duration::minutes(count as i64);
        let mut price = base_price;

        for i in 0..count {
            let open = Price::from_f64(price);
            let high = Price::from_f64(price + 1.0);
            let low = Price::from_f64(price - 1.0);
            let close = Price::from_f64(price + 0.5);
            let volume = Volume::from_f64(1000.0 + i as f64 * 100.0);

            bars.push(Bar::new(
                "AAPL".to_string(),
                "NASDAQ".to_string(),
                Timeframe::Minute1,
                timestamp,
                open,
                high,
                low,
                close,
                volume,
            ));

            timestamp += Duration::minutes(1);
            price += 0.1;
        }
        bars
    }

    #[test]
    fn test_validator_basic() {
        let validator = DataValidator::new();
        let bars = create_test_bars(10, 100.0);
        let quality = validator
            .validate_bars(&bars, "AAPL", Timeframe::Minute1)
            .unwrap();
        assert_eq!(quality.total_records, 10);
        assert_eq!(quality.valid_records, 10);
        assert_eq!(quality.invalid_records, 0);
        assert!(quality.quality_score > 0.99);
    }

    #[test]
    fn test_validator_invalid_ohlc() {
        let validator = DataValidator::with_config(ValidationConfig {
            min_quality_score: 0.5, // Lower threshold for test
            ..Default::default()
        });
        let mut bars = create_test_bars(5, 100.0);
        // Make one bar invalid: high < open
        bars[2] = Bar::new(
            "AAPL".to_string(),
            "NASDAQ".to_string(),
            Timeframe::Minute1,
            bars[2].timestamp,
            Price::from_f64(100.0),
            Price::from_f64(95.0), // Invalid: high < open
            Price::from_f64(95.0),
            Price::from_f64(102.0),
            Volume::from_f64(1000.0),
        );

        let quality = validator
            .validate_bars(&bars, "AAPL", Timeframe::Minute1)
            .unwrap();
        assert_eq!(quality.total_records, 5);
        assert_eq!(quality.invalid_records, 1);
        assert_eq!(quality.valid_records, 4);
    }

    #[test]
    fn test_validator_gaps() {
        let validator = DataValidator::with_config(ValidationConfig {
            min_quality_score: 0.5, // Lower threshold for test
            ..Default::default()
        });
        let mut bars = create_test_bars(5, 100.0);
        // Create a gap: skip 2 bars (3 minute gap for 1m timeframe)
        bars[2].timestamp += Duration::minutes(3);

        let quality = validator
            .validate_bars(&bars, "AAPL", Timeframe::Minute1)
            .unwrap();
        assert_eq!(quality.missing_records, 1);
    }

    #[test]
    fn test_validator_duplicates() {
        let validator = DataValidator::with_config(ValidationConfig {
            min_quality_score: 0.5, // Lower threshold for test
            ..Default::default()
        });
        let mut bars = create_test_bars(5, 100.0);
        // Add duplicate
        bars.push(bars[2].clone());

        let quality = validator
            .validate_bars(&bars, "AAPL", Timeframe::Minute1)
            .unwrap();
        assert_eq!(quality.duplicate_records, 1);
    }

    #[test]
    fn test_validator_outliers_iqr() {
        let validator = DataValidator::with_config(ValidationConfig {
            check_outliers: true,
            outlier_method: OutlierMethod::IQR,
            iqr_multiplier: 1.5,
            min_quality_score: 0.5, // Lower threshold for test
            ..Default::default()
        });

        let mut bars = create_test_bars(10, 100.0);
        // Add an outlier
        bars[5] = Bar::new(
            "AAPL".to_string(),
            "NASDAQ".to_string(),
            Timeframe::Minute1,
            bars[5].timestamp,
            Price::from_f64(100.0),
            Price::from_f64(200.0), // Huge outlier
            Price::from_f64(95.0),
            Price::from_f64(195.0),
            Volume::from_f64(1000.0),
        );

        let quality = validator
            .validate_bars(&bars, "AAPL", Timeframe::Minute1)
            .unwrap();
        assert!(quality.invalid_records > 0);
    }

    #[test]
    fn test_validate_symbol() {
        assert!(validate_symbol("AAPL", "yahoo").is_ok());
        assert!(validate_symbol("BTC-USD", "binance").is_ok());
        assert!(validate_symbol("", "yahoo").is_err());
        assert!(validate_symbol("AAPL!", "yahoo").is_err());
    }

    #[test]
    fn test_validate_time_range() {
        let now = Utc::now();
        let range = TimeRange::new(now - Duration::hours(1), now).unwrap();
        assert!(validate_time_range(&range).is_ok());

        let bad_range = TimeRange::new(now, now - Duration::hours(1));
        assert!(bad_range.is_err());
    }
}

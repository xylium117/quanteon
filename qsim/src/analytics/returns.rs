//! Returns analysis

use crate::types::EquityPoint;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReturnsAnalysis {
    pub total_return: f64,
    pub annualized_return: f64,
    pub cagr: f64,
    pub volatility: f64,
    pub annualized_volatility: f64,
    pub skewness: f64,
    pub kurtosis: f64,
    pub best_day: f64,
    pub worst_day: f64,
    pub positive_days: usize,
    pub negative_days: usize,
    pub flat_days: usize,
    pub avg_positive_return: f64,
    pub avg_negative_return: f64,
    pub return_distribution: ReturnDistribution,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReturnDistribution {
    pub percentiles: HashMap<u8, f64>, // 1, 5, 10, 25, 50, 75, 90, 95, 99
    pub histogram: Vec<HistogramBin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistogramBin {
    pub lower: f64,
    pub upper: f64,
    pub count: usize,
    pub frequency: f64,
}

pub fn analyze(returns: &[f64], _risk_free_rate: f64, periods_per_year: f64) -> ReturnsAnalysis {
    if returns.is_empty() {
        return ReturnsAnalysis::default();
    }

    let n = returns.len() as f64;
    let mean = returns.iter().sum::<f64>() / n;
    let variance = returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    let std = variance.sqrt();
    let annualized_std = std * periods_per_year.sqrt();

    let total_return = (1.0 + mean).powf(n) - 1.0;
    let annualized_return = (1.0 + mean).powf(periods_per_year) - 1.0;

    // CAGR
    let cagr = if n > 0.0 {
        (1.0 + total_return).powf(periods_per_year / n) - 1.0
    } else {
        0.0
    };

    // Skewness
    let skewness = if std > 0.0 {
        returns
            .iter()
            .map(|r| ((r - mean) / std).powi(3))
            .sum::<f64>()
            / n
    } else {
        0.0
    };

    // Kurtosis (excess)
    let kurtosis = if std > 0.0 {
        returns
            .iter()
            .map(|r| ((r - mean) / std).powi(4))
            .sum::<f64>()
            / n
            - 3.0
    } else {
        0.0
    };

    let positive: Vec<_> = returns.iter().filter(|&&r| r > 0.0).copied().collect();
    let negative: Vec<_> = returns.iter().filter(|&&r| r < 0.0).copied().collect();

    let avg_positive = if !positive.is_empty() {
        positive.iter().sum::<f64>() / positive.len() as f64
    } else {
        0.0
    };

    let avg_negative = if !negative.is_empty() {
        negative.iter().sum::<f64>() / negative.len() as f64
    } else {
        0.0
    };

    // Percentiles
    let mut sorted = returns.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let mut percentiles = HashMap::new();
    for p in [1, 5, 10, 25, 50, 75, 90, 95, 99] {
        let idx = ((p as f64 / 100.0) * (sorted.len() - 1) as f64).round() as usize;
        percentiles.insert(p, sorted[idx.min(sorted.len() - 1)]);
    }

    // Histogram
    let histogram = create_histogram(&sorted, 20);

    ReturnsAnalysis {
        total_return,
        annualized_return,
        cagr,
        volatility: std,
        annualized_volatility: annualized_std,
        skewness,
        kurtosis,
        best_day: *returns
            .iter()
            .max_by(|a, b| a.partial_cmp(b).unwrap())
            .unwrap_or(&0.0),
        worst_day: *returns
            .iter()
            .min_by(|a, b| a.partial_cmp(b).unwrap())
            .unwrap_or(&0.0),
        positive_days: positive.len(),
        negative_days: negative.len(),
        flat_days: returns.len() - positive.len() - negative.len(),
        avg_positive_return: avg_positive,
        avg_negative_return: avg_negative,
        return_distribution: ReturnDistribution {
            percentiles,
            histogram,
        },
    }
}

fn create_histogram(sorted_returns: &[f64], bins: usize) -> Vec<HistogramBin> {
    if sorted_returns.is_empty() {
        return Vec::new();
    }

    let min = sorted_returns[0];
    let max = sorted_returns[sorted_returns.len() - 1];
    let range = max - min;

    if range <= 0.0 {
        return vec![HistogramBin {
            lower: min,
            upper: max,
            count: sorted_returns.len(),
            frequency: 1.0,
        }];
    }

    let bin_width = range / bins as f64;
    let mut histogram = Vec::new();

    for i in 0..bins {
        let lower = min + i as f64 * bin_width;
        let upper = lower + bin_width;
        let count = sorted_returns
            .iter()
            .filter(|&&r| r >= lower && (i == bins - 1 || r < upper))
            .count();

        histogram.push(HistogramBin {
            lower,
            upper,
            count,
            frequency: count as f64 / sorted_returns.len() as f64,
        });
    }

    histogram
}

/// Calculate rolling returns
pub fn rolling_returns(equity_curve: &[EquityPoint], window: Duration) -> Vec<RollingReturn> {
    let _periods_per_day = 1.0; // Assuming daily data
    let window_days = window.num_days().max(1) as usize;

    equity_curve
        .windows(window_days + 1)
        .enumerate()
        .map(|(_i, window_points)| {
            let start = window_points.first().unwrap();
            let end = window_points.last().unwrap();
            let ret = (end.equity - start.equity) / start.equity;
            let ann_ret = (1.0 + ret).powf(252.0 / window_days as f64) - 1.0;

            RollingReturn {
                timestamp: end.timestamp,
                period_return: ret,
                annualized_return: ann_ret,
                window: window,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollingReturn {
    pub timestamp: DateTime<Utc>,
    pub period_return: f64,
    pub annualized_return: f64,
    pub window: Duration,
}

impl Default for ReturnsAnalysis {
    fn default() -> Self {
        Self {
            total_return: 0.0,
            annualized_return: 0.0,
            cagr: 0.0,
            volatility: 0.0,
            annualized_volatility: 0.0,
            skewness: 0.0,
            kurtosis: 0.0,
            best_day: 0.0,
            worst_day: 0.0,
            positive_days: 0,
            negative_days: 0,
            flat_days: 0,
            avg_positive_return: 0.0,
            avg_negative_return: 0.0,
            return_distribution: ReturnDistribution {
                percentiles: HashMap::new(),
                histogram: Vec::new(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_returns_analysis() {
        let returns = vec![
            0.01, -0.005, 0.02, -0.01, 0.015, 0.0, -0.005, 0.01, 0.02, -0.015,
        ];
        let result = analyze(&returns, 0.02, 252.0);

        assert!(result.total_return > -1.0);
        assert!(result.volatility > 0.0);
        assert_eq!(
            result.positive_days + result.negative_days + result.flat_days,
            returns.len()
        );
    }

    #[test]
    fn test_histogram() {
        let returns = vec![
            0.01, -0.005, 0.02, -0.01, 0.015, 0.0, -0.005, 0.01, 0.02, -0.015,
        ];
        let mut sorted = returns.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let hist = create_histogram(&sorted, 5);
        assert_eq!(hist.len(), 5);
        let total_count: usize = hist.iter().map(|b| b.count).sum();
        assert_eq!(total_count, returns.len());
    }
}

//! Drawdown analysis

use crate::types::{DrawdownPoint, EquityPoint};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawdownAnalysis {
    pub max_drawdown: f64,
    pub max_drawdown_duration: Duration,
    pub max_drawdown_start: DateTime<Utc>,
    pub max_drawdown_end: DateTime<Utc>,
    pub avg_drawdown: f64,
    pub avg_drawdown_duration: Duration,
    pub drawdown_periods: usize,
    pub current_drawdown: f64,
    pub time_to_recovery: Duration,
    pub underwater_curve: Vec<DrawdownPoint>,
    pub drawdown_distribution: DrawdownDistribution,
    pub recovery_periods: Vec<RecoveryPeriod>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawdownDistribution {
    pub percentiles: std::collections::HashMap<u8, f64>,
    pub histogram: Vec<HistogramBin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistogramBin {
    pub lower: f64,
    pub upper: f64,
    pub count: usize,
    pub frequency: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryPeriod {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub duration: Duration,
    pub drawdown: f64,
    pub peak: f64,
    pub valley: f64,
}

pub fn analyze(equity_curve: &[EquityPoint]) -> DrawdownAnalysis {
    if equity_curve.len() < 2 {
        return DrawdownAnalysis::default();
    }

    let mut peak = equity_curve[0].equity;
    let mut peak_time = equity_curve[0].timestamp;
    let mut valley = peak;
    let mut _valley_time = peak_time;

    let mut max_dd: f64 = 0.0;
    let mut max_dd_start = peak_time;
    let mut max_dd_end = peak_time;
    let mut max_dd_duration = Duration::zero();

    let mut in_drawdown = false;
    let mut dd_start = equity_curve[0].timestamp;
    let mut dd_peak = peak;
    let mut dd_valley = valley;

    let mut underwater: Vec<DrawdownPoint> = Vec::new();
    let mut recoveries = Vec::new();

    for point in equity_curve {
        let equity = point.equity;

        if equity >= peak {
            // New peak or equal - recovery
            if in_drawdown {
                let recovery = RecoveryPeriod {
                    start: dd_start,
                    end: point.timestamp,
                    duration: point.timestamp - dd_start,
                    drawdown: (dd_peak - dd_valley) / dd_peak,
                    peak: dd_peak,
                    valley: dd_valley,
                };
                recoveries.push(recovery);
                in_drawdown = false;
            }
            peak = equity;
            peak_time = point.timestamp;
            valley = equity;
            _valley_time = point.timestamp;
        } else {
            // In drawdown
            valley = equity;
            _valley_time = point.timestamp;

            if !in_drawdown {
                in_drawdown = true;
                dd_start = peak_time;
                dd_peak = peak;
                dd_valley = valley;
            } else {
                dd_valley = valley;
            }
        }

        let dd = (peak - equity) / peak;
        max_dd = max_dd.max(dd);

        if dd == max_dd {
            max_dd_start = peak_time;
            max_dd_end = point.timestamp;
            max_dd_duration = point.timestamp - peak_time;
        }

        underwater.push(DrawdownPoint {
            timestamp: point.timestamp,
            drawdown: dd,
            peak,
            valley,
            duration: point.timestamp - peak_time,
        });
    }

    // Handle case where we end in a drawdown
    if in_drawdown {
        let recovery = RecoveryPeriod {
            start: dd_start,
            end: equity_curve.last().unwrap().timestamp,
            duration: equity_curve.last().unwrap().timestamp - dd_start,
            drawdown: (dd_peak - dd_valley) / dd_peak,
            peak: dd_peak,
            valley: dd_valley,
        };
        recoveries.push(recovery);
    }

    // Calculate statistics
    let drawdown_values: Vec<f64> = underwater.iter().map(|p| p.drawdown).collect();
    let positive_dds: Vec<f64> = drawdown_values
        .iter()
        .filter(|&&d| d > 0.0)
        .copied()
        .collect();

    let avg_drawdown = if !positive_dds.is_empty() {
        positive_dds.iter().sum::<f64>() / positive_dds.len() as f64
    } else {
        0.0
    };

    let avg_dd_duration = if !recoveries.is_empty() {
        let total: Duration = recoveries.iter().map(|r| r.duration).sum();
        total / recoveries.len() as i32
    } else {
        Duration::zero()
    };

    let current_drawdown = underwater.last().map(|p| p.drawdown).unwrap_or(0.0);

    // Time to recovery (for current drawdown)
    let time_to_recovery = if current_drawdown > 0.0 {
        let last_peak_time = underwater
            .iter()
            .rev()
            .find(|p| p.drawdown == 0.0)
            .map(|p| p.timestamp);
        if let Some(peak_t) = last_peak_time {
            equity_curve.last().unwrap().timestamp - peak_t
        } else {
            Duration::zero()
        }
    } else {
        Duration::zero()
    };

    // Drawdown distribution
    let drawdown_distribution = create_distribution(&positive_dds);

    DrawdownAnalysis {
        max_drawdown: max_dd,
        max_drawdown_duration: max_dd_duration,
        max_drawdown_start: max_dd_start,
        max_drawdown_end: max_dd_end,
        avg_drawdown,
        avg_drawdown_duration: avg_dd_duration,
        drawdown_periods: recoveries.len(),
        current_drawdown,
        time_to_recovery,
        underwater_curve: underwater,
        drawdown_distribution,
        recovery_periods: recoveries,
    }
}

fn create_distribution(values: &[f64]) -> DrawdownDistribution {
    if values.is_empty() {
        return DrawdownDistribution {
            percentiles: std::collections::HashMap::new(),
            histogram: Vec::new(),
        };
    }

    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let mut percentiles = std::collections::HashMap::new();
    for p in [1, 5, 10, 25, 50, 75, 90, 95, 99] {
        let idx = ((p as f64 / 100.0) * (sorted.len() - 1) as f64).round() as usize;
        percentiles.insert(p, sorted[idx.min(sorted.len() - 1)]);
    }

    // Histogram
    let min = sorted[0];
    let max = sorted[sorted.len() - 1];
    let range = max - min;
    let bins = 20;

    let mut histogram = Vec::new();
    if range > 0.0 {
        let bin_width = range / bins as f64;
        for i in 0..bins {
            let lower = min + i as f64 * bin_width;
            let upper = lower + bin_width;
            let count = sorted
                .iter()
                .filter(|&&v| v >= lower && (i == bins - 1 || v < upper))
                .count();

            histogram.push(HistogramBin {
                lower,
                upper,
                count,
                frequency: count as f64 / sorted.len() as f64,
            });
        }
    }

    DrawdownDistribution {
        percentiles,
        histogram,
    }
}

/// Calculate drawdown series for plotting
pub fn drawdown_series(equity_curve: &[EquityPoint]) -> Vec<DrawdownPoint> {
    let mut peak = 0.0;
    let mut result = Vec::new();

    for point in equity_curve {
        if point.equity > peak {
            peak = point.equity;
        }
        let dd = if peak > 0.0 {
            (peak - point.equity) / peak
        } else {
            0.0
        };
        result.push(DrawdownPoint {
            timestamp: point.timestamp,
            drawdown: dd,
            peak,
            valley: point.equity,
            duration: Duration::zero(), // Would need peak time tracking
        });
    }

    result
}

impl Default for DrawdownAnalysis {
    fn default() -> Self {
        Self {
            max_drawdown: 0.0,
            max_drawdown_duration: Duration::zero(),
            max_drawdown_start: Utc::now(),
            max_drawdown_end: Utc::now(),
            avg_drawdown: 0.0,
            avg_drawdown_duration: Duration::zero(),
            drawdown_periods: 0,
            current_drawdown: 0.0,
            time_to_recovery: Duration::zero(),
            underwater_curve: Vec::new(),
            drawdown_distribution: DrawdownDistribution {
                percentiles: std::collections::HashMap::new(),
                histogram: Vec::new(),
            },
            recovery_periods: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::EquityPoint;
    use chrono::Utc;

    #[test]
    fn test_drawdown_analysis() {
        let mut equity_curve = Vec::new();
        let mut equity = 1_000_000.0;

        // Up 10%
        for i in 0..50 {
            equity *= 1.002;
            equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i),
                equity,
                cash: 0.0,
                positions_value: equity,
                leverage: 1.0,
            });
        }
        // Down 20%
        for i in 50..100 {
            equity *= 0.996;
            equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i),
                equity,
                cash: 0.0,
                positions_value: equity,
                leverage: 1.0,
            });
        }
        // Recovery
        for i in 100..150 {
            equity *= 1.001;
            equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i),
                equity,
                cash: 0.0,
                positions_value: equity,
                leverage: 1.0,
            });
        }

        let result = analyze(&equity_curve);

        assert!(result.max_drawdown > 0.15); // ~20% drawdown
        assert!(result.max_drawdown < 0.25);
        assert!(result.drawdown_periods > 0);
        assert!(!result.underwater_curve.is_empty());
    }

    #[test]
    fn test_no_drawdown() {
        let mut equity_curve = Vec::new();
        let mut equity = 1_000_000.0;

        for i in 0..100 {
            equity *= 1.001; // Always up
            equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i),
                equity,
                cash: 0.0,
                positions_value: equity,
                leverage: 1.0,
            });
        }

        let result = analyze(&equity_curve);

        assert_eq!(result.max_drawdown, 0.0);
        assert_eq!(result.drawdown_periods, 0);
    }
}

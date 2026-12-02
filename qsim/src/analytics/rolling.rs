//! Rolling window analytics

use crate::types::EquityPoint;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollingMetrics {
    pub rolling_returns: Vec<RollingReturn>,
    pub rolling_sharpe: Vec<RollingMetricPoint>,
    pub rolling_sortino: Vec<RollingMetricPoint>,
    pub rolling_volatility: Vec<RollingMetricPoint>,
    pub rolling_max_drawdown: Vec<RollingMetricPoint>,
    pub rolling_beta: Vec<RollingMetricPoint>,
    pub rolling_correlation: Vec<RollingMetricPoint>,
    pub rolling_win_rate: Vec<RollingMetricPoint>,
    pub rolling_profit_factor: Vec<RollingMetricPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollingMetricPoint {
    pub timestamp: DateTime<Utc>,
    pub value: f64,
    pub window: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollingReturn {
    pub timestamp: DateTime<Utc>,
    pub period_return: f64,
    pub annualized_return: f64,
    pub window: Duration,
}

pub fn analyze(
    equity_curve: &[EquityPoint],
    window: Duration,
    risk_free_rate: f64,
    periods_per_year: f64,
) -> RollingMetrics {
    if equity_curve.len() < window.num_days().max(2) as usize {
        return RollingMetrics::default();
    }

    let window_days = window.num_days().max(1) as usize;

    let mut rolling_returns = Vec::new();
    let mut rolling_sharpe = Vec::new();
    let mut rolling_sortino = Vec::new();
    let mut rolling_volatility = Vec::new();
    let mut rolling_max_drawdown = Vec::new();
    let mut rolling_win_rate = Vec::new();
    let mut rolling_profit_factor = Vec::new();

    // Need at least window + 1 points for returns
    for i in window_days..equity_curve.len() {
        let window_points = &equity_curve[i - window_days..=i];
        let timestamp = window_points.last().unwrap().timestamp;

        // Calculate returns for this window
        let returns: Vec<f64> = window_points
            .windows(2)
            .map(|w| (w[1].equity - w[0].equity) / w[0].equity)
            .collect();

        if returns.len() < 2 {
            continue;
        }

        let period_return = (window_points.last().unwrap().equity
            - window_points.first().unwrap().equity)
            / window_points.first().unwrap().equity;

        let annualized_return =
            (1.0 + period_return).powf(periods_per_year / window_days as f64) - 1.0;

        rolling_returns.push(RollingReturn {
            timestamp,
            period_return,
            annualized_return,
            window,
        });

        // Rolling Sharpe
        let mean_ret = returns.iter().sum::<f64>() / returns.len() as f64;
        let excess_mean = mean_ret - risk_free_rate / periods_per_year;
        let variance = returns.iter().map(|r| (r - mean_ret).powi(2)).sum::<f64>()
            / (returns.len() - 1).max(1) as f64;
        let std = variance.sqrt();

        let sharpe = if std > 0.0 {
            excess_mean / std * periods_per_year.sqrt()
        } else {
            0.0
        };
        rolling_sharpe.push(RollingMetricPoint {
            timestamp,
            value: sharpe,
            window,
        });

        // Rolling Sortino
        let downside: Vec<f64> = returns.iter().filter(|&&r| r < 0.0).copied().collect();
        let downside_var = if downside.len() > 1 {
            let ds_mean = downside.iter().sum::<f64>() / downside.len() as f64;
            downside.iter().map(|r| (r - ds_mean).powi(2)).sum::<f64>()
                / (downside.len() - 1) as f64
        } else {
            0.0
        };
        let downside_std = downside_var.sqrt();

        let sortino = if downside_std > 0.0 {
            excess_mean / downside_std * periods_per_year.sqrt()
        } else {
            0.0
        };
        rolling_sortino.push(RollingMetricPoint {
            timestamp,
            value: sortino,
            window,
        });

        // Rolling volatility
        rolling_volatility.push(RollingMetricPoint {
            timestamp,
            value: std * periods_per_year.sqrt(),
            window,
        });

        // Rolling max drawdown
        let mut peak = window_points[0].equity;
        let mut max_dd: f64 = 0.0;
        for point in window_points {
            if point.equity > peak {
                peak = point.equity;
            }
            let dd = (peak - point.equity) / peak;
            max_dd = max_dd.max(dd);
        }
        rolling_max_drawdown.push(RollingMetricPoint {
            timestamp,
            value: max_dd,
            window,
        });

        // Rolling win rate
        let wins = returns.iter().filter(|&&r| r > 0.0).count();
        rolling_win_rate.push(RollingMetricPoint {
            timestamp,
            value: wins as f64 / returns.len() as f64,
            window,
        });

        // Rolling profit factor
        let gross_profit: f64 = returns.iter().filter(|&&r| r > 0.0).sum();
        let gross_loss: f64 = returns.iter().filter(|&&r| r < 0.0).map(|r| r.abs()).sum();
        let pf = if gross_loss > 0.0 {
            gross_profit / gross_loss
        } else {
            f64::INFINITY
        };
        rolling_profit_factor.push(RollingMetricPoint {
            timestamp,
            value: if pf.is_infinite() { 0.0 } else { pf },
            window,
        });
    }

    RollingMetrics {
        rolling_returns,
        rolling_sharpe,
        rolling_sortino,
        rolling_volatility,
        rolling_max_drawdown,
        rolling_beta: Vec::new(),        // Would need benchmark
        rolling_correlation: Vec::new(), // Would need benchmark
        rolling_win_rate,
        rolling_profit_factor,
    }
}

/// Calculate rolling beta against a benchmark
pub fn rolling_beta(
    equity_curve: &[EquityPoint],
    benchmark: &[EquityPoint],
    window: Duration,
) -> Vec<RollingMetricPoint> {
    if equity_curve.len() != benchmark.len() || equity_curve.is_empty() {
        return Vec::new();
    }

    let window_days = window.num_days().max(1) as usize;
    let mut result = Vec::new();

    for i in window_days..equity_curve.len() {
        let eq_window = &equity_curve[i - window_days..=i];
        let bm_window = &benchmark[i - window_days..=i];
        let timestamp = eq_window.last().unwrap().timestamp;

        let eq_returns: Vec<f64> = eq_window
            .windows(2)
            .map(|w| (w[1].equity - w[0].equity) / w[0].equity)
            .collect();
        let bm_returns: Vec<f64> = bm_window
            .windows(2)
            .map(|w| (w[1].equity - w[0].equity) / w[0].equity)
            .collect();

        if eq_returns.len() != bm_returns.len() || eq_returns.len() < 2 {
            continue;
        }

        let eq_mean = eq_returns.iter().sum::<f64>() / eq_returns.len() as f64;
        let bm_mean = bm_returns.iter().sum::<f64>() / bm_returns.len() as f64;

        let mut covariance = 0.0;
        let mut bm_variance = 0.0;
        for j in 0..eq_returns.len() {
            covariance += (eq_returns[j] - eq_mean) * (bm_returns[j] - bm_mean);
            bm_variance += (bm_returns[j] - bm_mean).powi(2);
        }
        covariance /= eq_returns.len() as f64;
        bm_variance /= eq_returns.len() as f64;

        let beta = if bm_variance > 0.0 {
            covariance / bm_variance
        } else {
            0.0
        };
        result.push(RollingMetricPoint {
            timestamp,
            value: beta,
            window,
        });
    }

    result
}

/// Calculate rolling correlation against a benchmark
pub fn rolling_correlation(
    equity_curve: &[EquityPoint],
    benchmark: &[EquityPoint],
    window: Duration,
) -> Vec<RollingMetricPoint> {
    if equity_curve.len() != benchmark.len() || equity_curve.is_empty() {
        return Vec::new();
    }

    let window_days = window.num_days().max(1) as usize;
    let mut result = Vec::new();

    for i in window_days..equity_curve.len() {
        let eq_window = &equity_curve[i - window_days..=i];
        let bm_window = &benchmark[i - window_days..=i];
        let timestamp = eq_window.last().unwrap().timestamp;

        let eq_returns: Vec<f64> = eq_window
            .windows(2)
            .map(|w| (w[1].equity - w[0].equity) / w[0].equity)
            .collect();
        let bm_returns: Vec<f64> = bm_window
            .windows(2)
            .map(|w| (w[1].equity - w[0].equity) / w[0].equity)
            .collect();

        if eq_returns.len() != bm_returns.len() || eq_returns.len() < 2 {
            continue;
        }

        let eq_mean = eq_returns.iter().sum::<f64>() / eq_returns.len() as f64;
        let bm_mean = bm_returns.iter().sum::<f64>() / bm_returns.len() as f64;

        let mut covariance = 0.0;
        let mut eq_variance = 0.0;
        let mut bm_variance = 0.0;
        for j in 0..eq_returns.len() {
            covariance += (eq_returns[j] - eq_mean) * (bm_returns[j] - bm_mean);
            eq_variance += (eq_returns[j] - eq_mean).powi(2);
            bm_variance += (bm_returns[j] - bm_mean).powi(2);
        }
        covariance /= eq_returns.len() as f64;
        eq_variance /= eq_returns.len() as f64;
        bm_variance /= eq_returns.len() as f64;

        let correlation = if eq_variance > 0.0 && bm_variance > 0.0 {
            covariance / (eq_variance * bm_variance).sqrt()
        } else {
            0.0
        };
        result.push(RollingMetricPoint {
            timestamp,
            value: correlation,
            window,
        });
    }

    result
}

impl Default for RollingMetrics {
    fn default() -> Self {
        Self {
            rolling_returns: Vec::new(),
            rolling_sharpe: Vec::new(),
            rolling_sortino: Vec::new(),
            rolling_volatility: Vec::new(),
            rolling_max_drawdown: Vec::new(),
            rolling_beta: Vec::new(),
            rolling_correlation: Vec::new(),
            rolling_win_rate: Vec::new(),
            rolling_profit_factor: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::EquityPoint;
    use chrono::Utc;
    use rand::Rng;

    #[test]
    fn test_rolling_analysis() {
        let mut equity_curve = Vec::new();
        let mut equity = 1_000_000.0;

        for i in 0..252 {
            equity *= 1.0 + 0.0005; // 0.05% daily return
            equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i),
                equity,
                cash: 100_000.0,
                positions_value: equity - 100_000.0,
                leverage: 1.0,
            });
        }

        let window = Duration::days(63); // ~3 months
        let result = analyze(&equity_curve, window, 0.02, 252.0);

        assert!(!result.rolling_returns.is_empty());
        assert!(!result.rolling_sharpe.is_empty());
        assert!(!result.rolling_volatility.is_empty());
        assert!(!result.rolling_max_drawdown.is_empty());
    }

    #[test]
    fn test_rolling_beta() {
        let mut equity_curve = Vec::new();
        let mut benchmark = Vec::new();
        let mut eq_equity = 1_000_000.0;
        let mut bm_equity = 1_000_000.0;

        // Generate correlated returns: equity = 2 * benchmark + noise
        let mut rng = rand::rng();
        for i in 0..252 {
            let bm_ret = 0.0005 + 0.001 * rng.random::<f64>(); // benchmark return 0.05% to 0.15%
            let eq_ret = 2.0 * bm_ret + 0.0005 * (rng.random::<f64>() - 0.5); // ~2x beta with noise

            eq_equity *= 1.0 + eq_ret;
            bm_equity *= 1.0 + bm_ret;

            equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i as i64),
                equity: eq_equity,
                cash: 0.0,
                positions_value: eq_equity,
                leverage: 1.0,
            });
            benchmark.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i as i64),
                equity: bm_equity,
                cash: 0.0,
                positions_value: bm_equity,
                leverage: 1.0,
            });
        }

        let beta = rolling_beta(&equity_curve, &benchmark, Duration::days(63));
        assert!(!beta.is_empty());
        // Beta should be positive and around 2.0
        for b in &beta {
            assert!(b.value > 0.5 && b.value < 3.5, "Beta was {}", b.value);
        }
    }
}

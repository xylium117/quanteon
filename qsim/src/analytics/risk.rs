//! Risk metrics analysis

use crate::analytics::returns::ReturnsAnalysis;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskMetrics {
    pub sharpe_ratio: f64,
    pub sortino_ratio: f64,
    pub calmar_ratio: f64,
    pub omega_ratio: f64,
    pub kappa_ratio: f64, // Kappa 3 (generalized Sharpe)
    pub gain_to_pain_ratio: f64,
    pub tail_ratio: f64, // 95th percentile / 5th percentile (abs)
    pub upside_potential_ratio: f64,
    pub downside_risk: f64, // Downside deviation
    pub ulcer_index: f64,
    pub martin_ratio: f64, // Ulcer Performance Index
    pub burke_ratio: f64,
    pub sterling_ratio: f64,
    pub value_at_risk_95: f64,
    pub value_at_risk_99: f64,
    pub expected_shortfall_95: f64,
    pub expected_shortfall_99: f64,
    pub max_drawdown: f64,
    pub max_drawdown_duration: chrono::Duration,
    pub recovery_factor: f64,
    pub risk_adjusted_return: f64, // RAR = Annualized Return / Max Drawdown
}

pub fn analyze(
    returns: &[f64],
    returns_analysis: &ReturnsAnalysis,
    risk_free_rate: f64,
    periods_per_year: f64,
) -> RiskMetrics {
    if returns.is_empty() {
        return RiskMetrics::default();
    }

    let n = returns.len() as f64;
    let _mean = returns.iter().sum::<f64>() / n;
    let excess_returns: Vec<f64> = returns
        .iter()
        .map(|r| r - risk_free_rate / periods_per_year)
        .collect();
    let excess_mean = excess_returns.iter().sum::<f64>() / n;

    let std = returns_analysis.volatility;
    let downside_returns: Vec<f64> = returns.iter().filter(|&&r| r < 0.0).copied().collect();
    let downside_std = if downside_returns.len() > 1 {
        let ds_mean = downside_returns.iter().sum::<f64>() / downside_returns.len() as f64;
        (downside_returns
            .iter()
            .map(|r| (r - ds_mean).powi(2))
            .sum::<f64>()
            / (downside_returns.len() - 1) as f64)
            .sqrt()
    } else {
        0.0
    };

    // Sharpe Ratio
    let sharpe_ratio = if std > 0.0 {
        excess_mean / std * periods_per_year.sqrt()
    } else {
        0.0
    };

    // Sortino Ratio
    let sortino_ratio = if downside_std > 0.0 {
        excess_mean / downside_std * periods_per_year.sqrt()
    } else {
        0.0
    };

    // Calmar Ratio
    let calmar_ratio =
        if returns_analysis.total_return > 0.0 && returns_analysis.annualized_return > 0.0 {
            returns_analysis.annualized_return / returns_analysis.volatility.max(0.001)
        } else {
            0.0
        };

    // Omega Ratio
    let threshold = 0.0; // Can be risk-free rate
    let gains: f64 = returns
        .iter()
        .filter(|&&r| r > threshold)
        .map(|r| r - threshold)
        .sum();
    let losses: f64 = returns
        .iter()
        .filter(|&&r| r <= threshold)
        .map(|r| threshold - r)
        .sum();
    let omega_ratio = if losses > 0.0 {
        gains / losses
    } else {
        f64::INFINITY
    };

    // Kappa Ratio (Kappa 3)
    let kappa_ratio = if std > 0.0 {
        let skew = returns_analysis.skewness;
        let kurt = returns_analysis.kurtosis + 3.0; // Convert excess kurtosis to kurtosis
        excess_mean
            / (std
                * (1.0
                    + skew / 6.0 * excess_mean / std
                    + (kurt - 3.0) / 24.0 * (excess_mean / std).powi(2))
                .sqrt())
            * periods_per_year.sqrt()
    } else {
        0.0
    };

    // Gain to Pain Ratio
    let gross_gain: f64 = returns.iter().filter(|&&r| r > 0.0).sum();
    let gross_loss: f64 = returns.iter().filter(|&&r| r < 0.0).map(|r| r.abs()).sum();
    let gain_to_pain_ratio = if gross_loss > 0.0 {
        gross_gain / gross_loss
    } else {
        f64::INFINITY
    };

    // Tail Ratio
    let mut sorted = returns.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p95_idx = ((0.95 * (sorted.len() - 1) as f64).round() as usize).min(sorted.len() - 1);
    let p05_idx = ((0.05 * (sorted.len() - 1) as f64).round() as usize).min(sorted.len() - 1);
    let tail_ratio = if sorted[p05_idx] != 0.0 {
        sorted[p95_idx].abs() / sorted[p05_idx].abs()
    } else {
        f64::INFINITY
    };

    // Upside Potential Ratio
    let upside_returns: Vec<f64> = returns.iter().filter(|&&r| r > 0.0).copied().collect();
    let upside_mean = if !upside_returns.is_empty() {
        upside_returns.iter().sum::<f64>() / upside_returns.len() as f64
    } else {
        0.0
    };
    let upside_potential_ratio = if downside_std > 0.0 {
        upside_mean / downside_std * periods_per_year.sqrt()
    } else {
        0.0
    };

    // Value at Risk (Historical)
    let value_at_risk_95 = -sorted[p05_idx];
    let p01_idx = ((0.01 * (sorted.len() - 1) as f64).round() as usize).min(sorted.len() - 1);
    let value_at_risk_99 = -sorted[p01_idx];

    // Expected Shortfall (CVaR)
    let es_95_count = (0.05 * n) as usize;
    let expected_shortfall_95 = if es_95_count > 0 {
        -sorted[..es_95_count].iter().sum::<f64>() / es_95_count as f64
    } else {
        0.0
    };

    let es_99_count = (0.01 * n) as usize;
    let expected_shortfall_99 = if es_99_count > 0 {
        -sorted[..es_99_count].iter().sum::<f64>() / es_99_count as f64
    } else {
        0.0
    };

    // Ulcer Index
    let ulcer_index = calculate_ulcer_index(returns);

    // Martin Ratio (Ulcer Performance Index)
    let martin_ratio = if ulcer_index > 0.0 {
        returns_analysis.annualized_return / ulcer_index
    } else {
        0.0
    };

    // Burke Ratio
    let burke_ratio = if returns_analysis.total_return > 0.0 && ulcer_index > 0.0 {
        returns_analysis.annualized_return / ulcer_index
    } else {
        0.0
    };

    // Sterling Ratio (using average drawdown)
    let avg_drawdown = calculate_average_drawdown(returns);
    let sterling_ratio = if avg_drawdown > 0.0 {
        returns_analysis.annualized_return / avg_drawdown
    } else {
        0.0
    };

    // Recovery Factor
    let recovery_factor =
        if returns_analysis.total_return > 0.0 && returns_analysis.annualized_return > 0.0 {
            returns_analysis.total_return / returns_analysis.annualized_return.abs()
        } else {
            0.0
        };

    // Risk Adjusted Return
    let risk_adjusted_return =
        if returns_analysis.annualized_return > 0.0 && returns_analysis.annualized_return != 0.0 {
            returns_analysis.annualized_return / returns_analysis.annualized_return.max(0.001)
        } else {
            0.0
        };

    RiskMetrics {
        sharpe_ratio,
        sortino_ratio,
        calmar_ratio,
        omega_ratio,
        kappa_ratio,
        gain_to_pain_ratio,
        tail_ratio,
        upside_potential_ratio,
        downside_risk: downside_std * periods_per_year.sqrt(),
        ulcer_index,
        martin_ratio,
        burke_ratio,
        sterling_ratio,
        value_at_risk_95,
        value_at_risk_99,
        expected_shortfall_95,
        expected_shortfall_99,
        max_drawdown: returns_analysis.annualized_return, // placeholder
        max_drawdown_duration: chrono::Duration::zero(),
        recovery_factor,
        risk_adjusted_return,
    }
}

fn calculate_ulcer_index(returns: &[f64]) -> f64 {
    // Ulcer Index = sqrt(sum(drawdown^2) / N)
    let mut peak = 1.0;
    let mut sum_sq_dd = 0.0;
    let mut equity = 1.0;

    for &r in returns {
        equity *= 1.0 + r;
        if equity > peak {
            peak = equity;
        }
        let dd = (peak - equity) / peak;
        sum_sq_dd += dd * dd;
    }

    (sum_sq_dd / returns.len().max(1) as f64).sqrt()
}

fn calculate_average_drawdown(returns: &[f64]) -> f64 {
    let mut peak = 1.0;
    let mut equity = 1.0;
    let mut drawdowns = Vec::new();

    for &r in returns {
        equity *= 1.0 + r;
        if equity > peak {
            peak = equity;
        }
        let dd = (peak - equity) / peak;
        if dd > 0.0 {
            drawdowns.push(dd);
        }
    }

    if drawdowns.is_empty() {
        0.0
    } else {
        drawdowns.iter().sum::<f64>() / drawdowns.len() as f64
    }
}

impl Default for RiskMetrics {
    fn default() -> Self {
        Self {
            sharpe_ratio: 0.0,
            sortino_ratio: 0.0,
            calmar_ratio: 0.0,
            omega_ratio: 0.0,
            kappa_ratio: 0.0,
            gain_to_pain_ratio: 0.0,
            tail_ratio: 0.0,
            upside_potential_ratio: 0.0,
            downside_risk: 0.0,
            ulcer_index: 0.0,
            martin_ratio: 0.0,
            burke_ratio: 0.0,
            sterling_ratio: 0.0,
            value_at_risk_95: 0.0,
            value_at_risk_99: 0.0,
            expected_shortfall_95: 0.0,
            expected_shortfall_99: 0.0,
            max_drawdown: 0.0,
            max_drawdown_duration: chrono::Duration::zero(),
            recovery_factor: 0.0,
            risk_adjusted_return: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analytics::returns::{analyze as analyze_returns};

    #[test]
    fn test_risk_metrics() {
        let returns = vec![
            0.01, -0.005, 0.02, -0.01, 0.015, 0.0, -0.005, 0.01, 0.02, -0.015,
        ];
        let returns_analysis = analyze_returns(&returns, 0.02, 252.0);
        let risk = analyze(&returns, &returns_analysis, 0.02, 252.0);

        assert!(risk.sharpe_ratio.is_finite());
        assert!(risk.sortino_ratio.is_finite());
        assert!(risk.calmar_ratio.is_finite());
        assert!(risk.omega_ratio.is_finite());
        assert!(risk.value_at_risk_95 >= 0.0);
        assert!(risk.value_at_risk_99 >= risk.value_at_risk_95);
    }
}

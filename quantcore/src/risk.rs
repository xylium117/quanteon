//! Coherent tail risk metrics and Extreme Value Theory (EVT).
//!
//! Mirrors `@quanteon/core/risk`:
//! - Historical, Parametric, Cornish–Fisher, and Bootstrap Value-at-Risk (VaR)
//! - Conditional Value-at-Risk (CVaR / Expected Shortfall)
//! - Hill tail-index estimator
//! - Peaks-Over-Threshold (POT) Generalized Pareto Distribution (GPD) fitting

use rand::Rng;

/// Fitted Generalized Pareto Distribution parameters for exceedances above a threshold `u`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpdFit {
    /// Threshold `u`.
    pub threshold: f64,
    /// Shape parameter `ξ` (`ξ > 0` heavy-tailed, `ξ = 0` exponential, `ξ < 0` bounded).
    pub shape: f64,
    /// Scale parameter `β > 0`.
    pub scale: f64,
    /// Number of exceedances above `threshold`.
    pub exceedances: usize,
}

/// Comprehensive tail-risk summary at a given confidence level `alpha ∈ (0, 1)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailRiskSummary {
    /// Confidence level (e.g. `0.95` or `0.99`).
    pub confidence: f64,
    /// Historical Value-at-Risk (loss magnitude, positive = loss).
    pub var_historical: f64,
    /// Gaussian parametric VaR.
    pub var_parametric: f64,
    /// Cornish–Fisher skewness/kurtosis-adjusted VaR.
    pub var_cornish_fisher: f64,
    /// Historical Conditional VaR (Expected Shortfall).
    pub cvar_historical: f64,
    /// Hill tail-index estimate on upper losses.
    pub hill_index: f64,
}

/// Computes historical Value-at-Risk (positive loss magnitude) at `confidence ∈ (0, 1)`
/// from a slice of portfolio returns (negative values represent losses).
pub fn var_historical(returns: &[f64], confidence: f64) -> f64 {
    if returns.is_empty() {
        return 0.0;
    }
    let mut sorted = returns.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let idx = ((1.0 - confidence.clamp(0.0, 1.0)) * (sorted.len() - 1) as f64).floor() as usize;
    -sorted[idx]
}

/// Computes historical Conditional Value-at-Risk (Expected Shortfall) at `confidence ∈ (0, 1)`.
pub fn cvar_historical(returns: &[f64], confidence: f64) -> f64 {
    if returns.is_empty() {
        return 0.0;
    }
    let mut sorted = returns.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let tail_count =
        (((1.0 - confidence.clamp(0.0, 1.0)) * sorted.len() as f64).ceil() as usize).max(1);
    let tail_sum: f64 = sorted.iter().take(tail_count).sum();
    -(tail_sum / tail_count as f64)
}

/// Standard normal inverse CDF (Acklam's rational approximation).
fn norm_inv_cdf(p: f64) -> f64 {
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    let a = [
        -3.969683028665376e+01,
        2.209460984245205e+02,
        -2.759285104469687e+02,
        1.383_577_518_672_69e2,
        -3.066479806614716e+01,
        2.506628277459239e+00,
    ];
    let b = [
        -5.447609879822406e+01,
        1.615858368580409e+02,
        -1.556989798598866e+02,
        6.680131188771972e+01,
        -1.328068155288572e+01,
    ];
    let c = [
        -7.784894002430293e-03,
        -3.223964580411365e-01,
        -2.400758277161838e+00,
        -2.549732539343734e+00,
        4.374664141464968e+00,
        2.938163982698783e+00,
    ];
    let d = [
        7.784695709041462e-03,
        3.224671290700398e-01,
        2.445134137142996e+00,
        3.754408661907416e+00,
    ];
    let p_low = 0.02425;
    let p_high = 1.0 - p_low;

    if p < p_low {
        let q = (-2.0 * p.ln()).sqrt();
        (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    } else if p <= p_high {
        let q = p - 0.5;
        let r = q * q;
        (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q
            / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    }
}

fn sample_moments(data: &[f64]) -> (f64, f64, f64, f64) {
    let n = data.len() as f64;
    if data.len() < 2 {
        return (data.first().copied().unwrap_or(0.0), 0.0, 0.0, 0.0);
    }
    let mean = data.iter().sum::<f64>() / n;
    let mut m2 = 0.0;
    let mut m3 = 0.0;
    let mut m4 = 0.0;
    for &x in data {
        let d = x - mean;
        let d2 = d * d;
        m2 += d2;
        m3 += d2 * d;
        m4 += d2 * d2;
    }
    let var = m2 / (n - 1.0);
    let std = var.sqrt();
    if std <= 1e-15 {
        return (mean, 0.0, 0.0, 0.0);
    }
    let skew = (m3 / n) / std.powi(3);
    let excess_kurt = (m4 / n) / (var * var) - 3.0;
    (mean, std, skew, excess_kurt)
}

/// Computes Gaussian parametric VaR (loss magnitude).
pub fn var_parametric(returns: &[f64], confidence: f64) -> f64 {
    let (mean, std, _, _) = sample_moments(returns);
    let z = norm_inv_cdf(1.0 - confidence);
    -(mean + z * std)
}

/// Computes Cornish–Fisher VaR accounting for sample skewness and excess kurtosis.
pub fn var_cornish_fisher(returns: &[f64], confidence: f64) -> f64 {
    let (mean, std, s, k) = sample_moments(returns);
    let z = norm_inv_cdf(1.0 - confidence);
    let z_cf = z + (z * z - 1.0) * s / 6.0 + (z.powi(3) - 3.0 * z) * k / 24.0
        - (2.0 * z.powi(3) - 5.0 * z) * s * s / 36.0;
    -(mean + z_cf * std)
}

/// Estimates VaR via nonparametric bootstrap resampling over `resamples` replicates.
pub fn var_bootstrap<R: Rng + ?Sized>(
    returns: &[f64],
    confidence: f64,
    resamples: usize,
    rng: &mut R,
) -> f64 {
    if returns.is_empty() || resamples == 0 {
        return 0.0;
    }
    let n = returns.len();
    let mut buf = vec![0.0; n];
    let mut sum = 0.0;
    for _ in 0..resamples {
        for slot in &mut buf {
            *slot = returns[rng.gen_range(0..n)];
        }
        sum += var_historical(&buf, confidence);
    }
    sum / resamples as f64
}

/// Computes the Hill tail-index estimator `α̂ = [ (1/k) ∑ ln(X_{(i)} / X_{(k+1)}) ]⁻¹`
/// on positive loss magnitudes `losses = -returns`.
pub fn hill_tail_index(returns: &[f64], k: usize) -> f64 {
    let mut losses: Vec<f64> = returns.iter().map(|&r| -r).filter(|&l| l > 0.0).collect();
    if losses.len() <= 2 {
        return 0.0;
    }
    losses.sort_by(|a, b| b.total_cmp(a));
    let k = k.clamp(1, losses.len() - 1);
    let threshold = losses[k];
    if threshold <= 0.0 {
        return 0.0;
    }
    let avg_log: f64 = losses[..k]
        .iter()
        .map(|&x| (x / threshold).ln())
        .sum::<f64>()
        / k as f64;
    if avg_log <= 1e-15 {
        0.0
    } else {
        1.0 / avg_log
    }
}

/// Fits a Peaks-Over-Threshold Generalized Pareto Distribution (GPD) to losses exceeding
/// `threshold` via Method of Moments (`ξ = 0.5(1 - m²/s²)`, `β = 0.5 m (1 + m²/s²)`).
pub fn fit_gpd_pot(returns: &[f64], threshold: f64) -> GpdFit {
    let excess: Vec<f64> = returns
        .iter()
        .map(|&r| -r - threshold)
        .filter(|&e| e > 0.0)
        .collect();
    let n = excess.len();
    if n < 2 {
        return GpdFit {
            threshold,
            shape: 0.0,
            scale: 0.0,
            exceedances: n,
        };
    }
    let mean = excess.iter().sum::<f64>() / n as f64;
    let var = excess.iter().map(|&e| (e - mean).powi(2)).sum::<f64>() / (n - 1) as f64;
    let ratio = if var > 1e-18 {
        (mean * mean) / var
    } else {
        1.0
    };
    let shape = 0.5 * (1.0 - ratio);
    let scale = 0.5 * mean * (1.0 + ratio);
    GpdFit {
        threshold,
        shape,
        scale,
        exceedances: n,
    }
}

/// Computes a full [`TailRiskSummary`] for a return series.
pub fn tail_risk_summary(returns: &[f64], confidence: f64) -> TailRiskSummary {
    let k = ((returns.len() as f64).sqrt() as usize).max(2);
    TailRiskSummary {
        confidence,
        var_historical: var_historical(returns, confidence),
        var_parametric: var_parametric(returns, confidence),
        var_cornish_fisher: var_cornish_fisher(returns, confidence),
        cvar_historical: cvar_historical(returns, confidence),
        hill_index: hill_tail_index(returns, k),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_var_cvar_and_evt() {
        let returns: Vec<f64> = (-50..=50).map(|i| i as f64 * 0.002).collect();
        let summary = tail_risk_summary(&returns, 0.95);
        assert!(summary.cvar_historical >= summary.var_historical);
        assert!(summary.var_historical > 0.0);
        assert!(summary.var_parametric > 0.0);
        assert!(summary.hill_index > 0.0);

        let gpd = fit_gpd_pot(&returns, 0.05);
        assert!(gpd.exceedances > 10);
        assert!(gpd.scale > 0.0);
    }
}

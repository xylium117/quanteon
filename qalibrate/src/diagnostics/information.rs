//! Information criteria: AIC, AICc, BIC, DIC, WAIC, and PSIS-LOO.

use crate::error::{DiagnosticError, Result};

/// Compute frequentist AIC, AICc, and BIC from log-likelihood, free params `k`, and sample size `n`.
pub fn frequentist_criteria(log_likelihood: f64, k: usize, n: usize) -> (f64, f64, f64) {
    let kf = k as f64;
    let nf = n.max(1) as f64;
    let aic = 2.0 * kf - 2.0 * log_likelihood;
    let aicc = if nf > kf + 1.0 {
        aic + (2.0 * kf * (kf + 1.0)) / (nf - kf - 1.0)
    } else {
        aic
    };
    let bic = kf * nf.ln() - 2.0 * log_likelihood;
    (aic, aicc, bic)
}

/// Compute Deviance Information Criterion (DIC) from posterior log-likelihood draws and
/// log-likelihood evaluated at the posterior mean.
pub fn compute_dic(posterior_lls: &[f64], ll_at_mean: f64) -> Result<f64> {
    if posterior_lls.is_empty() {
        return Err(DiagnosticError::InsufficientSamples("DIC".into()).into());
    }
    let mean_dev = -2.0 * (posterior_lls.iter().sum::<f64>() / posterior_lls.len() as f64);
    let dev_at_mean = -2.0 * ll_at_mean;
    let p_d = mean_dev - dev_at_mean;
    Ok(dev_at_mean + 2.0 * p_d)
}

/// Compute Watanabe-Akaike Information Criterion (WAIC) from pointwise log-likelihood matrix
/// `pointwise_lls[draw][obs]`.
pub fn compute_waic(pointwise_lls: &[Vec<f64>]) -> Result<f64> {
    let s = pointwise_lls.len();
    if s < 2 || pointwise_lls[0].is_empty() {
        return Err(DiagnosticError::InsufficientSamples("WAIC".into()).into());
    }
    let n_obs = pointwise_lls[0].len();
    let mut lppd = 0.0;
    let mut p_waic = 0.0;

    for i in 0..n_obs {
        let vals: Vec<f64> = pointwise_lls.iter().map(|row| row[i]).collect();
        let max_v = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let log_mean_exp =
            max_v + (vals.iter().map(|&v| (v - max_v).exp()).sum::<f64>() / s as f64).ln();
        lppd += log_mean_exp;

        let mean_v = vals.iter().sum::<f64>() / s as f64;
        let var_v = vals.iter().map(|&v| (v - mean_v).powi(2)).sum::<f64>() / (s - 1) as f64;
        p_waic += var_v;
    }

    Ok(-2.0 * (lppd - p_waic))
}

/// Compute importance-sampled LOO-CV (PSIS-LOO approximation) from `pointwise_lls[draw][obs]`.
pub fn compute_psis_loo(pointwise_lls: &[Vec<f64>]) -> Result<f64> {
    let s = pointwise_lls.len();
    if s < 2 || pointwise_lls[0].is_empty() {
        return Err(DiagnosticError::InsufficientSamples("PSIS-LOO".into()).into());
    }
    let n_obs = pointwise_lls[0].len();
    let mut elpd_loo = 0.0;

    for i in 0..n_obs {
        let log_r: Vec<f64> = pointwise_lls.iter().map(|row| -row[i]).collect();
        let max_lr = log_r.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let weights: Vec<f64> = log_r.iter().map(|&v| (v - max_lr).exp()).collect();
        // Smooth/clip extreme importance weights (Pareto-smoothed truncation cap)
        let mean_w = weights.iter().sum::<f64>() / s as f64;
        let cap = mean_w * (s as f64).sqrt();
        let mut num = 0.0;
        let mut den = 0.0;
        for (draw, &w) in weights.iter().enumerate() {
            let wc = w.min(cap);
            num += wc * pointwise_lls[draw][i].exp();
            den += wc;
        }
        elpd_loo += (num / den.max(1e-300)).max(1e-300).ln();
    }

    Ok(-2.0 * elpd_loo)
}

//! Convergence diagnostics for MLE and Bayesian MCMC.

use crate::results::{CalibrationResult, ConvergenceStatus};

/// Summary of convergence health for a calibration result.
#[derive(Debug, Clone)]
pub struct ConvergenceReport {
    pub status: ConvergenceStatus,
    pub max_r_hat: Option<f64>,
    pub min_ess_bulk: Option<f64>,
    pub divergences: usize,
    pub gradient_norm: Option<f64>,
    pub warnings: Vec<String>,
}

/// Inspect convergence metrics from a [`CalibrationResult`].
pub fn analyze_convergence(result: &CalibrationResult) -> ConvergenceReport {
    let mut warnings = Vec::new();
    let mut max_r_hat = None;
    let mut min_ess_bulk = None;
    let mut divergences = 0usize;

    if let Some(ref post) = result.posterior {
        divergences = post.divergences;
        if divergences > 0 {
            warnings.push(format!("{divergences} divergent transitions detected"));
        }
        let rhats: Vec<f64> = post
            .parameter_summaries
            .iter()
            .filter_map(|s| s.r_hat)
            .collect();
        if let Some(&mx) = rhats.iter().max_by(|a, b| a.total_cmp(b)) {
            max_r_hat = Some(mx);
            if mx > 1.05 {
                warnings.push(format!("Split R-hat {mx:.3} exceeds 1.05"));
            }
        }
        let esss: Vec<f64> = post
            .parameter_summaries
            .iter()
            .filter_map(|s| s.ess_bulk)
            .collect();
        if let Some(&mn) = esss.iter().min_by(|a, b| a.total_cmp(b)) {
            min_ess_bulk = Some(mn);
            if mn < 100.0 {
                warnings.push(format!("Low bulk ESS ({mn:.1} < 100)"));
            }
        }
    }

    let gradient_norm = result.optimization.as_ref().and_then(|o| o.gradient_norm);
    if let Some(gn) = gradient_norm {
        if gn > 1e-3 {
            warnings.push(format!("Large final gradient norm ({gn:.3e})"));
        }
    }

    ConvergenceReport {
        status: result.status,
        max_r_hat,
        min_ess_bulk,
        divergences,
        gradient_norm,
        warnings,
    }
}

//! 1D Profile Likelihood and likelihood-ratio confidence intervals.

use crate::error::{ParameterError, Result};
use crate::optimization::{minimize, OptimizationConfig};
use crate::problem::{CalibrationModel, CalibrationProblem};
use crate::results::ConfidenceInterval;

/// Profile likelihood curve for a single named parameter.
#[derive(Debug, Clone)]
pub struct ProfileLikelihood {
    pub parameter: String,
    pub grid: Vec<f64>,
    pub log_likelihoods: Vec<f64>,
    pub mle_value: f64,
    pub max_log_likelihood: f64,
    pub ci_95: Option<ConfidenceInterval>,
}

/// Compute 1D profile likelihood for `param_name` around `mle_params`.
pub fn compute_profile_likelihood<M: CalibrationModel + ?Sized>(
    problem: &CalibrationProblem<M>,
    param_name: &str,
    mle_params: &[f64],
    grid: &[f64],
    opt_cfg: &OptimizationConfig,
) -> Result<ProfileLikelihood> {
    let target_idx = problem
        .parameter_space
        .index_of(param_name)
        .ok_or_else(|| ParameterError::UnknownParameter(param_name.to_string()))?;

    let mle_ll = -problem.evaluate(mle_params)?;
    let mut space = problem.parameter_space.clone();
    space.parameters[target_idx].fixed = true;

    let mut lls = Vec::with_capacity(grid.len());
    for &val in grid {
        space.parameters[target_idx].initial = val;
        let u0 = space.initial_unconstrained();
        let run = minimize(
            &u0,
            opt_cfg,
            |u| {
                let x = space.to_constrained(u);
                problem.evaluate(&x)
            },
            |u| {
                crate::estimators::mle::gradients::central_difference_gradient(u, |uu| {
                    let x = space.to_constrained(uu);
                    problem.evaluate(&x)
                })
            },
        );
        match run {
            Ok(r) => lls.push(-r.value),
            Err(_) => lls.push(f64::NEG_INFINITY),
        }
    }

    // 95% LR CI: 2 * (ll_max - ll(theta)) <= 3.841459
    let threshold = mle_ll - 0.5 * 3.841459;
    let in_ci: Vec<f64> = grid
        .iter()
        .zip(lls.iter())
        .filter_map(|(&g, &ll)| if ll >= threshold { Some(g) } else { None })
        .collect();
    let ci_95 = if let (Some(&lo), Some(&hi)) = (in_ci.first(), in_ci.last()) {
        Some(ConfidenceInterval {
            level: 0.95,
            lower: lo,
            upper: hi,
        })
    } else {
        None
    };

    Ok(ProfileLikelihood {
        parameter: param_name.to_string(),
        grid: grid.to_vec(),
        log_likelihoods: lls,
        mle_value: mle_params[target_idx],
        max_log_likelihood: mle_ll,
        ci_95,
    })
}

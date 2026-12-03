//! Prior distribution evaluation reusing `quantcore::distributions`.

use quantcore::distributions::{
    Beta, Distribution, Exponential, Gamma, LogNormal, Normal, Uniform,
};

use crate::error::Result;
use crate::parameters::{ParameterSpace, PriorSpec};
use crate::problem::{CalibrationModel, CalibrationObjective, CalibrationProblem};

/// Evaluate `log p(x)` for a scalar [`PriorSpec`].
pub fn eval_log_prior(prior: &PriorSpec, x: f64) -> f64 {
    match *prior {
        PriorSpec::Flat => 0.0,
        PriorSpec::Normal { mean, std } => Normal::new(mean, std)
            .map(|d| d.log_pdf(x))
            .unwrap_or(f64::NEG_INFINITY),
        PriorSpec::HalfNormal { scale } => {
            if x < 0.0 || scale <= 0.0 {
                f64::NEG_INFINITY
            } else {
                Normal::new(0.0, scale)
                    .map(|d| d.log_pdf(x) + std::f64::consts::LN_2)
                    .unwrap_or(f64::NEG_INFINITY)
            }
        }
        PriorSpec::Uniform { lower, upper } => Uniform::new(lower, upper)
            .map(|d| d.log_pdf(x))
            .unwrap_or(f64::NEG_INFINITY),
        PriorSpec::LogNormal { mu, sigma } => {
            if x <= 0.0 {
                f64::NEG_INFINITY
            } else {
                LogNormal::new(mu, sigma)
                    .map(|d| d.log_pdf(x))
                    .unwrap_or(f64::NEG_INFINITY)
            }
        }
        PriorSpec::StudentT { df, loc, scale } => {
            if df <= 0.0 || scale <= 0.0 {
                return f64::NEG_INFINITY;
            }
            let z = (x - loc) / scale;
            -0.5 * (df + 1.0) * (1.0 + (z * z) / df).ln() - scale.ln()
        }
        PriorSpec::Gamma { shape, rate } => {
            if x <= 0.0 || shape <= 0.0 || rate <= 0.0 {
                f64::NEG_INFINITY
            } else {
                Gamma::new(shape, rate)
                    .map(|d| d.log_pdf(x))
                    .unwrap_or(f64::NEG_INFINITY)
            }
        }
        PriorSpec::Beta { alpha, beta } => {
            if x <= 0.0 || x >= 1.0 {
                f64::NEG_INFINITY
            } else {
                Beta::new(alpha, beta)
                    .map(|d| d.log_pdf(x))
                    .unwrap_or(f64::NEG_INFINITY)
            }
        }
        PriorSpec::Exponential { rate } => {
            if x < 0.0 || rate <= 0.0 {
                f64::NEG_INFINITY
            } else {
                Exponential::new(rate)
                    .map(|d| d.log_pdf(x))
                    .unwrap_or(f64::NEG_INFINITY)
            }
        }
    }
}

/// Sum of log-priors across all free parameters in `space`.
pub fn total_log_prior(space: &ParameterSpace, constrained: &[f64]) -> f64 {
    let mut total = 0.0;
    for (p, &val) in space.parameters.iter().zip(constrained.iter()) {
        if p.fixed {
            continue;
        }
        if let Some(ref prior) = p.prior {
            let lp = eval_log_prior(prior, val);
            if !lp.is_finite() {
                return f64::NEG_INFINITY;
            }
            total += lp;
        }
    }
    total
}

/// Evaluate unnormalized log-posterior `log p(y | x(u)) + log p(x(u)) + log |dx/du|` in unconstrained `u`.
pub fn log_posterior_unconstrained<M: CalibrationModel + ?Sized>(
    problem: &CalibrationProblem<M>,
    u: &[f64],
) -> Result<f64> {
    let x = problem.parameter_space.to_constrained(u);
    if problem.parameter_space.validate_values(&x).is_err() {
        return Ok(f64::NEG_INFINITY);
    }
    let lp = total_log_prior(&problem.parameter_space, &x);
    if !lp.is_finite() {
        return Ok(f64::NEG_INFINITY);
    }
    let obj = problem.model.objective(
        &x,
        &problem.data,
        CalibrationObjective::NegativeLogLikelihood,
    )?;
    if !obj.is_finite() {
        return Ok(f64::NEG_INFINITY);
    }
    let jac = problem.parameter_space.log_jacobian(u);
    Ok(-obj + lp + jac)
}

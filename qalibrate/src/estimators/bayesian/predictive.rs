//! Posterior predictive simulation and Bayesian predictive checks.

use crate::error::Result;
use crate::problem::SimulationModel;

/// Summary of posterior predictive replicated statistics.
#[derive(Debug, Clone)]
pub struct PosteriorPredictiveSummary {
    pub predictive_means: Vec<f64>,
    pub predictive_stds: Vec<f64>,
    pub bayesian_p_value_mean: f64,
    pub bayesian_p_value_std: f64,
}

/// Run posterior predictive checks by simulating replicated datasets from posterior parameter draws.
pub fn posterior_predictive_check<M: SimulationModel + ?Sized>(
    model: &M,
    posterior_draws: &[Vec<f64>],
    observed: &[f64],
    seed: u64,
) -> Result<PosteriorPredictiveSummary> {
    let n_obs = observed.len().max(1);
    let obs_mean = observed.iter().sum::<f64>() / n_obs as f64;
    let obs_std = (observed
        .iter()
        .map(|&v| (v - obs_mean).powi(2))
        .sum::<f64>()
        / (n_obs - 1).max(1) as f64)
        .sqrt();

    let mut means = Vec::with_capacity(posterior_draws.len());
    let mut stds = Vec::with_capacity(posterior_draws.len());
    let mut ge_mean = 0usize;
    let mut ge_std = 0usize;

    for (i, params) in posterior_draws.iter().enumerate() {
        let rep = model.simulate(params, n_obs, seed.wrapping_add(i as u64 + 1))?;
        let r_mean = rep.iter().sum::<f64>() / rep.len().max(1) as f64;
        let r_std = (rep
            .iter()
            .map(|&v| (v - r_mean).powi(2))
            .sum::<f64>()
            / (rep.len() - 1).max(1) as f64)
            .sqrt();
        if r_mean >= obs_mean {
            ge_mean += 1;
        }
        if r_std >= obs_std {
            ge_std += 1;
        }
        means.push(r_mean);
        stds.push(r_std);
    }

    let k = posterior_draws.len().max(1) as f64;
    Ok(PosteriorPredictiveSummary {
        predictive_means: means,
        predictive_stds: stds,
        bayesian_p_value_mean: ge_mean as f64 / k,
        bayesian_p_value_std: ge_std as f64 / k,
    })
}

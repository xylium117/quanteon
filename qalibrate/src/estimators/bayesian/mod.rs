//! Bayesian inference estimator (HMC, NUTS, ADVI).

pub mod hmc;
pub mod nuts;
pub mod posterior;
pub mod predictive;
pub mod priors;
pub mod variational;

use std::collections::HashMap;

use quantcore::compute::{create_parallel_streams, RngAlgorithm};
use rayon::prelude::*;

use crate::error::Result;
use crate::problem::{CalibrationMethod, CalibrationModel, CalibrationProblem};
use crate::results::{
    CalibrationResult, ConvergenceStatus, DiagnosticNote, ParameterEstimate, RESULT_VERSION,
};

use hmc::{run_hmc_chain, ChainSamples, HmcConfig};
use nuts::{run_nuts_chain, NutsConfig};
use posterior::summarize_posterior;
use priors::log_posterior_unconstrained;
use variational::{run_advi, AdviConfig};

/// Bayesian inference sampler choice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BayesianSampler {
    #[default]
    Nuts,
    Hmc,
    Advi,
}

/// Bayesian estimator supporting multi-chain NUTS/HMC and ADVI.
#[derive(Debug, Clone)]
pub struct BayesianEstimator {
    pub sampler: BayesianSampler,
    pub chains: usize,
    pub warmup: usize,
    pub draws: usize,
    pub step_size: f64,
    pub target_accept: f64,
    pub leapfrog_steps: usize,
}

impl Default for BayesianEstimator {
    fn default() -> Self {
        Self {
            sampler: BayesianSampler::Nuts,
            chains: 4,
            warmup: 400,
            draws: 800,
            step_size: 0.08,
            target_accept: 0.8,
            leapfrog_steps: 12,
        }
    }
}

impl BayesianEstimator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_sampler(mut self, sampler: BayesianSampler) -> Self {
        self.sampler = sampler;
        self
    }

    pub fn with_chains(mut self, chains: usize) -> Self {
        self.chains = chains.max(1);
        self
    }

    pub fn with_warmup(mut self, warmup: usize) -> Self {
        self.warmup = warmup;
        self
    }

    pub fn with_draws(mut self, draws: usize) -> Self {
        self.draws = draws.max(10);
        self
    }

    /// Run Bayesian inference on `problem`.
    pub fn estimate<M: CalibrationModel + ?Sized>(
        &self,
        problem: &CalibrationProblem<M>,
    ) -> Result<CalibrationResult> {
        let u0 = problem.parameter_space.initial_unconstrained();
        let param_names: Vec<String> = problem
            .parameter_space
            .parameters
            .iter()
            .map(|p| p.name.clone())
            .collect();

        if self.sampler == BayesianSampler::Advi {
            let advi_cfg = AdviConfig {
                draws: self.draws,
                max_iterations: self.warmup.max(150),
                seed: problem.options.seed,
                ..Default::default()
            };
            let res = run_advi(&u0, &advi_cfg, |u| log_posterior_unconstrained(problem, u))?;
            let constrained_samples: Vec<Vec<f64>> = res
                .samples
                .iter()
                .map(|u| problem.parameter_space.to_constrained(u))
                .collect();
            let post = summarize_posterior(
                &param_names,
                vec![constrained_samples],
                0,
                0,
                1.0,
            );
            let estimates = post
                .parameter_summaries
                .iter()
                .zip(problem.parameter_space.parameters.iter())
                .map(|(s, p)| ParameterEstimate {
                    name: s.name.clone(),
                    value: s.mean,
                    std_error: Some(s.std_dev),
                    confidence_interval: Some(s.hdi_95),
                    fixed: p.fixed,
                })
                .collect();
            return Ok(CalibrationResult {
                version: RESULT_VERSION.to_string(),
                model_name: problem.model.name().to_string(),
                method: CalibrationMethod::VariationalInference,
                objective: problem.objective,
                status: if res.converged {
                    ConvergenceStatus::Converged
                } else {
                    ConvergenceStatus::MaxIterationsReached
                },
                objective_value: -res.elbo,
                log_likelihood: None,
                estimates,
                uncertainty: None,
                information_criteria: None,
                posterior: Some(post),
                optimization: None,
                diagnostics: Vec::new(),
                metadata: HashMap::new(),
            });
        }

        let mut streams = create_parallel_streams(
            RngAlgorithm::Pcg64,
            problem.options.seed,
            self.chains,
        );
        let seeds: Vec<u64> = (0..self.chains)
            .map(|i| problem.options.seed.wrapping_add(i as u64 * 10_007 + 1))
            .collect();
        let init_qs: Vec<Vec<f64>> = streams
            .iter_mut()
            .enumerate()
            .map(|(c_idx, rng)| {
                if c_idx == 0 {
                    u0.clone()
                } else {
                    u0.iter()
                        .map(|&v| v + (rng.next_f64() * 2.0 - 1.0) * 0.1)
                        .collect()
                }
            })
            .collect();

        let chain_results: Vec<Result<ChainSamples>> = if problem.options.parallel && self.chains > 1 {
            (0..self.chains)
                .into_par_iter()
                .map(|i| self.run_chain(problem, &init_qs[i], seeds[i]))
                .collect()
        } else {
            (0..self.chains)
                .map(|i| self.run_chain(problem, &init_qs[i], seeds[i]))
                .collect()
        };

        let mut constrained_chains = Vec::with_capacity(self.chains);
        let mut total_acc = 0usize;
        let mut total_draws = 0usize;
        let mut total_div = 0usize;

        for cr in chain_results {
            let cs = cr?;
            total_acc += cs.accepted;
            total_draws += cs.total;
            total_div += cs.divergences;
            let mapped: Vec<Vec<f64>> = cs
                .draws
                .iter()
                .map(|u| problem.parameter_space.to_constrained(u))
                .collect();
            constrained_chains.push(mapped);
        }

        let acc_rate = if total_draws > 0 {
            total_acc as f64 / total_draws as f64
        } else {
            0.0
        };
        let post = summarize_posterior(
            &param_names,
            constrained_chains,
            self.warmup,
            total_div,
            acc_rate,
        );

        let mut notes = Vec::new();
        if total_div > 0 {
            notes.push(DiagnosticNote {
                metric: "divergences".to_string(),
                severity: "warning".to_string(),
                message: format!("{total_div} divergent transitions detected"),
            });
        }
        let max_rhat = post
            .parameter_summaries
            .iter()
            .filter_map(|s| s.r_hat)
            .fold(1.0_f64, f64::max);
        if max_rhat > 1.05 {
            notes.push(DiagnosticNote {
                metric: "r_hat".to_string(),
                severity: "warning".to_string(),
                message: format!("Max split R-hat is {max_rhat:.3} (> 1.05)"),
            });
        }

        let estimates: Vec<ParameterEstimate> = post
            .parameter_summaries
            .iter()
            .zip(problem.parameter_space.parameters.iter())
            .map(|(s, p)| ParameterEstimate {
                name: s.name.clone(),
                value: s.mean,
                std_error: Some(s.std_dev),
                confidence_interval: Some(s.hdi_95),
                fixed: p.fixed,
            })
            .collect();

        let mean_vals: Vec<f64> = estimates.iter().map(|e| e.value).collect();
        let obj_val = problem.evaluate(&mean_vals).unwrap_or(f64::NAN);

        Ok(CalibrationResult {
            version: RESULT_VERSION.to_string(),
            model_name: problem.model.name().to_string(),
            method: CalibrationMethod::BayesianMcmc,
            objective: problem.objective,
            status: ConvergenceStatus::Converged,
            objective_value: obj_val,
            log_likelihood: if obj_val.is_finite() { Some(-obj_val) } else { None },
            estimates,
            uncertainty: None,
            information_criteria: None,
            posterior: Some(post),
            optimization: None,
            diagnostics: notes,
            metadata: HashMap::new(),
        })
    }

    fn run_chain<M: CalibrationModel + ?Sized>(
        &self,
        problem: &CalibrationProblem<M>,
        q0: &[f64],
        seed: u64,
    ) -> Result<ChainSamples> {
        match self.sampler {
            BayesianSampler::Hmc => {
                let cfg = HmcConfig {
                    step_size: self.step_size,
                    leapfrog_steps: self.leapfrog_steps,
                    warmup: self.warmup,
                    draws: self.draws,
                };
                run_hmc_chain(q0, &cfg, seed, |u| log_posterior_unconstrained(problem, u))
            }
            BayesianSampler::Nuts | BayesianSampler::Advi => {
                let cfg = NutsConfig {
                    initial_step_size: self.step_size,
                    target_accept: self.target_accept,
                    max_tree_depth: 8,
                    warmup: self.warmup,
                    draws: self.draws,
                };
                run_nuts_chain(q0, &cfg, seed, |u| log_posterior_unconstrained(problem, u))
            }
        }
    }
}

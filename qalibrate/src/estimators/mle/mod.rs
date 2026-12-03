//! Maximum Likelihood Estimation (MLE) engine.

pub mod em;
pub mod gradients;
pub mod multi_start;
pub mod profile;
pub mod standard_errors;

use std::collections::HashMap;
use std::time::Instant;

use crate::error::Result;
use crate::optimization::{OptimizationConfig, SolverKind};
use crate::problem::{CalibrationModel, CalibrationObjective, CalibrationProblem};
use crate::results::{
    CalibrationResult, ConfidenceInterval, ConvergenceStatus, DiagnosticNote,
    InformationCriteriaSummary, OptimizationSummary, ParameterEstimate, UncertaintyEstimate,
    RESULT_VERSION,
};

/// Generic Maximum Likelihood Estimator (also supports LS/WLS/GMM via `CalibrationObjective`).
#[derive(Debug, Clone)]
pub struct MLEEstimator {
    pub optimization: OptimizationConfig,
    pub multi_starts: usize,
    pub jitter_scale: f64,
    pub compute_standard_errors: bool,
}

impl Default for MLEEstimator {
    fn default() -> Self {
        Self {
            optimization: OptimizationConfig::default(),
            multi_starts: 1,
            jitter_scale: 0.35,
            compute_standard_errors: true,
        }
    }
}

impl MLEEstimator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_solver(mut self, solver: SolverKind) -> Self {
        self.optimization.solver = solver;
        self
    }

    pub fn with_multi_starts(mut self, starts: usize) -> Self {
        self.multi_starts = starts.max(1);
        self
    }

    pub fn with_standard_errors(mut self, enabled: bool) -> Self {
        self.compute_standard_errors = enabled;
        self
    }

    /// Estimate parameters for any [`CalibrationProblem`].
    pub fn estimate<M: CalibrationModel + ?Sized>(
        &self,
        problem: &CalibrationProblem<M>,
    ) -> Result<CalibrationResult> {
        let t0 = Instant::now();
        let ms = multi_start::run_multi_start(
            problem,
            self.multi_starts,
            self.jitter_scale,
            problem.options.seed,
            &self.optimization,
        )?;
        let run = ms.best;
        let constrained = problem.parameter_space.to_constrained(&run.x);
        problem.parameter_space.validate_values(&constrained)?;

        let mut diagnostics = Vec::new();
        if ms.failed_starts > 0 {
            diagnostics.push(DiagnosticNote {
                metric: "multi_start_failures".to_string(),
                severity: "warning".to_string(),
                message: format!(
                    "{} of {} starts failed",
                    ms.failed_starts, ms.total_starts
                ),
            });
        }

        // Standard errors on constrained parameters via Hessian of constrained objective
        let mut free_se: Vec<Option<f64>> = vec![None; problem.parameter_space.len()];
        let mut uncertainty = None;

        if self.compute_standard_errors && problem.parameter_space.free_count() > 0 {
            let free_idx = problem.parameter_space.free_indices();
            let free_x: Vec<f64> = free_idx.iter().map(|&i| constrained[i]).collect();
            let base = constrained.clone();
            let se_res = standard_errors::hessian_standard_errors(&free_x, |fx| {
                let mut full = base.clone();
                for (&idx, &v) in free_idx.iter().zip(fx.iter()) {
                    full[idx] = v;
                }
                problem.evaluate(&full)
            });

            match se_res {
                Ok((cov, se)) => {
                    for (&idx, &s) in free_idx.iter().zip(se.iter()) {
                        if s.is_finite() {
                            free_se[idx] = Some(s);
                        }
                    }
                    let names = free_idx
                        .iter()
                        .map(|&i| problem.parameter_space.parameters[i].name.clone())
                        .collect();
                    uncertainty = Some(UncertaintyEstimate {
                        covariance_matrix: cov,
                        parameter_names: names,
                        method: "observed_fisher_hessian".to_string(),
                    });
                }
                Err(e) => {
                    diagnostics.push(DiagnosticNote {
                        metric: "hessian_se".to_string(),
                        severity: "warning".to_string(),
                        message: format!("Could not invert Hessian for standard errors: {e}"),
                    });
                }
            }
        }

        let estimates: Vec<ParameterEstimate> = problem
            .parameter_space
            .parameters
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let val = constrained[i];
                let se = free_se[i];
                let ci = se.map(|s| ConfidenceInterval {
                    level: 0.95,
                    lower: val - 1.959_964 * s,
                    upper: val + 1.959_964 * s,
                });
                ParameterEstimate {
                    name: p.name.clone(),
                    value: val,
                    std_error: se,
                    confidence_interval: ci,
                    fixed: p.fixed,
                }
            })
            .collect();

        let log_likelihood = match problem.objective {
            CalibrationObjective::NegativeLogLikelihood => Some(-run.value),
            CalibrationObjective::LogLikelihood => Some(run.value),
            _ => None,
        };

        let k = problem.parameter_space.free_count() as f64;
        let n = problem.data.len().max(1) as f64;
        let information_criteria = log_likelihood.map(|ll| {
            let aic = 2.0 * k - 2.0 * ll;
            let aicc = if n > k + 1.0 {
                aic + (2.0 * k * (k + 1.0)) / (n - k - 1.0)
            } else {
                aic
            };
            let bic = k * n.ln() - 2.0 * ll;
            InformationCriteriaSummary {
                aic: Some(aic),
                aicc: Some(aicc),
                bic: Some(bic),
                dic: None,
                waic: None,
                psis_loo: None,
            }
        });

        let status = if run.converged {
            ConvergenceStatus::Converged
        } else {
            ConvergenceStatus::MaxIterationsReached
        };

        Ok(CalibrationResult {
            version: RESULT_VERSION.to_string(),
            model_name: problem.model.name().to_string(),
            method: problem.method,
            objective: problem.objective,
            status,
            objective_value: run.value,
            log_likelihood,
            estimates,
            uncertainty,
            information_criteria,
            posterior: None,
            optimization: Some(OptimizationSummary {
                solver: format!("{:?}", self.optimization.solver),
                iterations: run.iterations,
                evaluations: run.evaluations,
                gradient_norm: run.gradient_norm,
                elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
            }),
            diagnostics,
            metadata: HashMap::new(),
        })
    }
}

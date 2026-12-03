//! Reproducible parallel multi-start MLE optimization.

use quantcore::compute::{create_parallel_streams, RngAlgorithm};
use rayon::prelude::*;

use crate::error::{EstimationError, Result};
use crate::optimization::{minimize, OptimizationConfig, OptimizationRun};
use crate::problem::{CalibrationModel, CalibrationProblem};

/// Summary of a multi-start optimization.
#[derive(Debug, Clone)]
pub struct MultiStartSummary {
    pub best: OptimizationRun,
    pub total_starts: usize,
    pub successful_starts: usize,
    pub failed_starts: usize,
}

/// Run `n_starts` parallel optimizations from jittered unconstrained initial points.
pub fn run_multi_start<M: CalibrationModel + ?Sized>(
    problem: &CalibrationProblem<M>,
    n_starts: usize,
    jitter_scale: f64,
    seed: u64,
    opt_cfg: &OptimizationConfig,
) -> Result<MultiStartSummary> {
    let base_u = problem.parameter_space.initial_unconstrained();
    let n_starts = n_starts.max(1);
    let mut streams = create_parallel_streams(RngAlgorithm::Pcg64, seed, n_starts);

    let mut starts = Vec::with_capacity(n_starts);
    starts.push(base_u.clone());
    for stream in streams.iter_mut().skip(1) {
        let u: Vec<f64> = base_u
            .iter()
            .map(|&v| {
                let z = (stream.next_f64() * 2.0 - 1.0) * jitter_scale;
                v + z
            })
            .collect();
        starts.push(u);
    }

    let runs: Vec<Result<OptimizationRun>> = if problem.options.parallel && n_starts > 1 {
        starts
            .par_iter()
            .map(|u0| run_single(problem, u0, opt_cfg))
            .collect()
    } else {
        starts
            .iter()
            .map(|u0| run_single(problem, u0, opt_cfg))
            .collect()
    };

    let mut best: Option<OptimizationRun> = None;
    let mut ok_count = 0usize;
    let mut fail_count = 0usize;

    for r in runs {
        match r {
            Ok(run) if run.value.is_finite() => {
                ok_count += 1;
                if best
                    .as_ref()
                    .map(|b| run.value < b.value)
                    .unwrap_or(true)
                {
                    best = Some(run);
                }
            }
            _ => fail_count += 1,
        }
    }

    let best = best.ok_or(EstimationError::AllStartsFailed(n_starts))?;
    Ok(MultiStartSummary {
        best,
        total_starts: n_starts,
        successful_starts: ok_count,
        failed_starts: fail_count,
    })
}

fn run_single<M: CalibrationModel + ?Sized>(
    problem: &CalibrationProblem<M>,
    u0: &[f64],
    opt_cfg: &OptimizationConfig,
) -> Result<OptimizationRun> {
    minimize(
        u0,
        opt_cfg,
        |u| {
            let x = problem.parameter_space.to_constrained(u);
            problem.evaluate(&x)
        },
        |u| {
            crate::estimators::mle::gradients::central_difference_gradient(u, |uu| {
                let x = problem.parameter_space.to_constrained(uu);
                problem.evaluate(&x)
            })
        },
    )
}

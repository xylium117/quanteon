//! Generic Expectation-Maximization (EM) framework.

use crate::error::Result;

/// Trait implemented by models with a tractable E-step and M-step.
pub trait ExpectationMaximization {
    type Expectations;

    fn e_step(&self, params: &[f64]) -> Result<Self::Expectations>;
    fn m_step(&self, expectations: &Self::Expectations) -> Result<Vec<f64>>;
    fn log_likelihood(&self, params: &[f64]) -> Result<f64>;
}

/// EM execution result.
#[derive(Debug, Clone)]
pub struct EmResult {
    pub params: Vec<f64>,
    pub log_likelihood: f64,
    pub iterations: usize,
    pub converged: bool,
    pub ll_history: Vec<f64>,
}

/// Run EM iterations until `|ll_{k+1} - ll_k| <= tol` or `max_iters`.
pub fn run_em<E: ExpectationMaximization>(
    model: &E,
    initial_params: &[f64],
    max_iters: usize,
    tol: f64,
) -> Result<EmResult> {
    let mut params = initial_params.to_vec();
    let mut prev_ll = model.log_likelihood(&params)?;
    let mut history = vec![prev_ll];
    let mut converged = false;

    for iter in 1..=max_iters {
        let exp = model.e_step(&params)?;
        params = model.m_step(&exp)?;
        let ll = model.log_likelihood(&params)?;
        history.push(ll);
        if (ll - prev_ll).abs() <= tol * (1.0 + ll.abs()) {
            converged = true;
            return Ok(EmResult {
                params,
                log_likelihood: ll,
                iterations: iter,
                converged,
                ll_history: history,
            });
        }
        prev_ll = ll;
    }

    Ok(EmResult {
        params,
        log_likelihood: prev_ll,
        iterations: max_iters,
        converged,
        ll_history: history,
    })
}

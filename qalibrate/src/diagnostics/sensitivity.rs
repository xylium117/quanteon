//! Local parameter sensitivity and perturbation stability analysis.

use crate::error::Result;
use crate::problem::{CalibrationModel, CalibrationProblem};

/// Sensitivity of the objective w.r.t. each parameter around an estimate.
#[derive(Debug, Clone)]
pub struct SensitivityEntry {
    pub parameter: String,
    pub base_value: f64,
    pub objective_delta_plus: f64,
    pub objective_delta_minus: f64,
}

/// Perturb each parameter by `+/- rel_step` and record objective changes.
pub fn local_sensitivity<M: CalibrationModel + ?Sized>(
    problem: &CalibrationProblem<M>,
    params: &[f64],
    rel_step: f64,
) -> Result<Vec<SensitivityEntry>> {
    let base_obj = problem.evaluate(params)?;
    let mut entries = Vec::with_capacity(params.len());

    for (i, p) in problem.parameter_space.parameters.iter().enumerate() {
        let h = rel_step * (1.0 + params[i].abs());
        let mut p_plus = params.to_vec();
        p_plus[i] += h;
        let obj_p = problem.evaluate(&p_plus).unwrap_or(f64::NAN);

        let mut p_minus = params.to_vec();
        p_minus[i] -= h;
        let obj_m = problem.evaluate(&p_minus).unwrap_or(f64::NAN);

        entries.push(SensitivityEntry {
            parameter: p.name.clone(),
            base_value: params[i],
            objective_delta_plus: obj_p - base_obj,
            objective_delta_minus: obj_m - base_obj,
        });
    }
    Ok(entries)
}

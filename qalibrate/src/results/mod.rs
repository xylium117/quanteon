//! Calibration result structures, uncertainty quantification, and JSON serialization.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::problem::{CalibrationMethod, CalibrationObjective};

pub const RESULT_VERSION: &str = "1.0";

/// Convergence status of an estimation run.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConvergenceStatus {
    Converged,
    MaxIterationsReached,
    BoundaryConvergence,
    IdentifiabilityWarning,
    NumericalFailure,
    InvalidObjective,
}

/// Confidence or credible interval.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ConfidenceInterval {
    pub level: f64,
    pub lower: f64,
    pub upper: f64,
}

/// Estimated parameter with optional standard error and interval.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParameterEstimate {
    pub name: String,
    pub value: f64,
    pub std_error: Option<f64>,
    pub confidence_interval: Option<ConfidenceInterval>,
    pub fixed: bool,
}

/// Uncertainty summary across free parameters.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UncertaintyEstimate {
    /// Row-major `k x k` covariance matrix for free parameters.
    pub covariance_matrix: Vec<Vec<f64>>,
    pub parameter_names: Vec<String>,
    pub method: String,
}

/// Optimization execution metadata.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OptimizationSummary {
    pub solver: String,
    pub iterations: usize,
    pub evaluations: usize,
    pub gradient_norm: Option<f64>,
    pub elapsed_ms: f64,
}

/// Information criteria summary.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct InformationCriteriaSummary {
    pub aic: Option<f64>,
    pub aicc: Option<f64>,
    pub bic: Option<f64>,
    pub dic: Option<f64>,
    pub waic: Option<f64>,
    pub psis_loo: Option<f64>,
}

/// Posterior summary for a single parameter (Bayesian inference).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PosteriorParameterSummary {
    pub name: String,
    pub mean: f64,
    pub median: f64,
    pub std_dev: f64,
    pub q05: f64,
    pub q95: f64,
    pub hdi_95: ConfidenceInterval,
    pub ess_bulk: Option<f64>,
    pub ess_tail: Option<f64>,
    pub r_hat: Option<f64>,
    pub mcse: Option<f64>,
}

/// Complete posterior representation (chains x draws x params).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PosteriorSummary {
    pub chains: usize,
    pub draws_per_chain: usize,
    pub warmup: usize,
    pub divergences: usize,
    pub acceptance_rate: f64,
    pub parameter_summaries: Vec<PosteriorParameterSummary>,
    /// Stored posterior draws `[chain][draw][param]`.
    pub samples: Vec<Vec<Vec<f64>>>,
}

/// Unified calibration result returned by all Qalibrate estimators.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CalibrationResult {
    pub version: String,
    pub model_name: String,
    pub method: CalibrationMethod,
    pub objective: CalibrationObjective,
    pub status: ConvergenceStatus,
    pub objective_value: f64,
    pub log_likelihood: Option<f64>,
    pub estimates: Vec<ParameterEstimate>,
    pub uncertainty: Option<UncertaintyEstimate>,
    pub information_criteria: Option<InformationCriteriaSummary>,
    pub posterior: Option<PosteriorSummary>,
    pub optimization: Option<OptimizationSummary>,
    pub diagnostics: Vec<DiagnosticNote>,
    pub metadata: HashMap<String, String>,
}

/// Concise diagnostic message attached to a result.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiagnosticNote {
    pub metric: String,
    pub severity: String,
    pub message: String,
}

impl CalibrationResult {
    /// Return estimated parameter values in model parameter order.
    pub fn parameter_values(&self) -> Vec<f64> {
        self.estimates.iter().map(|e| e.value).collect()
    }

    /// Look up an estimated parameter value by name.
    pub fn get(&self, name: &str) -> Option<f64> {
        self.estimates
            .iter()
            .find(|e| e.name == name)
            .map(|e| e.value)
    }

    /// Serialize result to pretty JSON.
    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Deserialize result from JSON.
    pub fn from_json(json: &str) -> Result<Self> {
        Ok(serde_json::from_str(json)?)
    }
}

//! Calibration diagnostics, reports, JSON/CSV export, and `qvizz` visualization data.

pub mod convergence;
pub mod identification;
pub mod information;
pub mod residuals;
pub mod sensitivity;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::results::CalibrationResult;

/// Structured diagnostic metric with interpretation and severity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticMetric {
    pub metric: String,
    pub value: Option<f64>,
    pub severity: String,
    pub interpretation: String,
    pub methodology: String,
}

/// Unified diagnostic report for a calibration run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub model_name: String,
    pub metrics: Vec<DiagnosticMetric>,
    pub warnings: Vec<String>,
}

impl DiagnosticReport {
    /// Build a [`DiagnosticReport`] from a [`CalibrationResult`].
    pub fn from_result(result: &CalibrationResult) -> Self {
        let conv = convergence::analyze_convergence(result);
        let mut metrics = Vec::new();
        let mut warnings = conv.warnings;

        if let Some(rhat) = conv.max_r_hat {
            metrics.push(DiagnosticMetric {
                metric: "max_split_r_hat".to_string(),
                value: Some(rhat),
                severity: if rhat <= 1.05 { "ok" } else { "warning" }.to_string(),
                interpretation: "Values <= 1.05 indicate adequate chain mixing".to_string(),
                methodology: "Gelman-Rubin split R-hat".to_string(),
            });
        }
        if let Some(ess) = conv.min_ess_bulk {
            metrics.push(DiagnosticMetric {
                metric: "min_ess_bulk".to_string(),
                value: Some(ess),
                severity: if ess >= 100.0 { "ok" } else { "warning" }.to_string(),
                interpretation: "Effective number of independent posterior draws".to_string(),
                methodology: "Geyer initial positive sequence autocorrelation".to_string(),
            });
        }
        if let Some(ref ic) = result.information_criteria {
            if let Some(aic) = ic.aic {
                metrics.push(DiagnosticMetric {
                    metric: "aic".to_string(),
                    value: Some(aic),
                    severity: "info".to_string(),
                    interpretation: "Lower AIC indicates better penalized fit".to_string(),
                    methodology: "2k - 2*logL".to_string(),
                });
            }
            if let Some(bic) = ic.bic {
                metrics.push(DiagnosticMetric {
                    metric: "bic".to_string(),
                    value: Some(bic),
                    severity: "info".to_string(),
                    interpretation: "Lower BIC indicates better penalized fit".to_string(),
                    methodology: "k*ln(n) - 2*logL".to_string(),
                });
            }
        }
        if let Some(ref unc) = result.uncertainty {
            let id = identification::analyze_identification(
                &unc.parameter_names,
                &unc.covariance_matrix,
            );
            warnings.extend(id.weak_identification_warnings);
            if let Some(cond) = id.condition_number {
                metrics.push(DiagnosticMetric {
                    metric: "hessian_condition_number".to_string(),
                    value: Some(cond),
                    severity: if cond < 1e6 { "ok" } else { "warning" }.to_string(),
                    interpretation: "Condition number < 1e6 indicates well-identified parameters"
                        .to_string(),
                    methodology: "SVD ratio of covariance matrix".to_string(),
                });
            }
        }

        Self {
            model_name: result.model_name.clone(),
            metrics,
            warnings,
        }
    }

    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn to_csv(&self) -> String {
        let mut out = String::from("metric,value,severity,interpretation,methodology\n");
        for m in &self.metrics {
            let val = m.value.map(|v| format!("{v:.6}")).unwrap_or_default();
            out.push_str(&format!(
                "{},{},{},\"{}\",\"{}\"\n",
                m.metric, val, m.severity, m.interpretation, m.methodology
            ));
        }
        out
    }
}

/// Produce `qvizz::ChartData` payloads for posterior traces, densities, and parameter correlations.
#[cfg(feature = "qvizz")]
pub fn to_qvizz_posterior_charts(result: &CalibrationResult) -> Vec<(String, qvizz::ChartData)> {
    let mut charts = Vec::new();
    if let Some(ref post) = result.posterior {
        for (p_idx, summary) in post.parameter_summaries.iter().enumerate() {
            let mut series = Vec::with_capacity(post.samples.len());
            let mut all_draws = Vec::new();
            for (c_idx, chain) in post.samples.iter().enumerate() {
                let y: Vec<f64> = chain.iter().map(|d| d[p_idx]).collect();
                all_draws.extend_from_slice(&y);
                let x: Vec<f64> = (0..y.len()).map(|i| i as f64).collect();
                series.push(qvizz::SeriesData {
                    name: format!("Chain {}", c_idx + 1),
                    x,
                    y,
                    group: None,
                    lower: None,
                    upper: None,
                });
            }
            charts.push((
                format!("{}_trace", summary.name),
                qvizz::ChartData::Series(series),
            ));
            charts.push((
                format!("{}_posterior", summary.name),
                qvizz::ChartData::from_values(all_draws),
            ));
        }
    }
    if let Some(ref unc) = result.uncertainty {
        let id = identification::analyze_identification(
            &unc.parameter_names,
            &unc.covariance_matrix,
        );
        let flat: Vec<f64> = id.correlations.into_iter().flatten().collect();
        charts.push((
            "parameter_correlation".to_string(),
            qvizz::ChartData::Matrix(qvizz::MatrixData {
                row_labels: unc.parameter_names.clone(),
                col_labels: unc.parameter_names.clone(),
                values: flat,
                x_coords: None,
                y_coords: None,
                value_meta: Default::default(),
            }),
        ));
    }
    charts
}

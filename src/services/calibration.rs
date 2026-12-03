//! Calibration service delegating to `qalibrate` with bounded background jobs.

use crate::api::rest::error::ApiResult;
use crate::api::rest::validation::CalibrationJobRequest;
use crate::infra::{JobId, JobManager};
use qalibrate::estimators::MLEEstimator;
use qalibrate::models::{Garch11, HestonModel, SabrModel};
use qalibrate::problem::{CalibrationData, CalibrationProblem};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CalibrationJobResponse {
    pub job_id: String,
    pub status: CalibrationStatus,
    pub message: String,
}

#[derive(Clone)]
pub struct CalibrationService {
    jobs: JobManager,
}

impl CalibrationService {
    pub fn new(jobs: JobManager) -> Self {
        Self { jobs }
    }

    pub async fn submit_job(
        &self,
        request: CalibrationJobRequest,
    ) -> ApiResult<CalibrationJobResponse> {
        let job_id: JobId = self.jobs.submit("calibration", move |ctx| async move {
            ctx.report_progress(0.1, format!("Calibrating {}", request.model));
            let res = tokio::task::spawn_blocking(move || {
                let values: Vec<f64> = request
                    .market_data
                    .get("values")
                    .or_else(|| request.market_data.get("returns"))
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|x| x.as_f64()).collect())
                    .unwrap_or_default();

                let data = CalibrationData::Univariate {
                    values,
                    timestamps_ms: None,
                    frequency: Some("1d".to_string()),
                    unit: Some("log_return".to_string()),
                };

                let model_lower = request.model.to_lowercase();
                let est = MLEEstimator::new();

                let result = match model_lower.as_str() {
                    "garch" | "garch11" => {
                        let problem = CalibrationProblem::new(std::sync::Arc::new(Garch11), data)
                            .map_err(|e| e.to_string())?;
                        est.estimate(&problem).map_err(|e| e.to_string())?
                    }
                    "sabr" => {
                        let problem = CalibrationProblem::new(std::sync::Arc::new(SabrModel), data)
                            .map_err(|e| e.to_string())?;
                        est.estimate(&problem).map_err(|e| e.to_string())?
                    }
                    "heston" => {
                        let problem =
                            CalibrationProblem::new(std::sync::Arc::new(HestonModel), data)
                                .map_err(|e| e.to_string())?;
                        est.estimate(&problem).map_err(|e| e.to_string())?
                    }
                    _ => return Err(format!("Unsupported calibration model '{}'", request.model)),
                };

                serde_json::to_value(result).map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())??;

            Ok(res)
        });

        Ok(CalibrationJobResponse {
            job_id,
            status: CalibrationStatus::Pending,
            message: "Calibration job submitted".to_string(),
        })
    }

    pub fn list_models(&self) -> Vec<serde_json::Value> {
        vec![
            serde_json::json!({"name": "Garch11", "category": "Volatility", "methods": ["mle", "bayesian"]}),
            serde_json::json!({"name": "Heston", "category": "StochasticVolatility", "methods": ["mle", "least_squares"]}),
            serde_json::json!({"name": "Sabr", "category": "StochasticVolatility", "methods": ["mle", "least_squares"]}),
            serde_json::json!({"name": "MertonJumpDiffusion", "category": "JumpDiffusion", "methods": ["mle"]}),
        ]
    }
}

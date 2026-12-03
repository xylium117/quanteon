//! Statistics service delegating to `quantcore::stats`.

use crate::api::rest::error::{ApiError, ApiResult};
use quantcore::stats::{kurtosis, mean, median, pearson, skewness, spearman, std, variance};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DescriptiveStatsResult {
    pub count: usize,
    pub mean: f64,
    pub median: f64,
    pub variance: f64,
    pub std_dev: f64,
    pub skewness: f64,
    pub kurtosis: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CorrelationResult {
    pub pearson: f64,
    pub spearman: f64,
}

#[derive(Clone, Default)]
pub struct StatisticsService;

impl StatisticsService {
    pub fn new() -> Self {
        Self
    }

    pub async fn descriptive(&self, data: &[f64]) -> ApiResult<DescriptiveStatsResult> {
        if data.is_empty() {
            return Err(ApiError::BadRequest(
                "Input data cannot be empty".to_string(),
            ));
        }
        let m = mean(data, None).map_err(|e| ApiError::Computation(e.to_string()))?;
        let med = median(data, None).map_err(|e| ApiError::Computation(e.to_string()))?;
        let var = variance(data, None).map_err(|e| ApiError::Computation(e.to_string()))?;
        let sd = std(data, None).map_err(|e| ApiError::Computation(e.to_string()))?;
        let skew = skewness(data, None).unwrap_or(0.0);
        let kurt = kurtosis(data, None).unwrap_or(0.0);
        let min = data.iter().copied().fold(f64::INFINITY, f64::min);
        let max = data.iter().copied().fold(f64::NEG_INFINITY, f64::max);

        Ok(DescriptiveStatsResult {
            count: data.len(),
            mean: m,
            median: med,
            variance: var,
            std_dev: sd,
            skewness: skew,
            kurtosis: kurt,
            min,
            max,
        })
    }

    pub async fn correlation(&self, x: &[f64], y: &[f64]) -> ApiResult<CorrelationResult> {
        if x.len() != y.len() || x.len() < 2 {
            return Err(ApiError::BadRequest(
                "x and y must have identical length >= 2".to_string(),
            ));
        }
        let p = pearson(x, y, None).map_err(|e| ApiError::Computation(e.to_string()))?;
        let s = spearman(x, y, None).map_err(|e| ApiError::Computation(e.to_string()))?;
        Ok(CorrelationResult {
            pearson: p,
            spearman: s,
        })
    }
}

//! Compute service delegating to `quantcore::compute`.

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::validation::{
    AnalyticalPricingRequest, GreeksRequest, MonteCarloRequest, OptionType as ApiOptionType,
};
use crate::infra::{JobId, JobManager};
use quantcore::compute::analytical::OptionType as CoreOptionType;
use quantcore::compute::european::black_scholes;
use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::{Pcg64, Rng};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Percentile {
    pub percentile: f64,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MonteCarloStatistics {
    pub mean: f64,
    pub std_dev: f64,
    pub min: f64,
    pub max: f64,
    pub percentiles: Vec<Percentile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MonteCarloResult {
    pub paths: Vec<Vec<f64>>,
    pub statistics: MonteCarloStatistics,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MonteCarloChunk {
    pub path_index: usize,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PricingResult {
    pub price: f64,
    pub greeks: Option<HashMap<String, f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GreeksResult {
    pub greeks: HashMap<String, f64>,
}

#[derive(Clone)]
pub struct ComputeService {
    jobs: JobManager,
}

impl ComputeService {
    pub fn new(jobs: JobManager) -> Self {
        Self { jobs }
    }

    pub fn run_monte_carlo_sync(request: &MonteCarloRequest) -> ApiResult<MonteCarloResult> {
        let n_paths = request.n_paths;
        let n_steps = request.n_steps;
        let s0 = request.initial_value;
        let r = request.drift;
        let sigma = request.volatility;
        let t = request.time_horizon;
        let dt = t / (n_steps as f64);
        let drift = (r - 0.5 * sigma * sigma) * dt;
        let vol_sqrt_dt = sigma * dt.sqrt();

        let normal = Normal::new(0.0, 1.0).map_err(|e| ApiError::Computation(e.to_string()))?;
        let mut rng = match request.seed {
            Some(s) => Pcg64::seed_from_u64(s),
            None => Pcg64::seed_from_u64(42),
        };

        let store_paths = n_paths <= 1000 && n_steps <= 1000;
        let mut paths = if store_paths {
            Vec::with_capacity(n_paths)
        } else {
            Vec::new()
        };
        let mut terminal = Vec::with_capacity(n_paths);

        for _ in 0..n_paths {
            let mut s = s0;
            let mut path = if store_paths {
                Vec::with_capacity(n_steps + 1)
            } else {
                Vec::new()
            };
            if store_paths {
                path.push(s);
            }
            for _ in 0..n_steps {
                let z = normal.sample(&mut rng);
                s *= (drift + vol_sqrt_dt * z).exp();
                if store_paths {
                    path.push(s);
                }
            }
            terminal.push(s);
            if store_paths {
                paths.push(path);
            }
        }

        terminal.sort_by(|a, b| a.total_cmp(b));
        let n = terminal.len() as f64;
        let mean = terminal.iter().sum::<f64>() / n;
        let var = terminal.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / n;
        let std_dev = var.sqrt();
        let min = terminal.first().copied().unwrap_or(0.0);
        let max = terminal.last().copied().unwrap_or(0.0);

        let pct = |p: f64| -> f64 {
            let idx = ((p / 100.0) * (terminal.len().saturating_sub(1) as f64)).round() as usize;
            terminal.get(idx).copied().unwrap_or(0.0)
        };

        Ok(MonteCarloResult {
            paths,
            statistics: MonteCarloStatistics {
                mean,
                std_dev,
                min,
                max,
                percentiles: vec![
                    Percentile {
                        percentile: 5.0,
                        value: pct(5.0),
                    },
                    Percentile {
                        percentile: 25.0,
                        value: pct(25.0),
                    },
                    Percentile {
                        percentile: 50.0,
                        value: pct(50.0),
                    },
                    Percentile {
                        percentile: 75.0,
                        value: pct(75.0),
                    },
                    Percentile {
                        percentile: 95.0,
                        value: pct(95.0),
                    },
                ],
            },
        })
    }

    pub async fn monte_carlo(&self, request: MonteCarloRequest) -> ApiResult<MonteCarloResult> {
        tokio::task::spawn_blocking(move || Self::run_monte_carlo_sync(&request))
            .await
            .map_err(|e| ApiError::Computation(format!("Task join error: {}", e)))?
    }

    pub fn submit_monte_carlo_job(&self, request: MonteCarloRequest) -> JobId {
        self.jobs.submit("monte_carlo", move |ctx| async move {
            ctx.report_progress(0.2, "Running Monte Carlo paths");
            let res = tokio::task::spawn_blocking(move || Self::run_monte_carlo_sync(&request))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        })
    }

    pub async fn analytical_price(
        &self,
        request: AnalyticalPricingRequest,
    ) -> ApiResult<PricingResult> {
        let opt = match request.option_type {
            ApiOptionType::EuropeanCall | ApiOptionType::AmericanCall => CoreOptionType::Call,
            ApiOptionType::EuropeanPut | ApiOptionType::AmericanPut => CoreOptionType::Put,
        };
        let carry = request.risk_free_rate - request.dividend_yield;
        let res = black_scholes(
            request.spot,
            request.strike,
            request.time_to_expiry,
            request.risk_free_rate,
            request.volatility,
            opt,
            Some(carry),
        )
        .map_err(|e| ApiError::Computation(e.to_string()))?;

        let mut greeks = HashMap::new();
        greeks.insert("delta".to_string(), res.delta);
        greeks.insert("gamma".to_string(), res.gamma);
        greeks.insert("vega".to_string(), res.vega);
        greeks.insert("theta".to_string(), res.theta);
        greeks.insert("rho".to_string(), res.rho);

        Ok(PricingResult {
            price: res.price,
            greeks: Some(greeks),
        })
    }

    pub async fn greeks(&self, request: GreeksRequest) -> ApiResult<GreeksResult> {
        let opt = match request.option_type {
            ApiOptionType::EuropeanCall | ApiOptionType::AmericanCall => CoreOptionType::Call,
            ApiOptionType::EuropeanPut | ApiOptionType::AmericanPut => CoreOptionType::Put,
        };
        let carry = request.risk_free_rate - request.dividend_yield;
        let res = black_scholes(
            request.spot,
            request.strike,
            request.time_to_expiry,
            request.risk_free_rate,
            request.volatility,
            opt,
            Some(carry),
        )
        .map_err(|e| ApiError::Computation(e.to_string()))?;

        let mut greeks = HashMap::new();
        greeks.insert("delta".to_string(), res.delta);
        greeks.insert("gamma".to_string(), res.gamma);
        greeks.insert("vega".to_string(), res.vega);
        greeks.insert("theta".to_string(), res.theta);
        greeks.insert("rho".to_string(), res.rho);
        Ok(GreeksResult { greeks })
    }
}

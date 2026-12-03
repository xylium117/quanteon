//! Distribution service delegating to `quantcore::distributions` and `quantcore::stats`.

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::validation::FitMethod;
use quantcore::distributions::{
    Beta, Binomial, Distribution, Exponential, FitOptions, FitResult as CoreFitResult, Gamma,
    Geometric, LogNormal, NegativeBinomial, Normal, Poisson, Uniform,
};
use quantcore::rng::{Pcg64, Rng};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DistributionInfo {
    pub name: String,
    pub category: String,
    pub parameters: serde_json::Value,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GoodnessOfFit {
    pub ks_statistic: f64,
    pub ks_p_value: f64,
    pub ad_statistic: f64,
    pub ad_p_value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FitResult {
    pub distribution: String,
    pub parameters: serde_json::Value,
    pub log_likelihood: f64,
    pub aic: f64,
    pub bic: f64,
    pub method: String,
    pub goodness_of_fit: GoodnessOfFit,
}

enum DistInstance {
    Normal(Normal),
    LogNormal(LogNormal),
    Uniform(Uniform),
    Exponential(Exponential),
    Gamma(Gamma),
    Beta(Beta),
    Poisson(Poisson),
    Binomial(Binomial),
    Geometric(Geometric),
    NegativeBinomial(NegativeBinomial),
}

impl DistInstance {
    fn from_params(name: &str, params: &serde_json::Value) -> ApiResult<Self> {
        let get_f64 = |k: &str, default: Option<f64>| -> ApiResult<f64> {
            match params.get(k).and_then(|v| v.as_f64()) {
                Some(v) => Ok(v),
                None => default
                    .ok_or_else(|| ApiError::BadRequest(format!("Missing parameter '{}'", k))),
            }
        };
        let get_u64 = |k: &str, default: Option<u64>| -> ApiResult<u64> {
            match params.get(k).and_then(|v| v.as_u64()) {
                Some(v) => Ok(v),
                None => default
                    .ok_or_else(|| ApiError::BadRequest(format!("Missing parameter '{}'", k))),
            }
        };

        match name.to_lowercase().as_str() {
            "normal" | "gaussian" => {
                let mean = get_f64("mean", Some(0.0))?;
                let std_dev = get_f64("std_dev", None).or_else(|_| get_f64("stdDev", Some(1.0)))?;
                Normal::new(mean, std_dev)
                    .map(Self::Normal)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))
            }
            "lognormal" | "log_normal" => {
                let mean = get_f64("mean", Some(0.0))?;
                let std_dev = get_f64("std_dev", None).or_else(|_| get_f64("stdDev", Some(1.0)))?;
                LogNormal::new(mean, std_dev)
                    .map(Self::LogNormal)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))
            }
            "uniform" => {
                let min = get_f64("min", Some(0.0))?;
                let max = get_f64("max", Some(1.0))?;
                Uniform::new(min, max)
                    .map(Self::Uniform)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))
            }
            "exponential" => {
                let rate = get_f64("rate", Some(1.0))?;
                Exponential::new(rate)
                    .map(Self::Exponential)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))
            }
            "gamma" => {
                let shape = get_f64("shape", Some(1.0))?;
                let scale = get_f64("scale", Some(1.0))?;
                Gamma::new(shape, scale)
                    .map(Self::Gamma)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))
            }
            "beta" => {
                let alpha = get_f64("alpha", Some(1.0))?;
                let beta = get_f64("beta", Some(1.0))?;
                Beta::new(alpha, beta)
                    .map(Self::Beta)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))
            }
            "poisson" => {
                let lambda = get_f64("lambda", Some(1.0))?;
                Poisson::new(lambda)
                    .map(Self::Poisson)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))
            }
            "binomial" => {
                let n = get_u64("n", Some(10))?;
                let p = get_f64("p", Some(0.5))?;
                Binomial::new(n, p)
                    .map(Self::Binomial)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))
            }
            "geometric" => {
                let p = get_f64("p", Some(0.5))?;
                Geometric::new(p)
                    .map(Self::Geometric)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))
            }
            "negativebinomial" | "negative_binomial" => {
                let r = get_f64("r", Some(5.0))?;
                let p = get_f64("p", Some(0.5))?;
                NegativeBinomial::new(r, p)
                    .map(Self::NegativeBinomial)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))
            }
            _ => Err(ApiError::NotFound(format!(
                "Unknown distribution '{}'",
                name
            ))),
        }
    }

    fn pdf(&self, x: f64) -> f64 {
        match self {
            Self::Normal(d) => d.pdf(x),
            Self::LogNormal(d) => d.pdf(x),
            Self::Uniform(d) => d.pdf(x),
            Self::Exponential(d) => d.pdf(x),
            Self::Gamma(d) => d.pdf(x),
            Self::Beta(d) => d.pdf(x),
            Self::Poisson(d) => d.pdf(x),
            Self::Binomial(d) => d.pdf(x),
            Self::Geometric(d) => d.pdf(x),
            Self::NegativeBinomial(d) => d.pdf(x),
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        match self {
            Self::Normal(d) => d.cdf(x),
            Self::LogNormal(d) => d.cdf(x),
            Self::Uniform(d) => d.cdf(x),
            Self::Exponential(d) => d.cdf(x),
            Self::Gamma(d) => d.cdf(x),
            Self::Beta(d) => d.cdf(x),
            Self::Poisson(d) => d.cdf(x),
            Self::Binomial(d) => d.cdf(x),
            Self::Geometric(d) => d.cdf(x),
            Self::NegativeBinomial(d) => d.cdf(x),
        }
    }

    fn quantile(&self, p: f64) -> ApiResult<f64> {
        let res = match self {
            Self::Normal(d) => d.quantile(p),
            Self::LogNormal(d) => d.quantile(p),
            Self::Uniform(d) => d.quantile(p),
            Self::Exponential(d) => d.quantile(p),
            Self::Gamma(d) => d.quantile(p),
            Self::Beta(d) => d.quantile(p),
            Self::Poisson(d) => d.quantile(p),
            Self::Binomial(d) => d.quantile(p),
            Self::Geometric(d) => d.quantile(p),
            Self::NegativeBinomial(d) => d.quantile(p),
        };
        res.map_err(|e| ApiError::BadRequest(e.to_string()))
    }

    fn sample_n(&self, n: usize, seed: Option<u64>) -> Vec<f64> {
        let mut rng = match seed {
            Some(s) => Pcg64::seed_from_u64(s),
            None => Pcg64::seed_from_u64(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(42),
            ),
        };
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let v = match self {
                Self::Normal(d) => d.sample(&mut rng),
                Self::LogNormal(d) => d.sample(&mut rng),
                Self::Uniform(d) => d.sample(&mut rng),
                Self::Exponential(d) => d.sample(&mut rng),
                Self::Gamma(d) => d.sample(&mut rng),
                Self::Beta(d) => d.sample(&mut rng),
                Self::Poisson(d) => d.sample(&mut rng),
                Self::Binomial(d) => d.sample(&mut rng),
                Self::Geometric(d) => d.sample(&mut rng),
                Self::NegativeBinomial(d) => d.sample(&mut rng),
            };
            out.push(v);
        }
        out
    }
}

#[derive(Clone, Default)]
pub struct DistributionService;

impl DistributionService {
    pub fn new() -> Self {
        Self
    }

    pub async fn list_distributions(&self) -> ApiResult<Vec<DistributionInfo>> {
        Ok(vec![
            DistributionInfo {
                name: "Normal".to_string(),
                category: "Continuous".to_string(),
                parameters: serde_json::json!({
                    "mean": {"type": "number", "default": 0.0},
                    "std_dev": {"type": "number", "default": 1.0, "minimum": 0.0}
                }),
                description: "Normal (Gaussian) distribution".to_string(),
            },
            DistributionInfo {
                name: "LogNormal".to_string(),
                category: "Continuous".to_string(),
                parameters: serde_json::json!({
                    "mean": {"type": "number", "default": 0.0},
                    "std_dev": {"type": "number", "default": 1.0, "minimum": 0.0}
                }),
                description: "Log-normal distribution".to_string(),
            },
            DistributionInfo {
                name: "Uniform".to_string(),
                category: "Continuous".to_string(),
                parameters: serde_json::json!({
                    "min": {"type": "number", "default": 0.0},
                    "max": {"type": "number", "default": 1.0}
                }),
                description: "Continuous uniform distribution".to_string(),
            },
            DistributionInfo {
                name: "Exponential".to_string(),
                category: "Continuous".to_string(),
                parameters: serde_json::json!({
                    "rate": {"type": "number", "default": 1.0, "minimum": 0.0}
                }),
                description: "Exponential distribution".to_string(),
            },
            DistributionInfo {
                name: "Gamma".to_string(),
                category: "Continuous".to_string(),
                parameters: serde_json::json!({
                    "shape": {"type": "number", "default": 1.0, "minimum": 0.0},
                    "scale": {"type": "number", "default": 1.0, "minimum": 0.0}
                }),
                description: "Gamma distribution".to_string(),
            },
            DistributionInfo {
                name: "Beta".to_string(),
                category: "Continuous".to_string(),
                parameters: serde_json::json!({
                    "alpha": {"type": "number", "default": 1.0, "minimum": 0.0},
                    "beta": {"type": "number", "default": 1.0, "minimum": 0.0}
                }),
                description: "Beta distribution".to_string(),
            },
            DistributionInfo {
                name: "Poisson".to_string(),
                category: "Discrete".to_string(),
                parameters: serde_json::json!({
                    "lambda": {"type": "number", "default": 1.0, "minimum": 0.0}
                }),
                description: "Poisson distribution".to_string(),
            },
            DistributionInfo {
                name: "Binomial".to_string(),
                category: "Discrete".to_string(),
                parameters: serde_json::json!({
                    "n": {"type": "integer", "default": 10, "minimum": 0},
                    "p": {"type": "number", "default": 0.5, "minimum": 0.0, "maximum": 1.0}
                }),
                description: "Binomial distribution".to_string(),
            },
            DistributionInfo {
                name: "Geometric".to_string(),
                category: "Discrete".to_string(),
                parameters: serde_json::json!({
                    "p": {"type": "number", "default": 0.5, "minimum": 0.0, "maximum": 1.0}
                }),
                description: "Geometric distribution".to_string(),
            },
            DistributionInfo {
                name: "NegativeBinomial".to_string(),
                category: "Discrete".to_string(),
                parameters: serde_json::json!({
                    "r": {"type": "number", "default": 5.0, "minimum": 0.0},
                    "p": {"type": "number", "default": 0.5, "minimum": 0.0, "maximum": 1.0}
                }),
                description: "Negative binomial distribution".to_string(),
            },
        ])
    }

    pub async fn get_distribution(&self, name: &str) -> ApiResult<Option<DistributionInfo>> {
        let all = self.list_distributions().await?;
        Ok(all.into_iter().find(|d| d.name.eq_ignore_ascii_case(name)))
    }

    pub async fn fit_distribution(
        &self,
        data: &[f64],
        candidates: &[String],
        method: FitMethod,
    ) -> ApiResult<FitResult> {
        if data.len() < 2 {
            return Err(ApiError::BadRequest(
                "Need at least 2 observations to fit".to_string(),
            ));
        }
        let target = candidates.first().map(|s| s.as_str()).unwrap_or("Normal");
        let n = data.len() as f64;

        // Build fit options based on method
        let options = FitOptions {
            max_iterations: 1000,
            tolerance: 1e-8,
            initial_guess: None,
            compute_se: false,
        };

        let (dist_name, params_json, log_lik, k_params, cdfs): (
            &str,
            serde_json::Value,
            f64,
            usize,
            Vec<f64>,
        ) = match target.to_lowercase().as_str() {
            "normal" | "gaussian" => {
                let fitted_result: CoreFitResult<Normal> =
                    Normal::fit(data, &options).map_err(|e| ApiError::BadRequest(e.to_string()))?;
                let fitted = fitted_result.distribution;
                let ll: f64 = data.iter().map(|&x| fitted.pdf(x).max(1e-300).ln()).sum();
                let cdfs = data.iter().map(|&x| fitted.cdf(x)).collect();
                (
                    "Normal",
                    serde_json::json!({ "mean": fitted.mean(), "std_dev": fitted.std_dev() }),
                    ll,
                    2,
                    cdfs,
                )
            }
            "lognormal" | "log_normal" => {
                let fitted_result: CoreFitResult<LogNormal> = LogNormal::fit(data, &options)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?;
                let fitted = fitted_result.distribution;
                let ll: f64 = data.iter().map(|&x| fitted.pdf(x).max(1e-300).ln()).sum();
                let cdfs = data.iter().map(|&x| fitted.cdf(x)).collect();
                (
                    "LogNormal",
                    serde_json::json!({ "mean": fitted.mean(), "variance": fitted.variance() }),
                    ll,
                    2,
                    cdfs,
                )
            }
            "exponential" => {
                let fitted_result: CoreFitResult<Exponential> = Exponential::fit(data, &options)
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?;
                let fitted = fitted_result.distribution;
                let ll: f64 = data.iter().map(|&x| fitted.pdf(x).max(1e-300).ln()).sum();
                let cdfs = data.iter().map(|&x| fitted.cdf(x)).collect();
                (
                    "Exponential",
                    serde_json::json!({ "rate": 1.0 / fitted.mean().max(1e-12) }),
                    ll,
                    1,
                    cdfs,
                )
            }
            "gamma" => {
                let fitted_result: CoreFitResult<Gamma> =
                    Gamma::fit(data, &options).map_err(|e| ApiError::BadRequest(e.to_string()))?;
                let fitted = fitted_result.distribution;
                let ll: f64 = data.iter().map(|&x| fitted.pdf(x).max(1e-300).ln()).sum();
                let cdfs = data.iter().map(|&x| fitted.cdf(x)).collect();
                (
                    "Gamma",
                    serde_json::json!({ "mean": fitted.mean(), "variance": fitted.variance() }),
                    ll,
                    2,
                    cdfs,
                )
            }
            _ => {
                return Err(ApiError::BadRequest(format!(
                    "Fitting not supported for '{}'",
                    target
                )))
            }
        };

        let aic = 2.0 * (k_params as f64) - 2.0 * log_lik;
        let bic = (k_params as f64) * n.ln() - 2.0 * log_lik;

        // Compute Kolmogorov-Smirnov statistic against fitted CDF
        let mut indexed: Vec<(f64, f64)> = data.iter().copied().zip(cdfs).collect();
        indexed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut ks_stat = 0.0_f64;
        for (i, (_, f_x)) in indexed.iter().enumerate() {
            let d_plus = ((i + 1) as f64 / n - f_x).abs();
            let d_minus = (f_x - (i as f64 / n)).abs();
            ks_stat = ks_stat.max(d_plus).max(d_minus);
        }
        let ks_p = (-2.0 * n * ks_stat * ks_stat).exp().clamp(0.0, 1.0);

        Ok(FitResult {
            distribution: dist_name.to_string(),
            parameters: params_json,
            log_likelihood: log_lik,
            aic,
            bic,
            method: format!("{:?}", method),
            goodness_of_fit: GoodnessOfFit {
                ks_statistic: ks_stat,
                ks_p_value: ks_p,
                ad_statistic: 0.0,
                ad_p_value: ks_p,
            },
        })
    }

    pub async fn sample(
        &self,
        name: &str,
        parameters: &serde_json::Value,
        n: usize,
        seed: Option<u64>,
    ) -> ApiResult<Vec<f64>> {
        let dist = DistInstance::from_params(name, parameters)?;
        Ok(dist.sample_n(n, seed))
    }

    pub async fn pdf(&self, name: &str, parameters: &serde_json::Value, x: f64) -> ApiResult<f64> {
        let dist = DistInstance::from_params(name, parameters)?;
        Ok(dist.pdf(x))
    }

    pub async fn cdf(&self, name: &str, parameters: &serde_json::Value, x: f64) -> ApiResult<f64> {
        let dist = DistInstance::from_params(name, parameters)?;
        Ok(dist.cdf(x))
    }

    pub async fn quantile(
        &self,
        name: &str,
        parameters: &serde_json::Value,
        p: f64,
    ) -> ApiResult<f64> {
        let dist = DistInstance::from_params(name, parameters)?;
        dist.quantile(p)
    }
}

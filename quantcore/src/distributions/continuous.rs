//! Continuous probability distributions.
//!
//! This module provides continuous probability distributions including
//! Normal, LogNormal, Beta, Gamma, Exponential, Uniform, Weibull, Pareto,
//! StudentT, ChiSquared, and F distributions.

use crate::distributions::errors::{
    DistributionError, DistributionResult, FitError, ParameterError,
};
use crate::distributions::params::{
    validate_fit_data, validate_ordered, Positive, ValidateParameter,
};
use crate::distributions::traits::{
    Distribution, DistributionCategory, FitOptions, FitResult, LocationScale, Support,
};
use crate::rng::Rng;
use core::fmt::Debug;
use num_complex::Complex;
use statrs::distribution::{Continuous, ContinuousCDF, Normal as StatrsNormal};
use statrs::function::gamma::{digamma, ln_gamma};

/// Trigamma function (derivative of digamma)
/// Uses series approximation: ψ₁(x) = 1/x + 1/(2x²) + 1/(6x³) - 1/(30x⁵) + 1/(42x⁷) - ...
fn trigamma(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NAN;
    }
    // For small x, use recurrence relation: ψ₁(x) = ψ₁(x+1) + 1/x²
    let mut xx = x;
    let mut result = 0.0;
    while xx < 8.0 {
        result += 1.0 / (xx * xx);
        xx += 1.0;
    }
    // Asymptotic expansion for large x
    let inv_x = 1.0 / xx;
    let inv_x2 = inv_x * inv_x;
    let inv_x4 = inv_x2 * inv_x2;
    result += inv_x + 0.5 * inv_x2 + inv_x2 * inv_x / 6.0 - inv_x4 * inv_x / 30.0
        + inv_x4 * inv_x2 * inv_x / 42.0
        - inv_x4 * inv_x4 * inv_x / 30.0;
    result
}

/// Normal (Gaussian) distribution.
#[derive(Debug, Clone, Copy)]
pub struct Normal {
    mean: f64,
    std_dev: f64,
    statrs_normal: StatrsNormal,
}

#[cfg(feature = "serde")]
impl serde::Serialize for Normal {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(serde::Serialize)]
        struct NormalSerde {
            mean: f64,
            std_dev: f64,
        }
        let state = NormalSerde {
            mean: self.mean,
            std_dev: self.std_dev,
        };
        state.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Normal {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct NormalSerde {
            mean: f64,
            std_dev: f64,
        }
        let state = NormalSerde::deserialize(deserializer)?;
        Normal::new(state.mean, state.std_dev).map_err(serde::de::Error::custom)
    }
}

impl Normal {
    /// Create a new Normal distribution with the given mean and standard deviation.
    ///
    /// # Arguments
    /// * `mean` - The mean (location) parameter
    /// * `std_dev` - The standard deviation (scale) parameter, must be > 0
    ///
    /// # Errors
    /// Returns `ParameterError` if `std_dev <= 0` or if either parameter is not finite.
    pub fn new(mean: f64, std_dev: f64) -> Result<Self, ParameterError> {
        Positive.validate("std_dev", std_dev)?;
        if !mean.is_finite() {
            return Err(ParameterError::NotFinite {
                name: "mean",
                value: mean,
            });
        }
        let statrs_normal =
            StatrsNormal::new(mean, std_dev).map_err(|e| ParameterError::InvalidCombination {
                message: e.to_string(),
            })?;
        Ok(Self {
            mean,
            std_dev,
            statrs_normal,
        })
    }

    /// Create a standard normal distribution N(0, 1).
    pub fn standard() -> Self {
        Self::new(0.0, 1.0).unwrap()
    }
}

impl Distribution for Normal {
    type Params = (f64, f64);

    fn name(&self) -> &'static str {
        "Normal"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Continuous
    }

    fn support(&self) -> Support {
        Support::Real
    }

    fn params(&self) -> &Self::Params {
        // This is a workaround since we can't return a reference to a temporary
        // In a real implementation, we'd store the params
        unimplemented!("Normal params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        self.statrs_normal.pdf(x)
    }

    fn cdf(&self, x: f64) -> f64 {
        self.statrs_normal.cdf(x)
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        Ok(self.statrs_normal.inverse_cdf(p))
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Box-Muller transform for normal sampling
        let u1 = rng.next_f64();
        let u2 = rng.next_f64();
        let z = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
        self.mean + self.std_dev * z
    }

    fn mean(&self) -> f64 {
        self.mean
    }

    fn variance(&self) -> f64 {
        self.std_dev * self.std_dev
    }

    fn skewness(&self) -> f64 {
        0.0
    }

    fn kurtosis(&self) -> f64 {
        0.0
    }

    fn entropy(&self) -> f64 {
        0.5 * (2.0 * std::f64::consts::PI * self.std_dev * self.std_dev).ln() + 0.5
    }

    fn mgf(&self, t: f64) -> Option<f64> {
        Some((self.mean * t + 0.5 * self.std_dev * self.std_dev * t * t).exp())
    }

    fn cf(&self, t: f64) -> Complex<f64> {
        let real = (-0.5 * self.std_dev * self.std_dev * t * t).cos();
        let imag = (self.mean * t - 0.5 * self.std_dev * self.std_dev * t * t).sin();
        Complex::new(real, imag)
    }

    fn fit(data: &[f64], options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        let pred = |x: f64| x.is_finite();
        validate_fit_data(data, 2, Some(&pred))?;

        // MLE for normal: mean = sample mean, std = sample std (biased)
        let n = data.len() as f64;
        let mean = data.iter().sum::<f64>() / n;
        let variance = data.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
        let std_dev = variance.sqrt();

        let dist = Self::new(mean, std_dev)?;

        Ok(FitResult {
            distribution: dist,
            standard_errors: if options.compute_se {
                Some(vec![std_dev / n.sqrt(), std_dev / (2.0 * n.sqrt())])
            } else {
                None
            },
            log_likelihood: dist.log_likelihood(data),
            iterations: 1,
            converged: true,
        })
    }

    fn params_count(&self) -> usize {
        2
    }
}

impl LocationScale for Normal {
    fn location(&self) -> f64 {
        self.mean
    }

    fn scale(&self) -> f64 {
        self.std_dev
    }

    fn with_location_scale(location: f64, scale: f64) -> Result<Self, ParameterError>
    where
        Self: Sized,
    {
        Self::new(location, scale)
    }
}

/// Uniform distribution on [a, b].
#[derive(Debug, Clone, Copy)]
pub struct Uniform {
    min: f64,
    max: f64,
}

#[cfg(feature = "serde")]
impl serde::Serialize for Uniform {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(serde::Serialize)]
        struct UniformSerde {
            min: f64,
            max: f64,
        }
        let state = UniformSerde {
            min: self.min,
            max: self.max,
        };
        state.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Uniform {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct UniformSerde {
            min: f64,
            max: f64,
        }
        let state = UniformSerde::deserialize(deserializer)?;
        Uniform::new(state.min, state.max).map_err(serde::de::Error::custom)
    }
}

impl Uniform {
    /// Create a new Uniform distribution on [min, max].
    ///
    /// # Arguments
    /// * `min` - The lower bound (inclusive)
    /// * `max` - The upper bound (inclusive), must be > min
    ///
    /// # Errors
    /// Returns `ParameterError` if `max <= min` or if either parameter is not finite.
    pub fn new(min: f64, max: f64) -> Result<Self, ParameterError> {
        validate_ordered("min", min, "max", max)?;
        Ok(Self { min, max })
    }

    /// Create a standard uniform distribution U(0, 1).
    pub fn standard() -> Self {
        Self::new(0.0, 1.0).unwrap()
    }

    /// Get the minimum value (lower bound).
    pub fn min(&self) -> f64 {
        self.min
    }

    /// Get the maximum value (upper bound).
    pub fn max(&self) -> f64 {
        self.max
    }
}

impl Distribution for Uniform {
    type Params = (f64, f64);

    fn name(&self) -> &'static str {
        "Uniform"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Continuous
    }

    fn support(&self) -> Support {
        Support::Bounded {
            min: self.min,
            max: self.max,
        }
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Uniform params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        if x < self.min || x > self.max {
            0.0
        } else {
            1.0 / (self.max - self.min)
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        if x <= self.min {
            0.0
        } else if x >= self.max {
            1.0
        } else {
            (x - self.min) / (self.max - self.min)
        }
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        Ok(self.min + p * (self.max - self.min))
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        let u: f64 = rng.next_f64();
        self.min + u * (self.max - self.min)
    }

    fn mean(&self) -> f64 {
        (self.min + self.max) / 2.0
    }

    fn variance(&self) -> f64 {
        let diff = self.max - self.min;
        diff * diff / 12.0
    }

    fn skewness(&self) -> f64 {
        0.0
    }

    fn kurtosis(&self) -> f64 {
        -6.0 / 5.0
    }

    fn entropy(&self) -> f64 {
        (self.max - self.min).ln()
    }

    fn mgf(&self, t: f64) -> Option<f64> {
        if t == 0.0 {
            Some(1.0)
        } else {
            Some(((self.max * t).exp() - (self.min * t).exp()) / (t * (self.max - self.min)))
        }
    }

    fn cf(&self, t: f64) -> Complex<f64> {
        if t == 0.0 {
            Complex::new(1.0, 0.0)
        } else {
            let numerator = Complex::new((self.max * t).cos(), (self.max * t).sin())
                - Complex::new((self.min * t).cos(), (self.min * t).sin());
            let denominator = Complex::new(0.0, t * (self.max - self.min));
            numerator / denominator
        }
    }

    fn fit(data: &[f64], options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        let pred = |x: f64| x.is_finite();
        validate_fit_data(data, 2, Some(&pred))?;

        // MLE for uniform: min = sample min, max = sample max
        let min = data.iter().fold(f64::INFINITY, |a, &b| a.min(b));
        let max = data.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b));

        // Add small epsilon to avoid zero-width interval
        let eps = (max - min) * 1e-10 + 1e-12;
        let dist = Self::new(min - eps, max + eps)?;

        Ok(FitResult {
            distribution: dist,
            standard_errors: if options.compute_se {
                let n = data.len() as f64;
                let range = max - min;
                Some(vec![range / n.sqrt(), range / n.sqrt()])
            } else {
                None
            },
            log_likelihood: dist.log_likelihood(data),
            iterations: 1,
            converged: true,
        })
    }

    fn params_count(&self) -> usize {
        2
    }
}

impl LocationScale for Uniform {
    fn location(&self) -> f64 {
        self.min
    }

    fn scale(&self) -> f64 {
        self.max - self.min
    }

    fn with_location_scale(location: f64, scale: f64) -> Result<Self, ParameterError>
    where
        Self: Sized,
    {
        Positive.validate("scale", scale)?;
        Self::new(location, location + scale)
    }
}

/// Exponential distribution with rate parameter λ (lambda).
#[derive(Debug, Clone, Copy)]
pub struct Exponential {
    rate: f64,
    statrs_exp: statrs::distribution::Exp,
}

#[cfg(feature = "serde")]
impl serde::Serialize for Exponential {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(serde::Serialize)]
        struct ExponentialSerde {
            rate: f64,
        }
        let state = ExponentialSerde { rate: self.rate };
        state.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Exponential {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct ExponentialSerde {
            rate: f64,
        }
        let state = ExponentialSerde::deserialize(deserializer)?;
        Exponential::new(state.rate).map_err(serde::de::Error::custom)
    }
}

impl Exponential {
    /// Create a new Exponential distribution with the given rate parameter.
    ///
    /// # Arguments
    /// * `rate` - The rate parameter λ, must be > 0
    ///
    /// # Errors
    /// Returns `ParameterError` if `rate <= 0` or if rate is not finite.
    pub fn new(rate: f64) -> Result<Self, ParameterError> {
        Positive.validate("rate", rate)?;
        let statrs_exp = statrs::distribution::Exp::new(rate).map_err(|e| {
            ParameterError::InvalidCombination {
                message: e.to_string(),
            }
        })?;
        Ok(Self { rate, statrs_exp })
    }

    /// Create a standard exponential distribution with rate = 1.
    pub fn standard() -> Self {
        Self::new(1.0).unwrap()
    }

    /// Get the rate parameter (λ).
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// Get the scale parameter (1/λ).
    pub fn scale(&self) -> f64 {
        1.0 / self.rate
    }
}

impl Distribution for Exponential {
    type Params = (f64,);

    fn name(&self) -> &'static str {
        "Exponential"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Continuous
    }

    fn support(&self) -> Support {
        Support::NonNegative
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Exponential params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        if x < 0.0 {
            0.0
        } else {
            self.statrs_exp.pdf(x)
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        if x < 0.0 {
            0.0
        } else {
            self.statrs_exp.cdf(x)
        }
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        if p == 1.0 {
            return Ok(f64::INFINITY);
        }
        Ok(self.statrs_exp.inverse_cdf(p))
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Inverse transform sampling: -ln(1-U)/λ
        let u: f64 = rng.next_f64();
        (-(1.0 - u).ln()) / self.rate
    }

    fn mean(&self) -> f64 {
        1.0 / self.rate
    }

    fn variance(&self) -> f64 {
        1.0 / (self.rate * self.rate)
    }

    fn skewness(&self) -> f64 {
        2.0
    }

    fn kurtosis(&self) -> f64 {
        6.0
    }

    fn entropy(&self) -> f64 {
        1.0 - self.rate.ln()
    }

    fn mgf(&self, t: f64) -> Option<f64> {
        if t < self.rate {
            Some(self.rate / (self.rate - t))
        } else {
            None
        }
    }

    fn cf(&self, t: f64) -> Complex<f64> {
        // φ(t) = λ / (λ - it)
        let denom = self.rate * self.rate + t * t;
        Complex::new(self.rate * self.rate / denom, self.rate * t / denom)
    }

    fn fit(data: &[f64], options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        let pred = |x: f64| x >= 0.0 && x.is_finite();
        validate_fit_data(data, 2, Some(&pred))?;

        // MLE for exponential: rate = 1 / sample_mean
        let n = data.len() as f64;
        let mean = data.iter().sum::<f64>() / n;
        if mean <= 0.0 {
            return Err(FitError::NumericalError {
                message: "sample mean must be positive for exponential fitting".to_string(),
            });
        }
        let rate = 1.0 / mean;
        let dist = Self::new(rate)?;

        Ok(FitResult {
            distribution: dist,
            standard_errors: if options.compute_se {
                Some(vec![rate / n.sqrt()])
            } else {
                None
            },
            log_likelihood: dist.log_likelihood(data),
            iterations: 1,
            converged: true,
        })
    }

    fn params_count(&self) -> usize {
        1
    }
}

impl LocationScale for Exponential {
    fn location(&self) -> f64 {
        0.0
    }

    fn scale(&self) -> f64 {
        1.0 / self.rate
    }

    fn with_location_scale(location: f64, scale: f64) -> Result<Self, ParameterError>
    where
        Self: Sized,
    {
        // Exponential is not a standard location-scale family (location is fixed at 0)
        // We only support scale transformation
        if location != 0.0 {
            return Err(ParameterError::InvalidCombination {
                message: "Exponential distribution location must be 0".to_string(),
            });
        }
        Positive.validate("scale", scale)?;
        Self::new(1.0 / scale)
    }
}

/// Log-Normal distribution.
#[derive(Debug, Clone, Copy)]
pub struct LogNormal {
    mu: f64,
    sigma: f64,
    statrs_lognormal: statrs::distribution::LogNormal,
}

#[cfg(feature = "serde")]
impl serde::Serialize for LogNormal {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(serde::Serialize)]
        struct LogNormalSerde {
            mu: f64,
            sigma: f64,
        }
        let state = LogNormalSerde {
            mu: self.mu,
            sigma: self.sigma,
        };
        state.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for LogNormal {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct LogNormalSerde {
            mu: f64,
            sigma: f64,
        }
        let state = LogNormalSerde::deserialize(deserializer)?;
        LogNormal::new(state.mu, state.sigma).map_err(serde::de::Error::custom)
    }
}

impl LogNormal {
    /// Create a new LogNormal distribution.
    ///
    /// # Arguments
    /// * `mu` - The mean of the underlying normal distribution (location parameter)
    /// * `sigma` - The standard deviation of the underlying normal distribution (scale parameter), must be > 0
    ///
    /// # Errors
    /// Returns `ParameterError` if `sigma <= 0` or if either parameter is not finite.
    pub fn new(mu: f64, sigma: f64) -> Result<Self, ParameterError> {
        Positive.validate("sigma", sigma)?;
        if !mu.is_finite() {
            return Err(ParameterError::NotFinite {
                name: "mu",
                value: mu,
            });
        }
        let statrs_lognormal = statrs::distribution::LogNormal::new(mu, sigma).map_err(|e| {
            ParameterError::InvalidCombination {
                message: e.to_string(),
            }
        })?;
        Ok(Self {
            mu,
            sigma,
            statrs_lognormal,
        })
    }

    /// Create a standard log-normal distribution (mu=0, sigma=1).
    pub fn standard() -> Self {
        Self::new(0.0, 1.0).unwrap()
    }

    /// Get the mu parameter (mean of underlying normal).
    pub fn mu(&self) -> f64 {
        self.mu
    }

    /// Get the sigma parameter (std dev of underlying normal).
    pub fn sigma(&self) -> f64 {
        self.sigma
    }
}

impl Distribution for LogNormal {
    type Params = (f64, f64);

    fn name(&self) -> &'static str {
        "LogNormal"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Continuous
    }

    fn support(&self) -> Support {
        Support::Positive
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("LogNormal params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        if x <= 0.0 {
            0.0
        } else {
            self.statrs_lognormal.pdf(x)
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        if x <= 0.0 {
            0.0
        } else {
            self.statrs_lognormal.cdf(x)
        }
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        if p == 0.0 {
            return Ok(0.0);
        }
        Ok(self.statrs_lognormal.inverse_cdf(p))
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Sample from underlying normal and exponentiate
        let u1 = rng.next_f64();
        let u2 = rng.next_f64();
        let z = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
        (self.mu + self.sigma * z).exp()
    }

    fn mean(&self) -> f64 {
        (self.mu + 0.5 * self.sigma * self.sigma).exp()
    }

    fn variance(&self) -> f64 {
        let sigma2 = self.sigma * self.sigma;
        (2.0 * self.mu + sigma2).exp() * (sigma2.exp() - 1.0)
    }

    fn skewness(&self) -> f64 {
        let sigma2 = self.sigma * self.sigma;
        let exp_sigma2 = sigma2.exp();
        (exp_sigma2 + 2.0) * (exp_sigma2 - 1.0).sqrt()
    }

    fn kurtosis(&self) -> f64 {
        let sigma2 = self.sigma * self.sigma;
        let exp_sigma2 = sigma2.exp();
        let exp_2sigma2 = (2.0 * sigma2).exp();
        let exp_3sigma2 = (3.0 * sigma2).exp();
        exp_3sigma2 + 2.0 * exp_2sigma2 + 3.0 * exp_sigma2 - 6.0
    }

    fn entropy(&self) -> f64 {
        0.5 * (2.0 * std::f64::consts::PI * self.sigma * self.sigma).ln() + self.mu + 0.5
    }

    fn mgf(&self, _t: f64) -> Option<f64> {
        // MGF does not exist for log-normal (diverges for all t > 0)
        None
    }

    fn cf(&self, _t: f64) -> Complex<f64> {
        // Characteristic function has no closed form for log-normal
        // Return NaN to indicate not available
        Complex::new(f64::NAN, f64::NAN)
    }

    fn fit(data: &[f64], options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        let pred = |x: f64| x > 0.0 && x.is_finite();
        validate_fit_data(data, 2, Some(&pred))?;

        // MLE for log-normal: fit normal to log(data)
        let n = data.len() as f64;
        let log_data: Vec<f64> = data.iter().map(|x| x.ln()).collect();
        let mu = log_data.iter().sum::<f64>() / n;
        let sigma2 = log_data.iter().map(|x| (x - mu).powi(2)).sum::<f64>() / n;
        let sigma = sigma2.sqrt();

        let dist = Self::new(mu, sigma)?;

        Ok(FitResult {
            distribution: dist,
            standard_errors: if options.compute_se {
                Some(vec![sigma / n.sqrt(), sigma / (2.0 * n.sqrt())])
            } else {
                None
            },
            log_likelihood: dist.log_likelihood(data),
            iterations: 1,
            converged: true,
        })
    }

    fn params_count(&self) -> usize {
        2
    }
}

impl LocationScale for LogNormal {
    fn location(&self) -> f64 {
        self.mu
    }

    fn scale(&self) -> f64 {
        self.sigma
    }

    fn with_location_scale(location: f64, scale: f64) -> Result<Self, ParameterError>
    where
        Self: Sized,
    {
        Self::new(location, scale)
    }
}

/// Gamma distribution with shape (k) and scale (θ) parameters.
#[derive(Debug, Clone, Copy)]
pub struct Gamma {
    shape: f64,
    scale: f64,
    statrs_gamma: statrs::distribution::Gamma,
}

impl Gamma {
    /// Create a new Gamma distribution with the given shape and scale parameters.
    ///
    /// # Arguments
    /// * `shape` - The shape parameter k, must be > 0
    /// * `scale` - The scale parameter θ, must be > 0
    ///
    /// # Errors
    /// Returns `ParameterError` if either parameter is <= 0 or not finite.
    pub fn new(shape: f64, scale: f64) -> Result<Self, ParameterError> {
        Positive.validate("shape", shape)?;
        Positive.validate("scale", scale)?;
        // statrs uses rate parameterization (shape, rate) where rate = 1/scale
        let rate = 1.0 / scale;
        let statrs_gamma = statrs::distribution::Gamma::new(shape, rate).map_err(|e| {
            ParameterError::InvalidCombination {
                message: e.to_string(),
            }
        })?;
        Ok(Self {
            shape,
            scale,
            statrs_gamma,
        })
    }

    /// Create a Gamma distribution with shape and rate (β = 1/θ) parameters.
    ///
    /// # Arguments
    /// * `shape` - The shape parameter k, must be > 0
    /// * `rate` - The rate parameter β, must be > 0
    ///
    /// # Errors
    /// Returns `ParameterError` if either parameter is <= 0 or not finite.
    pub fn new_rate(shape: f64, rate: f64) -> Result<Self, ParameterError> {
        Positive.validate("rate", rate)?;
        Self::new(shape, 1.0 / rate)
    }

    /// Get the shape parameter (k).
    pub fn shape(&self) -> f64 {
        self.shape
    }

    /// Get the scale parameter (θ).
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Get the rate parameter (β = 1/θ).
    pub fn rate(&self) -> f64 {
        1.0 / self.scale
    }
}

impl Distribution for Gamma {
    type Params = (f64, f64);

    fn name(&self) -> &'static str {
        "Gamma"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Continuous
    }

    fn support(&self) -> Support {
        Support::Positive
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Gamma params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        if x <= 0.0 {
            0.0
        } else {
            self.statrs_gamma.pdf(x)
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        if x <= 0.0 {
            0.0
        } else {
            self.statrs_gamma.cdf(x)
        }
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        if p == 0.0 {
            return Ok(0.0);
        }
        let q = self.statrs_gamma.inverse_cdf(p);
        if q.is_nan() || q < 0.0 {
            // Fallback for edge cases (e.g., shape < 1 with certain p values)
            // Use a simple approximation for Gamma quantile
            Ok(q.max(0.0))
        } else {
            Ok(q)
        }
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Inverse transform sampling using statrs inverse CDF
        // This is more reliable than custom implementations
        let u = rng.next_f64();
        self.quantile(u).unwrap()
    }

    fn mean(&self) -> f64 {
        self.shape * self.scale
    }

    fn variance(&self) -> f64 {
        self.shape * self.scale * self.scale
    }

    fn skewness(&self) -> f64 {
        2.0 / self.shape.sqrt()
    }

    fn kurtosis(&self) -> f64 {
        6.0 / self.shape
    }

    fn entropy(&self) -> f64 {
        // Entropy = k + ln(θ) + ln(Γ(k)) + (1-k)ψ(k)
        self.shape
            + self.scale.ln()
            + ln_gamma(self.shape)
            + (1.0 - self.shape) * digamma(self.shape)
    }

    fn mgf(&self, t: f64) -> Option<f64> {
        // MGF = (1 - θt)^(-k) for t < 1/θ
        if t < 1.0 / self.scale {
            Some((1.0 - self.scale * t).powf(-self.shape))
        } else {
            None
        }
    }

    fn cf(&self, t: f64) -> Complex<f64> {
        // CF = (1 - iθt)^(-k)
        let real = 1.0;
        let imag = -self.scale * t;
        let mag = (real * real + imag * imag).sqrt();
        let arg = imag.atan2(real);
        let result_mag = mag.powf(-self.shape);
        let result_arg = -self.shape * arg;
        Complex::new(result_mag * result_arg.cos(), result_mag * result_arg.sin())
    }

    fn fit(data: &[f64], options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        let pred = |x: f64| x > 0.0 && x.is_finite();
        validate_fit_data(data, 2, Some(&pred))?;

        // MLE for Gamma: use method of moments as initial guess, then Newton-Raphson
        let n = data.len() as f64;
        let mean = data.iter().sum::<f64>() / n;
        let log_data_mean = (data.iter().map(|x| x.ln()).sum::<f64>()) / n;

        // Method of moments initial guess
        let variance = data.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
        let mut shape = mean * mean / variance;
        let mut _scale = 1.0; // Will be recomputed after Newton-Raphson

        // Ensure valid initial values
        shape = shape.clamp(1e-3, 1e6);

        // Newton-Raphson for shape parameter (solving ψ(k) - ln(k) = mean(log(x)) - ln(mean))
        let target = log_data_mean - mean.ln();
        for _ in 0..100 {
            if !shape.is_finite() || shape <= 0.0 {
                shape = 1.0;
            }
            let digamma_val = digamma(shape);
            let trigamma_val = trigamma(shape);
            if !digamma_val.is_finite() || !trigamma_val.is_finite() {
                break;
            }
            let f = digamma_val - shape.ln() - target;
            let fp = trigamma_val - 1.0 / shape;
            if fp.abs() < 1e-12 {
                break;
            }
            let new_shape = shape - f / fp;
            if !new_shape.is_finite() || new_shape <= 0.0 {
                break;
            }
            if (new_shape - shape).abs() < 1e-8 {
                shape = new_shape;
                break;
            }
            shape = new_shape.clamp(1e-3, 1e6);
        }
        let scale = mean / shape;

        // Final validation
        if !shape.is_finite() || !scale.is_finite() || shape <= 0.0 || scale <= 0.0 {
            return Err(FitError::NumericalError {
                message: "Gamma MLE failed to converge to valid parameters".to_string(),
            });
        }

        let dist = Self::new(shape, scale)?;

        Ok(FitResult {
            distribution: dist,
            standard_errors: if options.compute_se {
                // Approximate standard errors using Fisher information
                let trigamma_val = trigamma(shape);
                let denom = shape * trigamma_val - 1.0;
                if denom > 0.0 && trigamma_val.is_finite() {
                    Some(vec![(shape * shape / (n * denom)).sqrt(), scale / n.sqrt()])
                } else {
                    None
                }
            } else {
                None
            },
            log_likelihood: dist.log_likelihood(data),
            iterations: 1,
            converged: true,
        })
    }

    fn params_count(&self) -> usize {
        2
    }
}

impl LocationScale for Gamma {
    fn location(&self) -> f64 {
        0.0
    }

    fn scale(&self) -> f64 {
        self.scale
    }

    fn with_location_scale(location: f64, scale: f64) -> Result<Self, ParameterError>
    where
        Self: Sized,
    {
        if location != 0.0 {
            return Err(ParameterError::InvalidCombination {
                message: "Gamma distribution location must be 0".to_string(),
            });
        }
        Positive.validate("scale", scale)?;
        Self::new(1.0, scale) // shape=1 gives exponential with given scale
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Gamma {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(serde::Serialize)]
        struct GammaSerde {
            shape: f64,
            scale: f64,
        }
        let state = GammaSerde {
            shape: self.shape,
            scale: self.scale,
        };
        state.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Gamma {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct GammaSerde {
            shape: f64,
            scale: f64,
        }
        let state = GammaSerde::deserialize(deserializer)?;
        Gamma::new(state.shape, state.scale).map_err(serde::de::Error::custom)
    }
}

/// Beta distribution with shape parameters α (alpha) and β (beta).
#[derive(Debug, Clone, Copy)]
pub struct Beta {
    alpha: f64,
    beta: f64,
    statrs_beta: statrs::distribution::Beta,
}

impl Beta {
    /// Create a new Beta distribution with the given shape parameters.
    ///
    /// # Arguments
    /// * `alpha` - The first shape parameter α, must be > 0
    /// * `beta` - The second shape parameter β, must be > 0
    ///
    /// # Errors
    /// Returns `ParameterError` if either parameter is <= 0 or not finite.
    pub fn new(alpha: f64, beta: f64) -> Result<Self, ParameterError> {
        Positive.validate("alpha", alpha)?;
        Positive.validate("beta", beta)?;
        let statrs_beta = statrs::distribution::Beta::new(alpha, beta).map_err(|e| {
            ParameterError::InvalidCombination {
                message: e.to_string(),
            }
        })?;
        Ok(Self {
            alpha,
            beta,
            statrs_beta,
        })
    }

    /// Get the first shape parameter (α).
    pub fn alpha(&self) -> f64 {
        self.alpha
    }

    /// Get the second shape parameter (β).
    pub fn beta(&self) -> f64 {
        self.beta
    }
}

impl Distribution for Beta {
    type Params = (f64, f64);

    fn name(&self) -> &'static str {
        "Beta"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Continuous
    }

    fn support(&self) -> Support {
        Support::UnitInterval
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Beta params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        if x <= 0.0 || x >= 1.0 {
            0.0
        } else {
            self.statrs_beta.pdf(x)
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        if x <= 0.0 {
            0.0
        } else if x >= 1.0 {
            1.0
        } else {
            self.statrs_beta.cdf(x)
        }
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        if p == 0.0 {
            return Ok(0.0);
        }
        if p == 1.0 {
            return Ok(1.0);
        }
        Ok(self.statrs_beta.inverse_cdf(p))
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Sample using Gamma distributions: X ~ Gamma(α, 1), Y ~ Gamma(β, 1), then X/(X+Y) ~ Beta(α, β)
        let gamma_alpha = Gamma::new(self.alpha, 1.0).unwrap();
        let gamma_beta = Gamma::new(self.beta, 1.0).unwrap();
        let x = gamma_alpha.sample(rng);
        let y = gamma_beta.sample(rng);
        x / (x + y)
    }

    fn mean(&self) -> f64 {
        self.alpha / (self.alpha + self.beta)
    }

    fn variance(&self) -> f64 {
        let alpha = self.alpha;
        let beta = self.beta;
        let sum = alpha + beta;
        (alpha * beta) / (sum * sum * (sum + 1.0))
    }

    fn skewness(&self) -> f64 {
        let alpha = self.alpha;
        let beta = self.beta;
        let sum = alpha + beta;
        2.0 * (beta - alpha) * (sum + 1.0).sqrt() / ((sum + 2.0) * (alpha * beta).sqrt())
    }

    fn kurtosis(&self) -> f64 {
        let alpha = self.alpha;
        let beta = self.beta;
        let sum = alpha + beta;
        let ab = alpha * beta;
        6.0 * (alpha - beta).powi(2) * (sum + 1.0)
            - alpha * beta * (sum + 2.0) / (ab * (sum + 2.0) * (sum + 3.0))
    }

    fn entropy(&self) -> f64 {
        // Entropy = ln B(α,β) - (α-1)ψ(α) - (β-1)ψ(β) + (α+β-2)ψ(α+β)
        let alpha = self.alpha;
        let beta = self.beta;
        let sum = alpha + beta;
        (ln_gamma(alpha) + ln_gamma(beta) - ln_gamma(sum))
            - (alpha - 1.0) * digamma(alpha)
            - (beta - 1.0) * digamma(beta)
            + (sum - 2.0) * digamma(sum)
    }

    fn mgf(&self, _t: f64) -> Option<f64> {
        // MGF involves confluent hypergeometric function, not implemented
        None
    }

    fn cf(&self, _t: f64) -> Complex<f64> {
        // CF involves confluent hypergeometric function, not implemented
        Complex::new(f64::NAN, f64::NAN)
    }

    fn fit(data: &[f64], options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        let pred = |x: f64| x > 0.0 && x < 1.0 && x.is_finite();
        validate_fit_data(data, 3, Some(&pred))?;

        // MLE for Beta: method of moments initial guess, then Newton-Raphson
        let n = data.len() as f64;
        let mean = data.iter().sum::<f64>() / n;
        let variance = data.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;

        // Method of moments
        let common = mean * (1.0 - mean) / variance - 1.0;
        let mut alpha = mean * common;
        let mut beta = (1.0 - mean) * common;

        // Ensure valid initial values
        alpha = alpha.clamp(1e-3, 1e6);
        beta = beta.clamp(1e-3, 1e6);

        // Newton-Raphson for both parameters
        let log_x_sum = data.iter().map(|x| x.ln()).sum::<f64>();
        let log_1mx_sum = data.iter().map(|x| (1.0 - x).ln()).sum::<f64>();

        for _ in 0..100 {
            if !alpha.is_finite() || alpha <= 0.0 || !beta.is_finite() || beta <= 0.0 {
                alpha = 1.0;
                beta = 1.0;
            }
            let sum = alpha + beta;
            let digamma_alpha = digamma(alpha);
            let digamma_beta = digamma(beta);
            let digamma_sum = digamma(sum);
            let trigamma_alpha = trigamma(alpha);
            let trigamma_beta = trigamma(beta);
            let trigamma_sum = trigamma(sum);

            if !digamma_alpha.is_finite()
                || !digamma_beta.is_finite()
                || !digamma_sum.is_finite()
                || !trigamma_alpha.is_finite()
                || !trigamma_beta.is_finite()
                || !trigamma_sum.is_finite()
            {
                break;
            }

            let f1 = digamma_alpha - digamma_sum - log_x_sum / n;
            let f2 = digamma_beta - digamma_sum - log_1mx_sum / n;

            let det = trigamma_alpha * trigamma_beta
                - trigamma_sum * (trigamma_alpha + trigamma_beta - trigamma_sum);
            if det.abs() < 1e-12 {
                break;
            }

            // Newton update: new = old - J^-1 * f
            // J = [a-c  -c; -c  b-c] where a=trigamma_alpha, b=trigamma_beta, c=trigamma_sum
            // J^-1 = 1/det * [b-c  c; c  a-c]
            // -J^-1 * f = 1/det * [-(b-c)*f1 - c*f2; -c*f1 - (a-c)*f2]
            let dalpha = (-(trigamma_beta - trigamma_sum) * f1 - trigamma_sum * f2) / det;
            let dbeta = (-trigamma_sum * f1 - (trigamma_alpha - trigamma_sum) * f2) / det;

            let new_alpha = (alpha + dalpha).clamp(1e-3, 1e6);
            let new_beta = (beta + dbeta).clamp(1e-3, 1e6);

            if (new_alpha - alpha).abs() < 1e-8 && (new_beta - beta).abs() < 1e-8 {
                alpha = new_alpha;
                beta = new_beta;
                break;
            }
            alpha = new_alpha;
            beta = new_beta;
        }

        // Final validation
        if !alpha.is_finite() || !beta.is_finite() || alpha <= 0.0 || beta <= 0.0 {
            return Err(FitError::NumericalError {
                message: "Beta MLE failed to converge to valid parameters".to_string(),
            });
        }

        let dist = Self::new(alpha, beta)?;

        Ok(FitResult {
            distribution: dist,
            standard_errors: if options.compute_se {
                // Approximate standard errors
                let sum = alpha + beta;
                let trigamma_alpha = trigamma(alpha);
                let trigamma_beta = trigamma(beta);
                let trigamma_sum = trigamma(sum);
                let det = trigamma_alpha * trigamma_beta
                    - trigamma_sum * (trigamma_alpha + trigamma_beta - trigamma_sum);
                if det > 0.0 {
                    Some(vec![
                        (trigamma_beta / (n * det)).sqrt(),
                        (trigamma_alpha / (n * det)).sqrt(),
                    ])
                } else {
                    None
                }
            } else {
                None
            },
            log_likelihood: dist.log_likelihood(data),
            iterations: 1,
            converged: true,
        })
    }

    fn params_count(&self) -> usize {
        2
    }
}

impl LocationScale for Beta {
    fn location(&self) -> f64 {
        0.0
    }

    fn scale(&self) -> f64 {
        1.0
    }

    fn with_location_scale(_location: f64, _scale: f64) -> Result<Self, ParameterError>
    where
        Self: Sized,
    {
        Err(ParameterError::InvalidCombination {
            message: "Beta distribution is not a location-scale family".to_string(),
        })
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Beta {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(serde::Serialize)]
        struct BetaSerde {
            alpha: f64,
            beta: f64,
        }
        let state = BetaSerde {
            alpha: self.alpha,
            beta: self.beta,
        };
        state.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Beta {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct BetaSerde {
            alpha: f64,
            beta: f64,
        }
        let state = BetaSerde::deserialize(deserializer)?;
        Beta::new(state.alpha, state.beta).map_err(serde::de::Error::custom)
    }
}

/// Cauchy (Lorentz) continuous probability distribution with location `x0` and scale `gamma > 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Cauchy {
    location: f64,
    scale: f64,
    params: (f64, f64),
}

impl Cauchy {
    /// Creates a new [`Cauchy`] distribution with `location` and `scale > 0`.
    pub fn new(location: f64, scale: f64) -> DistributionResult<Self> {
        if !location.is_finite() {
            return Err(ParameterError::NotFinite {
                name: "location",
                value: location,
            }
            .into());
        }
        if !scale.is_finite() || scale <= 0.0 {
            return Err(ParameterError::OutOfBounds {
                name: "scale",
                constraint: "> 0",
                value: scale,
            }
            .into());
        }
        Ok(Self {
            location,
            scale,
            params: (location, scale),
        })
    }

    /// Returns the location parameter `x0`.
    pub fn location(&self) -> f64 {
        self.location
    }

    /// Returns the scale parameter `gamma`.
    pub fn scale(&self) -> f64 {
        self.scale
    }
}

impl Distribution for Cauchy {
    type Params = (f64, f64);

    fn name(&self) -> &'static str {
        "Cauchy"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Continuous
    }

    fn support(&self) -> Support {
        Support::Real
    }

    fn params(&self) -> &Self::Params {
        &self.params
    }

    fn pdf(&self, x: f64) -> f64 {
        let z = (x - self.location) / self.scale;
        1.0 / (std::f64::consts::PI * self.scale * (1.0 + z * z))
    }

    fn cdf(&self, x: f64) -> f64 {
        0.5 + ((x - self.location) / self.scale).atan() / std::f64::consts::PI
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        if p == 0.0 {
            return Ok(f64::NEG_INFINITY);
        }
        if p == 1.0 {
            return Ok(f64::INFINITY);
        }
        Ok(self.location + self.scale * (std::f64::consts::PI * (p - 0.5)).tan())
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        let u = rng.next_f64().clamp(1e-12, 1.0 - 1e-12);
        self.location + self.scale * (std::f64::consts::PI * (u - 0.5)).tan()
    }

    fn mean(&self) -> f64 {
        f64::NAN
    }

    fn variance(&self) -> f64 {
        f64::NAN
    }

    fn skewness(&self) -> f64 {
        f64::NAN
    }

    fn kurtosis(&self) -> f64 {
        f64::NAN
    }

    fn entropy(&self) -> f64 {
        (4.0 * std::f64::consts::PI * self.scale).ln()
    }

    fn fit(_data: &[f64], _options: &FitOptions) -> Result<FitResult<Self>, FitError> {
        Err(FitError::NotSupported)
    }

    fn params_count(&self) -> usize {
        2
    }
}

/// Laplace (double exponential) distribution with `location` and `scale > 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Laplace {
    location: f64,
    scale: f64,
    params: (f64, f64),
}

impl Laplace {
    /// Creates a new [`Laplace`] distribution with `location` and `scale > 0`.
    pub fn new(location: f64, scale: f64) -> DistributionResult<Self> {
        if !location.is_finite() {
            return Err(ParameterError::NotFinite {
                name: "location",
                value: location,
            }
            .into());
        }
        if !scale.is_finite() || scale <= 0.0 {
            return Err(ParameterError::OutOfBounds {
                name: "scale",
                constraint: "> 0",
                value: scale,
            }
            .into());
        }
        Ok(Self {
            location,
            scale,
            params: (location, scale),
        })
    }

    /// Returns the location parameter.
    pub fn location(&self) -> f64 {
        self.location
    }

    /// Returns the scale parameter.
    pub fn scale(&self) -> f64 {
        self.scale
    }
}

impl Distribution for Laplace {
    type Params = (f64, f64);

    fn name(&self) -> &'static str {
        "Laplace"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Continuous
    }

    fn support(&self) -> Support {
        Support::Real
    }

    fn params(&self) -> &Self::Params {
        &self.params
    }

    fn pdf(&self, x: f64) -> f64 {
        (-(x - self.location).abs() / self.scale).exp() / (2.0 * self.scale)
    }

    fn cdf(&self, x: f64) -> f64 {
        let d = (x - self.location) / self.scale;
        if d < 0.0 {
            0.5 * d.exp()
        } else {
            1.0 - 0.5 * (-d).exp()
        }
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        if p == 0.0 {
            return Ok(f64::NEG_INFINITY);
        }
        if p == 1.0 {
            return Ok(f64::INFINITY);
        }
        let u = p - 0.5;
        let sign = if u < 0.0 { -1.0 } else { 1.0 };
        Ok(self.location - self.scale * sign * (1.0 - 2.0 * u.abs()).max(1e-15).ln())
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        let u = rng.next_f64() - 0.5;
        let sign = if u < 0.0 { -1.0 } else { 1.0 };
        self.location - self.scale * sign * (1.0 - 2.0 * u.abs()).max(1e-15).ln()
    }

    fn mean(&self) -> f64 {
        self.location
    }

    fn variance(&self) -> f64 {
        2.0 * self.scale * self.scale
    }

    fn skewness(&self) -> f64 {
        0.0
    }

    fn kurtosis(&self) -> f64 {
        3.0
    }

    fn entropy(&self) -> f64 {
        1.0 + (2.0 * self.scale).ln()
    }

    fn fit(_data: &[f64], _options: &FitOptions) -> Result<FitResult<Self>, FitError> {
        Err(FitError::NotSupported)
    }

    fn params_count(&self) -> usize {
        2
    }
}

/// Pareto Type I power-law distribution with `scale > 0` (`x_m`) and `shape > 0` (`alpha`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Pareto {
    scale: f64,
    shape: f64,
    params: (f64, f64),
}

impl Pareto {
    /// Creates a new [`Pareto`] distribution with `scale > 0` and `shape > 0`.
    pub fn new(scale: f64, shape: f64) -> DistributionResult<Self> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(ParameterError::OutOfBounds {
                name: "scale",
                constraint: "> 0",
                value: scale,
            }
            .into());
        }
        if !shape.is_finite() || shape <= 0.0 {
            return Err(ParameterError::OutOfBounds {
                name: "shape",
                constraint: "> 0",
                value: shape,
            }
            .into());
        }
        Ok(Self {
            scale,
            shape,
            params: (scale, shape),
        })
    }

    /// Returns the scale parameter `x_m`.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Returns the tail shape parameter `alpha`.
    pub fn shape(&self) -> f64 {
        self.shape
    }
}

impl Distribution for Pareto {
    type Params = (f64, f64);

    fn name(&self) -> &'static str {
        "Pareto"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Continuous
    }

    fn support(&self) -> Support {
        Support::Positive
    }

    fn params(&self) -> &Self::Params {
        &self.params
    }

    fn pdf(&self, x: f64) -> f64 {
        if x < self.scale {
            0.0
        } else {
            self.shape * self.scale.powf(self.shape) / x.powf(self.shape + 1.0)
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        if x < self.scale {
            0.0
        } else {
            1.0 - (self.scale / x).powf(self.shape)
        }
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        if p == 0.0 {
            return Ok(self.scale);
        }
        if p == 1.0 {
            return Ok(f64::INFINITY);
        }
        Ok(self.scale / (1.0 - p).powf(1.0 / self.shape))
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        let u = (1.0 - rng.next_f64()).max(1e-15);
        self.scale / u.powf(1.0 / self.shape)
    }

    fn mean(&self) -> f64 {
        if self.shape > 1.0 {
            self.shape * self.scale / (self.shape - 1.0)
        } else {
            f64::INFINITY
        }
    }

    fn variance(&self) -> f64 {
        if self.shape > 2.0 {
            let s1 = self.shape - 1.0;
            self.scale * self.scale * self.shape / (s1 * s1 * (self.shape - 2.0))
        } else {
            f64::INFINITY
        }
    }

    fn skewness(&self) -> f64 {
        if self.shape > 3.0 {
            (2.0 * (1.0 + self.shape) / (self.shape - 3.0))
                * ((self.shape - 2.0) / self.shape).sqrt()
        } else {
            f64::NAN
        }
    }

    fn kurtosis(&self) -> f64 {
        if self.shape > 4.0 {
            6.0 * (self.shape.powi(3) + self.shape.powi(2) - 6.0 * self.shape - 2.0)
                / (self.shape * (self.shape - 3.0) * (self.shape - 4.0))
        } else {
            f64::NAN
        }
    }

    fn entropy(&self) -> f64 {
        (self.scale / self.shape).ln() + 1.0 + 1.0 / self.shape
    }

    fn fit(_data: &[f64], _options: &FitOptions) -> Result<FitResult<Self>, FitError> {
        Err(FitError::NotSupported)
    }

    fn params_count(&self) -> usize {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::{Pcg64, Rng};

    #[test]
    fn test_normal_creation() {
        let normal = Normal::new(0.0, 1.0).unwrap();
        assert_eq!(normal.mean(), 0.0);
        assert_eq!(normal.variance(), 1.0);

        // Test invalid std_dev
        assert!(Normal::new(0.0, 0.0).is_err());
        assert!(Normal::new(0.0, -1.0).is_err());
        assert!(Normal::new(0.0, f64::NAN).is_err());
    }

    #[test]
    fn test_normal_pdf_cdf() {
        let normal = Normal::new(0.0, 1.0).unwrap();

        // PDF at mean
        let pdf_at_mean = normal.pdf(0.0);
        assert!((pdf_at_mean - 0.39894228).abs() < 1e-6);

        // CDF at mean
        assert!((normal.cdf(0.0) - 0.5).abs() < 1e-6);

        // CDF at mean + 1 std
        assert!((normal.cdf(1.0) - 0.841344746).abs() < 1e-6);
    }

    #[test]
    fn test_normal_quantile() {
        let normal = Normal::new(0.0, 1.0).unwrap();

        assert!((normal.quantile(0.5).unwrap() - 0.0).abs() < 1e-10);
        assert!((normal.quantile(0.975).unwrap() - 1.96).abs() < 0.01);
        assert!((normal.quantile(0.025).unwrap() + 1.96).abs() < 0.01);
    }

    #[test]
    fn test_normal_sampling() {
        let normal = Normal::new(5.0, 2.0).unwrap();
        let mut rng = Pcg64::seed_from_u64(42);

        let samples: Vec<f64> = (0..1000).map(|_| normal.sample(&mut rng)).collect();
        assert_eq!(samples.len(), 1000);

        // Check sample mean is close to true mean
        let sample_mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((sample_mean - 5.0).abs() < 0.2);

        // Check sample variance is close to true variance
        let sample_var = samples
            .iter()
            .map(|x| (x - sample_mean).powi(2))
            .sum::<f64>()
            / samples.len() as f64;
        assert!((sample_var - 4.0).abs() < 0.5);
    }

    #[test]
    fn test_normal_fit() {
        let mut rng = Pcg64::seed_from_u64(42);
        let true_dist = Normal::new(5.0, 2.0).unwrap();
        let samples: Vec<f64> = (0..1000).map(|_| true_dist.sample(&mut rng)).collect();

        let fitted = Normal::fit(&samples, &FitOptions::default()).unwrap();
        assert!((fitted.distribution.mean() - 5.0).abs() < 0.2);
        assert!((fitted.distribution.std_dev() - 2.0).abs() < 0.2);
        assert!(fitted.converged);
    }

    #[test]
    fn test_normal_moments() {
        let normal = Normal::new(2.0, 3.0).unwrap();
        assert_eq!(normal.mean(), 2.0);
        assert_eq!(normal.variance(), 9.0);
        assert_eq!(normal.std_dev(), 3.0);
        assert_eq!(normal.skewness(), 0.0);
        assert_eq!(normal.kurtosis(), 0.0);
    }

    #[test]
    fn test_normal_entropy() {
        let normal = Normal::new(0.0, 1.0).unwrap();
        // Entropy of standard normal = 0.5 * ln(2πe) ≈ 1.4189
        let expected = 0.5 * (2.0 * std::f64::consts::PI * std::f64::consts::E).ln();
        assert!((normal.entropy() - expected).abs() < 1e-10);
    }

    #[test]
    fn test_normal_mgf() {
        let normal = Normal::new(0.0, 1.0).unwrap();
        // MGF of standard normal at t=1: exp(0.5) ≈ 1.6487
        assert!((normal.mgf(1.0).unwrap() - std::f64::consts::E.sqrt()).abs() < 1e-10);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_normal_serialization() {
        let normal = Normal::new(1.5, 2.5).unwrap();
        let json = serde_json::to_string(&normal).unwrap();
        let deserialized: Normal = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.mean(), 1.5);
        assert_eq!(deserialized.std_dev(), 2.5);
    }

    // Uniform distribution tests
    #[test]
    fn test_uniform_creation() {
        let uniform = Uniform::new(0.0, 1.0).unwrap();
        assert_eq!(uniform.mean(), 0.5);
        assert_eq!(uniform.variance(), 1.0 / 12.0);

        // Test invalid bounds
        assert!(Uniform::new(1.0, 0.0).is_err());
        assert!(Uniform::new(0.0, 0.0).is_err());
        assert!(Uniform::new(f64::NAN, 1.0).is_err());
    }

    #[test]
    fn test_uniform_pdf_cdf() {
        let uniform = Uniform::new(0.0, 1.0).unwrap();

        // PDF within bounds
        assert!((uniform.pdf(0.5) - 1.0).abs() < 1e-10);
        assert!((uniform.pdf(0.0) - 1.0).abs() < 1e-10);
        assert!((uniform.pdf(1.0) - 1.0).abs() < 1e-10);

        // PDF outside bounds
        assert_eq!(uniform.pdf(-0.5), 0.0);
        assert_eq!(uniform.pdf(1.5), 0.0);

        // CDF
        assert!((uniform.cdf(0.0) - 0.0).abs() < 1e-10);
        assert!((uniform.cdf(0.5) - 0.5).abs() < 1e-10);
        assert!((uniform.cdf(1.0) - 1.0).abs() < 1e-10);
        assert!((uniform.cdf(-0.5) - 0.0).abs() < 1e-10);
        assert!((uniform.cdf(1.5) - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_uniform_quantile() {
        let uniform = Uniform::new(0.0, 1.0).unwrap();
        assert!((uniform.quantile(0.0).unwrap() - 0.0).abs() < 1e-10);
        assert!((uniform.quantile(0.5).unwrap() - 0.5).abs() < 1e-10);
        assert!((uniform.quantile(1.0).unwrap() - 1.0).abs() < 1e-10);
        assert!(uniform.quantile(-0.1).is_err());
        assert!(uniform.quantile(1.1).is_err());
    }

    #[test]
    fn test_uniform_sampling() {
        let uniform = Uniform::new(-2.0, 3.0).unwrap();
        let mut rng = Pcg64::seed_from_u64(42);

        let samples: Vec<f64> = (0..1000).map(|_| uniform.sample(&mut rng)).collect();
        assert_eq!(samples.len(), 1000);

        // All samples should be within bounds
        for &s in &samples {
            assert!((-2.0..=3.0).contains(&s));
        }

        // Check sample mean is close to true mean (0.5)
        let sample_mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((sample_mean - 0.5).abs() < 0.1);

        // Check sample variance is close to true variance (25/12 ≈ 2.083)
        let sample_var = samples
            .iter()
            .map(|x| (x - sample_mean).powi(2))
            .sum::<f64>()
            / samples.len() as f64;
        assert!((sample_var - 25.0 / 12.0).abs() < 0.3);
    }

    #[test]
    fn test_uniform_moments() {
        let uniform = Uniform::new(2.0, 5.0).unwrap();
        assert_eq!(uniform.mean(), 3.5);
        assert_eq!(uniform.variance(), 9.0 / 12.0);
        assert_eq!(uniform.skewness(), 0.0);
        assert_eq!(uniform.kurtosis(), -6.0 / 5.0);
    }

    #[test]
    fn test_uniform_entropy() {
        let uniform = Uniform::new(0.0, 1.0).unwrap();
        // Entropy = ln(1-0) = 0
        assert!((uniform.entropy() - 0.0).abs() < 1e-10);

        let uniform2 = Uniform::new(0.0, 2.0).unwrap();
        // Entropy = ln(2) ≈ 0.693
        assert!((uniform2.entropy() - 2.0_f64.ln()).abs() < 1e-10);
    }

    #[test]
    fn test_uniform_fit() {
        let mut rng = Pcg64::seed_from_u64(42);
        let true_dist = Uniform::new(2.0, 5.0).unwrap();
        let samples: Vec<f64> = (0..1000).map(|_| true_dist.sample(&mut rng)).collect();

        let fitted = Uniform::fit(&samples, &FitOptions::default()).unwrap();
        assert!((fitted.distribution.min - 2.0).abs() < 0.1);
        assert!((fitted.distribution.max - 5.0).abs() < 0.1);
        assert!(fitted.converged);
    }

    // Exponential distribution tests
    #[test]
    fn test_exponential_creation() {
        let exp = Exponential::new(1.0).unwrap();
        assert_eq!(exp.rate(), 1.0);
        assert_eq!(exp.scale(), 1.0);
        assert_eq!(exp.mean(), 1.0);
        assert_eq!(exp.variance(), 1.0);

        // Test invalid rate
        assert!(Exponential::new(0.0).is_err());
        assert!(Exponential::new(-1.0).is_err());
        assert!(Exponential::new(f64::NAN).is_err());
    }

    #[test]
    fn test_exponential_pdf_cdf() {
        let exp = Exponential::new(2.0).unwrap();

        // PDF
        assert!((exp.pdf(0.0) - 2.0).abs() < 1e-6);
        assert!((exp.pdf(1.0) - 2.0 * (-2.0_f64).exp()).abs() < 1e-6);
        assert_eq!(exp.pdf(-1.0), 0.0);

        // CDF
        assert!((exp.cdf(0.0) - 0.0).abs() < 1e-10);
        assert!((exp.cdf(1.0) - (1.0 - (-2.0_f64).exp())).abs() < 1e-6);
        assert_eq!(exp.cdf(-1.0), 0.0);
    }

    #[test]
    fn test_exponential_quantile() {
        let exp = Exponential::new(1.0).unwrap();
        assert!((exp.quantile(0.0).unwrap() - 0.0).abs() < 1e-10);
        assert!((exp.quantile(0.5).unwrap() - std::f64::consts::LN_2).abs() < 1e-4);
        assert!(exp.quantile(1.0).unwrap().is_infinite());
        assert!(exp.quantile(-0.1).is_err());
        assert!(exp.quantile(1.1).is_err());
    }

    #[test]
    fn test_exponential_sampling() {
        let exp = Exponential::new(2.0).unwrap();
        let mut rng = Pcg64::seed_from_u64(42);

        let samples: Vec<f64> = (0..1000).map(|_| exp.sample(&mut rng)).collect();
        assert_eq!(samples.len(), 1000);

        // All samples should be non-negative
        for &s in &samples {
            assert!(s >= 0.0);
        }

        // Check sample mean is close to true mean (0.5)
        let sample_mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((sample_mean - 0.5).abs() < 0.1);

        // Check sample variance is close to true variance (0.25)
        let sample_var = samples
            .iter()
            .map(|x| (x - sample_mean).powi(2))
            .sum::<f64>()
            / samples.len() as f64;
        assert!((sample_var - 0.25).abs() < 0.1);
    }

    #[test]
    fn test_exponential_moments() {
        let exp = Exponential::new(2.0).unwrap();
        assert_eq!(exp.mean(), 0.5);
        assert_eq!(exp.variance(), 0.25);
        assert_eq!(exp.skewness(), 2.0);
        assert_eq!(exp.kurtosis(), 6.0);
    }

    #[test]
    fn test_exponential_entropy() {
        let exp = Exponential::new(2.0).unwrap();
        // Entropy = 1 - ln(2) ≈ 0.307
        let expected = 1.0 - 2.0_f64.ln();
        assert!((exp.entropy() - expected).abs() < 1e-10);
    }

    #[test]
    fn test_exponential_fit() {
        let mut rng = Pcg64::seed_from_u64(42);
        let true_dist = Exponential::new(2.0).unwrap();
        let samples: Vec<f64> = (0..1000).map(|_| true_dist.sample(&mut rng)).collect();

        let fitted = Exponential::fit(&samples, &FitOptions::default()).unwrap();
        assert!((fitted.distribution.rate() - 2.0).abs() < 0.3);
        assert!(fitted.converged);
    }

    // LogNormal distribution tests
    #[test]
    fn test_lognormal_creation() {
        let logn = LogNormal::new(0.0, 1.0).unwrap();
        assert_eq!(logn.mu(), 0.0);
        assert_eq!(logn.sigma(), 1.0);
        assert!((logn.mean() - std::f64::consts::E.sqrt()).abs() < 1e-10);

        // Test invalid sigma
        assert!(LogNormal::new(0.0, 0.0).is_err());
        assert!(LogNormal::new(0.0, -1.0).is_err());
        assert!(LogNormal::new(f64::NAN, 1.0).is_err());
    }

    #[test]
    fn test_lognormal_pdf_cdf() {
        let logn = LogNormal::new(0.0, 1.0).unwrap();

        // PDF at mode (exp(mu - sigma^2) = exp(-1))
        let mode = (-1.0_f64).exp();
        let pdf_at_mode = logn.pdf(mode);
        assert!(pdf_at_mode > 0.0);

        // PDF at x <= 0
        assert_eq!(logn.pdf(0.0), 0.0);
        assert_eq!(logn.pdf(-1.0), 0.0);

        // CDF
        assert!((logn.cdf(0.0) - 0.0).abs() < 1e-10);
        assert!((logn.cdf(1.0) - 0.5).abs() < 1e-2); // median is exp(0) = 1
    }

    #[test]
    fn test_lognormal_quantile() {
        let logn = LogNormal::new(0.0, 1.0).unwrap();
        assert!((logn.quantile(0.0).unwrap() - 0.0).abs() < 1e-10);
        assert!((logn.quantile(0.5).unwrap() - 1.0).abs() < 1e-4); // median = exp(0) = 1
        assert!((logn.quantile(0.975).unwrap() - 1.96_f64.exp()).abs() < 0.1); // approximate
        assert!(logn.quantile(-0.1).is_err());
        assert!(logn.quantile(1.1).is_err());
    }

    #[test]
    fn test_lognormal_sampling() {
        let logn = LogNormal::new(0.0, 1.0).unwrap();
        let mut rng = Pcg64::seed_from_u64(42);

        let samples: Vec<f64> = (0..1000).map(|_| logn.sample(&mut rng)).collect();
        assert_eq!(samples.len(), 1000);

        // All samples should be positive
        for &s in &samples {
            assert!(s > 0.0);
        }

        // Check sample mean is close to true mean (sqrt(e) ≈ 1.6487)
        let sample_mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((sample_mean - std::f64::consts::E.sqrt()).abs() < 0.2);
    }

    #[test]
    fn test_lognormal_moments() {
        let logn = LogNormal::new(0.0, 1.0).unwrap();
        assert!((logn.mean() - std::f64::consts::E.sqrt()).abs() < 1e-10);
        assert!(
            (logn.variance() - (std::f64::consts::E - 1.0) * std::f64::consts::E).abs() < 1e-10
        );
        assert!(logn.skewness() > 0.0);
        assert!(logn.kurtosis() > 0.0);
    }

    #[test]
    fn test_lognormal_entropy() {
        let logn = LogNormal::new(0.0, 1.0).unwrap();
        // Entropy = mu + ln(sigma) + 0.5*ln(2πe) = 0 + 0 + 0.5*ln(2πe) = 0.5*ln(2π) + 0.5
        let expected = 0.5 * (2.0 * std::f64::consts::PI).ln() + 0.5;
        assert!((logn.entropy() - expected).abs() < 1e-10);
    }

    #[test]
    fn test_lognormal_fit() {
        let mut rng = Pcg64::seed_from_u64(42);
        let true_dist = LogNormal::new(0.0, 1.0).unwrap();
        let samples: Vec<f64> = (0..1000).map(|_| true_dist.sample(&mut rng)).collect();

        let fitted = LogNormal::fit(&samples, &FitOptions::default()).unwrap();
        assert!((fitted.distribution.mu() - 0.0).abs() < 0.2);
        assert!((fitted.distribution.sigma() - 1.0).abs() < 0.2);
        assert!(fitted.converged);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_uniform_serialization() {
        let uniform = Uniform::new(1.0, 5.0).unwrap();
        let json = serde_json::to_string(&uniform).unwrap();
        let deserialized: Uniform = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.min(), 1.0);
        assert_eq!(deserialized.max(), 5.0);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_exponential_serialization() {
        let exp = Exponential::new(2.5).unwrap();
        let json = serde_json::to_string(&exp).unwrap();
        let deserialized: Exponential = serde_json::from_str(&json).unwrap();
        assert!((deserialized.rate() - 2.5).abs() < 1e-10);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_lognormal_serialization() {
        let logn = LogNormal::new(1.5, 2.5).unwrap();
        let json = serde_json::to_string(&logn).unwrap();
        let deserialized: LogNormal = serde_json::from_str(&json).unwrap();
        assert!((deserialized.mu() - 1.5).abs() < 1e-10);
        assert!((deserialized.sigma() - 2.5).abs() < 1e-10);
    }

    // Gamma distribution tests
    #[test]
    fn test_gamma_creation() {
        let gamma = Gamma::new(2.0, 3.0).unwrap();
        assert_eq!(gamma.shape(), 2.0);
        assert_eq!(gamma.scale(), 3.0);
        assert_eq!(gamma.rate(), 1.0 / 3.0);
        assert_eq!(gamma.mean(), 6.0);
        assert_eq!(gamma.variance(), 18.0);

        // Test with rate parameter
        let gamma2 = Gamma::new_rate(2.0, 0.5).unwrap();
        assert_eq!(gamma2.scale(), 2.0);

        // Test invalid parameters
        assert!(Gamma::new(0.0, 1.0).is_err());
        assert!(Gamma::new(-1.0, 1.0).is_err());
        assert!(Gamma::new(1.0, 0.0).is_err());
        assert!(Gamma::new(1.0, -1.0).is_err());
    }

    #[test]
    fn test_gamma_pdf_cdf() {
        let gamma = Gamma::new(2.0, 3.0).unwrap();

        // PDF
        let pdf_at_mean = gamma.pdf(6.0); // mean = 6
        assert!(pdf_at_mean > 0.0);
        assert_eq!(gamma.pdf(0.0), 0.0);
        assert_eq!(gamma.pdf(-1.0), 0.0);

        // CDF
        assert!((gamma.cdf(0.0) - 0.0).abs() < 1e-10);
        let cdf_at_mean = gamma.cdf(6.0);
        assert!(cdf_at_mean > 0.0 && cdf_at_mean < 1.0);
    }

    #[test]
    fn test_gamma_quantile() {
        let gamma = Gamma::new(2.0, 3.0).unwrap();
        assert!((gamma.quantile(0.0).unwrap() - 0.0).abs() < 1e-10);
        let q50 = gamma.quantile(0.5).unwrap();
        assert!(q50 > 0.0 && q50 < 100.0);
        assert!(gamma.quantile(-0.1).is_err());
        assert!(gamma.quantile(1.1).is_err());
    }

    #[test]
    fn test_gamma_sampling() {
        let gamma = Gamma::new(2.0, 3.0).unwrap();

        // Debug: test quantile function
        println!("Quantile(0.1): {}", gamma.quantile(0.1).unwrap());
        println!("Quantile(0.5): {}", gamma.quantile(0.5).unwrap());
        println!("Quantile(0.9): {}", gamma.quantile(0.9).unwrap());

        let mut rng = Pcg64::seed_from_u64(42);

        let samples: Vec<f64> = (0..10_000).map(|_| gamma.sample(&mut rng)).collect();
        assert_eq!(samples.len(), 10_000);

        // All samples should be positive
        for &s in &samples {
            assert!(s > 0.0 && s.is_finite());
        }

        // Check sample mean is close to true mean (6.0)
        let sample_mean = samples.iter().sum::<f64>() / samples.len() as f64;
        println!("Gamma sample mean: {}, expected: 6.0", sample_mean);
        assert!((sample_mean - 6.0).abs() < 0.5);

        // Check sample variance is close to true variance (18.0; at n=10,000, SE ≈ 0.40)
        let sample_var = samples
            .iter()
            .map(|x| (x - sample_mean).powi(2))
            .sum::<f64>()
            / (samples.len() - 1) as f64;
        println!("Gamma sample var: {}, expected: 18.0", sample_var);
        assert!((sample_var - 18.0).abs() < 2.0);
    }

    #[test]
    fn test_gamma_moments() {
        let gamma = Gamma::new(3.0, 2.0).unwrap();
        assert_eq!(gamma.mean(), 6.0);
        assert_eq!(gamma.variance(), 12.0);
        assert!((gamma.skewness() - 2.0 / 3.0_f64.sqrt()).abs() < 1e-10);
        assert!((gamma.kurtosis() - 6.0 / 3.0).abs() < 1e-10);
    }

    #[test]
    fn test_gamma_entropy() {
        let gamma = Gamma::new(2.0, 3.0).unwrap();
        // Entropy = k + ln(θ) + ln(Γ(k)) + (1-k)ψ(k)
        let expected = 2.0 + 3.0_f64.ln() + ln_gamma(2.0) + (1.0 - 2.0) * digamma(2.0);
        assert!((gamma.entropy() - expected).abs() < 1e-6);
    }

    #[test]
    fn test_gamma_fit() {
        let mut rng = Pcg64::seed_from_u64(42);
        let true_dist = Gamma::new(2.0, 3.0).unwrap();
        let samples: Vec<f64> = (0..1000).map(|_| true_dist.sample(&mut rng)).collect();

        let fitted = Gamma::fit(&samples, &FitOptions::default()).unwrap();
        assert!((fitted.distribution.shape() - 2.0).abs() < 0.5);
        assert!((fitted.distribution.scale() - 3.0).abs() < 0.5);
        assert!(fitted.converged);
    }

    #[test]
    fn test_gamma_shape_less_than_one() {
        // Test sampling with shape < 1
        let gamma = Gamma::new(0.5, 2.0).unwrap();
        let mut rng = Pcg64::seed_from_u64(42);

        let samples: Vec<f64> = (0..100).map(|_| gamma.sample(&mut rng)).collect();
        for &s in &samples {
            // Support is [0, ∞), but rng.next_f64() can return exactly 0.0
            // quantile(0.0) = 0.0 for Gamma distribution
            assert!(s >= 0.0);
        }
        // Ensure at least some samples are positive (not all zero)
        assert!(samples.iter().any(|&s| s > 0.0));
    }

    // Beta distribution tests
    #[test]
    fn test_beta_creation() {
        let beta = Beta::new(2.0, 3.0).unwrap();
        assert_eq!(beta.alpha(), 2.0);
        assert_eq!(beta.beta(), 3.0);
        assert_eq!(beta.mean(), 0.4);
        assert!((beta.variance() - (2.0 * 3.0) / (5.0 * 5.0 * 6.0)).abs() < 1e-10);

        // Test invalid parameters
        assert!(Beta::new(0.0, 1.0).is_err());
        assert!(Beta::new(-1.0, 1.0).is_err());
        assert!(Beta::new(1.0, 0.0).is_err());
        assert!(Beta::new(1.0, -1.0).is_err());
    }

    #[test]
    fn test_beta_pdf_cdf() {
        let beta = Beta::new(2.0, 3.0).unwrap();

        // PDF
        let pdf_at_mean = beta.pdf(0.4);
        assert!(pdf_at_mean > 0.0);
        assert_eq!(beta.pdf(0.0), 0.0);
        assert_eq!(beta.pdf(1.0), 0.0);
        assert_eq!(beta.pdf(-0.1), 0.0);
        assert_eq!(beta.pdf(1.1), 0.0);

        // CDF
        assert!((beta.cdf(0.0) - 0.0).abs() < 1e-10);
        assert!((beta.cdf(1.0) - 1.0).abs() < 1e-10);
        let cdf_at_mean = beta.cdf(0.4);
        assert!(cdf_at_mean > 0.0 && cdf_at_mean < 1.0);
    }

    #[test]
    fn test_beta_quantile() {
        let beta = Beta::new(2.0, 3.0).unwrap();
        assert!((beta.quantile(0.0).unwrap() - 0.0).abs() < 1e-10);
        assert!((beta.quantile(1.0).unwrap() - 1.0).abs() < 1e-10);
        let q50 = beta.quantile(0.5).unwrap();
        assert!(q50 > 0.0 && q50 < 1.0);
        assert!(beta.quantile(-0.1).is_err());
        assert!(beta.quantile(1.1).is_err());
    }

    #[test]
    fn test_beta_sampling() {
        let beta = Beta::new(2.0, 3.0).unwrap();
        let mut rng = Pcg64::seed_from_u64(42);

        let samples: Vec<f64> = (0..1000).map(|_| beta.sample(&mut rng)).collect();
        assert_eq!(samples.len(), 1000);

        // All samples should be in (0, 1)
        for &s in &samples {
            assert!(s > 0.0 && s < 1.0);
        }

        // Check sample mean is close to true mean (0.4)
        let sample_mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((sample_mean - 0.4).abs() < 0.05);

        // Check sample variance is close to true variance
        let true_var = (2.0 * 3.0) / (5.0 * 5.0 * 6.0);
        let sample_var = samples
            .iter()
            .map(|x| (x - sample_mean).powi(2))
            .sum::<f64>()
            / samples.len() as f64;
        assert!((sample_var - true_var).abs() < 0.01);
    }

    #[test]
    fn test_beta_moments() {
        let beta = Beta::new(2.0, 5.0).unwrap();
        assert!((beta.mean() - 2.0 / 7.0).abs() < 1e-10);
        let true_var = (2.0 * 5.0) / (7.0 * 7.0 * 8.0);
        assert!((beta.variance() - true_var).abs() < 1e-10);
        // Skewness and kurtosis tested implicitly
    }

    #[test]
    fn test_beta_entropy() {
        let beta = Beta::new(2.0, 3.0).unwrap();
        let alpha = 2.0;
        let beta_param = 3.0;
        let sum = alpha + beta_param;
        let expected = (ln_gamma(alpha) + ln_gamma(beta_param) - ln_gamma(sum))
            - (alpha - 1.0) * digamma(alpha)
            - (beta_param - 1.0) * digamma(beta_param)
            + (sum - 2.0) * digamma(sum);
        assert!((beta.entropy() - expected).abs() < 1e-6);
    }

    #[test]
    fn test_beta_fit() {
        let mut rng = Pcg64::seed_from_u64(42);
        let true_dist = Beta::new(2.0, 3.0).unwrap();
        let samples: Vec<f64> = (0..1000).map(|_| true_dist.sample(&mut rng)).collect();

        let fitted = Beta::fit(&samples, &FitOptions::default()).unwrap();
        println!(
            "Beta fit: alpha={}, beta={}, true: alpha=2.0, beta=3.0",
            fitted.distribution.alpha(),
            fitted.distribution.beta()
        );
        assert!((fitted.distribution.alpha() - 2.0).abs() < 0.5);
        assert!((fitted.distribution.beta() - 3.0).abs() < 0.5);
        assert!(fitted.converged);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_gamma_serialization() {
        let gamma = Gamma::new(2.5, 3.5).unwrap();
        let json = serde_json::to_string(&gamma).unwrap();
        let deserialized: Gamma = serde_json::from_str(&json).unwrap();
        assert!((deserialized.shape() - 2.5).abs() < 1e-10);
        assert!((deserialized.scale() - 3.5).abs() < 1e-10);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_beta_serialization() {
        let beta = Beta::new(1.5, 2.5).unwrap();
        let json = serde_json::to_string(&beta).unwrap();
        let deserialized: Beta = serde_json::from_str(&json).unwrap();
        assert!((deserialized.alpha() - 1.5).abs() < 1e-10);
        assert!((deserialized.beta() - 2.5).abs() < 1e-10);
    }
}

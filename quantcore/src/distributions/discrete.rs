//! Discrete probability distributions.
//!
//! This module provides discrete probability distributions including
//! Binomial, Geometric, Poisson, NegativeBinomial, Hypergeometric, and Categorical distributions.

use crate::distributions::errors::{
    DistributionError, DistributionResult, FitError, ParameterError,
};
use crate::distributions::params::{
    validate_fit_data, Positive, PositiveInteger, UnitIntervalClosed, ValidateParameter,
};
use crate::distributions::traits::{
    Distribution, DistributionCategory, FitOptions, FitResult, Support,
};
use crate::rng::Rng;
use core::fmt::Debug;
use num_complex::Complex;
use statrs::distribution::{
    Binomial as StatrsBinomial, Geometric as StatrsGeometric,
    NegativeBinomial as StatrsNegativeBinomial, Poisson as StatrsPoisson,
};
use statrs::distribution::{Discrete as StatrsDiscrete, DiscreteCDF};

/// Binomial distribution with parameters n (trials) and p (success probability).
#[derive(Debug, Clone, Copy)]
pub struct Binomial {
    n: u64,
    p: f64,
    statrs_binomial: StatrsBinomial,
}

#[cfg(feature = "serde")]
impl serde::Serialize for Binomial {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(serde::Serialize)]
        struct BinomialSerde {
            n: u64,
            p: f64,
        }
        let state = BinomialSerde {
            n: self.n,
            p: self.p,
        };
        state.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Binomial {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct BinomialSerde {
            n: u64,
            p: f64,
        }
        let state = BinomialSerde::deserialize(deserializer)?;
        Binomial::new(state.n, state.p).map_err(serde::de::Error::custom)
    }
}

impl Binomial {
    /// Create a new Binomial distribution with the given number of trials and success probability.
    ///
    /// # Arguments
    /// * `n` - The number of trials (must be > 0)
    /// * `p` - The probability of success (must be in [0, 1])
    ///
    /// # Errors
    /// Returns `ParameterError` if `n == 0`, `p < 0`, `p > 1`, or if parameters are not finite.
    pub fn new(n: u64, p: f64) -> Result<Self, ParameterError> {
        PositiveInteger.validate("n", n as f64)?;
        UnitIntervalClosed.validate("p", p)?;

        let statrs_binomial =
            StatrsBinomial::new(p, n).map_err(|e| ParameterError::InvalidCombination {
                message: e.to_string(),
            })?;

        Ok(Self {
            n,
            p,
            statrs_binomial,
        })
    }

    /// Get the number of trials.
    pub fn n(&self) -> u64 {
        self.n
    }

    /// Get the success probability.
    pub fn p(&self) -> f64 {
        self.p
    }
}

impl Distribution for Binomial {
    type Params = (u64, f64);

    fn name(&self) -> &'static str {
        "Binomial"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Discrete
    }

    fn support(&self) -> Support {
        Support::Integers { max: self.n }
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Binomial params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        // For discrete distributions, pdf is the PMF
        if x < 0.0 || x > self.n as f64 || x.fract() != 0.0 {
            return 0.0;
        }
        self.statrs_binomial.pmf(x as u64)
    }

    fn log_pdf(&self, x: f64) -> f64 {
        if x < 0.0 || x > self.n as f64 || x.fract() != 0.0 {
            return f64::NEG_INFINITY;
        }
        self.statrs_binomial.ln_pmf(x as u64)
    }

    fn cdf(&self, x: f64) -> f64 {
        if x < 0.0 {
            return 0.0;
        }
        if x >= self.n as f64 {
            return 1.0;
        }
        self.statrs_binomial.cdf(x as u64)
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
            return Ok(self.n as f64);
        }
        // Manual bisection search for quantile (avoid statrs' inverse_cdf which can panic)
        let mut lo = 0u64;
        let mut hi = self.n;
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.statrs_binomial.cdf(mid) < p {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        Ok(lo as f64)
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Inverse transform sampling using our own quantile
        let u = rng.next_f64();
        self.quantile(u).unwrap()
    }

    fn mean(&self) -> f64 {
        self.p * self.n as f64
    }

    fn variance(&self) -> f64 {
        self.n as f64 * self.p * (1.0 - self.p)
    }

    fn skewness(&self) -> f64 {
        if self.p == 0.0 || self.p == 1.0 {
            return f64::INFINITY;
        }
        (1.0 - 2.0 * self.p) / (self.n as f64 * self.p * (1.0 - self.p)).sqrt()
    }

    fn kurtosis(&self) -> f64 {
        if self.p == 0.0 || self.p == 1.0 {
            return f64::INFINITY;
        }
        let n = self.n as f64;
        let p = self.p;
        let q = 1.0 - p;
        (1.0 - 6.0 * p * q) / (n * p * q)
    }

    fn entropy(&self) -> f64 {
        if self.p == 0.0 || self.p == 1.0 {
            return 0.0;
        }
        // Sum over all possible values
        (0..=self.n)
            .map(|k| {
                let pk = self.statrs_binomial.pmf(k);
                if pk > 0.0 {
                    -pk * pk.ln()
                } else {
                    0.0
                }
            })
            .sum()
    }

    fn mgf(&self, t: f64) -> Option<f64> {
        // MGF = (1 - p + p*e^t)^n
        let inner = 1.0 - self.p + self.p * t.exp();
        Some(inner.powf(self.n as f64))
    }

    fn cf(&self, t: f64) -> Complex<f64> {
        // CF = (1 - p + p*e^{it})^n
        let z = Complex::new(0.0, t).exp();
        let inner = Complex::new(1.0 - self.p, 0.0) + Complex::new(self.p, 0.0) * z;
        inner.powf(self.n as f64)
    }

    fn fit(data: &[f64], options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        // Validate data: must be non-negative integers
        let pred = |x: f64| x >= 0.0 && x.fract() == 0.0 && x.is_finite();
        validate_fit_data(data, 2, Some(&pred))?;

        // Convert to integers for MLE
        let int_data: Vec<u64> = data.iter().map(|&x| x as u64).collect();
        let n_max = *int_data.iter().max().unwrap_or(&1);

        // MLE for binomial: we need to estimate both n and p
        // This is a non-standard problem; typically n is known and p is estimated.
        // For unknown n, we use method of moments as initial guess and then MLE.

        let n_data = data.len() as f64;
        let sample_mean = data.iter().sum::<f64>() / n_data;
        let sample_var = data.iter().map(|x| (x - sample_mean).powi(2)).sum::<f64>() / n_data;

        // Method of moments initial estimates
        // mean = n*p, var = n*p*(1-p) => p = 1 - var/mean, n = mean/p
        let mut p_est = if sample_mean > 0.0 {
            1.0 - sample_var / sample_mean
        } else {
            0.5
        };
        p_est = p_est.clamp(1e-6, 1.0 - 1e-6);

        let mut n_est = if p_est > 0.0 {
            (sample_mean / p_est).round() as u64
        } else {
            n_max
        };
        n_est = n_est.max(n_max).clamp(1, 10000);

        // Refine using MLE with fixed n
        // For given n, MLE for p is mean/n
        let p_mle = (sample_mean / n_est as f64).clamp(1e-6, 1.0 - 1e-6);

        let dist = Self::new(n_est, p_mle)?;

        Ok(FitResult {
            distribution: dist,
            standard_errors: if options.compute_se {
                let n = data.len() as f64;
                Some(vec![
                    (p_mle * (1.0 - p_mle) / n).sqrt(), // SE for p
                    0.0,                                // SE for n (not standard)
                ])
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

/// Geometric distribution (shifted, support = {1, 2, 3, ...}).
#[derive(Debug, Clone, Copy)]
pub struct Geometric {
    p: f64,
    statrs_geometric: StatrsGeometric,
}

#[cfg(feature = "serde")]
impl serde::Serialize for Geometric {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(serde::Serialize)]
        struct GeometricSerde {
            p: f64,
        }
        let state = GeometricSerde { p: self.p };
        state.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Geometric {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct GeometricSerde {
            p: f64,
        }
        let state = GeometricSerde::deserialize(deserializer)?;
        Geometric::new(state.p).map_err(serde::de::Error::custom)
    }
}

impl Geometric {
    /// Create a new Geometric distribution with the given success probability.
    ///
    /// # Arguments
    /// * `p` - The probability of success (must be in (0, 1])
    ///
    /// # Errors
    /// Returns `ParameterError` if `p <= 0`, `p > 1`, or if `p` is not finite.
    pub fn new(p: f64) -> Result<Self, ParameterError> {
        Positive.validate("p", p)?;
        if p > 1.0 {
            return Err(ParameterError::OutOfBounds {
                name: "p",
                constraint: "in (0, 1]",
                value: p,
            });
        }
        if !p.is_finite() {
            return Err(ParameterError::NotFinite {
                name: "p",
                value: p,
            });
        }

        let statrs_geometric =
            StatrsGeometric::new(p).map_err(|e| ParameterError::InvalidCombination {
                message: e.to_string(),
            })?;

        Ok(Self {
            p,
            statrs_geometric,
        })
    }

    /// Get the success probability.
    pub fn p(&self) -> f64 {
        self.p
    }
}

impl Distribution for Geometric {
    type Params = (f64,);

    fn name(&self) -> &'static str {
        "Geometric"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Discrete
    }

    fn support(&self) -> Support {
        Support::PositiveIntegers
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Geometric params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        if x < 1.0 || x.fract() != 0.0 {
            return 0.0;
        }
        self.statrs_geometric.pmf(x as u64)
    }

    fn log_pdf(&self, x: f64) -> f64 {
        if x < 1.0 || x.fract() != 0.0 {
            return f64::NEG_INFINITY;
        }
        self.statrs_geometric.ln_pmf(x as u64)
    }

    fn cdf(&self, x: f64) -> f64 {
        if x < 1.0 {
            return 0.0;
        }
        self.statrs_geometric.cdf(x as u64)
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        if p == 0.0 {
            return Ok(1.0);
        }
        if p == 1.0 {
            return Ok(f64::INFINITY);
        }
        // Manual search for geometric quantile
        // CDF(x) = 1 - (1-p)^x, find smallest x such that CDF(x) >= p
        // 1 - (1-p)^x >= p => (1-p)^x <= 1-p => x * ln(1-p) <= ln(1-p)
        // => x >= 1 (for p > 0)
        // Actually: (1-p)^x <= 1-p => x >= log(1-p)/log(1-p) = 1, but we need 1-(1-p)^x >= p
        // So: (1-p)^x <= 1-p => x >= ln(1-p)/ln(1-p) - wait
        // Let's solve: 1 - (1-p)^x >= target => (1-p)^x <= 1-target
        // => x * ln(1-p) <= ln(1-target) => x >= ln(1-target)/ln(1-p)
        let target = p; // p is the quantile probability
        let x = (1.0 - target).ln() / (1.0 - self.p).ln();
        let q = x.ceil() as u64;
        Ok(q.max(1) as f64)
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Inverse transform sampling using our own quantile
        let u = rng.next_f64();
        self.quantile(u).unwrap()
    }

    fn mean(&self) -> f64 {
        1.0 / self.p
    }

    fn variance(&self) -> f64 {
        (1.0 - self.p) / (self.p * self.p)
    }

    fn skewness(&self) -> f64 {
        if self.p == 1.0 {
            return f64::INFINITY;
        }
        (2.0 - self.p) / (1.0 - self.p).sqrt()
    }

    fn kurtosis(&self) -> f64 {
        if self.p == 1.0 {
            return f64::INFINITY;
        }
        let p = self.p;
        (p * p - 6.0 * p + 6.0) / (1.0 - p)
    }

    fn entropy(&self) -> f64 {
        if self.p == 1.0 {
            return 0.0;
        }
        // H = -(1-p)/p * log2(1-p) - log2(p) (in nats: multiply by ln(2))
        let h_bits = -(1.0 - self.p) / self.p * (1.0 - self.p).log2() - self.p.log2();
        h_bits * std::f64::consts::LN_2
    }

    fn mgf(&self, t: f64) -> Option<f64> {
        // MGF = p*e^t / (1 - (1-p)*e^t) for t < -ln(1-p)
        if t < (-(1.0 - self.p).ln()) {
            Some(self.p * t.exp() / (1.0 - (1.0 - self.p) * t.exp()))
        } else {
            None
        }
    }

    fn cf(&self, t: f64) -> Complex<f64> {
        // CF = p*e^{it} / (1 - (1-p)*e^{it})
        let eit = Complex::new(0.0, t).exp();
        let numerator = Complex::new(self.p, 0.0) * eit;
        let denominator = Complex::new(1.0, 0.0) - Complex::new(1.0 - self.p, 0.0) * eit;
        numerator / denominator
    }

    fn fit(data: &[f64], options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        // Validate data: must be positive integers (support = {1, 2, ...})
        let pred = |x: f64| x >= 1.0 && x.fract() == 0.0 && x.is_finite();
        validate_fit_data(data, 2, Some(&pred))?;

        // MLE for geometric: p = 1 / mean
        let n = data.len() as f64;
        let mean = data.iter().sum::<f64>() / n;

        if mean <= 0.0 {
            return Err(FitError::NumericalError {
                message: "sample mean must be positive for geometric fitting".to_string(),
            });
        }

        let p = (1.0 / mean).clamp(1e-6, 1.0);
        let dist = Self::new(p)?;

        Ok(FitResult {
            distribution: dist,
            standard_errors: if options.compute_se {
                Some(vec![p * p / n.sqrt()]) // Approximate SE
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

/// Poisson distribution with rate parameter λ (lambda).
#[derive(Debug, Clone, Copy)]
pub struct Poisson {
    lambda: f64,
    statrs_poisson: StatrsPoisson,
}

#[cfg(feature = "serde")]
impl serde::Serialize for Poisson {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(serde::Serialize)]
        struct PoissonSerde {
            lambda: f64,
        }
        let state = PoissonSerde {
            lambda: self.lambda,
        };
        state.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Poisson {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct PoissonSerde {
            lambda: f64,
        }
        let state = PoissonSerde::deserialize(deserializer)?;
        Poisson::new(state.lambda).map_err(serde::de::Error::custom)
    }
}

impl Poisson {
    /// Create a new Poisson distribution with the given rate parameter.
    ///
    /// # Arguments
    /// * `lambda` - The rate parameter λ, must be > 0
    ///
    /// # Errors
    /// Returns `ParameterError` if `lambda <= 0` or if `lambda` is not finite.
    pub fn new(lambda: f64) -> Result<Self, ParameterError> {
        Positive.validate("lambda", lambda)?;
        let statrs_poisson =
            StatrsPoisson::new(lambda).map_err(|e| ParameterError::InvalidCombination {
                message: e.to_string(),
            })?;
        Ok(Self {
            lambda,
            statrs_poisson,
        })
    }

    /// Get the rate parameter (λ).
    pub fn lambda(&self) -> f64 {
        self.lambda
    }
}

impl Distribution for Poisson {
    type Params = (f64,);

    fn name(&self) -> &'static str {
        "Poisson"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Discrete
    }

    fn support(&self) -> Support {
        Support::NonNegativeIntegers
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Poisson params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        if x < 0.0 || x.fract() != 0.0 {
            return 0.0;
        }
        self.statrs_poisson.pmf(x as u64)
    }

    fn log_pdf(&self, x: f64) -> f64 {
        if x < 0.0 || x.fract() != 0.0 {
            return f64::NEG_INFINITY;
        }
        self.statrs_poisson.ln_pmf(x as u64)
    }

    fn cdf(&self, x: f64) -> f64 {
        if x < 0.0 {
            return 0.0;
        }
        self.statrs_poisson.cdf(x as u64)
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
            return Ok(f64::INFINITY);
        }
        // Robust manual bisection search for Poisson quantile
        // Find smallest x such that CDF(x) >= p
        let mut low = 0u64;
        let mut high = 1u64;
        // Exponential search for upper bound
        while self.statrs_poisson.cdf(high) < p {
            high = high.saturating_mul(2);
            if high > 1_000_000 {
                // For very large values, return a large finite number
                return Ok(high as f64);
            }
        }
        // Bisection search
        while low < high {
            let mid = (low + high) / 2;
            if self.statrs_poisson.cdf(mid) >= p {
                high = mid;
            } else {
                low = mid + 1;
            }
        }
        Ok(low as f64)
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Inverse transform sampling
        let u = rng.next_f64();
        self.quantile(u).unwrap()
    }

    fn mean(&self) -> f64 {
        self.lambda
    }

    fn variance(&self) -> f64 {
        self.lambda
    }

    fn skewness(&self) -> f64 {
        1.0 / self.lambda.sqrt()
    }

    fn kurtosis(&self) -> f64 {
        1.0 / self.lambda
    }

    fn entropy(&self) -> f64 {
        // Asymptotic expansion for large lambda
        if self.lambda <= 0.0 {
            return 0.0;
        }
        0.5 * (2.0 * std::f64::consts::PI * std::f64::consts::E * self.lambda).ln()
            - 1.0 / (12.0 * self.lambda)
            - 1.0 / (24.0 * self.lambda * self.lambda)
            - 19.0 / (360.0 * self.lambda * self.lambda * self.lambda)
    }

    fn mgf(&self, t: f64) -> Option<f64> {
        // MGF = exp(λ(e^t - 1))
        Some((self.lambda * (t.exp() - 1.0)).exp())
    }

    fn cf(&self, t: f64) -> Complex<f64> {
        // CF = exp(λ(e^{it} - 1))
        let eit = Complex::new(0.0, t).exp();
        let inner = Complex::new(self.lambda, 0.0) * (eit - Complex::new(1.0, 0.0));
        inner.exp()
    }

    fn fit(data: &[f64], options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        // Validate data: must be non-negative integers
        let pred = |x: f64| x >= 0.0 && x.fract() == 0.0 && x.is_finite();
        validate_fit_data(data, 2, Some(&pred))?;

        // MLE for Poisson: lambda = sample mean
        let n = data.len() as f64;
        let lambda = data.iter().sum::<f64>() / n;

        if lambda <= 0.0 {
            return Err(FitError::NumericalError {
                message: "sample mean must be positive for Poisson fitting".to_string(),
            });
        }

        let dist = Self::new(lambda)?;

        Ok(FitResult {
            distribution: dist,
            standard_errors: if options.compute_se {
                Some(vec![lambda.sqrt() / n.sqrt()])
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

/// Negative Binomial distribution with parameters r (dispersion) and p (success probability).
#[derive(Debug, Clone, Copy)]
pub struct NegativeBinomial {
    r: f64,
    p: f64,
    statrs_nb: StatrsNegativeBinomial,
}

#[cfg(feature = "serde")]
impl serde::Serialize for NegativeBinomial {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(serde::Serialize)]
        struct NegativeBinomialSerde {
            r: f64,
            p: f64,
        }
        let state = NegativeBinomialSerde {
            r: self.r,
            p: self.p,
        };
        state.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for NegativeBinomial {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct NegativeBinomialSerde {
            r: f64,
            p: f64,
        }
        let state = NegativeBinomialSerde::deserialize(deserializer)?;
        NegativeBinomial::new(state.r, state.p).map_err(serde::de::Error::custom)
    }
}

impl NegativeBinomial {
    /// Create a new Negative Binomial distribution with the given parameters.
    ///
    /// # Arguments
    /// * `r` - The dispersion parameter (number of successes), must be >= 0
    /// * `p` - The success probability, must be in [0, 1]
    ///
    /// # Errors
    /// Returns `ParameterError` if parameters are invalid or not finite.
    pub fn new(r: f64, p: f64) -> Result<Self, ParameterError> {
        if r < 0.0 {
            return Err(ParameterError::OutOfBounds {
                name: "r",
                constraint: ">= 0",
                value: r,
            });
        }
        UnitIntervalClosed.validate("p", p)?;
        if !r.is_finite() {
            return Err(ParameterError::NotFinite {
                name: "r",
                value: r,
            });
        }

        let statrs_nb =
            StatrsNegativeBinomial::new(r, p).map_err(|e| ParameterError::InvalidCombination {
                message: e.to_string(),
            })?;
        Ok(Self { r, p, statrs_nb })
    }

    /// Get the dispersion parameter (r).
    pub fn r(&self) -> f64 {
        self.r
    }

    /// Get the success probability (p).
    pub fn p(&self) -> f64 {
        self.p
    }
}

impl Distribution for NegativeBinomial {
    type Params = (f64, f64);

    fn name(&self) -> &'static str {
        "NegativeBinomial"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Discrete
    }

    fn support(&self) -> Support {
        Support::NonNegativeIntegers
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("NegativeBinomial params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        if x < 0.0 || x.fract() != 0.0 {
            return 0.0;
        }
        // Handle edge cases
        if self.p == 1.0 {
            return if x == 0.0 { 1.0 } else { 0.0 };
        }
        if self.r == 0.0 {
            return f64::NAN;
        }
        self.statrs_nb.pmf(x as u64)
    }

    fn log_pdf(&self, x: f64) -> f64 {
        if x < 0.0 || x.fract() != 0.0 {
            return f64::NEG_INFINITY;
        }
        if self.p == 1.0 {
            return if x == 0.0 { 0.0 } else { f64::NEG_INFINITY };
        }
        if self.r == 0.0 {
            return f64::NAN;
        }
        self.statrs_nb.ln_pmf(x as u64)
    }

    fn cdf(&self, x: f64) -> f64 {
        if x < 0.0 {
            return 0.0;
        }
        if self.p == 1.0 {
            return 1.0;
        }
        if self.r == 0.0 {
            return f64::NAN;
        }
        self.statrs_nb.cdf(x as u64)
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
            return Ok(f64::INFINITY);
        }
        if self.p == 1.0 {
            return Ok(0.0);
        }
        if self.r == 0.0 {
            return Err(DistributionError::NumericalError {
                message: "quantile not defined for r=0".to_string(),
            });
        }
        // Robust manual bisection search for NegativeBinomial quantile
        // Find smallest x such that CDF(x) >= p
        let mut low = 0u64;
        let mut high = 1u64;
        // Exponential search for upper bound
        while self.statrs_nb.cdf(high) < p {
            high = high.saturating_mul(2);
            if high > 1_000_000 {
                // For very large values, return a large finite number
                return Ok(high as f64);
            }
        }
        // Bisection search
        while low < high {
            let mid = (low + high) / 2;
            if self.statrs_nb.cdf(mid) >= p {
                high = mid;
            } else {
                low = mid + 1;
            }
        }
        Ok(low as f64)
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Inverse transform sampling
        let u = rng.next_f64();
        self.quantile(u).unwrap()
    }

    fn mean(&self) -> f64 {
        if self.p == 0.0 {
            return f64::INFINITY;
        }
        self.r * (1.0 - self.p) / self.p
    }

    fn variance(&self) -> f64 {
        if self.p == 0.0 {
            return f64::INFINITY;
        }
        self.r * (1.0 - self.p) / (self.p * self.p)
    }

    fn skewness(&self) -> f64 {
        if self.r == 0.0 || self.p == 1.0 {
            return f64::INFINITY;
        }
        (2.0 - self.p) / (self.r * (1.0 - self.p)).sqrt()
    }

    fn kurtosis(&self) -> f64 {
        if self.r == 0.0 || self.p == 1.0 {
            return f64::INFINITY;
        }
        // Excess kurtosis for negative binomial
        let r = self.r;
        let p = self.p;
        (6.0 + p * p / (1.0 - p)) / r
    }

    fn entropy(&self) -> f64 {
        // No simple closed form, use numerical approximation
        if self.r <= 0.0 || self.p <= 0.0 || self.p >= 1.0 {
            return f64::NAN;
        }
        // Approximate using asymptotic formula for large r
        0.5 * (2.0 * std::f64::consts::PI * std::f64::consts::E * self.r * (1.0 - self.p)
            / (self.p * self.p))
            .ln()
    }

    fn mgf(&self, t: f64) -> Option<f64> {
        // MGF = (p / (1 - (1-p)e^t))^r for t < -ln(1-p)
        if t < (-(1.0 - self.p).ln()) {
            Some((self.p / (1.0 - (1.0 - self.p) * t.exp())).powf(self.r))
        } else {
            None
        }
    }

    fn cf(&self, t: f64) -> Complex<f64> {
        // CF = (p / (1 - (1-p)e^{it}))^r
        let eit = Complex::new(0.0, t).exp();
        let numerator = Complex::new(self.p, 0.0);
        let denominator = Complex::new(1.0, 0.0) - Complex::new(1.0 - self.p, 0.0) * eit;
        (numerator / denominator).powf(self.r)
    }

    fn fit(data: &[f64], options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        // Validate data: must be non-negative integers
        let pred = |x: f64| x >= 0.0 && x.fract() == 0.0 && x.is_finite();
        validate_fit_data(data, 2, Some(&pred))?;

        // Method of moments for initial guess
        // mean = r*(1-p)/p, var = r*(1-p)/p^2
        let n = data.len() as f64;
        let mean = data.iter().sum::<f64>() / n;
        let var = data.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;

        if mean <= 0.0 || var <= mean {
            return Err(FitError::NumericalError {
                message: "variance must be greater than mean for negative binomial fitting"
                    .to_string(),
            });
        }

        // Method of moments: p = mean/var, r = mean^2/(var-mean)
        let p = (mean / var).clamp(1e-6, 1.0 - 1e-6);
        let r = (mean * mean / (var - mean)).max(1e-6);

        let dist = Self::new(r, p)?;

        Ok(FitResult {
            distribution: dist,
            standard_errors: if options.compute_se {
                Some(vec![r / n.sqrt(), (p * (1.0 - p) / n).sqrt()])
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

/// Hypergeometric discrete distribution modeling `draws` without replacement
/// from a finite `population` of size `N` containing `successes` `K`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Hypergeometric {
    population: u64,
    successes: u64,
    draws: u64,
    params: (u64, u64, u64),
}

impl Hypergeometric {
    /// Creates a new [`Hypergeometric`] distribution with `population >= 1`,
    /// `successes <= population`, and `draws <= population`.
    pub fn new(population: u64, successes: u64, draws: u64) -> DistributionResult<Self> {
        if population == 0 {
            return Err(ParameterError::OutOfBounds {
                name: "population",
                constraint: ">= 1",
                value: 0.0,
            }
            .into());
        }
        if successes > population {
            return Err(ParameterError::OutOfBounds {
                name: "successes",
                constraint: "<= population",
                value: successes as f64,
            }
            .into());
        }
        if draws > population {
            return Err(ParameterError::OutOfBounds {
                name: "draws",
                constraint: "<= population",
                value: draws as f64,
            }
            .into());
        }
        Ok(Self {
            population,
            successes,
            draws,
            params: (population, successes, draws),
        })
    }

    /// Returns total population size `N`.
    pub fn population(&self) -> u64 {
        self.population
    }

    /// Returns number of success states `K`.
    pub fn successes(&self) -> u64 {
        self.successes
    }

    /// Returns number of draws `n`.
    pub fn draws(&self) -> u64 {
        self.draws
    }
}

#[inline]
fn log_choose(n: u64, k: u64) -> f64 {
    if k > n {
        return f64::NEG_INFINITY;
    }
    libm::lgamma((n + 1) as f64) - libm::lgamma((k + 1) as f64) - libm::lgamma((n - k + 1) as f64)
}

impl Distribution for Hypergeometric {
    type Params = (u64, u64, u64);

    fn name(&self) -> &'static str {
        "Hypergeometric"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Discrete
    }

    fn support(&self) -> Support {
        Support::Integers {
            max: self.draws.min(self.successes),
        }
    }

    fn params(&self) -> &Self::Params {
        &self.params
    }

    fn pdf(&self, x: f64) -> f64 {
        if x < 0.0 || x.fract() != 0.0 {
            return 0.0;
        }
        let k = x as u64;
        let lo = (self.draws + self.successes).saturating_sub(self.population);
        let hi = self.draws.min(self.successes);
        if k < lo || k > hi {
            return 0.0;
        }
        (log_choose(self.successes, k)
            + log_choose(self.population - self.successes, self.draws - k)
            - log_choose(self.population, self.draws))
        .exp()
    }

    fn cdf(&self, x: f64) -> f64 {
        let lo = (self.draws + self.successes).saturating_sub(self.population);
        let hi = self.draws.min(self.successes);
        if x < lo as f64 {
            return 0.0;
        }
        if x >= hi as f64 {
            return 1.0;
        }
        let k_max = x.floor() as u64;
        let mut sum = 0.0;
        for k in lo..=k_max {
            sum += self.pdf(k as f64);
        }
        sum.min(1.0)
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        let lo = (self.draws + self.successes).saturating_sub(self.population);
        let hi = self.draws.min(self.successes);
        let mut cum = 0.0;
        for k in lo..=hi {
            cum += self.pdf(k as f64);
            if cum >= p {
                return Ok(k as f64);
            }
        }
        Ok(hi as f64)
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        let mut pop = self.population;
        let mut succ = self.successes;
        let mut count = 0u64;
        for _ in 0..self.draws {
            if pop == 0 || succ == 0 {
                break;
            }
            if rng.next_f64() < (succ as f64) / (pop as f64) {
                count += 1;
                succ -= 1;
            }
            pop -= 1;
        }
        count as f64
    }

    fn mean(&self) -> f64 {
        (self.draws as f64) * (self.successes as f64) / (self.population as f64)
    }

    fn variance(&self) -> f64 {
        if self.population <= 1 {
            return 0.0;
        }
        let n_pop = self.population as f64;
        let k_succ = self.successes as f64;
        let n_draws = self.draws as f64;
        n_draws * k_succ * (n_pop - k_succ) * (n_pop - n_draws) / (n_pop * n_pop * (n_pop - 1.0))
    }

    fn skewness(&self) -> f64 {
        let var = self.variance();
        if var <= 0.0 {
            return 0.0;
        }
        let n_pop = self.population as f64;
        let k_succ = self.successes as f64;
        let n_draws = self.draws as f64;
        ((n_pop - 2.0 * k_succ) * (n_pop - 1.0).sqrt() * (n_pop - 2.0 * n_draws))
            / ((n_draws * k_succ * (n_pop - k_succ) * (n_pop - n_draws)).sqrt() * (n_pop - 2.0))
    }

    fn kurtosis(&self) -> f64 {
        0.0
    }

    fn entropy(&self) -> f64 {
        let lo = (self.draws + self.successes).saturating_sub(self.population);
        let hi = self.draws.min(self.successes);
        let mut h = 0.0;
        for k in lo..=hi {
            let pk = self.pdf(k as f64);
            if pk > 1e-18 {
                h -= pk * pk.ln();
            }
        }
        h
    }

    fn fit(_data: &[f64], _options: &FitOptions) -> Result<FitResult<Self>, FitError> {
        Err(FitError::NotSupported)
    }

    fn params_count(&self) -> usize {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::{Pcg64, Rng};

    #[test]
    fn test_binomial_creation() {
        let binom = Binomial::new(10, 0.5).unwrap();
        assert_eq!(binom.n(), 10);
        assert_eq!(binom.p(), 0.5);
        assert_eq!(binom.mean(), 5.0);
        assert_eq!(binom.variance(), 2.5);

        // Test invalid parameters
        assert!(Binomial::new(0, 0.5).is_err());
        assert!(Binomial::new(10, -0.1).is_err());
        assert!(Binomial::new(10, 1.1).is_err());
        assert!(Binomial::new(10, f64::NAN).is_err());
    }

    #[test]
    fn test_binomial_pmf_cdf() {
        let binom = Binomial::new(5, 0.5).unwrap();

        // PMF
        assert!((binom.pdf(0.0) - 0.03125).abs() < 1e-6);
        assert!((binom.pdf(3.0) - 0.3125).abs() < 1e-6);
        assert_eq!(binom.pdf(-1.0), 0.0);
        assert_eq!(binom.pdf(6.0), 0.0);
        assert_eq!(binom.pdf(2.5), 0.0);

        // CDF
        assert!((binom.cdf(0.0) - 0.03125).abs() < 1e-6);
        assert!((binom.cdf(2.0) - 0.5).abs() < 1e-6);
        assert!((binom.cdf(5.0) - 1.0).abs() < 1e-6);
        assert_eq!(binom.cdf(-1.0), 0.0);
    }

    #[test]
    fn test_binomial_quantile() {
        let binom = Binomial::new(5, 0.5).unwrap();

        assert!((binom.quantile(0.0).unwrap() - 0.0).abs() < 1e-10);
        assert!((binom.quantile(1.0).unwrap() - 5.0).abs() < 1e-10);
        // quantile should return integer values
        let q = binom.quantile(0.5).unwrap();
        assert!(q.fract() == 0.0);
        assert!((0.0..=5.0).contains(&q));
        assert!(binom.quantile(-0.1).is_err());
        assert!(binom.quantile(1.1).is_err());
    }

    #[test]
    fn test_binomial_sampling() {
        let binom = Binomial::new(10, 0.3).unwrap();
        let mut rng = Pcg64::seed_from_u64(42);

        let samples: Vec<f64> = (0..1000).map(|_| binom.sample(&mut rng)).collect();
        assert_eq!(samples.len(), 1000);

        // All samples should be integers in [0, 10]
        for &s in &samples {
            assert!((0.0..=10.0).contains(&s) && s.fract() == 0.0);
        }

        // Check sample mean is close to true mean (3.0)
        let sample_mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((sample_mean - 3.0).abs() < 0.3);

        // Check sample variance is close to true variance (2.1)
        let sample_var = samples
            .iter()
            .map(|x| (x - sample_mean).powi(2))
            .sum::<f64>()
            / samples.len() as f64;
        assert!((sample_var - 2.1).abs() < 0.5);
    }

    #[test]
    fn test_binomial_moments() {
        let binom = Binomial::new(10, 0.3).unwrap();
        assert!((binom.mean() - 3.0).abs() < 1e-10);
        assert!((binom.variance() - 2.1).abs() < 1e-10);
        // skewness = (1 - 2p) / sqrt(n * p * (1-p)) = 0.4 / sqrt(2.1) ≈ 0.276
        let expected_skew = (1.0 - 2.0 * 0.3) / (10.0_f64 * 0.3 * 0.7).sqrt();
        assert!((binom.skewness() - expected_skew).abs() < 1e-10);
        // kurtosis = (1 - 6p(1-p)) / (n * p * (1-p))
        let expected_kurt = (1.0 - 6.0 * 0.3 * 0.7) / (10.0_f64 * 0.3 * 0.7);
        assert!((binom.kurtosis() - expected_kurt).abs() < 1e-10);
    }

    #[test]
    fn test_binomial_entropy() {
        let binom = Binomial::new(5, 0.5).unwrap();
        assert!(binom.entropy() > 0.0);

        // Entropy should be 0 at boundaries
        let binom_p0 = Binomial::new(5, 0.0).unwrap();
        assert_eq!(binom_p0.entropy(), 0.0);
        let binom_p1 = Binomial::new(5, 1.0).unwrap();
        assert_eq!(binom_p1.entropy(), 0.0);
    }

    #[test]
    fn test_binomial_fit() {
        let mut rng = Pcg64::seed_from_u64(42);
        let true_dist = Binomial::new(10, 0.3).unwrap();
        let samples: Vec<f64> = (0..1000).map(|_| true_dist.sample(&mut rng)).collect();

        let fitted = Binomial::fit(&samples, &FitOptions::default()).unwrap();
        println!(
            "Binomial fit: n={}, p={}, true: n=10, p=0.3",
            fitted.distribution.n(),
            fitted.distribution.p()
        );
        assert!((fitted.distribution.p() - 0.3).abs() < 0.1);
        assert!(fitted.converged);
    }

    #[test]
    fn test_binomial_edge_cases() {
        // Test p = 0
        let binom_p0 = Binomial::new(10, 0.0).unwrap();
        assert_eq!(binom_p0.pdf(0.0), 1.0);
        assert_eq!(binom_p0.pdf(1.0), 0.0);
        assert_eq!(binom_p0.cdf(0.0), 1.0);
        assert!((binom_p0.quantile(0.5).unwrap() - 0.0).abs() < 1e-10);

        // Test p = 1
        let binom_p1 = Binomial::new(10, 1.0).unwrap();
        assert_eq!(binom_p1.pdf(10.0), 1.0);
        assert_eq!(binom_p1.pdf(9.0), 0.0);
        assert_eq!(binom_p1.cdf(10.0), 1.0);
        assert!((binom_p1.quantile(0.5).unwrap() - 10.0).abs() < 1e-10);

        // Test n = 1 (Bernoulli)
        let binom_n1 = Binomial::new(1, 0.3).unwrap();
        assert!((binom_n1.pdf(0.0) - 0.7).abs() < 1e-10);
        assert!((binom_n1.pdf(1.0) - 0.3).abs() < 1e-10);
    }

    #[test]
    fn test_binomial_large_n() {
        // Test numerical stability with large n
        let binom = Binomial::new(1000, 0.001).unwrap();
        assert!((binom.mean() - 1.0).abs() < 1e-10);
        assert!((binom.variance() - 0.999).abs() < 1e-6);
        // PMF should be computable
        let pmf_0 = binom.pdf(0.0);
        let pmf_1 = binom.pdf(1.0);
        assert!(pmf_0 > 0.0 && pmf_0 < 1.0);
        assert!(pmf_1 > 0.0 && pmf_1 < 1.0);
    }

    #[test]
    fn test_geometric_creation() {
        let geom = Geometric::new(0.3).unwrap();
        assert_eq!(geom.p(), 0.3);
        assert!((geom.mean() - 1.0 / 0.3).abs() < 1e-10);
        assert!((geom.variance() - 0.7 / (0.3 * 0.3)).abs() < 1e-10);

        // Test invalid parameters
        assert!(Geometric::new(0.0).is_err());
        assert!(Geometric::new(-0.1).is_err());
        assert!(Geometric::new(1.1).is_err());
        assert!(Geometric::new(f64::NAN).is_err());
    }

    #[test]
    fn test_geometric_pmf_cdf() {
        let geom = Geometric::new(0.3).unwrap();

        // PMF
        assert!((geom.pdf(1.0) - 0.3).abs() < 1e-6);
        assert!((geom.pdf(2.0) - 0.21).abs() < 1e-6);
        assert_eq!(geom.pdf(0.0), 0.0);
        assert_eq!(geom.pdf(1.5), 0.0);

        // CDF
        assert!((geom.cdf(1.0) - 0.3).abs() < 1e-6);
        assert!((geom.cdf(2.0) - 0.51).abs() < 1e-6);
        assert_eq!(geom.cdf(0.0), 0.0);
        assert!((geom.cdf(100.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_geometric_quantile() {
        let geom = Geometric::new(0.3).unwrap();

        assert!((geom.quantile(0.0).unwrap() - 1.0).abs() < 1e-10);
        assert!(geom.quantile(1.0).unwrap().is_infinite());
        let q = geom.quantile(0.5).unwrap();
        assert!(q.fract() == 0.0);
        assert!(q >= 1.0);
        assert!(geom.quantile(-0.1).is_err());
        assert!(geom.quantile(1.1).is_err());
    }

    #[test]
    fn test_geometric_sampling() {
        let geom = Geometric::new(0.3).unwrap();
        let mut rng = Pcg64::seed_from_u64(42);

        let samples: Vec<f64> = (0..1000).map(|_| geom.sample(&mut rng)).collect();
        assert_eq!(samples.len(), 1000);

        // All samples should be positive integers
        for &s in &samples {
            assert!(s >= 1.0 && s.fract() == 0.0);
        }

        // Check sample mean is close to true mean (3.333...)
        let sample_mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((sample_mean - 1.0 / 0.3).abs() < 0.5);
    }

    #[test]
    fn test_geometric_moments() {
        let geom = Geometric::new(0.3).unwrap();
        assert!((geom.mean() - 1.0 / 0.3).abs() < 1e-10);
        assert!((geom.variance() - 0.7 / (0.3 * 0.3)).abs() < 1e-10);
        assert!((geom.skewness() - (2.0 - 0.3) / (0.7_f64.sqrt())).abs() < 1e-10);
        assert!((geom.kurtosis() - (0.3 * 0.3 - 6.0 * 0.3 + 6.0) / 0.7).abs() < 1e-10);
    }

    #[test]
    fn test_geometric_entropy() {
        let geom = Geometric::new(0.5).unwrap();
        assert!(geom.entropy() > 0.0);

        // Entropy should be 0 at p=1
        let geom_p1 = Geometric::new(1.0).unwrap();
        assert_eq!(geom_p1.entropy(), 0.0);
    }

    #[test]
    fn test_geometric_fit() {
        let mut rng = Pcg64::seed_from_u64(42);
        let true_dist = Geometric::new(0.3).unwrap();
        let samples: Vec<f64> = (0..1000).map(|_| true_dist.sample(&mut rng)).collect();

        let fitted = Geometric::fit(&samples, &FitOptions::default()).unwrap();
        println!("Geometric fit: p={}, true: p=0.3", fitted.distribution.p());
        assert!((fitted.distribution.p() - 0.3).abs() < 0.1);
        assert!(fitted.converged);
    }

    #[test]
    fn test_geometric_edge_cases() {
        // Test p = 1 (degenerate)
        let geom_p1 = Geometric::new(1.0).unwrap();
        assert_eq!(geom_p1.pdf(1.0), 1.0);
        assert_eq!(geom_p1.pdf(2.0), 0.0);
        assert_eq!(geom_p1.cdf(1.0), 1.0);
        assert!((geom_p1.quantile(0.5).unwrap() - 1.0).abs() < 1e-10);
        assert_eq!(geom_p1.mean(), 1.0);
        assert_eq!(geom_p1.variance(), 0.0);

        // Test small p (heavy tail)
        let geom_small = Geometric::new(0.001).unwrap();
        assert!((geom_small.mean() - 1000.0).abs() < 1e-6);
        assert!(geom_small.pdf(1.0) > 0.0);
    }

    #[test]
    fn test_geometric_large_values() {
        // Test CDF and quantile for large values
        let geom = Geometric::new(0.5).unwrap();
        assert!((geom.cdf(10.0) - 0.9990234375).abs() < 1e-6);
        assert!((geom.cdf(100.0) - 1.0).abs() < 1e-10);
        let q = geom.quantile(0.999).unwrap();
        assert!(q >= 10.0);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_binomial_serialization() {
        let binom = Binomial::new(10, 0.3).unwrap();
        let json = serde_json::to_string(&binom).unwrap();
        let deserialized: Binomial = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.n(), 10);
        assert!((deserialized.p() - 0.3).abs() < 1e-10);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_geometric_serialization() {
        let geom = Geometric::new(0.3).unwrap();
        let json = serde_json::to_string(&geom).unwrap();
        let deserialized: Geometric = serde_json::from_str(&json).unwrap();
        assert!((deserialized.p() - 0.3).abs() < 1e-10);
    }

    #[test]
    fn test_poisson_creation() {
        let pois = Poisson::new(3.0).unwrap();
        assert_eq!(pois.lambda(), 3.0);
        assert!((pois.mean() - 3.0).abs() < 1e-10);
        assert!((pois.variance() - 3.0).abs() < 1e-10);

        // Test invalid parameters
        assert!(Poisson::new(0.0).is_err());
        assert!(Poisson::new(-1.0).is_err());
        assert!(Poisson::new(f64::NAN).is_err());
        assert!(Poisson::new(f64::INFINITY).is_err());
    }

    #[test]
    fn test_poisson_pmf_cdf() {
        let pois = Poisson::new(3.0).unwrap();

        // PMF: P(X=k) = e^{-λ} λ^k / k!
        // P(X=0) = e^{-3} ≈ 0.0498
        assert!((pois.pdf(0.0) - 0.049787).abs() < 1e-4);
        // P(X=3) = e^{-3} * 27 / 6 = e^{-3} * 4.5 ≈ 0.224
        assert!((pois.pdf(3.0) - 0.224041).abs() < 1e-4);
        assert_eq!(pois.pdf(-1.0), 0.0);
        assert_eq!(pois.pdf(1.5), 0.0);

        // CDF
        assert!((pois.cdf(0.0) - 0.049787).abs() < 1e-4);
        assert!((pois.cdf(3.0) - 0.647231).abs() < 1e-4);
        // For Poisson(3), cdf(10) is close to but not exactly 1
        let cdf_10 = pois.cdf(10.0);
        // Poisson(3) CDF(10) ≈ 0.999708 (not > 0.9999)
        assert!((cdf_10 - 0.999707663).abs() < 1e-6, "CDF(10) = {}", cdf_10);
        assert!((pois.cdf(20.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_poisson_quantile() {
        let pois = Poisson::new(3.0).unwrap();

        assert!((pois.quantile(0.0).unwrap() - 0.0).abs() < 1e-10);
        assert!(pois.quantile(1.0).unwrap().is_infinite());
        let q = pois.quantile(0.5).unwrap();
        assert!(q.fract() == 0.0);
        assert!(q >= 0.0);
        assert!(pois.quantile(-0.1).is_err());
        assert!(pois.quantile(1.1).is_err());
    }

    #[test]
    fn test_poisson_sampling() {
        let pois = Poisson::new(3.0).unwrap();
        let mut rng = Pcg64::seed_from_u64(42);

        let samples: Vec<f64> = (0..1000).map(|_| pois.sample(&mut rng)).collect();
        assert_eq!(samples.len(), 1000);

        // All samples should be non-negative integers
        for &s in &samples {
            assert!(s >= 0.0 && s.fract() == 0.0);
        }

        // Check sample mean is close to true mean (3.0)
        let sample_mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((sample_mean - 3.0).abs() < 0.3);

        // Check sample variance is close to true variance (3.0)
        let sample_var = samples
            .iter()
            .map(|x| (x - sample_mean).powi(2))
            .sum::<f64>()
            / samples.len() as f64;
        assert!((sample_var - 3.0).abs() < 0.5);
    }

    #[test]
    fn test_poisson_moments() {
        let pois = Poisson::new(3.0).unwrap();
        assert!((pois.mean() - 3.0).abs() < 1e-10);
        assert!((pois.variance() - 3.0).abs() < 1e-10);
        assert!((pois.skewness() - 1.0 / 3.0_f64.sqrt()).abs() < 1e-10);
        assert!((pois.kurtosis() - 1.0 / 3.0).abs() < 1e-10);
    }

    #[test]
    fn test_poisson_entropy() {
        let pois = Poisson::new(3.0).unwrap();
        assert!(pois.entropy() > 0.0);
    }

    #[test]
    fn test_poisson_fit() {
        let mut rng = Pcg64::seed_from_u64(42);
        let true_dist = Poisson::new(3.0).unwrap();
        let samples: Vec<f64> = (0..1000).map(|_| true_dist.sample(&mut rng)).collect();

        let fitted = Poisson::fit(&samples, &FitOptions::default()).unwrap();
        println!(
            "Poisson fit: lambda={}, true: lambda=3.0",
            fitted.distribution.lambda()
        );
        assert!((fitted.distribution.lambda() - 3.0).abs() < 0.1);
        assert!(fitted.converged);
    }

    #[test]
    fn test_poisson_edge_cases() {
        // Test small lambda
        let pois_small = Poisson::new(0.001).unwrap();
        assert!((pois_small.mean() - 0.001).abs() < 1e-10);
        assert!((pois_small.pdf(0.0) - 0.9990005).abs() < 1e-4);
        assert!((pois_small.pdf(1.0) - 0.000999).abs() < 1e-4);

        // Test large lambda
        let pois_large = Poisson::new(100.0).unwrap();
        assert!((pois_large.mean() - 100.0).abs() < 1e-10);
        assert!((pois_large.variance() - 100.0).abs() < 1e-10);
    }

    #[test]
    fn test_poisson_mgf_cf() {
        let pois = Poisson::new(3.0).unwrap();

        // MGF: exp(λ(e^t - 1))
        let mgf = pois.mgf(0.5).unwrap();
        assert!((mgf - (3.0 * (0.5_f64.exp() - 1.0)).exp()).abs() < 1e-10);

        // CF: exp(λ(e^{it} - 1))
        let cf = pois.cf(1.0);
        let expected =
            Complex::new(3.0, 0.0) * (Complex::new(0.0, 1.0).exp() - Complex::new(1.0, 0.0));
        assert!((cf - expected.exp()).norm() < 1e-10);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_poisson_serialization() {
        let pois = Poisson::new(3.0).unwrap();
        let json = serde_json::to_string(&pois).unwrap();
        let deserialized: Poisson = serde_json::from_str(&json).unwrap();
        assert!((deserialized.lambda() - 3.0).abs() < 1e-10);
    }

    #[test]
    fn test_negative_binomial_creation() {
        let nb = NegativeBinomial::new(5.0, 0.3).unwrap();
        assert_eq!(nb.r(), 5.0);
        assert_eq!(nb.p(), 0.3);
        assert!((nb.mean() - 5.0 * 0.7 / 0.3).abs() < 1e-10);
        assert!((nb.variance() - 5.0 * 0.7 / (0.3 * 0.3)).abs() < 1e-10);

        // Test invalid parameters
        assert!(NegativeBinomial::new(-1.0, 0.5).is_err());
        assert!(NegativeBinomial::new(5.0, -0.1).is_err());
        assert!(NegativeBinomial::new(5.0, 1.1).is_err());
        assert!(NegativeBinomial::new(f64::NAN, 0.5).is_err());
        assert!(NegativeBinomial::new(5.0, f64::NAN).is_err());
    }

    #[test]
    fn test_negative_binomial_pmf_cdf() {
        let nb = NegativeBinomial::new(5.0, 0.3).unwrap();

        // PMF
        let pmf_0 = nb.pdf(0.0);
        assert!(pmf_0 > 0.0 && pmf_0 < 1.0);
        assert_eq!(nb.pdf(-1.0), 0.0);
        assert_eq!(nb.pdf(1.5), 0.0);

        // CDF
        assert!((nb.cdf(0.0) - pmf_0).abs() < 1e-10);
        assert!((nb.cdf(100.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_negative_binomial_quantile() {
        let nb = NegativeBinomial::new(5.0, 0.3).unwrap();

        assert!((nb.quantile(0.0).unwrap() - 0.0).abs() < 1e-10);
        assert!(nb.quantile(1.0).unwrap().is_infinite());
        let q = nb.quantile(0.5).unwrap();
        assert!(q.fract() == 0.0);
        assert!(q >= 0.0);
        assert!(nb.quantile(-0.1).is_err());
        assert!(nb.quantile(1.1).is_err());
    }

    #[test]
    fn test_negative_binomial_sampling() {
        let nb = NegativeBinomial::new(5.0, 0.3).unwrap();
        let mut rng = Pcg64::seed_from_u64(42);

        let samples: Vec<f64> = (0..1000).map(|_| nb.sample(&mut rng)).collect();
        assert_eq!(samples.len(), 1000);

        // All samples should be non-negative integers
        for &s in &samples {
            assert!(s >= 0.0 && s.fract() == 0.0);
        }

        // Check sample mean is close to true mean (5.0 * 0.7 / 0.3 ≈ 11.67)
        let sample_mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((sample_mean - 5.0 * 0.7 / 0.3).abs() < 1.0);

        // Check sample variance is close to true variance (5.0 * 0.7 / 0.09 ≈ 38.89)
        let sample_var = samples
            .iter()
            .map(|x| (x - sample_mean).powi(2))
            .sum::<f64>()
            / samples.len() as f64;
        assert!((sample_var - 5.0 * 0.7 / (0.3 * 0.3)).abs() < 5.0);
    }

    #[test]
    fn test_negative_binomial_moments() {
        let nb = NegativeBinomial::new(5.0, 0.3).unwrap();
        let r = 5.0;
        let p = 0.3;
        assert!((nb.mean() - r * (1.0 - p) / p).abs() < 1e-10);
        assert!((nb.variance() - r * (1.0 - p) / (p * p)).abs() < 1e-10);
        assert!((nb.skewness() - (2.0 - p) / (r * (1.0 - p)).sqrt()).abs() < 1e-10);
        assert!((nb.kurtosis() - (6.0 + p * p / (1.0 - p)) / r).abs() < 1e-10);
    }

    #[test]
    fn test_negative_binomial_entropy() {
        let nb = NegativeBinomial::new(5.0, 0.3).unwrap();
        assert!(nb.entropy().is_finite());
    }

    #[test]
    fn test_negative_binomial_fit() {
        let mut rng = Pcg64::seed_from_u64(42);
        let true_dist = NegativeBinomial::new(5.0, 0.3).unwrap();
        let samples: Vec<f64> = (0..1000).map(|_| true_dist.sample(&mut rng)).collect();

        let fitted = NegativeBinomial::fit(&samples, &FitOptions::default()).unwrap();
        println!(
            "NegativeBinomial fit: r={}, p={}, true: r=5.0, p=0.3",
            fitted.distribution.r(),
            fitted.distribution.p()
        );
        assert!((fitted.distribution.p() - 0.3).abs() < 0.1);
        assert!((fitted.distribution.r() - 5.0).abs() < 2.0);
        assert!(fitted.converged);
    }

    #[test]
    fn test_negative_binomial_edge_cases() {
        // Test p = 1 (degenerate at 0)
        let nb_p1 = NegativeBinomial::new(5.0, 1.0).unwrap();
        assert_eq!(nb_p1.pdf(0.0), 1.0);
        assert_eq!(nb_p1.pdf(1.0), 0.0);
        assert_eq!(nb_p1.cdf(0.0), 1.0);
        assert!((nb_p1.quantile(0.5).unwrap() - 0.0).abs() < 1e-10);
        assert_eq!(nb_p1.mean(), 0.0);
        assert_eq!(nb_p1.variance(), 0.0);

        // Test small p (heavy tail but finite mean)
        let nb_small_p = NegativeBinomial::new(2.0, 0.001).unwrap();
        // mean = r * (1-p) / p = 2 * 0.999 / 0.001 = 1998
        assert!((nb_small_p.mean() - 1998.0).abs() < 1.0);
        // variance = r * (1-p) / p^2 = 2 * 0.999 / 1e-6 = 1.998e6
        assert!((nb_small_p.variance() - 1_998_000.0).abs() < 1000.0);

        // Test r -> 0 (mean and variance go to 0)
        let nb_r0 = NegativeBinomial::new(1e-10, 0.5).unwrap();
        assert!(nb_r0.mean().is_finite());
        assert!(nb_r0.variance().is_finite());
    }

    #[test]
    fn test_negative_binomial_mgf_cf() {
        let nb = NegativeBinomial::new(5.0, 0.3).unwrap();

        // MGF: (p / (1 - (1-p)e^t))^r for t < -ln(1-p)
        let mgf = nb.mgf(-1.0).unwrap(); // t < -ln(0.7) ≈ 0.357
        let expected = (0.3 / (1.0 - 0.7 * (-1.0_f64).exp())).powf(5.0);
        assert!((mgf - expected).abs() < 1e-6);

        // MGF should be None for t >= -ln(1-p)
        assert!(nb.mgf(1.0).is_none());

        // CF: (p / (1 - (1-p)e^{it}))^r
        let cf = nb.cf(1.0);
        let eit = Complex::new(0.0, 1.0).exp();
        let expected = (Complex::new(0.3, 0.0)
            / (Complex::new(1.0, 0.0) - Complex::new(0.7, 0.0) * eit))
            .powf(5.0);
        assert!((cf - expected).norm() < 1e-6);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_negative_binomial_serialization() {
        let nb = NegativeBinomial::new(5.0, 0.3).unwrap();
        let json = serde_json::to_string(&nb).unwrap();
        let deserialized: NegativeBinomial = serde_json::from_str(&json).unwrap();
        assert!((deserialized.r() - 5.0).abs() < 1e-10);
        assert!((deserialized.p() - 0.3).abs() < 1e-10);
    }
}

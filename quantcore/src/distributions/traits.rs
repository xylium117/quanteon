//! Core traits for probability distributions.
//!
//! This module defines the fundamental traits that all distributions implement,
//! providing a unified interface for probability functions, sampling, moments,
//! and parameter estimation.

use crate::distributions::errors::{
    DistributionError, DistributionResult, FitError, ParameterError,
};
use crate::rng::Rng;
use core::fmt::Debug;
use num_complex::Complex;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Category of a distribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum DistributionCategory {
    /// Continuous distribution (probability density function).
    Continuous,
    /// Discrete distribution (probability mass function).
    Discrete,
    /// Mixed/composite distribution.
    Composite,
}

/// The support (domain) of a distribution.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
pub enum Support {
    /// Support is the entire real line (-∞, ∞).
    Real,
    /// Support is positive real numbers (0, ∞).
    Positive,
    /// Support is non-negative real numbers [0, ∞).
    NonNegative,
    /// Support is a bounded interval [a, b].
    Bounded {
        /// Lower bound (inclusive)
        min: f64,
        /// Upper bound (inclusive)
        max: f64,
    },
    /// Support is a bounded interval (a, b).
    BoundedOpen {
        /// Lower bound (exclusive)
        min: f64,
        /// Upper bound (exclusive)
        max: f64,
    },
    /// Support is the interval [0, 1].
    UnitInterval,
    /// Support is the interval (0, 1).
    UnitIntervalOpen,
    /// Support is integers {0, 1, ..., n}.
    Integers {
        /// Maximum integer value (inclusive)
        max: u64,
    },
    /// Support is non-negative integers {0, 1, 2, ...}.
    NonNegativeIntegers,
    /// Support is positive integers {1, 2, 3, ...}.
    PositiveIntegers,
    /// Custom/other support.
    Other,
}

impl Support {
    /// Check if a value is within this support.
    pub fn contains(&self, x: f64) -> bool {
        match self {
            Support::Real => x.is_finite(),
            Support::Positive => x > 0.0 && x.is_finite(),
            Support::NonNegative => x >= 0.0 && x.is_finite(),
            Support::Bounded { min, max } => x >= *min && x <= *max && x.is_finite(),
            Support::BoundedOpen { min, max } => x > *min && x < *max && x.is_finite(),
            Support::UnitInterval => (0.0..=1.0).contains(&x),
            Support::UnitIntervalOpen => (0.0 < x) && (x < 1.0),
            Support::Integers { max } => x >= 0.0 && x <= *max as f64 && x.fract() == 0.0,
            Support::NonNegativeIntegers => x >= 0.0 && x.fract() == 0.0,
            Support::PositiveIntegers => x >= 1.0 && x.fract() == 0.0,
            Support::Other => true,
        }
    }
}

/// Options for maximum likelihood estimation.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FitOptions {
    /// Maximum number of iterations for iterative algorithms.
    pub max_iterations: usize,
    /// Convergence tolerance for parameter changes.
    pub tolerance: f64,
    /// Initial parameter guess (None for automatic).
    #[cfg_attr(feature = "serde", serde(default))]
    pub initial_guess: Option<Vec<f64>>,
    /// Whether to compute standard errors.
    #[cfg_attr(feature = "serde", serde(default))]
    pub compute_se: bool,
}

impl Default for FitOptions {
    fn default() -> Self {
        Self {
            max_iterations: 1000,
            tolerance: 1e-8,
            initial_guess: None,
            compute_se: false,
        }
    }
}

/// Result of a fitting operation.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FitResult<D> {
    /// The fitted distribution.
    pub distribution: D,
    /// Standard errors of parameter estimates (if requested).
    #[cfg_attr(feature = "serde", serde(default))]
    pub standard_errors: Option<Vec<f64>>,
    /// Log-likelihood at the optimum.
    pub log_likelihood: f64,
    /// Number of iterations used.
    pub iterations: usize,
    /// Whether convergence was achieved.
    pub converged: bool,
}

/// Core trait for all probability distributions.
///
/// This trait provides a unified interface for evaluating probability functions,
/// sampling, computing moments, and fitting parameters from data.
///
/// This trait is dyn-compatible (can be used as `Box<dyn Distribution>`).
pub trait Distribution: Debug + Send + Sync + 'static {
    /// The type of parameters for this distribution.
    type Params: Debug + Send + Sync;

    /// Get the name of this distribution.
    fn name(&self) -> &'static str;

    /// Get the category of this distribution.
    fn category(&self) -> DistributionCategory;

    /// Get the support (domain) of this distribution.
    fn support(&self) -> Support;

    /// Get the parameters of this distribution.
    fn params(&self) -> &Self::Params;

    /// Probability density function (continuous) or probability mass function (discrete).
    ///
    /// For continuous distributions, this returns the PDF value.
    /// For discrete distributions, this returns the PMF value (probability at exactly x).
    fn pdf(&self, x: f64) -> f64;

    /// Log probability density/mass function.
    ///
    /// Returns ln(pdf(x)). This is more numerically stable than `pdf(x).ln()`
    /// for very small probabilities.
    fn log_pdf(&self, x: f64) -> f64 {
        self.pdf(x).ln()
    }

    /// Cumulative distribution function.
    ///
    /// Returns P(X ≤ x) for continuous distributions,
    /// or P(X ≤ x) for discrete distributions.
    fn cdf(&self, x: f64) -> f64;

    /// Complementary cumulative distribution function (survival function).
    ///
    /// Returns P(X > x) = 1 - cdf(x).
    /// This is more numerically stable than `1.0 - cdf(x)` for x in the upper tail.
    fn sf(&self, x: f64) -> f64 {
        1.0 - self.cdf(x)
    }

    /// Log survival function.
    ///
    /// Returns ln(sf(x)) = ln(1 - cdf(x)).
    fn log_sf(&self, x: f64) -> f64 {
        self.sf(x).ln()
    }

    /// Quantile function (inverse CDF / percent point function).
    ///
    /// Returns the smallest x such that P(X ≤ x) ≥ p.
    /// For continuous distributions, this satisfies cdf(quantile(p)) = p.
    ///
    /// # Errors
    /// Returns `DistributionError::InvalidInput` if p is not in [0, 1].
    fn quantile(&self, p: f64) -> DistributionResult<f64>;

    /// Sample a single random variate from this distribution.
    fn sample<R: Rng>(&self, rng: &mut R) -> f64;

    /// Sample multiple random variates.
    fn sample_n<R: Rng>(&self, rng: &mut R, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.sample(rng)).collect()
    }

    /// Mean (expected value) of the distribution.
    fn mean(&self) -> f64;

    /// Variance of the distribution.
    fn variance(&self) -> f64;

    /// Standard deviation of the distribution.
    fn std_dev(&self) -> f64 {
        self.variance().sqrt()
    }

    /// Skewness of the distribution (third standardized moment).
    fn skewness(&self) -> f64;

    /// Excess kurtosis of the distribution (fourth standardized moment - 3).
    fn kurtosis(&self) -> f64;

    /// Entropy of the distribution.
    ///
    /// For continuous: -∫ p(x) ln p(x) dx
    /// For discrete: -∑ p(x) ln p(x)
    fn entropy(&self) -> f64;

    /// Moment generating function (if it exists).
    ///
    /// M(t) = E[exp(tX)]
    /// Returns None if the MGF does not exist for the given t.
    fn mgf(&self, _t: f64) -> Option<f64> {
        None
    }

    /// Characteristic function.
    ///
    /// φ(t) = E[exp(itX)]
    fn cf(&self, _t: f64) -> Complex<f64> {
        Complex::new(0.0, 0.0)
    }

    /// Fit distribution parameters to data using maximum likelihood estimation.
    ///
    /// Returns a `FitResult` containing the fitted distribution and diagnostics.
    fn fit(data: &[f64], options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized;

    /// Compute the log-likelihood of the data under this distribution.
    fn log_likelihood(&self, data: &[f64]) -> f64 {
        data.iter().map(|&x| self.log_pdf(x)).sum()
    }

    /// Compute the Akaike Information Criterion (AIC).
    ///
    /// AIC = 2k - 2ln(L) where k is the number of parameters and L is the likelihood.
    fn aic(&self, data: &[f64]) -> f64 {
        let k = self.params_count() as f64;
        let ll = self.log_likelihood(data);
        2.0 * k - 2.0 * ll
    }

    /// Compute the Bayesian Information Criterion (BIC).
    ///
    /// BIC = k*ln(n) - 2ln(L) where n is the sample size.
    fn bic(&self, data: &[f64]) -> f64 {
        let k = self.params_count() as f64;
        let n = data.len() as f64;
        let ll = self.log_likelihood(data);
        k * n.ln() - 2.0 * ll
    }

    /// Number of free parameters in this distribution.
    fn params_count(&self) -> usize;

    /// Check if a value is within the distribution's support.
    fn contains(&self, x: f64) -> bool {
        self.support().contains(x)
    }
}

/// Trait for distributions with location-scale families.
pub trait LocationScale: Distribution {
    /// Location parameter (mean/median).
    fn location(&self) -> f64;

    /// Scale parameter (standard deviation/spread).
    fn scale(&self) -> f64;

    /// Create a new distribution with the given location and scale.
    fn with_location_scale(location: f64, scale: f64) -> Result<Self, ParameterError>
    where
        Self: Sized;
}

/// Trait for distributions that support method of moments estimation.
pub trait MethodOfMoments: Distribution {
    /// Estimate parameters using method of moments.
    fn fit_moments(data: &[f64]) -> Result<Self, FitError>
    where
        Self: Sized;
}

/// Trait for distributions that can be transformed.
pub trait Transform: Distribution {
    /// Shift the distribution by a constant.
    fn shift(self, shift: f64) -> Shifted<Self>
    where
        Self: Sized,
    {
        Shifted::new(self, shift)
    }

    /// Scale the distribution by a constant.
    fn scale_dist(self, scale: f64) -> Scaled<Self>
    where
        Self: Sized,
    {
        Scaled::new(self, scale)
    }

    /// Truncate the distribution to an interval.
    fn truncate(self, lower: f64, upper: f64) -> Truncated<Self>
    where
        Self: Sized,
    {
        Truncated::new(self, lower, upper)
    }
}

impl<D: Distribution> Transform for D {}

/// A distribution shifted by a constant.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Shifted<D> {
    inner: D,
    shift: f64,
}

impl<D: Distribution> Shifted<D> {
    /// Create a new shifted distribution.
    pub fn new(inner: D, shift: f64) -> Self {
        Self { inner, shift }
    }

    /// Get the shift amount.
    pub fn shift(&self) -> f64 {
        self.shift
    }

    /// Get the inner distribution.
    pub fn inner(&self) -> &D {
        &self.inner
    }
}

impl<D: Distribution> Distribution for Shifted<D> {
    type Params = (D::Params, f64);

    fn name(&self) -> &'static str {
        "Shifted"
    }

    fn category(&self) -> DistributionCategory {
        self.inner.category()
    }

    fn support(&self) -> Support {
        shift_support(self.inner.support(), self.shift)
    }

    fn params(&self) -> &Self::Params {
        // We can't return a reference to a temporary tuple.
        // In practice, users should access shift() and inner().params() directly.
        unimplemented!("Use shift() and inner().params() to access parameters")
    }

    fn pdf(&self, x: f64) -> f64 {
        self.inner.pdf(x - self.shift)
    }

    fn log_pdf(&self, x: f64) -> f64 {
        self.inner.log_pdf(x - self.shift)
    }

    fn cdf(&self, x: f64) -> f64 {
        self.inner.cdf(x - self.shift)
    }

    fn sf(&self, x: f64) -> f64 {
        self.inner.sf(x - self.shift)
    }

    fn log_sf(&self, x: f64) -> f64 {
        self.inner.log_sf(x - self.shift)
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        self.inner.quantile(p).map(|q| q + self.shift)
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        self.inner.sample(rng) + self.shift
    }

    fn mean(&self) -> f64 {
        self.inner.mean() + self.shift
    }

    fn variance(&self) -> f64 {
        self.inner.variance()
    }

    fn skewness(&self) -> f64 {
        self.inner.skewness()
    }

    fn kurtosis(&self) -> f64 {
        self.inner.kurtosis()
    }

    fn entropy(&self) -> f64 {
        self.inner.entropy()
    }

    fn mgf(&self, t: f64) -> Option<f64> {
        self.inner.mgf(t).map(|m| m * (t * self.shift).exp())
    }

    fn cf(&self, t: f64) -> Complex<f64> {
        self.inner.cf(t) * Complex::new((t * self.shift).cos(), (t * self.shift).sin())
    }

    fn fit(_data: &[f64], _options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        // Fitting a shifted distribution requires knowing the shift value a priori.
        // This is not supported as a general operation.
        Err(FitError::NotSupported)
    }

    fn params_count(&self) -> usize {
        self.inner.params_count() + 1
    }
}

/// A distribution scaled by a constant.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Scaled<D> {
    inner: D,
    scale: f64,
}

impl<D: Distribution> Scaled<D> {
    /// Create a new scaled distribution.
    ///
    /// # Arguments
    /// * `inner` - The base distribution
    /// * `scale` - The scale factor. Must be non-zero.
    ///
    /// # Panics
    /// Panics if `scale == 0.0`. Use `ShiftedScaled` for combined operations.
    pub fn new(inner: D, scale: f64) -> Self {
        assert!(scale != 0.0, "Scale must be non-zero");
        Self { inner, scale }
    }

    /// Get the scale factor.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Get the inner distribution.
    pub fn inner(&self) -> &D {
        &self.inner
    }
}

impl<D: Distribution> Distribution for Scaled<D> {
    type Params = (D::Params, f64);

    fn name(&self) -> &'static str {
        "Scaled"
    }

    fn category(&self) -> DistributionCategory {
        self.inner.category()
    }

    fn support(&self) -> Support {
        scale_support(self.inner.support(), self.scale)
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Use scale() and inner().params() to access parameters")
    }

    fn pdf(&self, x: f64) -> f64 {
        if self.scale > 0.0 {
            self.inner.pdf(x / self.scale) / self.scale
        } else {
            self.inner.pdf(x / self.scale) / (-self.scale)
        }
    }

    fn log_pdf(&self, x: f64) -> f64 {
        if self.scale > 0.0 {
            self.inner.log_pdf(x / self.scale) - self.scale.ln()
        } else {
            self.inner.log_pdf(x / self.scale) - (-self.scale).ln()
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        if self.scale > 0.0 {
            self.inner.cdf(x / self.scale)
        } else {
            1.0 - self.inner.cdf(x / self.scale)
        }
    }

    fn sf(&self, x: f64) -> f64 {
        if self.scale > 0.0 {
            self.inner.sf(x / self.scale)
        } else {
            self.inner.cdf(x / self.scale)
        }
    }

    fn log_sf(&self, x: f64) -> f64 {
        if self.scale > 0.0 {
            self.inner.log_sf(x / self.scale)
        } else {
            self.inner.cdf(x / self.scale).ln()
        }
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        self.inner.quantile(p).map(|q| q * self.scale)
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        self.inner.sample(rng) * self.scale
    }

    fn mean(&self) -> f64 {
        self.inner.mean() * self.scale
    }

    fn variance(&self) -> f64 {
        self.inner.variance() * self.scale * self.scale
    }

    fn skewness(&self) -> f64 {
        if self.scale > 0.0 {
            self.inner.skewness()
        } else {
            -self.inner.skewness()
        }
    }

    fn kurtosis(&self) -> f64 {
        self.inner.kurtosis()
    }

    fn entropy(&self) -> f64 {
        self.inner.entropy() + self.scale.abs().ln()
    }

    fn mgf(&self, t: f64) -> Option<f64> {
        self.inner.mgf(t * self.scale)
    }

    fn cf(&self, t: f64) -> Complex<f64> {
        self.inner.cf(t * self.scale)
    }

    fn fit(_data: &[f64], _options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        Err(FitError::NotSupported)
    }

    fn params_count(&self) -> usize {
        self.inner.params_count() + 1
    }
}

/// A distribution with both location shift and scale transformation.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ShiftedScaled<D> {
    inner: D,
    shift: f64,
    scale: f64,
}

impl<D: Distribution> ShiftedScaled<D> {
    /// Create a new shifted and scaled distribution.
    ///
    /// Transforms X ~ inner to Y = scale * X + shift.
    ///
    /// # Arguments
    /// * `inner` - The base distribution
    /// * `shift` - The location shift
    /// * `scale` - The scale factor. Must be non-zero.
    ///
    /// # Panics
    /// Panics if `scale == 0.0`.
    pub fn new(inner: D, shift: f64, scale: f64) -> Self {
        assert!(scale != 0.0, "Scale must be non-zero");
        Self {
            inner,
            shift,
            scale,
        }
    }

    /// Get the location shift.
    pub fn shift(&self) -> f64 {
        self.shift
    }

    /// Get the scale factor.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Get the inner distribution.
    pub fn inner(&self) -> &D {
        &self.inner
    }
}

impl<D: Distribution> Distribution for ShiftedScaled<D> {
    type Params = (D::Params, f64, f64);

    fn name(&self) -> &'static str {
        "ShiftedScaled"
    }

    fn category(&self) -> DistributionCategory {
        self.inner.category()
    }

    fn support(&self) -> Support {
        let shifted = shift_support(self.inner.support(), self.shift);
        scale_support(shifted, self.scale)
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Use shift(), scale(), and inner().params() to access parameters")
    }

    fn pdf(&self, x: f64) -> f64 {
        let scaled_x = (x - self.shift) / self.scale;
        if self.scale > 0.0 {
            self.inner.pdf(scaled_x) / self.scale
        } else {
            self.inner.pdf(scaled_x) / (-self.scale)
        }
    }

    fn log_pdf(&self, x: f64) -> f64 {
        let scaled_x = (x - self.shift) / self.scale;
        if self.scale > 0.0 {
            self.inner.log_pdf(scaled_x) - self.scale.ln()
        } else {
            self.inner.log_pdf(scaled_x) - (-self.scale).ln()
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        let scaled_x = (x - self.shift) / self.scale;
        if self.scale > 0.0 {
            self.inner.cdf(scaled_x)
        } else {
            1.0 - self.inner.cdf(scaled_x)
        }
    }

    fn sf(&self, x: f64) -> f64 {
        let scaled_x = (x - self.shift) / self.scale;
        if self.scale > 0.0 {
            self.inner.sf(scaled_x)
        } else {
            self.inner.cdf(scaled_x)
        }
    }

    fn log_sf(&self, x: f64) -> f64 {
        let scaled_x = (x - self.shift) / self.scale;
        if self.scale > 0.0 {
            self.inner.log_sf(scaled_x)
        } else {
            self.inner.cdf(scaled_x).ln()
        }
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        self.inner.quantile(p).map(|q| self.scale * q + self.shift)
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        self.inner.sample(rng) * self.scale + self.shift
    }

    fn mean(&self) -> f64 {
        self.inner.mean() * self.scale + self.shift
    }

    fn variance(&self) -> f64 {
        self.inner.variance() * self.scale * self.scale
    }

    fn skewness(&self) -> f64 {
        if self.scale > 0.0 {
            self.inner.skewness()
        } else {
            -self.inner.skewness()
        }
    }

    fn kurtosis(&self) -> f64 {
        self.inner.kurtosis()
    }

    fn entropy(&self) -> f64 {
        self.inner.entropy() + self.scale.abs().ln()
    }

    fn mgf(&self, t: f64) -> Option<f64> {
        self.inner
            .mgf(t * self.scale)
            .map(|m| m * (t * self.shift).exp())
    }

    fn cf(&self, t: f64) -> Complex<f64> {
        self.inner.cf(t * self.scale) * Complex::new((t * self.shift).cos(), (t * self.shift).sin())
    }

    fn fit(_data: &[f64], _options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        Err(FitError::NotSupported)
    }

    fn params_count(&self) -> usize {
        self.inner.params_count() + 2
    }
}

/// Shift a support by a constant.
fn shift_support(support: Support, shift: f64) -> Support {
    match support {
        Support::Real => Support::Real,
        Support::Positive => {
            if shift >= 0.0 {
                Support::Positive
            } else {
                Support::Bounded {
                    min: shift,
                    max: f64::INFINITY,
                }
            }
        }
        Support::NonNegative => Support::Bounded {
            min: shift,
            max: f64::INFINITY,
        },
        Support::Bounded { min, max } => Support::Bounded {
            min: min + shift,
            max: max + shift,
        },
        Support::BoundedOpen { min, max } => Support::BoundedOpen {
            min: min + shift,
            max: max + shift,
        },
        Support::UnitInterval => Support::Bounded {
            min: shift,
            max: 1.0 + shift,
        },
        Support::UnitIntervalOpen => Support::BoundedOpen {
            min: shift,
            max: 1.0 + shift,
        },
        Support::Integers { max } => Support::Bounded {
            min: shift,
            max: max as f64 + shift,
        },
        Support::NonNegativeIntegers => Support::Bounded {
            min: shift,
            max: f64::INFINITY,
        },
        Support::PositiveIntegers => Support::Bounded {
            min: 1.0 + shift,
            max: f64::INFINITY,
        },
        Support::Other => Support::Other,
    }
}

/// Scale a support by a constant.
fn scale_support(support: Support, scale: f64) -> Support {
    if scale == 0.0 {
        return Support::Other; // Degenerate
    }
    let abs_scale = scale.abs();
    let flip = scale < 0.0;
    match support {
        Support::Real => Support::Real,
        Support::Positive => {
            if flip {
                Support::Bounded {
                    min: f64::NEG_INFINITY,
                    max: 0.0,
                }
            } else {
                Support::Positive
            }
        }
        Support::NonNegative => {
            if flip {
                Support::Bounded {
                    min: f64::NEG_INFINITY,
                    max: 0.0,
                }
            } else {
                Support::NonNegative
            }
        }
        Support::Bounded { min, max } => {
            let (new_min, new_max) = if flip {
                (-max * abs_scale, -min * abs_scale)
            } else {
                (min * abs_scale, max * abs_scale)
            };
            Support::Bounded {
                min: new_min,
                max: new_max,
            }
        }
        Support::BoundedOpen { min, max } => {
            let (new_min, new_max) = if flip {
                (-max * abs_scale, -min * abs_scale)
            } else {
                (min * abs_scale, max * abs_scale)
            };
            Support::BoundedOpen {
                min: new_min,
                max: new_max,
            }
        }
        Support::UnitInterval => {
            let (new_min, new_max) = if flip {
                (-abs_scale, 0.0)
            } else {
                (0.0, abs_scale)
            };
            Support::Bounded {
                min: new_min,
                max: new_max,
            }
        }
        Support::UnitIntervalOpen => {
            let (new_min, new_max) = if flip {
                (-abs_scale, 0.0)
            } else {
                (0.0, abs_scale)
            };
            Support::BoundedOpen {
                min: new_min,
                max: new_max,
            }
        }
        Support::Integers { max } => Support::Integers {
            max: (max as f64 * abs_scale) as u64,
        },
        Support::NonNegativeIntegers => Support::NonNegativeIntegers,
        Support::PositiveIntegers => Support::PositiveIntegers,
        Support::Other => Support::Other,
    }
}

/// A distribution truncated to an interval.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Truncated<D> {
    inner: D,
    lower: f64,
    upper: f64,
}

impl<D: Distribution> Truncated<D> {
    /// Create a new truncated distribution.
    ///
    /// # Arguments
    /// * `inner` - The base distribution
    /// * `lower` - Lower truncation bound (inclusive)
    /// * `upper` - Upper truncation bound (inclusive)
    ///
    /// If `lower >= upper`, the distribution will have zero probability mass.
    /// Bounds must be finite.
    pub fn new(inner: D, lower: f64, upper: f64) -> Self {
        assert!(
            lower.is_finite() && upper.is_finite(),
            "Bounds must be finite"
        );
        Self {
            inner,
            lower,
            upper,
        }
    }

    /// Get the lower truncation bound.
    pub fn lower(&self) -> f64 {
        self.lower
    }

    /// Get the upper truncation bound.
    pub fn upper(&self) -> f64 {
        self.upper
    }

    /// Get the inner distribution.
    pub fn inner(&self) -> &D {
        &self.inner
    }

    /// Compute the normalization constant (probability mass in truncation interval).
    pub fn normalization(&self) -> f64 {
        self.inner.cdf(self.upper) - self.inner.cdf(self.lower)
    }

    /// Get the truncated mean using the formula: E[X | a <= X <= b].
    pub fn truncated_mean(&self) -> Option<f64> {
        // For continuous distributions, this requires integration.
        // We provide a numerical approximation using the quantile function.
        // This is a simplified implementation; more sophisticated approaches
        // would use the PDF directly when available.
        let norm = self.normalization();
        if norm <= 0.0 {
            return None;
        }

        // Numerical integration using quantile function (inverse transform method)
        // E[X | a <= X <= b] = (1/norm) * integral_a^b x * pdf(x) dx
        // Change of variable: x = quantile(u), dx = 1/pdf(quantile(u)) du
        // = (1/norm) * integral_{F(a)}^{F(b)} quantile(u) du
        let cdf_lower = self.inner.cdf(self.lower);
        let cdf_upper = self.inner.cdf(self.upper);

        // Use trapezoidal rule with 1000 points
        let n = 1000;
        let mut sum = 0.0;
        for i in 0..n {
            let u1 = cdf_lower + (i as f64) * (cdf_upper - cdf_lower) / (n as f64);
            let u2 = cdf_lower + ((i + 1) as f64) * (cdf_upper - cdf_lower) / (n as f64);
            let q1 = self.inner.quantile(u1).ok()?;
            let q2 = self.inner.quantile(u2).ok()?;
            sum += (q1 + q2) * 0.5 * ((u2 - u1) / norm);
        }
        Some(sum)
    }

    /// Get the truncated variance using the formula: Var[X | a <= X <= b].
    pub fn truncated_variance(&self) -> Option<f64> {
        let norm = self.normalization();
        if norm <= 0.0 {
            return None;
        }

        let mean = self.truncated_mean()?;

        // E[X^2 | a <= X <= b] = (1/norm) * integral_a^b x^2 * pdf(x) dx
        let cdf_lower = self.inner.cdf(self.lower);
        let cdf_upper = self.inner.cdf(self.upper);

        let n = 1000;
        let mut sum = 0.0;
        for i in 0..n {
            let u1 = cdf_lower + (i as f64) * (cdf_upper - cdf_lower) / (n as f64);
            let u2 = cdf_lower + ((i + 1) as f64) * (cdf_upper - cdf_lower) / (n as f64);
            let q1 = self.inner.quantile(u1).ok()?;
            let q2 = self.inner.quantile(u2).ok()?;
            sum += (q1 * q1 + q2 * q2) * 0.5 * ((u2 - u1) / norm);
        }
        Some(sum - mean * mean)
    }
}

impl<D: Distribution> Distribution for Truncated<D> {
    type Params = (D::Params, f64, f64);

    fn name(&self) -> &'static str {
        "Truncated"
    }

    fn category(&self) -> DistributionCategory {
        self.inner.category()
    }

    fn support(&self) -> Support {
        Support::Bounded {
            min: self.lower,
            max: self.upper,
        }
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Truncated params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        if x < self.lower || x > self.upper {
            0.0
        } else {
            let cdf_lower = self.inner.cdf(self.lower);
            let cdf_upper = self.inner.cdf(self.upper);
            let denom = cdf_upper - cdf_lower;
            if denom <= 0.0 {
                0.0
            } else {
                self.inner.pdf(x) / denom
            }
        }
    }

    fn log_pdf(&self, x: f64) -> f64 {
        if x < self.lower || x > self.upper {
            f64::NEG_INFINITY
        } else {
            let cdf_lower = self.inner.cdf(self.lower);
            let cdf_upper = self.inner.cdf(self.upper);
            let denom = cdf_upper - cdf_lower;
            if denom <= 0.0 {
                f64::NEG_INFINITY
            } else {
                self.inner.log_pdf(x) - denom.ln()
            }
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        if x <= self.lower {
            0.0
        } else if x >= self.upper {
            1.0
        } else {
            let cdf_lower = self.inner.cdf(self.lower);
            let cdf_upper = self.inner.cdf(self.upper);
            let denom = cdf_upper - cdf_lower;
            if denom <= 0.0 {
                0.0
            } else {
                (self.inner.cdf(x) - cdf_lower) / denom
            }
        }
    }

    fn sf(&self, x: f64) -> f64 {
        if x <= self.lower {
            1.0
        } else if x >= self.upper {
            0.0
        } else {
            let cdf_lower = self.inner.cdf(self.lower);
            let cdf_upper = self.inner.cdf(self.upper);
            let denom = cdf_upper - cdf_lower;
            if denom <= 0.0 {
                1.0
            } else {
                (self.inner.sf(x) + cdf_lower) / denom
            }
        }
    }

    fn log_sf(&self, x: f64) -> f64 {
        self.sf(x).ln()
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        if p == 0.0 {
            return Ok(self.lower);
        }
        if p == 1.0 {
            return Ok(self.upper);
        }
        let cdf_lower = self.inner.cdf(self.lower);
        let cdf_upper = self.inner.cdf(self.upper);
        let denom = cdf_upper - cdf_lower;
        if denom <= 0.0 {
            return Err(DistributionError::NumericalError {
                message: "truncated distribution has zero probability mass".to_string(),
            });
        }
        let target = cdf_lower + p * denom;
        self.inner.quantile(target)
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Use inverse transform sampling for better efficiency
        let cdf_lower = self.inner.cdf(self.lower);
        let cdf_upper = self.inner.cdf(self.upper);
        let denom = cdf_upper - cdf_lower;

        if denom <= 0.0 {
            // Degenerate case - fall back to rejection sampling
            loop {
                let x = self.inner.sample(rng);
                if x >= self.lower && x <= self.upper {
                    return x;
                }
            }
        }

        // Inverse transform: sample u ~ Uniform(0,1), then x = quantile(cdf_lower + u * denom)
        let u: f64 = rng.next_f64();
        let target = cdf_lower + u * denom;
        self.inner.quantile(target).unwrap_or_else(|_| {
            // Fallback if quantile fails
            loop {
                let x = self.inner.sample(rng);
                if x >= self.lower && x <= self.upper {
                    return x;
                }
            }
        })
    }

    fn mean(&self) -> f64 {
        // Use numerically computed truncated mean, fallback to clamped mean
        self.truncated_mean()
            .unwrap_or_else(|| self.inner.mean().clamp(self.lower, self.upper))
    }

    fn variance(&self) -> f64 {
        // Use numerically computed truncated variance, fallback to original variance
        self.truncated_variance()
            .unwrap_or_else(|| self.inner.variance())
    }

    fn skewness(&self) -> f64 {
        // Skewness is not trivially computable for truncated distributions
        // Return NaN to indicate not available
        f64::NAN
    }

    fn kurtosis(&self) -> f64 {
        // Kurtosis is not trivially computable for truncated distributions
        f64::NAN
    }

    fn entropy(&self) -> f64 {
        // H = -E[log p_truncated(X)] = -E[log p_inner(X) - log norm]
        // = H_inner - log norm (for X in support)
        // But we need E under truncated distribution
        let norm = self.normalization();
        if norm <= 0.0 {
            return f64::NAN;
        }
        // Approximate: E[log p_inner(X)] under truncated dist ≈ H_inner - (cdf_upper - cdf_lower) * log norm
        // This is a rough approximation
        self.inner.entropy() - norm.ln()
    }

    fn fit(_data: &[f64], _options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        // Fitting truncated distributions requires knowing the bounds a priori
        // This is not supported as a general operation
        Err(FitError::NotSupported)
    }

    fn params_count(&self) -> usize {
        self.inner.params_count() + 2
    }
}

/// A finite mixture distribution.
///
/// A mixture distribution combines multiple component distributions with
/// corresponding weights that sum to 1.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Mixture<D> {
    components: Vec<D>,
    weights: Vec<f64>,
}

impl<D: Distribution> Mixture<D> {
    /// Create a new mixture distribution.
    ///
    /// # Arguments
    /// * `components` - The component distributions
    /// * `weights` - The mixture weights (must be non-negative and sum to 1)
    ///
    /// # Errors
    /// Returns `DistributionError::InvalidInput` if weights are invalid.
    pub fn new(components: Vec<D>, weights: Vec<f64>) -> DistributionResult<Self> {
        if components.is_empty() {
            return Err(DistributionError::InvalidInput {
                message: "Mixture must have at least one component".to_string(),
            });
        }
        if components.len() != weights.len() {
            return Err(DistributionError::InvalidInput {
                message: "Number of components must equal number of weights".to_string(),
            });
        }

        let sum: f64 = weights.iter().sum();
        if (sum - 1.0).abs() > 1e-10 {
            return Err(DistributionError::InvalidInput {
                message: format!("Weights must sum to 1, got {}", sum),
            });
        }

        if weights.iter().any(|&w| w < 0.0 || !w.is_finite()) {
            return Err(DistributionError::InvalidInput {
                message: "All weights must be non-negative and finite".to_string(),
            });
        }

        Ok(Self {
            components,
            weights,
        })
    }

    /// Create a new mixture distribution, normalizing weights.
    ///
    /// This is a convenience method that automatically normalizes the weights
    /// to sum to 1.
    pub fn new_normalized(components: Vec<D>, weights: Vec<f64>) -> DistributionResult<Self> {
        let sum: f64 = weights.iter().sum();
        if sum <= 0.0 || !sum.is_finite() {
            return Err(DistributionError::InvalidInput {
                message: "Weights must sum to a positive finite value".to_string(),
            });
        }
        let normalized: Vec<f64> = weights.into_iter().map(|w| w / sum).collect();
        Self::new(components, normalized)
    }

    /// Get the component distributions.
    pub fn components(&self) -> &[D] {
        &self.components
    }

    /// Get the mixture weights.
    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// Get the number of components.
    pub fn n_components(&self) -> usize {
        self.components.len()
    }

    /// Compute the log-sum-exp of weighted log-pdfs for numerical stability.
    fn log_sum_exp_weighted(&self, log_values: &[f64]) -> f64 {
        let max_log = log_values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if max_log.is_infinite() {
            return f64::NEG_INFINITY;
        }
        let mut sum = 0.0;
        for (log_val, &weight) in log_values.iter().zip(self.weights.iter()) {
            if weight > 0.0 && log_val.is_finite() {
                sum += weight * (log_val - max_log).exp();
            }
        }
        max_log + sum.ln()
    }
}

impl<D: Distribution> Distribution for Mixture<D> {
    type Params = (Vec<D::Params>, Vec<f64>);

    fn name(&self) -> &'static str {
        "Mixture"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Composite
    }

    fn support(&self) -> Support {
        // The support of a mixture is the union of component supports.
        // For simplicity, we return the most general support that covers all.
        // A more precise implementation would track union of intervals.
        let mut all_real = false;
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;

        for comp in &self.components {
            match comp.support() {
                Support::Real => {
                    all_real = true;
                }
                Support::Bounded {
                    min: c_min,
                    max: c_max,
                } => {
                    min = min.min(c_min);
                    max = max.max(c_max);
                }
                Support::BoundedOpen {
                    min: c_min,
                    max: c_max,
                } => {
                    min = min.min(c_min);
                    max = max.max(c_max);
                }
                Support::Positive => {
                    min = min.min(0.0);
                    max = max.max(f64::INFINITY);
                }
                Support::NonNegative => {
                    min = min.min(0.0);
                    max = max.max(f64::INFINITY);
                }
                Support::UnitInterval => {
                    min = min.min(0.0);
                    max = max.max(1.0);
                }
                Support::UnitIntervalOpen => {
                    min = min.min(0.0);
                    max = max.max(1.0);
                }
                Support::Integers { max: c_max } => {
                    min = min.min(0.0);
                    max = max.max(c_max as f64);
                }
                Support::NonNegativeIntegers => {
                    min = min.min(0.0);
                    max = max.max(f64::INFINITY);
                }
                Support::PositiveIntegers => {
                    min = min.min(1.0);
                    max = max.max(f64::INFINITY);
                }
                Support::Other => {
                    return Support::Other;
                }
            }
        }

        if all_real {
            Support::Real
        } else if min.is_finite() && max.is_finite() {
            Support::Bounded { min, max }
        } else if min <= 0.0 && max.is_infinite() {
            Support::Real
        } else if min >= 0.0 && max.is_infinite() {
            Support::NonNegative
        } else {
            Support::Other
        }
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Mixture params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        let mut result = 0.0;
        for (comp, &weight) in self.components.iter().zip(self.weights.iter()) {
            if weight > 0.0 {
                result += weight * comp.pdf(x);
            }
        }
        result
    }

    fn log_pdf(&self, x: f64) -> f64 {
        // Use log-sum-exp for numerical stability
        let log_values: Vec<f64> = self.components.iter().map(|c| c.log_pdf(x)).collect();
        self.log_sum_exp_weighted(&log_values)
    }

    fn cdf(&self, x: f64) -> f64 {
        let mut result = 0.0;
        for (comp, &weight) in self.components.iter().zip(self.weights.iter()) {
            if weight > 0.0 {
                result += weight * comp.cdf(x);
            }
        }
        result
    }

    fn sf(&self, x: f64) -> f64 {
        1.0 - self.cdf(x)
    }

    fn log_sf(&self, x: f64) -> f64 {
        self.sf(x).ln()
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        if p == 0.0 {
            // Return the minimum of all component quantiles at 0
            let mut min_q = f64::INFINITY;
            for comp in &self.components {
                if let Ok(q) = comp.quantile(0.0) {
                    min_q = min_q.min(q);
                }
            }
            return Ok(min_q);
        }
        if p == 1.0 {
            // Return the maximum of all component quantiles at 1
            let mut max_q = f64::NEG_INFINITY;
            for comp in &self.components {
                if let Ok(q) = comp.quantile(1.0) {
                    max_q = max_q.max(q);
                }
            }
            return Ok(max_q);
        }

        // Use bisection to find the quantile
        // We need bounds for the search
        let mut lower = f64::INFINITY;
        let mut upper = f64::NEG_INFINITY;
        for comp in &self.components {
            if let Ok(q) = comp.quantile(0.0) {
                lower = lower.min(q);
            }
            if let Ok(q) = comp.quantile(1.0) {
                upper = upper.max(q);
            }
        }

        if !lower.is_finite() || !upper.is_finite() {
            // Fallback: use a wide range based on component supports
            lower = -1e6;
            upper = 1e6;
        }

        // Bisection search
        for _ in 0..100 {
            let mid = (lower + upper) * 0.5;
            let cdf_mid = self.cdf(mid);
            if cdf_mid < p {
                lower = mid;
            } else {
                upper = mid;
            }
            if upper - lower < 1e-12 {
                break;
            }
        }

        Ok((lower + upper) * 0.5)
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Sample component using categorical distribution
        let u: f64 = rng.next_f64();
        let mut cumsum = 0.0;
        let mut selected_idx = 0;
        for (i, &weight) in self.weights.iter().enumerate() {
            cumsum += weight;
            if u <= cumsum {
                selected_idx = i;
                break;
            }
        }
        self.components[selected_idx].sample(rng)
    }

    fn mean(&self) -> f64 {
        let mut result = 0.0;
        for (comp, &weight) in self.components.iter().zip(self.weights.iter()) {
            result += weight * comp.mean();
        }
        result
    }

    fn variance(&self) -> f64 {
        // Law of total variance: Var(X) = E[Var(X|Z)] + Var(E[X|Z])
        let mut e_var = 0.0;
        let mut means = Vec::with_capacity(self.components.len());
        for (comp, &weight) in self.components.iter().zip(self.weights.iter()) {
            e_var += weight * comp.variance();
            means.push(comp.mean());
        }

        // Variance of conditional means
        let mean = self.mean();
        let mut var_means = 0.0;
        for (m, &weight) in means.iter().zip(self.weights.iter()) {
            var_means += weight * (m - mean).powi(2);
        }

        e_var + var_means
    }

    fn skewness(&self) -> f64 {
        // Skewness for mixtures is complex; return NaN to indicate not available
        f64::NAN
    }

    fn kurtosis(&self) -> f64 {
        // Kurtosis for mixtures is complex; return NaN to indicate not available
        f64::NAN
    }

    fn entropy(&self) -> f64 {
        // Entropy of mixture: H = -∫ p(x) log p(x) dx
        // No closed form in general; use Monte Carlo approximation
        // For now, return NaN
        f64::NAN
    }

    fn fit(_data: &[f64], _options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        // Mixture fitting requires EM algorithm and known number of components
        // Not supported as a general operation
        Err(FitError::NotSupported)
    }

    fn params_count(&self) -> usize {
        let mut count = self.components.len() - 1; // weights (sum to 1)
        for comp in &self.components {
            count += comp.params_count();
        }
        count
    }
}

/// An empirical distribution constructed from observed data.
///
/// The empirical distribution assigns probability 1/n to each observed data point.
/// For continuous interpolation, linear interpolation between sorted points is used.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Empirical {
    data: Vec<f64>,
    sorted_data: Vec<f64>,
    use_interpolation: bool,
}

impl Empirical {
    /// Create a new empirical distribution from data.
    ///
    /// # Arguments
    /// * `data` - The observed data points (must be non-empty and finite)
    /// * `use_interpolation` - Whether to use linear interpolation between points
    ///
    /// # Errors
    /// Returns `DistributionError::InvalidInput` if data is invalid.
    pub fn new(data: Vec<f64>, use_interpolation: bool) -> DistributionResult<Self> {
        if data.is_empty() {
            return Err(DistributionError::InvalidInput {
                message: "Empirical distribution requires at least one data point".to_string(),
            });
        }

        if data.iter().any(|&x| !x.is_finite()) {
            return Err(DistributionError::InvalidInput {
                message: "All data points must be finite".to_string(),
            });
        }

        let mut sorted_data = data.clone();
        sorted_data.sort_by(|a, b| a.partial_cmp(b).unwrap());

        Ok(Self {
            data,
            sorted_data,
            use_interpolation,
        })
    }

    /// Create a new empirical distribution with interpolation enabled.
    pub fn with_interpolation(data: Vec<f64>) -> DistributionResult<Self> {
        Self::new(data, true)
    }

    /// Create a new empirical distribution without interpolation (step function).
    pub fn without_interpolation(data: Vec<f64>) -> DistributionResult<Self> {
        Self::new(data, false)
    }

    /// Get the raw data points.
    pub fn data(&self) -> &[f64] {
        &self.data
    }

    /// Get the sorted data points.
    pub fn sorted_data(&self) -> &[f64] {
        &self.sorted_data
    }

    /// Get the number of observations.
    pub fn n(&self) -> usize {
        self.data.len()
    }

    /// Get the minimum value.
    pub fn min(&self) -> f64 {
        self.sorted_data[0]
    }

    /// Get the maximum value.
    pub fn max(&self) -> f64 {
        self.sorted_data[self.n() - 1]
    }

    /// Compute the empirical CDF at x.
    fn empirical_cdf(&self, x: f64) -> f64 {
        if x < self.sorted_data[0] {
            return 0.0;
        }
        if x >= self.sorted_data[self.n() - 1] {
            return 1.0;
        }

        // Find the index of the largest value <= x
        let idx = self.sorted_data.partition_point(|&v| v <= x);

        if self.use_interpolation && idx > 0 && idx < self.n() {
            // Linear interpolation between (x_{idx-1}, idx/n) and (x_{idx}, (idx+1)/n)
            // Note: idx is 0-based count of elements <= x
            let x0 = self.sorted_data[idx - 1];
            let x1 = self.sorted_data[idx];
            let y0 = (idx - 1) as f64 / self.n() as f64 + 1.0 / self.n() as f64; // = idx/n
            let y1 = idx as f64 / self.n() as f64 + 1.0 / self.n() as f64; // = (idx+1)/n
            if x1 == x0 {
                return y0;
            }
            y0 + (y1 - y0) * (x - x0) / (x1 - x0)
        } else {
            // Step function: right-continuous ECDF
            idx as f64 / self.n() as f64
        }
    }

    /// Compute the empirical quantile at p.
    fn empirical_quantile(&self, p: f64) -> f64 {
        let n = self.n() as f64;
        if p <= 0.0 {
            return self.sorted_data[0];
        }
        if p >= 1.0 {
            return self.sorted_data[self.n() - 1];
        }

        if self.use_interpolation {
            // Inverse of piecewise linear CDF connecting (x_i, (i+1)/n) points (0-based)
            // CDF knots: (x_0, 1/n), (x_1, 2/n), ..., (x_{n-1}, 1)
            // For p in [0, 1/n]: quantile = x_0
            // For p in [i/n, (i+1)/n] with i >= 1: interpolate between x_{i-1} and x_i
            let i = (p * n).floor() as usize;

            if i == 0 {
                // p in [0, 1/n]: quantile = x_0
                return self.sorted_data[0];
            }
            if i >= self.n() {
                // p in [(n-1)/n, 1] when i = n-1, or p=1 handled above
                // For i = n-1: interpolate between x_{n-2} and x_{n-1}
                let x0 = self.sorted_data[self.n() - 2];
                let x1 = self.sorted_data[self.n() - 1];
                let p0 = (self.n() - 1) as f64 / n;
                let p1 = 1.0;
                if p1 == p0 {
                    return x0;
                }
                return x0 + (p - p0) * (x1 - x0) / (p1 - p0);
            }

            // p in [i/n, (i+1)/n] with 1 <= i <= n-2: interpolate between x_{i-1} and x_i
            let x0 = self.sorted_data[i - 1];
            let x1 = self.sorted_data[i];
            let p0 = i as f64 / n;
            let p1 = (i + 1) as f64 / n;

            if p1 == p0 {
                return x0;
            }

            x0 + (p - p0) * (x1 - x0) / (p1 - p0)
        } else {
            // Inverse CDF of step function: smallest x such that CDF(x) >= p
            // CDF(x_i) = (i+1)/n for 0-based index i
            // We need smallest i such that (i+1)/n >= p => i >= p*n - 1
            let idx = (p * n - 1.0).ceil() as usize;
            self.sorted_data[idx.min(self.n() - 1)]
        }
    }
}

impl Distribution for Empirical {
    type Params = (Vec<f64>, bool);

    fn name(&self) -> &'static str {
        "Empirical"
    }

    fn category(&self) -> DistributionCategory {
        DistributionCategory::Composite
    }

    fn support(&self) -> Support {
        let min = self.min();
        let max = self.max();
        Support::Bounded { min, max }
    }

    fn params(&self) -> &Self::Params {
        unimplemented!("Empirical params not fully implemented")
    }

    fn pdf(&self, x: f64) -> f64 {
        // Empirical distribution doesn't have a proper PDF (it's discrete)
        // Return a density estimate if interpolation is used
        if self.use_interpolation && self.n() >= 2 {
            // Approximate density using local spacing
            if x < self.sorted_data[0] || x > self.sorted_data[self.n() - 1] {
                return 0.0;
            }

            // Find interval
            let idx = self.sorted_data.partition_point(|&v| v < x);
            if idx == 0 {
                let x0 = self.sorted_data[0];
                let x1 = self.sorted_data[1];
                1.0 / (self.n() as f64 * (x1 - x0))
            } else if idx >= self.n() {
                let x0 = self.sorted_data[self.n() - 2];
                let x1 = self.sorted_data[self.n() - 1];
                1.0 / (self.n() as f64 * (x1 - x0))
            } else {
                let x0 = self.sorted_data[idx - 1];
                let x1 = self.sorted_data[idx];
                if x1 == x0 {
                    0.0
                } else {
                    1.0 / (self.n() as f64 * (x1 - x0))
                }
            }
        } else {
            // Discrete: probability mass at exact data points
            // For continuous x, this is 0 almost everywhere
            if self.data.iter().any(|&v| (v - x).abs() < 1e-12) {
                1.0 / self.n() as f64
            } else {
                0.0
            }
        }
    }

    fn log_pdf(&self, x: f64) -> f64 {
        self.pdf(x).ln()
    }

    fn cdf(&self, x: f64) -> f64 {
        self.empirical_cdf(x)
    }

    fn sf(&self, x: f64) -> f64 {
        1.0 - self.cdf(x)
    }

    fn log_sf(&self, x: f64) -> f64 {
        self.sf(x).ln()
    }

    fn quantile(&self, p: f64) -> DistributionResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(DistributionError::InvalidInput {
                message: "quantile p must be in [0, 1]".to_string(),
            });
        }
        Ok(self.empirical_quantile(p))
    }

    fn sample<R: Rng>(&self, rng: &mut R) -> f64 {
        // Sample uniformly from the data points
        let u: f64 = rng.next_f64();
        let idx = (u * self.n() as f64).floor() as usize;
        self.sorted_data[idx.min(self.n() - 1)]
    }

    fn mean(&self) -> f64 {
        self.data.iter().sum::<f64>() / self.n() as f64
    }

    fn variance(&self) -> f64 {
        let mean = self.mean();
        self.data.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / self.n() as f64
    }

    fn skewness(&self) -> f64 {
        if self.n() < 3 {
            return f64::NAN;
        }
        let mean = self.mean();
        let std = self.variance().sqrt();
        if std == 0.0 {
            return 0.0;
        }
        let n = self.n() as f64;
        let m3 = self.data.iter().map(|&x| (x - mean).powi(3)).sum::<f64>() / n;
        m3 / (std * std * std)
    }

    fn kurtosis(&self) -> f64 {
        if self.n() < 4 {
            return f64::NAN;
        }
        let mean = self.mean();
        let var = self.variance();
        if var == 0.0 {
            return 0.0;
        }
        let n = self.n() as f64;
        let m4 = self.data.iter().map(|&x| (x - mean).powi(4)).sum::<f64>() / n;
        m4 / (var * var) - 3.0
    }

    fn entropy(&self) -> f64 {
        // For discrete empirical: H = log n
        if self.use_interpolation {
            f64::NAN // Continuous approximation doesn't have simple entropy
        } else {
            (self.n() as f64).ln()
        }
    }

    fn fit(data: &[f64], _options: &FitOptions) -> Result<FitResult<Self>, FitError>
    where
        Self: Sized,
    {
        // Fitting an empirical distribution just means storing the data
        let dist = Self::new(data.to_vec(), true).map_err(|e| FitError::NumericalError {
            message: e.to_string(),
        })?;
        Ok(FitResult {
            distribution: dist,
            standard_errors: None,
            log_likelihood: 0.0, // Not well-defined for empirical
            iterations: 0,
            converged: true,
        })
    }

    fn params_count(&self) -> usize {
        self.n() // Each data point is a "parameter"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_support_contains() {
        assert!(Support::Real.contains(0.0));
        assert!(Support::Real.contains(-100.0));
        assert!(Support::Real.contains(100.0));
        assert!(!Support::Real.contains(f64::INFINITY));
        assert!(!Support::Real.contains(f64::NAN));

        assert!(Support::Positive.contains(1.0));
        assert!(!Support::Positive.contains(0.0));
        assert!(!Support::Positive.contains(-1.0));

        assert!(Support::NonNegative.contains(0.0));
        assert!(Support::NonNegative.contains(1.0));
        assert!(!Support::NonNegative.contains(-1.0));

        assert!(Support::UnitInterval.contains(0.0));
        assert!(Support::UnitInterval.contains(1.0));
        assert!(Support::UnitInterval.contains(0.5));
        assert!(!Support::UnitInterval.contains(-0.1));
        assert!(!Support::UnitInterval.contains(1.1));

        assert!(Support::NonNegativeIntegers.contains(0.0));
        assert!(Support::NonNegativeIntegers.contains(5.0));
        assert!(!Support::NonNegativeIntegers.contains(-1.0));
        assert!(!Support::NonNegativeIntegers.contains(1.5));
    }

    #[test]
    fn test_fit_options_default() {
        let opts = FitOptions::default();
        assert_eq!(opts.max_iterations, 1000);
        assert_eq!(opts.tolerance, 1e-8);
        assert_eq!(opts.initial_guess, None);
        assert!(!opts.compute_se);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_serde_support() {
        let opts = FitOptions::default();
        let json = serde_json::to_string(&opts).unwrap();
        let deserialized: FitOptions = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.max_iterations, 1000);
        assert_eq!(deserialized.tolerance, 1e-8);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_support_serialization() {
        let support = Support::Real;
        let json = serde_json::to_string(&support).unwrap();
        let deserialized: Support = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, Support::Real);

        let bounded = Support::Bounded { min: 0.0, max: 1.0 };
        let json = serde_json::to_string(&bounded).unwrap();
        let deserialized: Support = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, Support::Bounded { min: 0.0, max: 1.0 });
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_distribution_category_serialization() {
        let cat = DistributionCategory::Continuous;
        let json = serde_json::to_string(&cat).unwrap();
        let deserialized: DistributionCategory = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, DistributionCategory::Continuous);
    }
}

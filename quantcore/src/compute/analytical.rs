//! Analytical Financial Pricing Models
//!
//! This module provides closed-form and analytical approximation formulas for
//! various financial derivatives. All formulas are derived from standard
//! quantitative finance literature and clearly distinguish exact pricing
//! from approximations.
//!
//! # Design Principles
//!
//! - **Validation**: All inputs (S, K, T, r, sigma) are validated
//! - **Edge Cases**: Explicit behavior at expiration, zero volatility, zero maturity
//! - **Separation**: Pricing formulas separated from sensitivity (Greeks) calculations
//! - **Documentation**: Continuous vs discrete monitoring, dividend/carry assumptions
//! - **Traceability**: Each formula references its source/derivation
//!
//! # Modules
//!
//! - `european` - Black-Scholes and Bachelier models
//! - `asian` - Geometric Asian (exact) and Arithmetic Asian (Levy approximation)
//! - `barrier` - Up/down and-in/out barrier options
//! - `lookback_binary` - Fixed/floating lookback, cash/asset-or-nothing
//! - `cliquet` - Local/global cap/floor cliquet options

use crate::compute::errors::{ComputeError, ComputeResult};
use crate::distributions::{Distribution, Normal};

/// Option type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionType {
    /// Call option (right to buy)
    Call,
    /// Put option (right to sell)
    Put,
}

/// Result of analytical pricing with Greeks
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalyticalResult {
    /// Option price
    pub price: f64,
    /// Delta (dPrice/dS)
    pub delta: f64,
    /// Gamma (d²Price/dS²)
    pub gamma: f64,
    /// Vega (dPrice/dσ)
    pub vega: f64,
    /// Theta (dPrice/dT, negative for time decay)
    pub theta: f64,
    /// Rho (dPrice/dr)
    pub rho: f64,
}

impl AnalyticalResult {
    /// Create a new result with all Greeks
    pub fn new(price: f64, delta: f64, gamma: f64, vega: f64, theta: f64, rho: f64) -> Self {
        Self {
            price,
            delta,
            gamma,
            vega,
            theta,
            rho,
        }
    }

    /// Create a result with only price (Greeks zero)
    pub fn price_only(price: f64) -> Self {
        Self {
            price,
            delta: 0.0,
            gamma: 0.0,
            vega: 0.0,
            theta: 0.0,
            rho: 0.0,
        }
    }
}

/// Validate standard option parameters
pub fn validate_option_params(
    spot: f64,
    strike: f64,
    time: f64,
    rate: f64,
    vol: f64,
) -> ComputeResult<()> {
    if !spot.is_finite() || spot <= 0.0 {
        return Err(ComputeError::invalid_parameter(
            "spot",
            "must be positive and finite",
        ));
    }
    if !strike.is_finite() || strike <= 0.0 {
        return Err(ComputeError::invalid_parameter(
            "strike",
            "must be positive and finite",
        ));
    }
    if !time.is_finite() || time < 0.0 {
        return Err(ComputeError::invalid_parameter(
            "time",
            "must be non-negative and finite",
        ));
    }
    if !rate.is_finite() {
        return Err(ComputeError::invalid_parameter("rate", "must be finite"));
    }
    if !vol.is_finite() || vol < 0.0 {
        return Err(ComputeError::invalid_parameter(
            "vol",
            "must be non-negative and finite",
        ));
    }
    Ok(())
}

/// Standard normal CDF
#[inline]
pub fn ncdf(x: f64) -> f64 {
    Normal::standard().cdf(x)
}

/// Standard normal PDF
#[inline]
pub fn npdf(x: f64) -> f64 {
    Normal::standard().pdf(x)
}

/// Discount factor
#[inline]
pub fn disc(rate: f64, time: f64) -> f64 {
    (-rate * time).exp()
}

/// Forward price
#[inline]
pub fn forward(spot: f64, _rate: f64, time: f64, carry: f64) -> f64 {
    spot * (carry * time).exp()
}

// Re-export submodules from parent compute module
pub use super::asian;
pub use super::barrier;
pub use super::cliquet;
pub use super::european;
pub use super::lookback_binary;

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_validate_option_params() {
        assert!(validate_option_params(100.0, 100.0, 1.0, 0.05, 0.2).is_ok());
        assert!(validate_option_params(0.0, 100.0, 1.0, 0.05, 0.2).is_err());
        assert!(validate_option_params(100.0, 0.0, 1.0, 0.05, 0.2).is_err());
        assert!(validate_option_params(100.0, 100.0, -1.0, 0.05, 0.2).is_err());
        assert!(validate_option_params(100.0, 100.0, 1.0, 0.05, -0.2).is_err());
        assert!(validate_option_params(f64::NAN, 100.0, 1.0, 0.05, 0.2).is_err());
    }
}

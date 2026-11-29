//! European Option Pricing Models
//!
//! This module implements the Black-Scholes-Merton and Bachelier (normal)
//! models for European vanilla options.
//!
//! # Black-Scholes-Merton Model
//!
//! Assumptions:
//! - Geometric Brownian motion for underlying: dS = (r - q)S dt + σS dW
//! - Continuous trading, no transaction costs
//! - Constant risk-free rate r and dividend yield q
//! - European exercise only
//! - Log-normal terminal distribution
//!
//! # Bachelier Model (Normal)
//!
//! Assumptions:
//! - Arithmetic Brownian motion: dS = (r - q) dt + σ dW
//! - Normal terminal distribution (allows negative prices)
//! - Used for interest rate options, spread options
//!
//! # Dividend/Carry Assumptions
//!
//! Both models use a continuous carry rate `carry = r - q` where:
//! - r = risk-free rate
//! - q = continuous dividend yield
//! - For non-dividend paying stocks: q = 0, carry = r
//! - For currencies: carry = r_domestic - r_foreign
//! - For futures: carry = 0

use crate::compute::analytical::{
    disc, forward, ncdf, npdf, validate_option_params, AnalyticalResult, OptionType,
};
use crate::compute::errors::{ComputeError, ComputeResult};

/// Black-Scholes-Merton European option pricing
///
/// Returns price and all first/second order Greeks.
///
/// # Arguments
/// * `spot` - Current underlying price (S > 0)
/// * `strike` - Strike price (K > 0)
/// * `time` - Time to expiration in years (T ≥ 0)
/// * `rate` - Risk-free rate (r, continuously compounded)
/// * `vol` - Volatility (σ ≥ 0)
/// * `option_type` - Call or Put
/// * `carry` - Carry rate (r - q). Default = rate (no dividends)
///
/// # Returns
/// AnalyticalResult with price, delta, gamma, vega, theta, rho
///
/// # Edge Cases
/// - T = 0: Returns intrinsic value, Greeks = 0 (except delta at strike)
/// - σ = 0: Returns discounted intrinsic value of forward
/// - Handles put-call parity automatically
pub fn black_scholes(
    spot: f64,
    strike: f64,
    time: f64,
    rate: f64,
    vol: f64,
    option_type: OptionType,
    carry: Option<f64>,
) -> ComputeResult<AnalyticalResult> {
    validate_option_params(spot, strike, time, rate, vol)?;

    let carry = carry.unwrap_or(rate);
    let df = disc(rate, time);
    let fwd = forward(spot, rate, time, carry);

    // Handle zero time to expiration
    if time == 0.0 {
        let intrinsic = match option_type {
            OptionType::Call => (spot - strike).max(0.0),
            OptionType::Put => (strike - spot).max(0.0),
        };
        let delta = match option_type {
            OptionType::Call => {
                if spot > strike {
                    1.0
                } else if spot < strike {
                    0.0
                } else {
                    0.5
                }
            }
            OptionType::Put => {
                if spot < strike {
                    -1.0
                } else if spot > strike {
                    0.0
                } else {
                    -0.5
                }
            }
        };
        return Ok(AnalyticalResult::new(intrinsic, delta, 0.0, 0.0, 0.0, 0.0));
    }

    // Handle zero volatility
    if vol == 0.0 {
        let intrinsic = match option_type {
            OptionType::Call => (fwd - strike).max(0.0) * df,
            OptionType::Put => (strike - fwd).max(0.0) * df,
        };
        let delta = match option_type {
            OptionType::Call => {
                if fwd > strike {
                    df * (carry / rate)
                } else {
                    0.0
                }
            }
            OptionType::Put => {
                if fwd < strike {
                    -df * (carry / rate)
                } else {
                    0.0
                }
            }
        };
        return Ok(AnalyticalResult::new(intrinsic, delta, 0.0, 0.0, 0.0, 0.0));
    }

    let vol_sqrt_t = vol * time.sqrt();
    let d1 = (fwd / strike).ln() / vol_sqrt_t + 0.5 * vol_sqrt_t;
    let d2 = d1 - vol_sqrt_t;

    let nd1 = ncdf(d1);
    let nd2 = ncdf(d2);
    let npd1 = npdf(d1);

    let (price, delta, gamma, vega, theta, rho) = match option_type {
        OptionType::Call => {
            let price = df * (fwd * nd1 - strike * nd2);
            // Delta with continuous dividend yield: e^(-qT) * N(d1) = df * (fwd/spot) * N(d1)
            let delta = df * (fwd / spot) * nd1;
            // Gamma: e^(-qT) * N'(d1) / (S * σ * √T) = df * (fwd/spot) * npd1 / (spot * vol * √T)
            let gamma = df * (fwd / spot) * npd1 / (spot * vol_sqrt_t);
            // Vega: S * e^(-qT) * N'(d1) * √T = fwd * df * npd1 * √T
            let vega = fwd * df * npd1 * time.sqrt();
            let theta = -spot * df * npd1 * vol / (2.0 * time.sqrt()) - rate * strike * df * nd2
                + carry * spot * df * nd1;
            let rho = strike * time * df * nd2;
            (price, delta, gamma, vega, theta, rho)
        }
        OptionType::Put => {
            let price = df * (strike * ncdf(-d2) - fwd * ncdf(-d1));
            // Put delta: -e^(-qT) * N(-d1) = -df * (fwd/spot) * N(-d1)
            let delta = -df * (fwd / spot) * ncdf(-d1);
            // Gamma: e^(-qT) * N'(d1) / (S * σ * √T) = df * (fwd/spot) * npd1 / (spot * vol * √T)
            let gamma = df * (fwd / spot) * npd1 / (spot * vol_sqrt_t);
            // Vega: S * e^(-qT) * N'(d1) * √T = fwd * df * npd1 * √T
            let vega = fwd * df * npd1 * time.sqrt();
            let theta = -spot * df * npd1 * vol / (2.0 * time.sqrt())
                + rate * strike * df * ncdf(-d2)
                - carry * spot * df * ncdf(-d1);
            let rho = -strike * time * df * ncdf(-d2);
            (price, delta, gamma, vega, theta, rho)
        }
    };

    Ok(AnalyticalResult::new(price, delta, gamma, vega, theta, rho))
}

/// Bachelier (Normal) European option pricing
///
/// Assumes arithmetic Brownian motion: dS = (r - q) dt + σ dW
/// Terminal distribution: S_T ~ N(S_0 + (r-q)T, σ²T)
///
/// # Arguments
/// * `spot` - Current underlying price (can be negative)
/// * `strike` - Strike price
/// * `time` - Time to expiration in years (T ≥ 0)
/// * `rate` - Risk-free rate (r)
/// * `vol` - Volatility (σ ≥ 0, in absolute price units)
/// * `option_type` - Call or Put
/// * `carry` - Carry rate (r - q). Default = rate
///
/// # Returns
/// AnalyticalResult with price, delta, gamma, vega, theta, rho
///
/// # Notes
/// - Allows negative underlying prices (used for rates, spreads)
/// - Vega is in currency per volatility unit (not %)
/// - Put-call parity: C - P = DF * (F - K)
pub fn bachelier(
    spot: f64,
    strike: f64,
    time: f64,
    rate: f64,
    vol: f64,
    option_type: OptionType,
    carry: Option<f64>,
) -> ComputeResult<AnalyticalResult> {
    // Bachelier allows negative spot, so only validate strike, time, rate, vol
    if !strike.is_finite() {
        return Err(ComputeError::invalid_parameter("strike", "must be finite"));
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
    if !spot.is_finite() {
        return Err(ComputeError::invalid_parameter("spot", "must be finite"));
    }

    let carry = carry.unwrap_or(rate);
    let df = disc(rate, time);
    let fwd = spot + carry * time; // Arithmetic forward

    // Handle zero time to expiration
    if time == 0.0 {
        let intrinsic = match option_type {
            OptionType::Call => (spot - strike).max(0.0),
            OptionType::Put => (strike - spot).max(0.0),
        };
        let delta = match option_type {
            OptionType::Call => {
                if spot > strike {
                    1.0
                } else if spot < strike {
                    0.0
                } else {
                    0.5
                }
            }
            OptionType::Put => {
                if spot < strike {
                    -1.0
                } else if spot > strike {
                    0.0
                } else {
                    -0.5
                }
            }
        };
        return Ok(AnalyticalResult::new(intrinsic, delta, 0.0, 0.0, 0.0, 0.0));
    }

    // Handle zero volatility
    if vol == 0.0 {
        let intrinsic = match option_type {
            OptionType::Call => (fwd - strike).max(0.0) * df,
            OptionType::Put => (strike - fwd).max(0.0) * df,
        };
        let delta = match option_type {
            OptionType::Call => {
                if fwd > strike {
                    df
                } else {
                    0.0
                }
            }
            OptionType::Put => {
                if fwd < strike {
                    -df
                } else {
                    0.0
                }
            }
        };
        return Ok(AnalyticalResult::new(intrinsic, delta, 0.0, 0.0, 0.0, 0.0));
    }

    let vol_sqrt_t = vol * time.sqrt();
    let d = (fwd - strike) / vol_sqrt_t;

    let nd = ncdf(d);
    let npd = npdf(d);

    let (price, delta, gamma, vega, theta, rho) = match option_type {
        OptionType::Call => {
            let price = df * ((fwd - strike) * nd + vol_sqrt_t * npd);
            let delta = df * nd;
            let gamma = df * npd / vol_sqrt_t;
            let vega = df * time.sqrt() * npd;
            let theta = -df
                * (vol * npd / (2.0 * time.sqrt())
                    + rate * ((fwd - strike) * nd + vol_sqrt_t * npd));
            let rho = -df * time * ((fwd - strike) * nd + vol_sqrt_t * npd);
            (price, delta, gamma, vega, theta, rho)
        }
        OptionType::Put => {
            let price = df * ((strike - fwd) * ncdf(-d) + vol_sqrt_t * npd);
            let delta = -df * ncdf(-d);
            let gamma = df * npd / vol_sqrt_t;
            let vega = df * time.sqrt() * npd;
            let theta = -df
                * (vol * npd / (2.0 * time.sqrt())
                    - rate * ((strike - fwd) * ncdf(-d) + vol_sqrt_t * npd));
            let rho = df * time * ((strike - fwd) * ncdf(-d) + vol_sqrt_t * npd);
            (price, delta, gamma, vega, theta, rho)
        }
    };

    Ok(AnalyticalResult::new(price, delta, gamma, vega, theta, rho))
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_black_scholes_call() {
        // Standard BS: S=100, K=100, T=1, r=0.05, σ=0.2
        let result = black_scholes(100.0, 100.0, 1.0, 0.05, 0.2, OptionType::Call, None).unwrap();
        assert_relative_eq!(result.price, 10.4506, epsilon = 1e-4);
        assert_relative_eq!(result.delta, 0.6368, epsilon = 1e-4);
        assert_relative_eq!(result.gamma, 0.0188, epsilon = 1e-4);
        assert_relative_eq!(result.vega, 37.524, epsilon = 1e-3);
    }

    #[test]
    fn test_black_scholes_put() {
        let result = black_scholes(100.0, 100.0, 1.0, 0.05, 0.2, OptionType::Put, None).unwrap();
        assert_relative_eq!(result.price, 5.5735, epsilon = 1e-4);
        assert_relative_eq!(result.delta, -0.3632, epsilon = 1e-4);
    }

    #[test]
    fn test_put_call_parity() {
        let call = black_scholes(100.0, 100.0, 1.0, 0.05, 0.2, OptionType::Call, None).unwrap();
        let put = black_scholes(100.0, 100.0, 1.0, 0.05, 0.2, OptionType::Put, None).unwrap();
        let df = (-0.05_f64 * 1.0).exp();
        let parity = call.price - put.price - (100.0 - 100.0 * df);
        assert_relative_eq!(parity, 0.0, epsilon = 1e-10);
    }

    #[test]
    fn test_black_scholes_zero_vol() {
        let result = black_scholes(100.0, 90.0, 1.0, 0.05, 0.0, OptionType::Call, None).unwrap();
        let fwd = 100.0 * (0.05_f64 * 1.0).exp();
        let expected = (fwd - 90.0) * (-0.05_f64).exp();
        assert_relative_eq!(result.price, expected, epsilon = 1e-10);
        assert_eq!(result.gamma, 0.0);
        assert_eq!(result.vega, 0.0);
    }

    #[test]
    fn test_black_scholes_expiration() {
        let result = black_scholes(110.0, 100.0, 0.0, 0.05, 0.2, OptionType::Call, None).unwrap();
        assert_relative_eq!(result.price, 10.0, epsilon = 1e-10);
        assert_relative_eq!(result.delta, 1.0, epsilon = 1e-10);
    }

    #[test]
    fn test_black_scholes_with_dividend() {
        // With q = 0.03, carry = 0.02
        let result =
            black_scholes(100.0, 100.0, 1.0, 0.05, 0.2, OptionType::Call, Some(0.02)).unwrap();
        assert_relative_eq!(result.price, 8.6525, epsilon = 1e-4);
    }

    #[test]
    fn test_bachelier_call() {
        let result = bachelier(100.0, 100.0, 1.0, 0.05, 20.0, OptionType::Call, None).unwrap();
        // Bachelier with σ=20, forward = 100.05
        // Delta = e^(-rT) * N(d) where d = (F-K)/(σ√T) ≈ 0 for ATM
        assert!(result.price > 0.0);
        assert_relative_eq!(result.delta, 0.4766, epsilon = 1e-3); // e^(-0.05) * N(0) ≈ 0.9512 * 0.5
    }

    #[test]
    fn test_bachelier_put() {
        let put = bachelier(100.0, 100.0, 1.0, 0.05, 20.0, OptionType::Put, None).unwrap();
        let call = bachelier(100.0, 100.0, 1.0, 0.05, 20.0, OptionType::Call, None).unwrap();
        let df = (-0.05_f64 * 1.0).exp();
        let fwd = 100.0 + 0.05_f64 * 1.0;
        let parity = call.price - put.price - df * (fwd - 100.0);
        assert_relative_eq!(parity, 0.0, epsilon = 1e-10);
    }

    #[test]
    fn test_bachelier_negative_spot() {
        // Test with negative rates/spreads
        let result = bachelier(-1.0, 0.0, 1.0, 0.02, 0.5, OptionType::Call, None).unwrap();
        assert!(result.price > 0.0);
        assert!(result.delta >= 0.0 && result.delta <= 1.0);
    }

    #[test]
    fn test_bachelier_zero_vol() {
        let result = bachelier(100.0, 90.0, 1.0, 0.05, 0.0, OptionType::Call, None).unwrap();
        let fwd = 100.0 + 0.05_f64 * 1.0;
        let expected = (fwd - 90.0) * (-0.05_f64).exp();
        assert_relative_eq!(result.price, expected, epsilon = 1e-10);
    }

    #[test]
    fn test_bachelier_expiration() {
        let result = bachelier(110.0, 100.0, 0.0, 0.05, 20.0, OptionType::Call, None).unwrap();
        assert_relative_eq!(result.price, 10.0, epsilon = 1e-10);
    }
}

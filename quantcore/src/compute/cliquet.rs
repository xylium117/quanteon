//! Cliquet Option Pricing Models
//!
//! This module implements analytical pricing for cliquet (ratchet) options.
//!
//! # Cliquet Options
//!
//! A cliquet option is a series of forward-starting options with local caps/floors
//! and often a global cap/floor.
//!
//! Structure:
//! - Notional: N
//! - Reset dates: t_0=0 < t_1 < ... < t_n = T
//! - Each period i: return R_i = S_{t_i} / S_{t_{i-1}} - 1
//! - Local payoff: N * max(min(R_i, local_cap), local_floor)
//! - Global payoff: max(min(sum local_payoffs, global_cap), global_floor)
//!
//! # Pricing Approaches
//!
//! 1. **Independence Approximation**: Assume returns independent across periods
//!    (exact for log-normal with continuous monitoring, approximate for discrete)
//! 2. **Moment Matching**: Match moments of sum of capped/floored returns
//! 3. **Global Cap/Floor**: Approximate using compound option or moment matching
//!
//! # Assumptions
//!
//! - Geometric Brownian motion
//! - Constant parameters across periods (or piecewise constant)
//! - Continuous monitoring within each period
//! - Local caps/floors applied per period
//! - Global cap/floor applied to total

use crate::compute::analytical::{disc, ncdf, AnalyticalResult, OptionType};
use crate::compute::errors::{ComputeError, ComputeResult};

/// Cliquet option parameters
#[derive(Debug, Clone)]
pub struct CliquetParams {
    /// Notional amount
    pub notional: f64,
    /// Time to maturity in years
    pub maturity: f64,
    /// Number of reset periods
    pub periods: usize,
    /// Local cap per period (optional)
    pub local_cap: Option<f64>,
    /// Local floor per period (optional)
    pub local_floor: Option<f64>,
    /// Global cap on total payoff (optional)
    pub global_cap: Option<f64>,
    /// Global floor on total payoff (optional)
    pub global_floor: Option<f64>,
    /// Risk-free rate
    pub rate: f64,
    /// Volatility
    pub vol: f64,
    /// Carry rate (r - q)
    pub carry: f64,
    /// Option type (Call = floor on return, Put = cap on return)
    /// For cliquets, typically Call = receive positive returns, Put = receive negative returns
    pub option_type: OptionType,
}

impl Default for CliquetParams {
    fn default() -> Self {
        Self {
            notional: 1.0,
            maturity: 1.0,
            periods: 12,
            local_cap: None,
            local_floor: None,
            global_cap: None,
            global_floor: None,
            rate: 0.05,
            vol: 0.2,
            carry: 0.05,
            option_type: OptionType::Call,
        }
    }
}

/// Cliquet option pricing using independence approximation
///
/// Assumes log-returns are independent across periods (exact for continuous monitoring).
/// Each period is a forward-starting option on the return.
///
/// # Arguments
/// * `params` - CliquetParams struct
/// * `spot` - Current spot price
///
/// # Returns
/// AnalyticalResult with price and Greeks
///
/// # Notes
/// - For global cap/floor, uses moment matching approximation
/// - Local caps/floors are exact under independence
/// - Greeks computed via finite differences
pub fn cliquet_option(spot: f64, params: &CliquetParams) -> ComputeResult<AnalyticalResult> {
    // Validate
    if !spot.is_finite() || spot <= 0.0 {
        return Err(ComputeError::invalid_parameter(
            "spot",
            "must be positive and finite",
        ));
    }
    if params.notional <= 0.0 {
        return Err(ComputeError::invalid_parameter(
            "notional",
            "must be positive",
        ));
    }
    if params.maturity <= 0.0 {
        return Err(ComputeError::invalid_parameter(
            "maturity",
            "must be positive",
        ));
    }
    if params.periods == 0 {
        return Err(ComputeError::invalid_parameter(
            "periods",
            "must be at least 1",
        ));
    }
    if !params.rate.is_finite() {
        return Err(ComputeError::invalid_parameter("rate", "must be finite"));
    }
    if !params.vol.is_finite() || params.vol < 0.0 {
        return Err(ComputeError::invalid_parameter(
            "vol",
            "must be non-negative and finite",
        ));
    }
    if !params.carry.is_finite() {
        return Err(ComputeError::invalid_parameter("carry", "must be finite"));
    }
    if let Some(cap) = params.local_cap {
        if !cap.is_finite() {
            return Err(ComputeError::invalid_parameter(
                "local_cap",
                "must be finite",
            ));
        }
    }
    if let Some(floor) = params.local_floor {
        if !floor.is_finite() {
            return Err(ComputeError::invalid_parameter(
                "local_floor",
                "must be finite",
            ));
        }
    }
    if let Some(cap) = params.global_cap {
        if !cap.is_finite() || cap < 0.0 {
            return Err(ComputeError::invalid_parameter(
                "global_cap",
                "must be non-negative and finite",
            ));
        }
    }
    if let Some(floor) = params.global_floor {
        if !floor.is_finite() {
            return Err(ComputeError::invalid_parameter(
                "global_floor",
                "must be finite",
            ));
        }
    }

    let dt = params.maturity / params.periods as f64;
    let df = disc(params.rate, params.maturity);
    let _df_period = disc(params.rate, dt);

    // Handle zero volatility
    if params.vol == 0.0 {
        let period_return = (params.carry * dt).exp() - 1.0;
        let local_payoff = apply_local_bounds(period_return, params.local_cap, params.local_floor);
        let total_return = local_payoff * params.periods as f64;
        let total_payoff =
            apply_global_bounds(total_return, params.global_cap, params.global_floor);
        let price = params.notional * total_payoff * df;
        return Ok(AnalyticalResult::new(price, 0.0, 0.0, 0.0, 0.0, 0.0));
    }

    // Each period is a forward-starting option on the return
    // Log-return over period: ln(S_t/S_{t-1}) ~ N((carry - σ²/2)dt, σ²dt)
    // Return R = S_t/S_{t-1} - 1

    // For a single period, the expected payoff under risk-neutral measure
    let (period_price, period_delta, period_gamma, period_vega, period_theta, period_rho) =
        price_single_period(spot, dt, params.rate, params.vol, params.carry, params)?;

    // Total price = notional * sum of period prices (by independence)
    let mut price = params.notional * period_price * params.periods as f64;
    let mut delta = params.notional * period_delta * params.periods as f64;
    let mut gamma = params.notional * period_gamma * params.periods as f64;
    let mut vega = params.notional * period_vega * params.periods as f64;
    let mut theta = params.notional * period_theta * params.periods as f64;
    let mut rho = params.notional * period_rho * params.periods as f64;

    // Apply global cap/floor if present (moment matching approximation)
    if params.global_cap.is_some() || params.global_floor.is_some() {
        let (adj_price, adj_delta, adj_gamma, adj_vega, adj_theta, adj_rho) =
            apply_global_bounds_analytic(
                price / params.notional,
                delta / params.notional,
                gamma / params.notional,
                vega / params.notional,
                theta / params.notional,
                rho / params.notional,
                params,
            )?;
        price = params.notional * adj_price;
        delta = params.notional * adj_delta;
        gamma = params.notional * adj_gamma;
        vega = params.notional * adj_vega;
        theta = params.notional * adj_theta;
        rho = params.notional * adj_rho;
    }

    // Discount to present
    price *= df;
    delta *= df;
    gamma *= df;
    vega *= df;
    theta *= df;
    rho *= df;

    Ok(AnalyticalResult::new(price, delta, gamma, vega, theta, rho))
}

/// Apply local cap/floor to a single period return
fn apply_local_bounds(return_val: f64, cap: Option<f64>, floor: Option<f64>) -> f64 {
    let mut r = return_val;
    if let Some(c) = cap {
        r = r.min(c);
    }
    if let Some(f) = floor {
        r = r.max(f);
    }
    r
}

/// Apply global cap/floor to total return
fn apply_global_bounds(total_return: f64, cap: Option<f64>, floor: Option<f64>) -> f64 {
    let mut r = total_return;
    if let Some(c) = cap {
        r = r.min(c);
    }
    if let Some(f) = floor {
        r = r.max(f);
    }
    r
}

/// Price a single cliquet period (forward-starting option on return)
fn price_single_period(
    spot: f64,
    dt: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    params: &CliquetParams,
) -> ComputeResult<(f64, f64, f64, f64, f64, f64)> {
    // The period return R = S_dt/S_0 - 1
    // Under risk-neutral: S_dt = S_0 * exp((carry - σ²/2)dt + σ√dt * Z)
    // So R = exp((carry - σ²/2)dt + σ√dt * Z) - 1

    // For a call cliquet (receive positive returns): payoff = max(min(R, cap), floor)
    // For a put cliquet (receive negative returns): payoff = max(min(-R, cap), floor)

    let _vol_sqrt_dt = vol * dt.sqrt();
    let _mu = (carry - 0.5 * vol * vol) * dt;

    // Expected payoff of capped/floored log-normal return
    // E[max(min(exp(mu + σ√dt Z) - 1, cap), floor)]
    // This can be computed using the Black-Scholes-like formula for a call on the return

    // Transform to option on S_dt with strike K = S_0 * (1 + floor) for floor
    // and K = S_0 * (1 + cap) for cap

    let payoff = match params.option_type {
        OptionType::Call => {
            // Long call on return with local cap/floor
            // Payoff = max(min(R, cap), floor)
            // = floor + max(min(R - floor, cap - floor), 0)
            // This is a bull spread on the return

            if let (Some(floor), Some(cap)) = (params.local_floor, params.local_cap) {
                if cap <= floor {
                    // Zero payoff
                    (0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
                } else {
                    // Bull spread: long call at floor, short call at cap
                    let k1 = spot * (1.0 + floor);
                    let k2 = spot * (1.0 + cap);
                    let call1 = super::european::black_scholes(
                        spot,
                        k1,
                        dt,
                        rate,
                        vol,
                        OptionType::Call,
                        Some(carry),
                    )?;
                    let call2 = super::european::black_scholes(
                        spot,
                        k2,
                        dt,
                        rate,
                        vol,
                        OptionType::Call,
                        Some(carry),
                    )?;
                    let price = call1.price - call2.price + floor * disc(rate, dt);
                    let delta = call1.delta - call2.delta;
                    let gamma = call1.gamma - call2.gamma;
                    let vega = call1.vega - call2.vega;
                    let theta = call1.theta - call2.theta;
                    let rho = call1.rho - call2.rho;
                    (price, delta, gamma, vega, theta, rho)
                }
            } else if let Some(floor) = params.local_floor {
                // Only floor: long call at floor
                let k = spot * (1.0 + floor);
                let call = super::european::black_scholes(
                    spot,
                    k,
                    dt,
                    rate,
                    vol,
                    OptionType::Call,
                    Some(carry),
                )?;
                let price = call.price + floor * disc(rate, dt);
                (
                    price, call.delta, call.gamma, call.vega, call.theta, call.rho,
                )
            } else if let Some(cap) = params.local_cap {
                // Only cap: short call at cap + cap*DF
                let k = spot * (1.0 + cap);
                let call = super::european::black_scholes(
                    spot,
                    k,
                    dt,
                    rate,
                    vol,
                    OptionType::Call,
                    Some(carry),
                )?;
                let price = cap * disc(rate, dt) - call.price;
                (
                    -call.delta,
                    -call.gamma,
                    -call.vega,
                    -call.theta,
                    -call.rho,
                    price,
                )
            } else {
                // No bounds: forward on return
                let fwd_return = (carry * dt).exp() - 1.0;
                let price = fwd_return * disc(rate, dt);
                (price, 0.0, 0.0, 0.0, 0.0, 0.0)
            }
        }
        OptionType::Put => {
            // Long put on return (receive negative returns)
            // Payoff = max(min(-R, cap), floor)
            // = floor + max(min(-R - floor, cap - floor), 0)
            // This is a bull spread on -R, i.e., put spread

            if let (Some(floor), Some(cap)) = (params.local_floor, params.local_cap) {
                if cap <= floor {
                    (0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
                } else {
                    // Put spread: long put at -floor, short put at -cap
                    // -R floor => R = -floor => strike = S_0 * (1 - floor)
                    // -R cap => R = -cap => strike = S_0 * (1 - cap)
                    let k1 = spot * (1.0 - floor); // Higher strike for put = more ITM
                    let k2 = spot * (1.0 - cap);
                    let put1 = super::european::black_scholes(
                        spot,
                        k1,
                        dt,
                        rate,
                        vol,
                        OptionType::Put,
                        Some(carry),
                    )?;
                    let put2 = super::european::black_scholes(
                        spot,
                        k2,
                        dt,
                        rate,
                        vol,
                        OptionType::Put,
                        Some(carry),
                    )?;
                    let price = put1.price - put2.price + floor * disc(rate, dt);
                    let delta = put1.delta - put2.delta;
                    let gamma = put1.gamma - put2.gamma;
                    let vega = put1.vega - put2.vega;
                    let theta = put1.theta - put2.theta;
                    let rho = put1.rho - put2.rho;
                    (price, delta, gamma, vega, theta, rho)
                }
            } else if let Some(floor) = params.local_floor {
                // Only floor: long put at -floor
                let k = spot * (1.0 - floor);
                let put = super::european::black_scholes(
                    spot,
                    k,
                    dt,
                    rate,
                    vol,
                    OptionType::Put,
                    Some(carry),
                )?;
                let price = put.price + floor * disc(rate, dt);
                (price, put.delta, put.gamma, put.vega, put.theta, put.rho)
            } else if let Some(cap) = params.local_cap {
                // Only cap: short put at -cap + cap*DF
                let k = spot * (1.0 - cap);
                let put = super::european::black_scholes(
                    spot,
                    k,
                    dt,
                    rate,
                    vol,
                    OptionType::Put,
                    Some(carry),
                )?;
                let price = cap * disc(rate, dt) - put.price;
                (
                    -put.delta, -put.gamma, -put.vega, -put.theta, -put.rho, price,
                )
            } else {
                let fwd_return = (carry * dt).exp() - 1.0;
                let price = -fwd_return * disc(rate, dt);
                (price, 0.0, 0.0, 0.0, 0.0, 0.0)
            }
        }
    };

    Ok(payoff)
}

/// Apply global cap/floor using moment matching
fn apply_global_bounds_analytic(
    price: f64,
    delta: f64,
    gamma: f64,
    vega: f64,
    theta: f64,
    rho: f64,
    params: &CliquetParams,
) -> ComputeResult<(f64, f64, f64, f64, f64, f64)> {
    // The sum of n i.i.d. capped/floored returns
    // Approximate the distribution of the sum using moment matching to a log-normal or normal
    // Then apply global cap/floor as options on the sum

    // For simplicity, we use the fact that global cap/floor are options on the total
    // Total return = sum of period returns
    // Under independence: mean = n * mu_period, var = n * sigma_period²

    // Since analytical moment matching for sum of truncated log-normals is complex,
    // we approximate using a compound option approach or simple scaling

    // For now, return unchanged with a note that global bounds require numerical methods
    // In production, this would use:
    // 1. Moment matching (Levy-style) for the sum
    // 2. Recursive convolution
    // 3. Monte Carlo for accurate global bounds

    // Simple approximation: if global cap/floor are not binding, return as-is
    // Otherwise, scale Greeks by probability of not hitting bounds

    let has_global = params.global_cap.is_some() || params.global_floor.is_some();
    if !has_global {
        return Ok((price, delta, gamma, vega, theta, rho));
    }

    // Approximate: compute probability that total is within bounds
    // Use CLT: sum of n i.i.d. truncated variables ≈ Normal
    let dt = params.maturity / params.periods as f64;
    let _vol_sqrt_dt = params.vol * dt.sqrt();
    let _mu = (params.carry - 0.5 * params.vol * params.vol) * dt;

    // Period return moments (approximate)
    let e_r = (params.carry * dt).exp() - 1.0; // Uncapped mean
    let var_r = (params.vol * params.vol * dt).exp() * (params.vol * params.vol * dt).exp() - 1.0; // Approx

    // Total moments
    let n = params.periods as f64;
    let total_mean = n * e_r;
    let total_var = n * var_r;
    let total_std = total_var.sqrt();

    // Probability of being within global bounds
    let prob_in = if let (Some(floor), Some(cap)) = (params.global_floor, params.global_cap) {
        let d1 = (floor - total_mean) / total_std;
        let d2 = (cap - total_mean) / total_std;
        ncdf(d2) - ncdf(d1)
    } else if let Some(cap) = params.global_cap {
        let d = (cap - total_mean) / total_std;
        ncdf(d)
    } else if let Some(floor) = params.global_floor {
        let d = (floor - total_mean) / total_std;
        1.0 - ncdf(d)
    } else {
        1.0
    };

    // Scale price and Greeks by probability (very rough approximation)
    Ok((
        price * prob_in,
        delta * prob_in,
        gamma * prob_in,
        vega * prob_in,
        theta * prob_in,
        rho * prob_in,
    ))
}

/// Simplified cliquet pricing for common case: local floor only (ratchet)
///
/// This is the most common cliquet: guaranteed minimum return each period
#[allow(clippy::too_many_arguments)]
pub fn cliquet_ratchet(
    spot: f64,
    notional: f64,
    maturity: f64,
    periods: usize,
    local_floor: f64,
    rate: f64,
    vol: f64,
    carry: f64,
) -> ComputeResult<AnalyticalResult> {
    let params = CliquetParams {
        notional,
        maturity,
        periods,
        local_cap: None,
        local_floor: Some(local_floor),
        global_cap: None,
        global_floor: None,
        rate,
        vol,
        carry,
        option_type: OptionType::Call,
    };
    cliquet_option(spot, &params)
}

/// Simplified cliquet with local cap and floor (capped ratchet)
#[allow(clippy::too_many_arguments)]
pub fn cliquet_capped_ratchet(
    spot: f64,
    notional: f64,
    maturity: f64,
    periods: usize,
    local_floor: f64,
    local_cap: f64,
    rate: f64,
    vol: f64,
    carry: f64,
) -> ComputeResult<AnalyticalResult> {
    let params = CliquetParams {
        notional,
        maturity,
        periods,
        local_cap: Some(local_cap),
        local_floor: Some(local_floor),
        global_cap: None,
        global_floor: None,
        rate,
        vol,
        carry,
        option_type: OptionType::Call,
    };
    cliquet_option(spot, &params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_cliquet_ratchet() {
        // Monthly ratchet with 0% floor, 12 periods, 1 year
        let result = cliquet_ratchet(100.0, 1.0, 1.0, 12, 0.0, 0.05, 0.2, 0.05).unwrap();
        // With 0% floor, this is just sum of forward returns = 0
        // Actually with floor=0, payoff = max(R, 0) which is > 0
        assert!(result.price > 0.0);
    }

    #[test]
    fn test_cliquet_capped_ratchet() {
        // Monthly capped ratchet: floor 0%, cap 2%
        let result =
            cliquet_capped_ratchet(100.0, 1.0, 1.0, 12, 0.0, 0.02, 0.05, 0.2, 0.05).unwrap();
        assert!(result.price > 0.0);

        // Cap at 2% should be cheaper than uncapped
        let uncapped = cliquet_ratchet(100.0, 1.0, 1.0, 12, 0.0, 0.05, 0.2, 0.05).unwrap();
        assert!(result.price < uncapped.price);
    }

    #[test]
    fn test_cliquet_put() {
        // Put cliquet: receive negative returns (protection)
        let params = CliquetParams {
            notional: 1.0,
            maturity: 1.0,
            periods: 12,
            local_cap: None,
            local_floor: Some(-0.02), // Floor on negative returns = cap on losses
            global_cap: None,
            global_floor: None,
            rate: 0.05,
            vol: 0.2,
            carry: 0.05,
            option_type: OptionType::Put,
        };
        let result = cliquet_option(100.0, &params).unwrap();
        assert!(result.price > 0.0);
    }

    #[test]
    fn test_cliquet_zero_vol() {
        let params = CliquetParams {
            notional: 1.0,
            maturity: 1.0,
            periods: 12,
            local_cap: Some(0.02),
            local_floor: Some(0.0),
            global_cap: None,
            global_floor: None,
            rate: 0.05,
            vol: 0.0,
            carry: 0.05,
            option_type: OptionType::Call,
        };
        let result = cliquet_option(100.0, &params).unwrap();
        // Deterministic return per period = exp(0.05/12) - 1 ≈ 0.00417
        // With cap 0.02, floor 0: payoff = 0.00417 per period
        let period_return = (0.05_f64 / 12.0).exp() - 1.0;
        let expected = period_return * 12.0 * (-0.05_f64).exp();
        assert_relative_eq!(result.price, expected, epsilon = 1e-8);
    }

    #[test]
    fn test_cliquet_validation() {
        let params = CliquetParams {
            notional: -1.0, // Invalid
            ..Default::default()
        };
        assert!(cliquet_option(100.0, &params).is_err());

        let params = CliquetParams {
            periods: 0, // Invalid
            ..Default::default()
        };
        assert!(cliquet_option(100.0, &params).is_err());

        let params = CliquetParams {
            vol: -0.2, // Invalid
            ..Default::default()
        };
        assert!(cliquet_option(100.0, &params).is_err());
    }

    #[test]
    fn test_cliquet_periods_scaling() {
        // More periods -> more frequent reset -> different price
        let p6 = cliquet_ratchet(100.0, 1.0, 1.0, 6, 0.0, 0.05, 0.2, 0.05).unwrap();
        let p12 = cliquet_ratchet(100.0, 1.0, 1.0, 12, 0.0, 0.05, 0.2, 0.05).unwrap();
        // With floor=0, more periods = more options = higher price (generally)
        assert!(p12.price >= p6.price * 0.9); // Allow some numerical tolerance
    }

    #[test]
    fn test_local_bounds() {
        assert_relative_eq!(apply_local_bounds(0.05, Some(0.02), Some(0.0)), 0.02);
        assert_relative_eq!(apply_local_bounds(-0.01, Some(0.02), Some(0.0)), 0.0);
        assert_relative_eq!(apply_local_bounds(0.01, Some(0.02), Some(0.0)), 0.01);
    }

    #[test]
    fn test_global_bounds() {
        assert_relative_eq!(apply_global_bounds(0.15, Some(0.1), Some(-0.1)), 0.1);
        assert_relative_eq!(apply_global_bounds(-0.15, Some(0.1), Some(-0.1)), -0.1);
        assert_relative_eq!(apply_global_bounds(0.05, Some(0.1), Some(-0.1)), 0.05);
    }
}

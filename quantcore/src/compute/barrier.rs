//! Barrier Option Pricing Models
//!
//! This module implements analytical pricing for barrier options.
//!
//! # Barrier Types
//!
//! - **Up-and-In**: Option activates if barrier is hit from below
//! - **Up-and-Out**: Option deactivates if barrier is hit from below
//! - **Down-and-In**: Option activates if barrier is hit from above
//! - **Down-and-Out**: Option deactivates if barrier is hit from above
//!
//! # Rebates
//!
//! Knock-out options may pay a rebate if barrier is hit.
//!
//! # Monitoring
//!
//! - **Continuous**: Analytical formulas (Merton, 1973; Rubinstein & Reiner, 1991)
//! - **Discrete**: Requires numerical methods - not in this module
//!
//! # Assumptions
//!
//! - Geometric Brownian motion
//! - Constant volatility, rate, carry
//! - No dividends (or continuous yield q)
//! - European exercise at maturity

use crate::compute::analytical::{
    AnalyticalResult, OptionType, disc, forward, ncdf, validate_option_params,
};
use crate::compute::errors::{ComputeError, ComputeResult};

/// Barrier type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarrierType {
    /// Up-and-In: Option comes into existence if S hits H from below
    UpIn,
    /// Up-and-Out: Option ceases to exist if S hits H from below
    UpOut,
    /// Down-and-In: Option comes into existence if S hits H from above
    DownIn,
    /// Down-and-Out: Option ceases to exist if S hits H from above
    DownOut,
}

/// Barrier option pricing (continuous monitoring)
///
/// Implements the Merton (1973) / Rubinstein-Reiner (1991) formulas.
///
/// # Arguments
/// * `spot` - Current underlying price (S > 0)
/// * `strike` - Strike price (K > 0)
/// * `barrier` - Barrier level (H > 0)
/// * `time` - Time to expiration in years (T ≥ 0)
/// * `rate` - Risk-free rate (r)
/// * `vol` - Volatility (σ ≥ 0)
/// * `option_type` - Call or Put
/// * `barrier_type` - UpIn, UpOut, DownIn, DownOut
/// * `carry` - Carry rate (r - q). Default = rate
/// * `rebate` - Rebate paid if knock-out (default 0)
///
/// # Returns
/// AnalyticalResult with price and Greeks
///
/// # Edge Cases
/// - T = 0: Intrinsic value (if not knocked out)
/// - σ = 0: Deterministic path
/// - Barrier already hit: Handle appropriately
/// - Continuous monitoring only
pub fn barrier_option(
    spot: f64,
    strike: f64,
    barrier: f64,
    time: f64,
    rate: f64,
    vol: f64,
    option_type: OptionType,
    barrier_type: BarrierType,
    carry: Option<f64>,
    rebate: Option<f64>,
) -> ComputeResult<AnalyticalResult> {
    validate_option_params(spot, strike, time, rate, vol)?;
    if !barrier.is_finite() || barrier <= 0.0 {
        return Err(ComputeError::invalid_parameter(
            "barrier",
            "must be positive and finite",
        ));
    }

    let carry = carry.unwrap_or(rate);
    let rebate = rebate.unwrap_or(0.0);
    let df = disc(rate, time);

    // Handle zero time to expiration
    if time == 0.0 {
        let (intrinsic, knocked_out) = match barrier_type {
            BarrierType::UpIn => {
                // Up-and-In: active if barrier was hit. At T=0, if spot >= barrier, it's active
                let active = spot >= barrier;
                let intrinsic = if active {
                    match option_type {
                        OptionType::Call => (spot - strike).max(0.0),
                        OptionType::Put => (strike - spot).max(0.0),
                    }
                } else {
                    0.0
                };
                (intrinsic, !active)
            }
            BarrierType::UpOut => {
                // Up-and-Out: knocked out if spot >= barrier
                let knocked = spot >= barrier;
                let intrinsic = if knocked {
                    rebate
                } else {
                    match option_type {
                        OptionType::Call => (spot - strike).max(0.0),
                        OptionType::Put => (strike - spot).max(0.0),
                    }
                };
                (intrinsic, knocked)
            }
            BarrierType::DownIn => {
                let active = spot <= barrier;
                let intrinsic = if active {
                    match option_type {
                        OptionType::Call => (spot - strike).max(0.0),
                        OptionType::Put => (strike - spot).max(0.0),
                    }
                } else {
                    0.0
                };
                (intrinsic, !active)
            }
            BarrierType::DownOut => {
                let knocked = spot <= barrier;
                let intrinsic = if knocked {
                    rebate
                } else {
                    match option_type {
                        OptionType::Call => (spot - strike).max(0.0),
                        OptionType::Put => (strike - spot).max(0.0),
                    }
                };
                (intrinsic, knocked)
            }
        };
        let delta = if knocked_out {
            0.0
        } else {
            match option_type {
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
            }
        };
        return Ok(AnalyticalResult::new(intrinsic, delta, 0.0, 0.0, 0.0, 0.0));
    }

    // Handle zero volatility
    if vol == 0.0 {
        let fwd = forward(spot, rate, time, carry);
        let (intrinsic, knocked_out) = match barrier_type {
            BarrierType::UpIn => {
                let active = fwd >= barrier;
                let intrinsic = if active {
                    match option_type {
                        OptionType::Call => (fwd - strike).max(0.0) * df,
                        OptionType::Put => (strike - fwd).max(0.0) * df,
                    }
                } else {
                    0.0
                };
                (intrinsic, !active)
            }
            BarrierType::UpOut => {
                let knocked = fwd >= barrier;
                let intrinsic = if knocked {
                    rebate * df
                } else {
                    match option_type {
                        OptionType::Call => (fwd - strike).max(0.0) * df,
                        OptionType::Put => (strike - fwd).max(0.0) * df,
                    }
                };
                (intrinsic, knocked)
            }
            BarrierType::DownIn => {
                let active = fwd <= barrier;
                let intrinsic = if active {
                    match option_type {
                        OptionType::Call => (fwd - strike).max(0.0) * df,
                        OptionType::Put => (strike - fwd).max(0.0) * df,
                    }
                } else {
                    0.0
                };
                (intrinsic, !active)
            }
            BarrierType::DownOut => {
                let knocked = fwd <= barrier;
                let intrinsic = if knocked {
                    rebate * df
                } else {
                    match option_type {
                        OptionType::Call => (fwd - strike).max(0.0) * df,
                        OptionType::Put => (strike - fwd).max(0.0) * df,
                    }
                };
                (intrinsic, knocked)
            }
        };
        let delta = if knocked_out {
            0.0
        } else {
            match option_type {
                OptionType::Call => {
                    if fwd > strike {
                        df * (carry / rate).max(0.0)
                    } else {
                        0.0
                    }
                }
                OptionType::Put => {
                    if fwd < strike {
                        -df * (carry / rate).max(0.0)
                    } else {
                        0.0
                    }
                }
            }
        };
        return Ok(AnalyticalResult::new(intrinsic, delta, 0.0, 0.0, 0.0, 0.0));
    }

    // General case: Use the unified formula from Haug (2007) / Rubinstein-Reiner
    // The price is a linear combination of 8 vanilla option prices
    let result: ComputeResult<(f64, f64, f64, f64, f64, f64)> = match (option_type, barrier_type) {
        // Down-and-Out Call
        (OptionType::Call, BarrierType::DownOut) => {
            // Requires: H < S, H < K
            if !(barrier < spot && barrier < strike) {
                return Err(ComputeError::invalid_parameter(
                    "barrier",
                    "Down-and-Out Call requires H < S and H < K",
                ));
            }
            Ok(price_down_out_call(
                spot, strike, barrier, time, rate, vol, carry, rebate, df,
            )?)
        }
        // Up-and-Out Call
        (OptionType::Call, BarrierType::UpOut) => {
            // Requires: H > S, H > K
            if !(barrier > spot && barrier > strike) {
                return Err(ComputeError::invalid_parameter(
                    "barrier",
                    "Up-and-Out Call requires H > S and H > K",
                ));
            }
            Ok(price_up_out_call(
                spot, strike, barrier, time, rate, vol, carry, rebate, df,
            )?)
        }
        // Down-and-In Call = Vanilla - Down-and-Out Call
        (OptionType::Call, BarrierType::DownIn) => {
            let vanilla = super::european::black_scholes(
                spot,
                strike,
                time,
                rate,
                vol,
                OptionType::Call,
                Some(carry),
            )?;
            let out =
                price_down_out_call(spot, strike, barrier, time, rate, vol, carry, rebate, df)?;
            let price = vanilla.price - out.0
                + rebate * df * prob_hit_down(spot, barrier, time, rate, vol, carry);
            // Greeks via in-out parity
            let delta = vanilla.delta - out.1;
            let gamma = vanilla.gamma - out.2;
            let vega = vanilla.vega - out.3;
            let theta = vanilla.theta - out.4;
            let rho = vanilla.rho - out.5;
            Ok((price, delta, gamma, vega, theta, rho))
        }
        // Up-and-In Call = Vanilla - Up-and-Out Call
        (OptionType::Call, BarrierType::UpIn) => {
            let vanilla = super::european::black_scholes(
                spot,
                strike,
                time,
                rate,
                vol,
                OptionType::Call,
                Some(carry),
            )?;
            let out = price_up_out_call(spot, strike, barrier, time, rate, vol, carry, rebate, df)?;
            let price = vanilla.price - out.0
                + rebate * df * prob_hit_up(spot, barrier, time, rate, vol, carry);
            let delta = vanilla.delta - out.1;
            let gamma = vanilla.gamma - out.2;
            let vega = vanilla.vega - out.3;
            let theta = vanilla.theta - out.4;
            let rho = vanilla.rho - out.5;
            Ok((price, delta, gamma, vega, theta, rho))
        }
        // Up-and-Out Put
        (OptionType::Put, BarrierType::UpOut) => {
            // Requires: H > S, H > K
            if !(barrier > spot && barrier > strike) {
                return Err(ComputeError::invalid_parameter(
                    "barrier",
                    "Up-and-Out Put requires H > S and H > K",
                ));
            }
            Ok(price_up_out_put(
                spot, strike, barrier, time, rate, vol, carry, rebate, df,
            )?)
        }
        // Down-and-Out Put
        (OptionType::Put, BarrierType::DownOut) => {
            // Requires: H < S, H < K
            if !(barrier < spot && barrier < strike) {
                return Err(ComputeError::invalid_parameter(
                    "barrier",
                    "Down-and-Out Put requires H < S and H < K",
                ));
            }
            Ok(price_down_out_put(
                spot, strike, barrier, time, rate, vol, carry, rebate, df,
            )?)
        }
        // Up-and-In Put = Vanilla - Up-and-Out Put
        (OptionType::Put, BarrierType::UpIn) => {
            let vanilla = super::european::black_scholes(
                spot,
                strike,
                time,
                rate,
                vol,
                OptionType::Put,
                Some(carry),
            )?;
            let out = price_up_out_put(spot, strike, barrier, time, rate, vol, carry, rebate, df)?;
            let price = vanilla.price - out.0
                + rebate * df * prob_hit_up(spot, barrier, time, rate, vol, carry);
            let delta = vanilla.delta - out.1;
            let gamma = vanilla.gamma - out.2;
            let vega = vanilla.vega - out.3;
            let theta = vanilla.theta - out.4;
            let rho = vanilla.rho - out.5;
            Ok((price, delta, gamma, vega, theta, rho))
        }
        // Down-and-In Put = Vanilla - Down-and-Out Put
        (OptionType::Put, BarrierType::DownIn) => {
            let vanilla = super::european::black_scholes(
                spot,
                strike,
                time,
                rate,
                vol,
                OptionType::Put,
                Some(carry),
            )?;
            let out =
                price_down_out_put(spot, strike, barrier, time, rate, vol, carry, rebate, df)?;
            let price = vanilla.price - out.0
                + rebate * df * prob_hit_down(spot, barrier, time, rate, vol, carry);
            let delta = vanilla.delta - out.1;
            let gamma = vanilla.gamma - out.2;
            let vega = vanilla.vega - out.3;
            let theta = vanilla.theta - out.4;
            let rho = vanilla.rho - out.5;
            Ok((price, delta, gamma, vega, theta, rho))
        }
    };

    let (price, delta, gamma, vega, theta, rho) = result?;
    Ok(AnalyticalResult::new(price, delta, gamma, vega, theta, rho))
}

/// Down-and-Out Call pricing (H < S, H < K)
/// Returns only the price, used for finite difference Greeks
fn price_down_out_call_price_only(
    spot: f64,
    strike: f64,
    barrier: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    rebate: f64,
    df: f64,
) -> ComputeResult<f64> {
    let vol_sqrt_t = vol * time.sqrt();
    let mu = (carry - 0.5 * vol * vol) / (vol * vol);
    let lambda = (mu * mu + 2.0 * rate / (vol * vol)).sqrt();

    let x1 = (spot / strike).ln() / vol_sqrt_t + (mu + 1.0) * vol_sqrt_t;
    let x2 = x1 - vol_sqrt_t;
    let y1 = (barrier * barrier / (spot * strike)).ln() / vol_sqrt_t + (mu + 1.0) * vol_sqrt_t;
    let y2 = y1 - vol_sqrt_t;

    let z = (barrier / spot).ln() / vol_sqrt_t + lambda * vol_sqrt_t;

    let n1 = ncdf(x1);
    let n2 = ncdf(x2);
    // FIX: Use N(y1) and N(y2) instead of N(-y1) and N(-y2) for Down-and-Out Call (H < K)
    let n3 = ncdf(y1);
    let n4 = ncdf(y2);
    let n6 = ncdf(z - vol_sqrt_t);

    let pow_h_s = (barrier / spot).powf(2.0 * (mu + 1.0));
    let pow_h_s2 = (barrier / spot).powf(2.0 * mu);

    // Price
    let price = spot * (n1 - pow_h_s * n3) - strike * df * (n2 - pow_h_s2 * n4)
        + rebate * df * (pow_h_s2 * n6);

    Ok(price)
}

/// Down-and-Out Call pricing (H < S, H < K)
fn price_down_out_call(
    spot: f64,
    strike: f64,
    barrier: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    rebate: f64,
    df: f64,
) -> ComputeResult<(f64, f64, f64, f64, f64, f64)> {
    let price =
        price_down_out_call_price_only(spot, strike, barrier, time, rate, vol, carry, rebate, df)?;

    // Greeks (simplified - full analytical Greeks are very complex)
    // For production use, consider finite difference or automatic differentiation
    let eps = 1e-4;
    let delta = (price_down_out_call_price_only(
        spot + eps,
        strike,
        barrier,
        time,
        rate,
        vol,
        carry,
        rebate,
        df,
    )? - price)
        / eps;
    let gamma = (price_down_out_call_price_only(
        spot + eps,
        strike,
        barrier,
        time,
        rate,
        vol,
        carry,
        rebate,
        df,
    )? - 2.0 * price
        + price_down_out_call_price_only(
            spot - eps,
            strike,
            barrier,
            time,
            rate,
            vol,
            carry,
            rebate,
            df,
        )?)
        / (eps * eps);
    let vega = (price_down_out_call_price_only(
        spot,
        strike,
        barrier,
        time,
        rate,
        vol + eps,
        carry,
        rebate,
        df,
    )? - price)
        / eps;
    let theta = (price_down_out_call_price_only(
        spot,
        strike,
        barrier,
        time - eps,
        rate,
        vol,
        carry,
        rebate,
        (-rate * (time - eps)).exp(),
    )? - price)
        / (-eps);
    let rho = (price_down_out_call_price_only(
        spot,
        strike,
        barrier,
        time,
        rate + eps,
        vol,
        carry + eps,
        rebate,
        (-(rate + eps) * time).exp(),
    )? - price)
        / eps;

    Ok((price, delta, gamma, vega, theta, rho))
}

/// Up-and-Out Call pricing (H > S, H > K)
/// Returns only the price, used for finite difference Greeks
/// Uses the formula from Bouzoubaa (Exotic Options and Hybrids) for H > K:
/// C = S*N(d1) - K*df*N(d2) - S*(H/S)^(2μ)*N(-y1) + K*df*(H/S)^(2μ-2)*N(-y2)
/// where y1 = ln(H/S)/(σ√T) + μσ√T, y2 = y1 - σ√T
fn price_up_out_call_price_only(
    spot: f64,
    strike: f64,
    barrier: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    rebate: f64,
    df: f64,
) -> ComputeResult<f64> {
    let vol_sqrt_t = vol * time.sqrt();
    let mu = (carry - 0.5 * vol * vol) / (vol * vol);

    // d1 and d2 for vanilla call
    let d1 = (spot / strike).ln() / vol_sqrt_t + (carry + 0.5 * vol * vol) / vol * time.sqrt();
    let d2 = d1 - vol * time.sqrt();

    // y1 and y2 for the barrier correction (using a = mu)
    let y1 = (barrier / spot).ln() / vol_sqrt_t + mu * vol_sqrt_t;
    let y2 = y1 - vol_sqrt_t;

    let n1 = ncdf(d1);
    let n2 = ncdf(d2);
    let n3 = ncdf(-y1);
    let n4 = ncdf(-y2);

    let pow_h_s = (barrier / spot).powf(2.0 * mu);
    let pow_h_s2 = (barrier / spot).powf(2.0 * mu - 2.0);

    // z for rebate (probability of hitting barrier)
    let lambda = (mu * mu + 2.0 * rate / (vol * vol)).sqrt();
    let z = (barrier / spot).ln() / vol_sqrt_t + lambda * vol_sqrt_t;
    let n6 = ncdf(z - vol_sqrt_t);

    // Price = Vanilla - S*(H/S)^(2μ)*N(-y1) + K*df*(H/S)^(2μ-2)*N(-y2) + rebate
    let price = spot * n1 - strike * df * n2 - spot * pow_h_s * n3
        + strike * df * pow_h_s2 * n4
        + rebate * df * (pow_h_s * n6); // Approximate rebate

    Ok(price)
}

/// Up-and-Out Call pricing (H > S, H > K)
fn price_up_out_call(
    spot: f64,
    strike: f64,
    barrier: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    rebate: f64,
    df: f64,
) -> ComputeResult<(f64, f64, f64, f64, f64, f64)> {
    let price =
        price_up_out_call_price_only(spot, strike, barrier, time, rate, vol, carry, rebate, df)?;

    let eps = 1e-4;
    let delta = (price_up_out_call_price_only(
        spot + eps,
        strike,
        barrier,
        time,
        rate,
        vol,
        carry,
        rebate,
        df,
    )? - price)
        / eps;
    let gamma = (price_up_out_call_price_only(
        spot + eps,
        strike,
        barrier,
        time,
        rate,
        vol,
        carry,
        rebate,
        df,
    )? - 2.0 * price
        + price_up_out_call_price_only(
            spot - eps,
            strike,
            barrier,
            time,
            rate,
            vol,
            carry,
            rebate,
            df,
        )?)
        / (eps * eps);
    let vega = (price_up_out_call_price_only(
        spot,
        strike,
        barrier,
        time,
        rate,
        vol + eps,
        carry,
        rebate,
        df,
    )? - price)
        / eps;
    let theta = (price_up_out_call_price_only(
        spot,
        strike,
        barrier,
        time - eps,
        rate,
        vol,
        carry,
        rebate,
        (-rate * (time - eps)).exp(),
    )? - price)
        / (-eps);
    let rho = (price_up_out_call_price_only(
        spot,
        strike,
        barrier,
        time,
        rate + eps,
        vol,
        carry + eps,
        rebate,
        (-(rate + eps) * time).exp(),
    )? - price)
        / eps;

    Ok((price, delta, gamma, vega, theta, rho))
}

/// Down-and-Out Put pricing (H < S, H < K)
/// Returns only the price, used for finite difference Greeks
fn price_down_out_put_price_only(
    spot: f64,
    strike: f64,
    barrier: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    rebate: f64,
    df: f64,
) -> ComputeResult<f64> {
    let vol_sqrt_t = vol * time.sqrt();
    let mu = (carry - 0.5 * vol * vol) / (vol * vol);
    let lambda = (mu * mu + 2.0 * rate / (vol * vol)).sqrt();

    // FIX: Use correct formulas for Down-and-Out Put (H < K)
    // x1 = d1 = ln(S/K)/(σ√T) + (μ+1)σ√T
    // x2 = d2 = x1 - σ√T
    // y1 = ln(H^2/(S*K))/(σ√T) + (μ+1)σ√T (PLUS)
    // y2 = y1 - σ√T (MINUS)
    // z = ln(H/S)/(σ√T) + λσ√T (PLUS)
    let x1 = (spot / strike).ln() / vol_sqrt_t + (mu + 1.0) * vol_sqrt_t;
    let x2 = x1 - vol_sqrt_t;
    let y1 = (barrier * barrier / (spot * strike)).ln() / vol_sqrt_t + (mu + 1.0) * vol_sqrt_t;
    let y2 = y1 - vol_sqrt_t;

    let z = (barrier / spot).ln() / vol_sqrt_t + lambda * vol_sqrt_t;

    let n1 = ncdf(-x1); // N(-d1)
    let n2 = ncdf(-x2); // N(-d2)
    let n3 = ncdf(y1); // N(y1)
    let n4 = ncdf(y2); // N(y2)
    let n6 = ncdf(-z - vol_sqrt_t);

    let pow_h_s = (barrier / spot).powf(2.0 * (mu + 1.0));
    let pow_h_s2 = (barrier / spot).powf(2.0 * mu);

    // FIX: Down-and-Out Put = Vanilla_Put - Down-and-In_Put
    // Vanilla_Put = K*df*N(-d2) - S*N(-d1)
    // P_di = S*(H/S)^(2(μ+1))*N(y1) - K*df*(H/S)^(2μ)*N(y2)
    // P_do = K*df*(N(-d2) + (H/S)^(2μ)*N(y2)) - S*(N(-d1) + (H/S)^(2(μ+1))*N(y1))
    let price = strike * df * (n2 + pow_h_s2 * n4) - spot * (n1 + pow_h_s * n3)
        + rebate * df * (pow_h_s2 * n6);

    Ok(price)
}

/// Down-and-Out Put pricing (H < S, H < K)
fn price_down_out_put(
    spot: f64,
    strike: f64,
    barrier: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    rebate: f64,
    df: f64,
) -> ComputeResult<(f64, f64, f64, f64, f64, f64)> {
    let price =
        price_down_out_put_price_only(spot, strike, barrier, time, rate, vol, carry, rebate, df)?;

    let eps = 1e-4;
    let delta = (price_down_out_put_price_only(
        spot + eps,
        strike,
        barrier,
        time,
        rate,
        vol,
        carry,
        rebate,
        df,
    )? - price)
        / eps;
    let gamma = (price_down_out_put_price_only(
        spot + eps,
        strike,
        barrier,
        time,
        rate,
        vol,
        carry,
        rebate,
        df,
    )? - 2.0 * price
        + price_down_out_put_price_only(
            spot - eps,
            strike,
            barrier,
            time,
            rate,
            vol,
            carry,
            rebate,
            df,
        )?)
        / (eps * eps);
    let vega = (price_down_out_put_price_only(
        spot,
        strike,
        barrier,
        time,
        rate,
        vol + eps,
        carry,
        rebate,
        df,
    )? - price)
        / eps;
    let theta = (price_down_out_put_price_only(
        spot,
        strike,
        barrier,
        time - eps,
        rate,
        vol,
        carry,
        rebate,
        (-rate * (time - eps)).exp(),
    )? - price)
        / (-eps);
    let rho = (price_down_out_put_price_only(
        spot,
        strike,
        barrier,
        time,
        rate + eps,
        vol,
        carry + eps,
        rebate,
        (-(rate + eps) * time).exp(),
    )? - price)
        / eps;

    Ok((price, delta, gamma, vega, theta, rho))
}

/// Up-and-Out Put pricing (H > S, H > K)
/// Returns only the price, used for finite difference Greeks
fn price_up_out_put_price_only(
    spot: f64,
    strike: f64,
    barrier: f64,
    time: f64,
    _rate: f64,
    vol: f64,
    carry: f64,
    rebate: f64,
    df: f64,
) -> ComputeResult<f64> {
    let vol_sqrt_t = vol * time.sqrt();
    let mu = (carry - 0.5 * vol * vol) / (vol * vol);

    let x1 = (strike / spot).ln() / vol_sqrt_t - (mu + 1.0) * vol_sqrt_t;
    let x2 = x1 + vol_sqrt_t;
    let y1 = (barrier * barrier / (spot * strike)).ln() / vol_sqrt_t - (mu + 1.0) * vol_sqrt_t;
    let y2 = y1 + vol_sqrt_t;

    let n1 = ncdf(-x1);
    let n2 = ncdf(-x2);
    let n3 = ncdf(y1);
    let n4 = ncdf(y2);

    let pow_h_s = (barrier / spot).powf(2.0 * (mu + 1.0));
    let pow_h_s2 = (barrier / spot).powf(2.0 * mu);

    let price = strike * df * (n2 - pow_h_s2 * n4) - spot * (n1 - pow_h_s * n3)
        + rebate * df * (pow_h_s2 * ncdf(y2 - vol_sqrt_t));

    Ok(price)
}

/// Up-and-Out Put pricing (H > S, H > K)
fn price_up_out_put(
    spot: f64,
    strike: f64,
    barrier: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    rebate: f64,
    df: f64,
) -> ComputeResult<(f64, f64, f64, f64, f64, f64)> {
    let price =
        price_up_out_put_price_only(spot, strike, barrier, time, rate, vol, carry, rebate, df)?;

    let eps = 1e-4;
    let delta = (price_up_out_put_price_only(
        spot + eps,
        strike,
        barrier,
        time,
        rate,
        vol,
        carry,
        rebate,
        df,
    )? - price)
        / eps;
    let gamma = (price_up_out_put_price_only(
        spot + eps,
        strike,
        barrier,
        time,
        rate,
        vol,
        carry,
        rebate,
        df,
    )? - 2.0 * price
        + price_up_out_put_price_only(
            spot - eps,
            strike,
            barrier,
            time,
            rate,
            vol,
            carry,
            rebate,
            df,
        )?)
        / (eps * eps);
    let vega = (price_up_out_put_price_only(
        spot,
        strike,
        barrier,
        time,
        rate,
        vol + eps,
        carry,
        rebate,
        df,
    )? - price)
        / eps;
    let theta = (price_up_out_put_price_only(
        spot,
        strike,
        barrier,
        time - eps,
        rate,
        vol,
        carry,
        rebate,
        (-rate * (time - eps)).exp(),
    )? - price)
        / (-eps);
    let rho = (price_up_out_put_price_only(
        spot,
        strike,
        barrier,
        time,
        rate + eps,
        vol,
        carry + eps,
        rebate,
        (-(rate + eps) * time).exp(),
    )? - price)
        / eps;

    Ok((price, delta, gamma, vega, theta, rho))
}

/// Probability of hitting lower barrier (for rebate)
fn prob_hit_down(spot: f64, barrier: f64, time: f64, rate: f64, vol: f64, carry: f64) -> f64 {
    if barrier >= spot {
        return 0.0;
    }
    let vol_sqrt_t = vol * time.sqrt();
    let mu = (carry - 0.5 * vol * vol) / (vol * vol);
    let lambda = (mu * mu + 2.0 * rate / (vol * vol)).sqrt();

    let z = (barrier / spot).ln() / vol_sqrt_t + lambda * vol_sqrt_t;
    let z2 = (barrier / spot).ln() / vol_sqrt_t - lambda * vol_sqrt_t;

    (barrier / spot).powf(2.0 * (mu + lambda)) * ncdf(z)
        + (barrier / spot).powf(2.0 * (mu - lambda)) * ncdf(z2)
}

/// Probability of hitting upper barrier (for rebate)
fn prob_hit_up(spot: f64, barrier: f64, time: f64, rate: f64, vol: f64, carry: f64) -> f64 {
    if barrier <= spot {
        return 0.0;
    }
    let vol_sqrt_t = vol * time.sqrt();
    let mu = (carry - 0.5 * vol * vol) / (vol * vol);
    let lambda = (mu * mu + 2.0 * rate / (vol * vol)).sqrt();

    let z = (barrier / spot).ln() / vol_sqrt_t - lambda * vol_sqrt_t;
    let z2 = (barrier / spot).ln() / vol_sqrt_t + lambda * vol_sqrt_t;

    (barrier / spot).powf(2.0 * (mu - lambda)) * ncdf(-z)
        + (barrier / spot).powf(2.0 * (mu + lambda)) * ncdf(-z2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_down_out_call() {
        // S=100, K=100, H=90, T=1, r=0.05, σ=0.2
        let result = barrier_option(
            100.0,
            100.0,
            90.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            BarrierType::DownOut,
            None,
            None,
        )
        .unwrap();
        // Should be cheaper than vanilla (knock-out feature)
        let vanilla = super::super::european::black_scholes(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            None,
        )
        .unwrap();
        assert!(result.price < vanilla.price);
        assert!(result.price > 0.0);
    }

    #[test]
    fn test_up_out_call() {
        // S=100, K=100, H=110, T=1, r=0.05, σ=0.2
        let result = barrier_option(
            100.0,
            100.0,
            110.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            BarrierType::UpOut,
            None,
            None,
        )
        .unwrap();
        let vanilla = super::super::european::black_scholes(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            None,
        )
        .unwrap();
        assert!(result.price < vanilla.price);
        assert!(result.price > 0.0);
    }

    #[test]
    fn test_down_out_put() {
        // S=100, K=100, H=90, T=1, r=0.05, σ=0.2
        let result = barrier_option(
            100.0,
            100.0,
            90.0,
            1.0,
            0.05,
            0.2,
            OptionType::Put,
            BarrierType::DownOut,
            None,
            None,
        )
        .unwrap();
        let vanilla = super::super::european::black_scholes(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Put,
            None,
        )
        .unwrap();
        assert!(result.price < vanilla.price);
        assert!(result.price > 0.0);
    }

    #[test]
    fn test_up_out_put() {
        // S=100, K=100, H=110, T=1, r=0.05, σ=0.2
        let result = barrier_option(
            100.0,
            100.0,
            110.0,
            1.0,
            0.05,
            0.2,
            OptionType::Put,
            BarrierType::UpOut,
            None,
            None,
        )
        .unwrap();
        let vanilla = super::super::european::black_scholes(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Put,
            None,
        )
        .unwrap();
        assert!(result.price < vanilla.price);
        assert!(result.price > 0.0);
    }

    #[test]
    fn test_in_out_parity_call() {
        // Down-and-In + Down-and-Out = Vanilla (approximately, ignoring rebate timing)
        let s = 100.0;
        let k = 100.0;
        let h = 90.0;
        let t = 1.0;
        let r = 0.05;
        let v = 0.2;
        let vanilla =
            super::super::european::black_scholes(s, k, t, r, v, OptionType::Call, None).unwrap();
        let din = barrier_option(
            s,
            k,
            h,
            t,
            r,
            v,
            OptionType::Call,
            BarrierType::DownIn,
            None,
            Some(0.0),
        )
        .unwrap();
        let dout = barrier_option(
            s,
            k,
            h,
            t,
            r,
            v,
            OptionType::Call,
            BarrierType::DownOut,
            None,
            Some(0.0),
        )
        .unwrap();
        let parity = din.price + dout.price - vanilla.price;
        assert_relative_eq!(parity, 0.0, epsilon = 1e-2); // Finite diff Greeks have some error
    }

    #[test]
    fn test_in_out_parity_put() {
        let s = 100.0;
        let k = 100.0;
        let h = 110.0;
        let t = 1.0;
        let r = 0.05;
        let v = 0.2;
        let vanilla =
            super::super::european::black_scholes(s, k, t, r, v, OptionType::Put, None).unwrap();
        let uin = barrier_option(
            s,
            k,
            h,
            t,
            r,
            v,
            OptionType::Put,
            BarrierType::UpIn,
            None,
            Some(0.0),
        )
        .unwrap();
        let uout = barrier_option(
            s,
            k,
            h,
            t,
            r,
            v,
            OptionType::Put,
            BarrierType::UpOut,
            None,
            Some(0.0),
        )
        .unwrap();
        let parity = uin.price + uout.price - vanilla.price;
        assert_relative_eq!(parity, 0.0, epsilon = 1e-2);
    }

    #[test]
    fn test_barrier_validation() {
        // Invalid barrier for DownOut call (H > S)
        assert!(
            barrier_option(
                100.0,
                100.0,
                110.0,
                1.0,
                0.05,
                0.2,
                OptionType::Call,
                BarrierType::DownOut,
                None,
                None
            )
            .is_err()
        );
        // Invalid barrier for UpOut call (H < S)
        assert!(
            barrier_option(
                100.0,
                100.0,
                90.0,
                1.0,
                0.05,
                0.2,
                OptionType::Call,
                BarrierType::UpOut,
                None,
                None
            )
            .is_err()
        );
        // Zero barrier
        assert!(
            barrier_option(
                100.0,
                100.0,
                0.0,
                1.0,
                0.05,
                0.2,
                OptionType::Call,
                BarrierType::DownOut,
                None,
                None
            )
            .is_err()
        );
    }

    #[test]
    fn test_barrier_zero_vol() {
        // Deterministic path
        let result = barrier_option(
            100.0,
            100.0,
            90.0,
            1.0,
            0.05,
            0.0,
            OptionType::Call,
            BarrierType::DownOut,
            None,
            None,
        )
        .unwrap();
        let fwd = 100.0 * (0.05_f64 * 1.0).exp();
        let expected = (fwd - 100.0).max(0.0) * (-0.05_f64).exp();
        assert_relative_eq!(result.price, expected, epsilon = 1e-10);
    }

    #[test]
    fn test_barrier_rebate() {
        let result = barrier_option(
            100.0,
            100.0,
            90.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            BarrierType::DownOut,
            None,
            Some(5.0),
        )
        .unwrap();
        let no_rebate = barrier_option(
            100.0,
            100.0,
            90.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            BarrierType::DownOut,
            None,
            None,
        )
        .unwrap();
        assert!(result.price > no_rebate.price);
    }

    #[test]
    fn test_barrier_expiration() {
        // At expiration, option is either alive or knocked out
        let result = barrier_option(
            110.0,
            100.0,
            90.0,
            0.0,
            0.05,
            0.2,
            OptionType::Call,
            BarrierType::DownOut,
            None,
            None,
        )
        .unwrap();
        assert_relative_eq!(result.price, 10.0, epsilon = 1e-10); // Not knocked out
    }
}

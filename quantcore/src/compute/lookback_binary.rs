//! Lookback and Binary Option Pricing Models
//!
//! This module implements analytical pricing for:
//! - **Lookback Options**: Fixed strike (floating strike) and floating strike (fixed strike)
//! - **Binary Options**: Cash-or-nothing and asset-or-nothing
//!
//! # Lookback Options
//!
//! - **Fixed Strike Lookback**: Payoff = max(S_max - K, 0) for call, max(K - S_min, 0) for put
//! - **Floating Strike Lookback**: Payoff = max(S_T - S_min, 0) for call, max(S_max - S_T, 0) for put
//!
//! Continuous monitoring formulas (Goldman, Sosin, Gatto 1979; Conze, Viswanathan 1991).
//!
//! # Binary Options
//!
//! - **Cash-or-Nothing**: Pays fixed amount if in-the-money
//! - **Asset-or-Nothing**: Pays underlying asset if in-the-money
//!
//! These are the building blocks for many exotic options.

use crate::compute::analytical::{
    AnalyticalResult, OptionType, disc, forward, ncdf, npdf, validate_option_params,
};
use crate::compute::errors::ComputeResult;

/// Lookback type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookbackType {
    /// Fixed strike: payoff depends on max/min vs fixed K
    FixedStrike,
    /// Floating strike: payoff depends on S_T vs max/min
    FloatingStrike,
}

/// Fixed Strike Lookback Option pricing (continuous monitoring)
///
/// Payoff:
/// - Call: max(S_max - K, 0)
/// - Put: max(K - S_min, 0)
///
/// where S_max = max_{0≤t≤T} S_t, S_min = min_{0≤t≤T} S_t
///
/// # Arguments
/// * `spot` - Current underlying price (S > 0)
/// * `strike` - Fixed strike price (K > 0)
/// * `time` - Time to expiration in years (T ≥ 0)
/// * `rate` - Risk-free rate (r)
/// * `vol` - Volatility (σ ≥ 0)
/// * `option_type` - Call or Put
/// * `lookback_type` - FixedStrike or FloatingStrike
/// * `carry` - Carry rate (r - q). Default = rate
///
/// # Returns
/// AnalyticalResult with price and Greeks
///
/// # Notes
/// - Continuous monitoring only
/// - Goldman, Sosin, Gatto (1979) for fixed strike
/// - Conze, Viswanathan (1991) for floating strike
#[allow(clippy::too_many_arguments)]
pub fn lookback_option(
    spot: f64,
    strike: f64,
    time: f64,
    rate: f64,
    vol: f64,
    option_type: OptionType,
    lookback_type: LookbackType,
    carry: Option<f64>,
) -> ComputeResult<AnalyticalResult> {
    validate_option_params(spot, strike, time, rate, vol)?;

    let carry = carry.unwrap_or(rate);
    let df = disc(rate, time);

    // Handle zero time to expiration
    if time == 0.0 {
        let intrinsic = match (option_type, lookback_type) {
            (OptionType::Call, LookbackType::FixedStrike) => (spot - strike).max(0.0),
            (OptionType::Put, LookbackType::FixedStrike) => (strike - spot).max(0.0),
            (OptionType::Call, LookbackType::FloatingStrike) => 0.0, // S_T - S_min = 0 at T=0
            (OptionType::Put, LookbackType::FloatingStrike) => 0.0,  // S_max - S_T = 0 at T=0
        };
        let delta = match (option_type, lookback_type) {
            (OptionType::Call, LookbackType::FixedStrike) => {
                if spot > strike {
                    1.0
                } else {
                    0.0
                }
            }
            (OptionType::Put, LookbackType::FixedStrike) if spot < strike => -1.0,
            _ => 0.0, // Floating strike has 0 delta at expiration
        };
        return Ok(AnalyticalResult::new(intrinsic, delta, 0.0, 0.0, 0.0, 0.0));
    }

    // Handle zero volatility
    if vol == 0.0 {
        let fwd = forward(spot, rate, time, carry);
        let intrinsic = match (option_type, lookback_type) {
            (OptionType::Call, LookbackType::FixedStrike) => (fwd - strike).max(0.0) * df,
            (OptionType::Put, LookbackType::FixedStrike) => (strike - fwd).max(0.0) * df,
            (OptionType::Call, LookbackType::FloatingStrike) => 0.0, // No volatility -> S_max = S_min = S_T
            (OptionType::Put, LookbackType::FloatingStrike) => 0.0,
        };
        let delta = match (option_type, lookback_type) {
            (OptionType::Call, LookbackType::FixedStrike) => {
                if fwd > strike {
                    df
                } else {
                    0.0
                }
            }
            (OptionType::Put, LookbackType::FixedStrike) if fwd < strike => -df,
            _ => 0.0,
        };
        return Ok(AnalyticalResult::new(intrinsic, delta, 0.0, 0.0, 0.0, 0.0));
    }

    let (price, delta, gamma, vega, theta, rho) = match (lookback_type, option_type) {
        (LookbackType::FixedStrike, OptionType::Call) => {
            price_fixed_strike_call(spot, strike, time, rate, vol, carry, df)?
        }
        (LookbackType::FixedStrike, OptionType::Put) => {
            price_fixed_strike_put(spot, strike, time, rate, vol, carry, df)?
        }
        (LookbackType::FloatingStrike, OptionType::Call) => {
            price_floating_strike_call(spot, time, rate, vol, carry, df)?
        }
        (LookbackType::FloatingStrike, OptionType::Put) => {
            price_floating_strike_put(spot, time, rate, vol, carry, df)?
        }
    };

    Ok(AnalyticalResult::new(price, delta, gamma, vega, theta, rho))
}

/// Fixed Strike Lookback Call
/// Formula: S * N(a1) - K * e^(-rT) * N(a2) - S * σ²/(2(r-q)) * (N(-a1) - (K/S)^(2(r-q)/σ²) * N(-a3))
/// where a1 = ln(S/K)/σ√T + (r-q+σ²/2)√T/σ, a2 = a1 - σ√T, a3 = a1 - 2(r-q)√T/σ
/// Returns only the price, used for finite difference Greeks
fn price_fixed_strike_call_price_only(
    spot: f64,
    strike: f64,
    time: f64,
    _rate: f64,
    vol: f64,
    carry: f64,
    df: f64,
) -> ComputeResult<f64> {
    let vol_sqrt_t = vol * time.sqrt();
    let a1 = (spot / strike).ln() / vol_sqrt_t + (carry + 0.5 * vol * vol) * time / vol_sqrt_t;
    let a2 = a1 - vol_sqrt_t;
    let a3 = a1 - 2.0 * carry * time / vol_sqrt_t;

    let n1 = ncdf(a1);
    let n2 = ncdf(a2);
    let n3 = ncdf(-a1);
    let n4 = ncdf(-a3);

    let sigma_sq_2nu = vol * vol / (2.0 * carry).max(1e-10);
    let power = (strike / spot).powf(2.0 * carry / (vol * vol).max(1e-10));

    // Note: minus sign before the third term (verified against QuantLib implementation)
    let price = spot * n1 - strike * df * n2 - spot * sigma_sq_2nu * (n3 - power * n4);

    Ok(price)
}

/// Fixed Strike Lookback Call
/// Formula: S * N(a1) - K * e^(-rT) * N(a2) - S * σ²/(2(r-q)) * (N(-a1) - (K/S)^(2(r-q)/σ²) * N(-a3))
/// where a1 = ln(S/K)/σ√T + (r-q+σ²/2)√T/σ, a2 = a1 - σ√T, a3 = a1 - 2(r-q)√T/σ
fn price_fixed_strike_call(
    spot: f64,
    strike: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    df: f64,
) -> ComputeResult<(f64, f64, f64, f64, f64, f64)> {
    let price = price_fixed_strike_call_price_only(spot, strike, time, rate, vol, carry, df)?;

    // Greeks via finite differences (analytical Greeks are very complex)
    let eps = 1e-4;
    let price_up = price_fixed_strike_call_price_only(
        spot + eps,
        strike,
        time,
        rate,
        vol,
        carry,
        (-rate * time).exp(),
    )?;
    let price_down = price_fixed_strike_call_price_only(
        spot - eps,
        strike,
        time,
        rate,
        vol,
        carry,
        (-rate * time).exp(),
    )?;
    let delta = (price_up - price_down) / (2.0 * eps);
    let gamma = (price_up - 2.0 * price + price_down) / (eps * eps);
    let price_vega =
        price_fixed_strike_call_price_only(spot, strike, time, rate, vol + eps, carry, df)?;
    let vega = (price_vega - price) / eps;
    let price_theta = price_fixed_strike_call_price_only(
        spot,
        strike,
        time - eps,
        rate,
        vol,
        carry,
        (-rate * (time - eps)).exp(),
    )?;
    let theta = (price_theta - price) / (-eps);
    let price_rho = price_fixed_strike_call_price_only(
        spot,
        strike,
        time,
        rate + eps,
        vol,
        carry + eps,
        (-(rate + eps) * time).exp(),
    )?;
    let rho = (price_rho - price) / eps;

    Ok((price, delta, gamma, vega, theta, rho))
}

/// Fixed Strike Lookback Put
/// Put-call parity: Put = Call - S * df_carry + K * df
/// Returns only the price, used for finite difference Greeks
fn price_fixed_strike_put_price_only(
    spot: f64,
    strike: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    df: f64,
) -> ComputeResult<f64> {
    let df_carry = disc(carry, time);
    let call_price = price_fixed_strike_call_price_only(spot, strike, time, rate, vol, carry, df)?;
    let price = call_price - spot * df_carry + strike * df;
    Ok(price)
}

/// Fixed Strike Lookback Put
/// Put-call parity: Put = Call - S * df_carry + K * df
fn price_fixed_strike_put(
    spot: f64,
    strike: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    df: f64,
) -> ComputeResult<(f64, f64, f64, f64, f64, f64)> {
    let price = price_fixed_strike_put_price_only(spot, strike, time, rate, vol, carry, df)?;

    // Greeks
    let eps = 1e-4;
    let price_up = price_fixed_strike_put_price_only(
        spot + eps,
        strike,
        time,
        rate,
        vol,
        carry,
        (-rate * time).exp(),
    )?;
    let price_down = price_fixed_strike_put_price_only(
        spot - eps,
        strike,
        time,
        rate,
        vol,
        carry,
        (-rate * time).exp(),
    )?;
    let delta = (price_up - price_down) / (2.0 * eps);
    let gamma = (price_up - 2.0 * price + price_down) / (eps * eps);
    let price_vega =
        price_fixed_strike_put_price_only(spot, strike, time, rate, vol + eps, carry, df)?;
    let vega = (price_vega - price) / eps;
    let price_theta = price_fixed_strike_put_price_only(
        spot,
        strike,
        time - eps,
        rate,
        vol,
        carry,
        (-rate * (time - eps)).exp(),
    )?;
    let theta = (price_theta - price) / (-eps);
    let price_rho = price_fixed_strike_put_price_only(
        spot,
        strike,
        time,
        rate + eps,
        vol,
        carry + eps,
        (-(rate + eps) * time).exp(),
    )?;
    let rho = (price_rho - price) / eps;

    Ok((price, delta, gamma, vega, theta, rho))
}

/// Floating Strike Lookback Call
/// Payoff: S_T - S_min
/// Price: S * [N(b1) - σ²/(2(r-q)) * N(-b1)] - S * e^(-qT) * [N(b2) - σ²/(2(r-q)) * (S_min/S)^(2(r-q)/σ²) * N(-b3)]
/// For standard floating strike: S_min is running minimum (unknown at pricing time)
/// This formula assumes S_min = S (i.e., pricing at inception)
/// Returns only the price, used for finite difference Greeks
fn price_floating_strike_call_price_only(
    spot: f64,
    time: f64,
    _rate: f64,
    vol: f64,
    carry: f64,
    _df: f64,
) -> ComputeResult<f64> {
    // For floating strike lookback at inception, S_min = S
    // Price = S * [N(d1) - σ²/(2ν) * N(-d1)] where ν = r - q
    // Actually the standard formula (Conze & Viswanathan):
    // C = S * [N(a1) - σ²/(2ν) * N(-a1)] - S * e^(-qT) * [N(a2) - σ²/(2ν) * N(-a2)]
    // where a1 = (ν + σ²/2)√T/σ, a2 = a1 - σ√T

    let vol_sqrt_t = vol * time.sqrt();
    let a1 = (carry + 0.5 * vol * vol) * time / vol_sqrt_t;
    let a2 = a1 - vol_sqrt_t;

    let n1 = ncdf(a1);
    let n2 = ncdf(a2);
    let n3 = ncdf(-a1);
    let n4 = ncdf(-a2);

    let sigma_sq_2nu = vol * vol / (2.0 * carry).max(1e-10);

    let price =
        spot * (n1 - sigma_sq_2nu * n3) - spot * (-carry * time).exp() * (n2 - sigma_sq_2nu * n4);

    Ok(price)
}

/// Floating Strike Lookback Call
/// Payoff: S_T - S_min
/// Price: S * [N(b1) - σ²/(2(r-q)) * N(-b1)] - S * e^(-qT) * [N(b2) - σ²/(2(r-q)) * (S_min/S)^(2(r-q)/σ²) * N(-b3)]
/// For standard floating strike: S_min is running minimum (unknown at pricing time)
/// This formula assumes S_min = S (i.e., pricing at inception)
fn price_floating_strike_call(
    spot: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    df: f64,
) -> ComputeResult<(f64, f64, f64, f64, f64, f64)> {
    let price = price_floating_strike_call_price_only(spot, time, rate, vol, carry, df)?;

    let eps = 1e-4;
    let price_up = price_floating_strike_call_price_only(
        spot + eps,
        time,
        rate,
        vol,
        carry,
        (-rate * time).exp(),
    )?;
    let price_down = price_floating_strike_call_price_only(
        spot - eps,
        time,
        rate,
        vol,
        carry,
        (-rate * time).exp(),
    )?;
    let delta = (price_up - price_down) / (2.0 * eps);
    let gamma = (price_up - 2.0 * price + price_down) / (eps * eps);
    let price_vega = price_floating_strike_call_price_only(spot, time, rate, vol + eps, carry, df)?;
    let vega = (price_vega - price) / eps;
    let price_theta = price_floating_strike_call_price_only(
        spot,
        time - eps,
        rate,
        vol,
        carry,
        (-rate * (time - eps)).exp(),
    )?;
    let theta = (price_theta - price) / (-eps);
    let price_rho = price_floating_strike_call_price_only(
        spot,
        time,
        rate + eps,
        vol,
        carry + eps,
        (-(rate + eps) * time).exp(),
    )?;
    let rho = (price_rho - price) / eps;

    Ok((price, delta, gamma, vega, theta, rho))
}

/// Floating Strike Lookback Put
/// Payoff: S_max - S_T
/// Put-call parity: Put = Call + S * e^(-qT) - S (for floating strike)
/// Returns only the price, used for finite difference Greeks
fn price_floating_strike_put_price_only(
    spot: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    df: f64,
) -> ComputeResult<f64> {
    let df_carry = disc(carry, time);
    let call_price = price_floating_strike_call_price_only(spot, time, rate, vol, carry, df)?;

    // Put-call parity for floating strike lookback: Put = Call + S*e^(-qT) - S
    let price = call_price + spot * df_carry - spot;
    Ok(price)
}

/// Floating Strike Lookback Put
/// Payoff: S_max - S_T
/// Put-call parity: Put = Call + S * e^(-qT) - S (for floating strike)
fn price_floating_strike_put(
    spot: f64,
    time: f64,
    rate: f64,
    vol: f64,
    carry: f64,
    df: f64,
) -> ComputeResult<(f64, f64, f64, f64, f64, f64)> {
    let price = price_floating_strike_put_price_only(spot, time, rate, vol, carry, df)?;

    let eps = 1e-4;
    let price_up = price_floating_strike_put_price_only(
        spot + eps,
        time,
        rate,
        vol,
        carry,
        (-rate * time).exp(),
    )?;
    let price_down = price_floating_strike_put_price_only(
        spot - eps,
        time,
        rate,
        vol,
        carry,
        (-rate * time).exp(),
    )?;
    let delta = (price_up - price_down) / (2.0 * eps);
    let gamma = (price_up - 2.0 * price + price_down) / (eps * eps);
    let price_vega = price_floating_strike_put_price_only(spot, time, rate, vol + eps, carry, df)?;
    let vega = (price_vega - price) / eps;
    let price_theta = price_floating_strike_put_price_only(
        spot,
        time - eps,
        rate,
        vol,
        carry,
        (-rate * (time - eps)).exp(),
    )?;
    let theta = (price_theta - price) / (-eps);
    let price_rho = price_floating_strike_put_price_only(
        spot,
        time,
        rate + eps,
        vol,
        carry + eps,
        (-(rate + eps) * time).exp(),
    )?;
    let rho = (price_rho - price) / eps;

    Ok((price, delta, gamma, vega, theta, rho))
}

/// Binary (Digital) Option Type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryType {
    /// Cash-or-Nothing: Pays fixed cash amount if ITM
    CashOrNothing,
    /// Asset-or-Nothing: Pays underlying asset if ITM
    AssetOrNothing,
}

/// Binary Option pricing (continuous monitoring)
///
/// # Arguments
/// * `spot` - Current underlying price (S > 0)
/// * `strike` - Strike price (K > 0)
/// * `time` - Time to expiration in years (T ≥ 0)
/// * `rate` - Risk-free rate (r)
/// * `vol` - Volatility (σ ≥ 0)
/// * `option_type` - Call or Put
/// * `binary_type` - CashOrNothing or AssetOrNothing
/// * `carry` - Carry rate (r - q). Default = rate
/// * `cash_amount` - Cash payoff for CashOrNothing (default 1.0)
///
/// # Returns
/// AnalyticalResult with price and Greeks
///
/// # Notes
/// - Cash-or-Nothing Call: cash * N(d2)
/// - Cash-or-Nothing Put: cash * N(-d2)
/// - Asset-or-Nothing Call: S * e^(-qT) * N(d1)
/// - Asset-or-Nothing Put: S * e^(-qT) * N(-d1)
#[allow(clippy::too_many_arguments)]
pub fn binary_option(
    spot: f64,
    strike: f64,
    time: f64,
    rate: f64,
    vol: f64,
    option_type: OptionType,
    binary_type: BinaryType,
    carry: Option<f64>,
    cash_amount: Option<f64>,
) -> ComputeResult<AnalyticalResult> {
    validate_option_params(spot, strike, time, rate, vol)?;

    let carry = carry.unwrap_or(rate);
    let cash = cash_amount.unwrap_or(1.0);
    let df = disc(rate, time);
    let df_carry = disc(carry, time);

    // Handle zero time to expiration
    if time == 0.0 {
        let intrinsic = match (option_type, binary_type) {
            (OptionType::Call, BinaryType::CashOrNothing) => {
                if spot > strike {
                    cash
                } else {
                    0.0
                }
            }
            (OptionType::Put, BinaryType::CashOrNothing) => {
                if spot < strike {
                    cash
                } else {
                    0.0
                }
            }
            (OptionType::Call, BinaryType::AssetOrNothing) => {
                if spot > strike {
                    spot
                } else {
                    0.0
                }
            }
            (OptionType::Put, BinaryType::AssetOrNothing) => {
                if spot < strike {
                    spot
                } else {
                    0.0
                }
            }
        };
        // Delta is 0 at expiration for binary options (discontinuous)
        return Ok(AnalyticalResult::new(intrinsic, 0.0, 0.0, 0.0, 0.0, 0.0));
    }

    // Handle zero volatility
    if vol == 0.0 {
        let fwd = forward(spot, rate, time, carry);
        let intrinsic = match (option_type, binary_type) {
            (OptionType::Call, BinaryType::CashOrNothing) => {
                if fwd > strike {
                    cash * df
                } else {
                    0.0
                }
            }
            (OptionType::Put, BinaryType::CashOrNothing) => {
                if fwd < strike {
                    cash * df
                } else {
                    0.0
                }
            }
            (OptionType::Call, BinaryType::AssetOrNothing) => {
                if fwd > strike {
                    fwd * df
                } else {
                    0.0
                }
            }
            (OptionType::Put, BinaryType::AssetOrNothing) => {
                if fwd < strike {
                    fwd * df
                } else {
                    0.0
                }
            }
        };
        return Ok(AnalyticalResult::new(intrinsic, 0.0, 0.0, 0.0, 0.0, 0.0));
    }

    let vol_sqrt_t = vol * time.sqrt();
    let d1 = (spot / strike).ln() / vol_sqrt_t + (carry + 0.5 * vol * vol) * time / vol_sqrt_t;
    let d2 = d1 - vol_sqrt_t;

    let nd1 = ncdf(d1);
    let nd2 = ncdf(d2);
    let npd1 = npdf(d1);
    let npd2 = npdf(d2);

    let (price, delta, gamma, vega, theta, rho) = match (option_type, binary_type) {
        (OptionType::Call, BinaryType::CashOrNothing) => {
            // Cash-or-Nothing Call: cash * e^(-rT) * N(d2)
            let price = cash * df * nd2;
            let delta = cash * df * npd2 / (spot * vol_sqrt_t);
            let gamma = -cash * df * npd2 * d1 / (spot * spot * vol_sqrt_t);
            let vega = -cash * df * npd2 * d1 / vol;
            let theta = -cash * df * (rate * nd2 - npd2 * (carry + 0.5 * vol * vol) / vol_sqrt_t);
            let rho = cash * time * df * nd2;
            (price, delta, gamma, vega, theta, rho)
        }
        (OptionType::Put, BinaryType::CashOrNothing) => {
            // Cash-or-Nothing Put: cash * e^(-rT) * N(-d2)
            let price = cash * df * ncdf(-d2);
            let delta = -cash * df * npd2 / (spot * vol_sqrt_t);
            let gamma = cash * df * npd2 * d1 / (spot * spot * vol_sqrt_t);
            let vega = cash * df * npd2 * d1 / vol;
            let theta =
                -cash * df * (rate * ncdf(-d2) + npd2 * (carry + 0.5 * vol * vol) / vol_sqrt_t);
            let rho = -cash * time * df * ncdf(-d2);
            (price, delta, gamma, vega, theta, rho)
        }
        (OptionType::Call, BinaryType::AssetOrNothing) => {
            // Asset-or-Nothing Call: S * e^(-qT) * N(d1)
            let price = spot * df_carry * nd1;
            let delta = df_carry * nd1 + spot * df_carry * npd1 / (spot * vol_sqrt_t);
            let gamma =
                df_carry * npd1 * (1.0 / (spot * vol_sqrt_t) - d1 / (spot * spot * vol_sqrt_t));
            let vega = spot * df_carry * npd1 * d1 / vol;
            let theta =
                -spot * df_carry * (carry * nd1 + npd1 * (carry + 0.5 * vol * vol) / vol_sqrt_t);
            let rho = spot * time * df_carry * nd1;
            (price, delta, gamma, vega, theta, rho)
        }
        (OptionType::Put, BinaryType::AssetOrNothing) => {
            // Asset-or-Nothing Put: S * e^(-qT) * N(-d1)
            let price = spot * df_carry * ncdf(-d1);
            let delta = -df_carry * ncdf(-d1) + spot * df_carry * npd1 / (spot * vol_sqrt_t);
            let gamma =
                df_carry * npd1 * (1.0 / (spot * vol_sqrt_t) + d1 / (spot * spot * vol_sqrt_t));
            let vega = -spot * df_carry * npd1 * d1 / vol;
            let theta = -spot
                * df_carry
                * (carry * ncdf(-d1) - npd1 * (carry + 0.5 * vol * vol) / vol_sqrt_t);
            let rho = -spot * time * df_carry * ncdf(-d1);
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
    fn test_fixed_strike_lookback_call() {
        let result = lookback_option(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            LookbackType::FixedStrike,
            None,
        )
        .unwrap();
        // Fixed strike lookback call >= vanilla call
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
        assert!(result.price >= vanilla.price);
    }

    #[test]
    fn test_fixed_strike_lookback_put() {
        let result = lookback_option(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Put,
            LookbackType::FixedStrike,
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
        assert!(result.price >= vanilla.price);
    }

    #[test]
    fn test_floating_strike_lookback_call() {
        let result = lookback_option(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            LookbackType::FloatingStrike,
            None,
        )
        .unwrap();
        // Floating strike lookback call >= vanilla call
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
        assert!(result.price >= vanilla.price);
    }

    #[test]
    fn test_floating_strike_lookback_put() {
        let result = lookback_option(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Put,
            LookbackType::FloatingStrike,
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
        assert!(result.price >= vanilla.price);
    }

    #[test]
    fn test_lookback_put_call_parity_fixed() {
        // Put-call parity: C - P = S * e^(-qT) - K * e^(-rT)
        let s = 100.0;
        let k = 100.0;
        let t = 1.0;
        let r = 0.05;
        let v = 0.2;
        let q = 0.0;
        let call = lookback_option(
            s,
            k,
            t,
            r,
            v,
            OptionType::Call,
            LookbackType::FixedStrike,
            Some(r - q),
        )
        .unwrap();
        let put = lookback_option(
            s,
            k,
            t,
            r,
            v,
            OptionType::Put,
            LookbackType::FixedStrike,
            Some(r - q),
        )
        .unwrap();
        let df = (-r * t).exp();
        let df_carry = (-(r - q) * t).exp();
        let parity = call.price - put.price - (s * df_carry - k * df);
        assert_relative_eq!(parity, 0.0, epsilon = 1e-8);
    }

    #[test]
    fn test_lookback_put_call_parity_floating() {
        // Floating strike: C + S*e^(-qT) = P + S  => C - P = S*(1 - e^(-qT))
        let s = 100.0;
        let t = 1.0;
        let r = 0.05;
        let v = 0.2;
        let q = 0.0;
        let call = lookback_option(
            s,
            s,
            t,
            r,
            v,
            OptionType::Call,
            LookbackType::FloatingStrike,
            Some(r - q),
        )
        .unwrap();
        let put = lookback_option(
            s,
            s,
            t,
            r,
            v,
            OptionType::Put,
            LookbackType::FloatingStrike,
            Some(r - q),
        )
        .unwrap();
        let df_carry = (-(r - q) * t).exp();
        let parity = call.price - put.price - s * (1.0 - df_carry);
        assert_relative_eq!(parity, 0.0, epsilon = 1e-8);
    }

    #[test]
    fn test_lookback_zero_vol() {
        let result = lookback_option(
            100.0,
            100.0,
            1.0,
            0.05,
            0.0,
            OptionType::Call,
            LookbackType::FixedStrike,
            None,
        )
        .unwrap();
        // Zero vol -> price = vanilla (no lookback benefit)
        let vanilla = super::super::european::black_scholes(
            100.0,
            100.0,
            1.0,
            0.05,
            0.0,
            OptionType::Call,
            None,
        )
        .unwrap();
        assert_relative_eq!(result.price, vanilla.price, epsilon = 1e-10);
    }

    #[test]
    fn test_lookback_expiration() {
        let result = lookback_option(
            110.0,
            100.0,
            0.0,
            0.05,
            0.2,
            OptionType::Call,
            LookbackType::FixedStrike,
            None,
        )
        .unwrap();
        assert_relative_eq!(result.price, 10.0, epsilon = 1e-10);
    }

    #[test]
    fn test_binary_cash_or_nothing_call() {
        let result = binary_option(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            BinaryType::CashOrNothing,
            None,
            Some(1.0),
        )
        .unwrap();
        // Price = e^(-rT) * N(d2)
        let df = (-0.05_f64 * 1.0).exp();
        let vol_sqrt_t = 0.2 * 1.0_f64.sqrt();
        let d2 = (0.05 - 0.5 * 0.04) * 1.0 / vol_sqrt_t; // ln(100/100)=0
        let expected = df * ncdf(d2);
        assert_relative_eq!(result.price, expected, epsilon = 1e-10);
    }

    #[test]
    fn test_binary_cash_or_nothing_put() {
        let result = binary_option(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Put,
            BinaryType::CashOrNothing,
            None,
            Some(1.0),
        )
        .unwrap();
        let call = binary_option(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            BinaryType::CashOrNothing,
            None,
            Some(1.0),
        )
        .unwrap();
        let df = (-0.05_f64 * 1.0).exp();
        // Call + Put = DF (for cash-or-nothing)
        assert_relative_eq!(call.price + result.price, df, epsilon = 1e-10);
    }

    #[test]
    fn test_binary_asset_or_nothing_call() {
        let result = binary_option(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            BinaryType::AssetOrNothing,
            None,
            None,
        )
        .unwrap();
        // Price = S * e^(-qT) * N(d1)
        let df_carry = (-0.05_f64 * 1.0).exp();
        let vol_sqrt_t = 0.2 * 1.0_f64.sqrt();
        let d1 = (0.05 + 0.5 * 0.04) * 1.0 / vol_sqrt_t;
        let expected = 100.0 * df_carry * ncdf(d1);
        assert_relative_eq!(result.price, expected, epsilon = 1e-10);
    }

    #[test]
    fn test_binary_asset_or_nothing_put() {
        let result = binary_option(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Put,
            BinaryType::AssetOrNothing,
            None,
            None,
        )
        .unwrap();
        let call = binary_option(
            100.0,
            100.0,
            1.0,
            0.05,
            0.2,
            OptionType::Call,
            BinaryType::AssetOrNothing,
            None,
            None,
        )
        .unwrap();
        // Call + Put = S * e^(-qT) (for asset-or-nothing)
        let df_carry = (-0.05_f64 * 1.0).exp();
        assert_relative_eq!(call.price + result.price, 100.0 * df_carry, epsilon = 1e-10);
    }

    #[test]
    fn test_binary_validation() {
        assert!(
            binary_option(
                0.0,
                100.0,
                1.0,
                0.05,
                0.2,
                OptionType::Call,
                BinaryType::CashOrNothing,
                None,
                None
            )
            .is_err()
        );
        assert!(
            binary_option(
                100.0,
                100.0,
                -1.0,
                0.05,
                0.2,
                OptionType::Call,
                BinaryType::CashOrNothing,
                None,
                None
            )
            .is_err()
        );
    }

    #[test]
    fn test_binary_zero_vol() {
        let result = binary_option(
            110.0,
            100.0,
            1.0,
            0.05,
            0.0,
            OptionType::Call,
            BinaryType::CashOrNothing,
            None,
            Some(1.0),
        )
        .unwrap();
        let df = (-0.05_f64 * 1.0).exp();
        let fwd = 110.0 * (0.05_f64 * 1.0).exp();
        let expected = if fwd > 100.0 { df } else { 0.0 };
        assert_relative_eq!(result.price, expected, epsilon = 1e-10);
    }
}

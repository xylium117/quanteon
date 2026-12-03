//! Shared mathematical helpers for Qalibrate models (complex ops, BS pricing/IV, CF integration).

use crate::error::{ModelError, Result};
use crate::problem::OptionObservation;

/// Complex number `(re, im)` for characteristic function evaluation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct C64 {
    pub re: f64,
    pub im: f64,
}

impl C64 {
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn c_add(self, o: Self) -> Self {
        Self::new(self.re + o.re, self.im + o.im)
    }

    pub fn c_sub(self, o: Self) -> Self {
        Self::new(self.re - o.re, self.im - o.im)
    }

    pub fn c_mul(self, o: Self) -> Self {
        Self::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }

    pub fn scale(self, s: f64) -> Self {
        Self::new(self.re * s, self.im * s)
    }

    pub fn c_div(self, o: Self) -> Self {
        let denom = (o.re * o.re + o.im * o.im).max(1e-300);
        Self::new(
            (self.re * o.re + self.im * o.im) / denom,
            (self.im * o.re - self.re * o.im) / denom,
        )
    }

    pub fn exp(self) -> Self {
        let e = self.re.clamp(-700.0, 700.0).exp();
        Self::new(e * self.im.cos(), e * self.im.sin())
    }

    pub fn ln(self) -> Self {
        let r = (self.re * self.re + self.im * self.im).sqrt().max(1e-300);
        Self::new(r.ln(), self.im.atan2(self.re))
    }

    pub fn sqrt(self) -> Self {
        let r = (self.re * self.re + self.im * self.im).sqrt();
        let theta = 0.5 * self.im.atan2(self.re);
        let mag = r.sqrt();
        Self::new(mag * theta.cos(), mag * theta.sin())
    }
}

pub fn norm_cdf(x: f64) -> f64 {
    0.5 * (1.0 + erf_approx(x / std::f64::consts::SQRT_2))
}

pub fn norm_pdf(x: f64) -> f64 {
    (-0.5 * x * x).exp() / (2.0 * std::f64::consts::PI).sqrt()
}

fn erf_approx(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-x * x).exp();
    sign * y
}

/// Black-Scholes European option price.
pub fn bs_price(spot: f64, strike: f64, t: f64, r: f64, q: f64, vol: f64, is_call: bool) -> f64 {
    if t <= 0.0 || vol <= 0.0 {
        let df_r = (-r * t).exp();
        let df_q = (-q * t).exp();
        return if is_call {
            (spot * df_q - strike * df_r).max(0.0)
        } else {
            (strike * df_r - spot * df_q).max(0.0)
        };
    }
    let sqrt_t = t.sqrt();
    let d1 = ((spot / strike).ln() + (r - q + 0.5 * vol * vol) * t) / (vol * sqrt_t);
    let d2 = d1 - vol * sqrt_t;
    let df_r = (-r * t).exp();
    let df_q = (-q * t).exp();
    if is_call {
        spot * df_q * norm_cdf(d1) - strike * df_r * norm_cdf(d2)
    } else {
        strike * df_r * norm_cdf(-d2) - spot * df_q * norm_cdf(-d1)
    }
}

/// Invert Black-Scholes price to implied volatility via safeguarded Newton-Raphson + bisection.
pub fn bs_implied_vol(obs: &OptionObservation, price: f64) -> Result<f64> {
    let mut lo = 1e-4;
    let mut hi = 4.0;
    let mut vol = 0.25;
    for _ in 0..60 {
        let p = bs_price(
            obs.spot,
            obs.strike,
            obs.maturity,
            obs.rate,
            obs.dividend_yield,
            vol,
            obs.is_call,
        );
        let diff = p - price;
        if diff.abs() < 1e-8 {
            return Ok(vol);
        }
        if diff > 0.0 {
            hi = vol;
        } else {
            lo = vol;
        }
        let sqrt_t = obs.maturity.sqrt();
        let d1 = ((obs.spot / obs.strike).ln()
            + (obs.rate - obs.dividend_yield + 0.5 * vol * vol) * obs.maturity)
            / (vol * sqrt_t);
        let vega = obs.spot * (-obs.dividend_yield * obs.maturity).exp() * norm_pdf(d1) * sqrt_t;
        if vega > 1e-8 {
            let next = vol - diff / vega;
            if next > lo && next < hi {
                vol = next;
            } else {
                vol = 0.5 * (lo + hi);
            }
        } else {
            vol = 0.5 * (lo + hi);
        }
    }
    Ok(vol)
}

/// Price a European option from a log-spot characteristic function `phi(u)` using Lewis (2001) formula.
pub fn price_from_cf<F>(obs: &OptionObservation, cf: F) -> Result<f64>
where
    F: Fn(f64, f64) -> Result<(f64, f64)>,
{
    let t = obs.maturity;
    let k_log =
        (obs.spot * (-obs.dividend_yield * t).exp() / (obs.strike * (-obs.rate * t).exp())).ln();
    let n_pts = 96usize;
    let u_max = 60.0;
    let du = u_max / n_pts as f64;
    let mut integral = 0.0;

    for i in 1..=n_pts {
        let u = (i as f64 - 0.5) * du;
        // Evaluate phi(u - 0.5i)
        let (re, im) = cf(u, -0.5)?;
        let phi = C64::new(re, im);
        let phase = C64::new(0.0, u * k_log).exp();
        let num = phase.c_mul(phi);
        let denom = u * u + 0.25;
        integral += (num.re / denom) * du;
    }

    let df_q = (-obs.dividend_yield * t).exp();
    let df_r = (-obs.rate * t).exp();
    let call = obs.spot * df_q
        - (obs.spot * obs.strike * df_q * df_r).sqrt() * integral / std::f64::consts::PI;
    let call = call.max(0.0);
    if obs.is_call {
        Ok(call)
    } else {
        Ok((call - obs.spot * df_q + obs.strike * df_r).max(0.0))
    }
}

/// Compute weighted SSE / implied-vol objective for option observations.
pub fn option_calibration_objective<F>(
    observations: &[OptionObservation],
    weighted: bool,
    mut eval_obs: F,
) -> Result<f64>
where
    F: FnMut(&OptionObservation) -> Result<(f64, f64)>, // returns (model_val, target_val)
{
    let mut sse = 0.0;
    for obs in observations {
        let (model_v, target_v) = eval_obs(obs)?;
        if !model_v.is_finite() || !target_v.is_finite() {
            return Err(ModelError::NumericalFailure {
                model: "option_pricing".to_string(),
                reason: "Non-finite model or target value".to_string(),
            }
            .into());
        }
        let w = if weighted { obs.weight.max(0.0) } else { 1.0 };
        let diff = model_v - target_v;
        sse += w * diff * diff;
    }
    Ok(sse)
}

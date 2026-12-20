//! 3.5 Automatic AAD–Vibrato Hybrid Greeks Engine for Discontinuous Payoffs.
//!
//! Partitions each Monte Carlo path into:
//! 1. **Smooth propagation (`t_0 -> t_{N-1}`):** Reverse-mode AAD tape tracks exact
//!    sensitivities of the penultimate conditional Gaussian parameters
//!    `(mu_{N-1}, sigma_{N-1})` with respect to model parameters `theta` in `O(1)`
//!    backward passes regardless of parameter count `P`.
//! 2. **Terminal discontinuity (`t_{N-1} -> t_N`):** Switches automatically to a
//!    conditional Gaussian Vibrato / Likelihood-Ratio (score-function) estimator:
//!    `d/d_mu E[f(mu + sigma Z)] = E[f(mu + sigma Z) * Z / sigma]`
//!    `d/d_sigma E[f(mu + sigma Z)] = E[f(mu + sigma Z) * (Z^2 - 1) / sigma]`
//!    avoiding hand-smoothed payoff hacks for digital / barrier options.

use crate::compute::aad::Tape;
use crate::rng::pcg::Pcg64;
use crate::rng::Rng;

/// Parameters for a multi-step GBM digital option pricing & hybrid Greeks test.
#[derive(Debug, Clone, Copy)]
pub struct VibratoParams {
    /// Initial spot `S_0`.
    pub s0: f64,
    /// Digital strike `K`.
    pub strike: f64,
    /// Risk-free rate `r`.
    pub rate: f64,
    /// Volatility `sigma`.
    pub vol: f64,
    /// Maturity `T`.
    pub maturity: f64,
    /// Time steps `N >= 1`.
    pub steps: usize,
}

/// Price and unbiased Greeks from the AAD–Vibrato hybrid engine.
#[derive(Debug, Clone, Copy)]
pub struct VibratoGreeks {
    /// Discounted digital call price `exp(-rT) * P(S_T > K)`.
    pub price: f64,
    /// Unbiased Delta `dV / dS_0`.
    pub delta: f64,
    /// Unbiased Vega `dV / dsigma`.
    pub vega: f64,
    /// Monte Carlo standard error of Delta.
    pub delta_std_error: f64,
}

#[inline]
fn next_uniform(rng: &mut Pcg64) -> f64 {
    let bits = rng.next_u64() >> 11;
    ((bits as f64) + 0.5) * (1.0 / ((1u64 << 53) as f64))
}

#[inline]
fn next_normal_pair(rng: &mut Pcg64) -> (f64, f64) {
    let u1 = next_uniform(rng);
    let u2 = next_uniform(rng);
    let r = (-2.0 * u1.ln()).sqrt();
    let theta = std::f64::consts::TAU * u2;
    (r * theta.cos(), r * theta.sin())
}

/// Computes unbiased price, Delta, and Vega of a cash-or-nothing digital call
/// (`1_{S_T > K}`) using reverse-mode AAD on `[0, t_{N-1}]` coupled to a conditional
/// Gaussian Vibrato / Likelihood-Ratio estimator on the terminal step `[t_{N-1}, T]`.
pub fn digital_call_aad_vibrato(p: VibratoParams, paths: usize, seed: u64) -> VibratoGreeks {
    assert!(p.steps >= 1 && paths >= 1);
    let mut rng = Pcg64::new(seed as u128, 0xda3e39cb94b95bdb_u128);
    let dt = p.maturity / (p.steps as f64);
    let sqrt_dt = dt.sqrt();
    let disc = (-p.rate * p.maturity).exp();

    let mut sum_p = 0.0;
    let mut sum_d = 0.0;
    let mut sum_d_sq = 0.0;
    let mut sum_v = 0.0;

    // Antithetic inner pair for Vibrato variance reduction on the terminal step.
    let mut tape = Tape::with_capacity(p.steps * 8 + 16);

    for _ in 0..paths {
        tape.clear();
        let s0 = tape.var(p.s0);
        let sigma = tape.var(p.vol);

        // Smooth forward propagation t_0 -> t_{N-1} recorded on AAD tape.
        let mut log_s = tape.ln(s0);
        let sigma_sq = tape.mul(sigma, sigma);
        let half_sig2 = tape.scale(sigma_sq, 0.5);
        let drift_per_yr = tape.scale(half_sig2, -1.0);
        let drift_dt_base = tape.scale(drift_per_yr, dt);
        let r_dt = p.rate * dt;

        for _ in 0..(p.steps - 1) {
            let (z, _) = next_normal_pair(&mut rng);
            let vol_term = tape.scale(sigma, sqrt_dt * z);
            let step_inc = tape.add(drift_dt_base, vol_term);
            // Constant r * dt does not depend on s0 or sigma.
            let log_s_next = tape.add(log_s, step_inc);
            log_s = log_s_next;
        }

        // Terminal conditional Gaussian parameters in log-space:
        //   log(S_T) | F_{N-1} ~ N(mu, std^2)
        //   mu  = log_s + (r - 0.5 * sigma^2) * dt
        //   std = sigma * sqrt(dt)
        let mu_var = tape.add(log_s, drift_dt_base);
        let std_var = tape.scale(sigma, sqrt_dt);
        let mu = mu_var.value + (p.steps as f64) * r_dt;
        let std = std_var.value.max(1e-12);

        // Vibrato estimator on the terminal transition using antithetic normal (z, -z).
        let (z, _) = next_normal_pair(&mut rng);
        let pay_p = if (mu + std * z).exp() > p.strike {
            disc
        } else {
            0.0
        };
        let pay_m = if (mu - std * z).exp() > p.strike {
            disc
        } else {
            0.0
        };

        let payoff = 0.5 * (pay_p + pay_m);
        // Likelihood-ratio weights for mu and std:
        let d_mu = 0.5 * (pay_p * (z / std) + pay_m * (-z / std));
        let d_std = 0.5 * (pay_p + pay_m) * ((z * z - 1.0) / std);

        // Reverse-mode AAD backward sweeps for (mu, std) -> (s0, sigma).
        let adj_mu = tape.backward(mu_var);
        let adj_std = tape.backward(std_var);

        let delta = d_mu * adj_mu[s0.id] + d_std * adj_std[s0.id];
        let vega = d_mu * adj_mu[sigma.id] + d_std * adj_std[sigma.id];

        sum_p += payoff;
        sum_d += delta;
        sum_d_sq += delta * delta;
        sum_v += vega;
    }

    let n = paths as f64;
    let mean_d = sum_d / n;
    let var_d = ((sum_d_sq / n) - mean_d * mean_d).max(0.0);

    VibratoGreeks {
        price: sum_p / n,
        delta: mean_d,
        vega: sum_v / n,
        delta_std_error: (var_d / n).sqrt(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_digital_call_aad_vibrato_matches_analytical_bs() {
        let s0 = 100.0_f64;
        let k = 100.0_f64;
        let r = 0.05_f64;
        let vol = 0.2_f64;
        let t = 1.0_f64;

        // Exact Black-Scholes cash-or-nothing digital call:
        //   V = exp(-rT) * N(d2)
        //   Delta = exp(-rT) * n(d2) / (S_0 * sigma * sqrt(T))
        let d2 = ((s0 / k).ln() + (r - 0.5 * vol * vol) * t) / (vol * t.sqrt());
        let disc = (-r * t).exp();
        let exact_price = disc * 0.5 * (1.0 + libm::erf(d2 / std::f64::consts::SQRT_2));
        let pdf_d2 = (-0.5 * d2 * d2).exp() / std::f64::consts::TAU.sqrt();
        let exact_delta = disc * pdf_d2 / (s0 * vol * t.sqrt());

        let g = digital_call_aad_vibrato(
            VibratoParams {
                s0,
                strike: k,
                rate: r,
                vol,
                maturity: t,
                steps: 8,
            },
            25_000,
            42,
        );

        assert!(
            (g.price - exact_price).abs() < 0.02,
            "price={} vs exact={}",
            g.price,
            exact_price
        );
        assert!(
            (g.delta - exact_delta).abs() < 3.5 * g.delta_std_error + 0.002,
            "delta={} vs exact={} (se={})",
            g.delta,
            exact_delta,
            g.delta_std_error
        );
        assert!(g.vega.is_finite());
    }
}

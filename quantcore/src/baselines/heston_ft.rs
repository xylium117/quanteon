//! Reference Lord–Koekkoek–Van Dijk (2010) Full-Truncation Euler scheme for Heston.
//!
//! This is a standard textbook Monte Carlo discretization used as a baseline
//! for comparing against `experimental::hbpi`.

use crate::rng::pcg::Pcg64;
use crate::rng::Rng;

/// Parameters for Heston Full-Truncation Monte Carlo simulation.
#[derive(Debug, Clone, Copy)]
pub struct HestonFtParams {
    /// Initial spot price `S_0`.
    pub s0: f64,
    /// Initial variance `v_0`.
    pub v0: f64,
    /// Mean-reversion speed `kappa`.
    pub kappa: f64,
    /// Long-run variance `theta`.
    pub theta: f64,
    /// Volatility of variance `xi`.
    pub xi: f64,
    /// Risk-free rate `r`.
    pub rate: f64,
    /// Spot-variance correlation `rho in [-1, 1]`.
    pub rho: f64,
    /// Option maturity `T`.
    pub maturity: f64,
}

/// Output summary from Heston Full-Truncation Monte Carlo pricing.
#[derive(Debug, Clone, Copy)]
pub struct HestonFtResult {
    /// Discounted European call price estimate.
    pub price: f64,
    /// Monte Carlo standard error.
    pub std_error: f64,
    /// Fraction of time steps where raw variance update hit `<= 0` and was truncated.
    pub truncation_rate: f64,
}

#[inline]
fn next_uniform(rng: &mut Pcg64) -> f64 {
    // Convert u64 to (0, 1) with 53-bit precision, bounded away from 0.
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

/// Single Full-Truncation Euler variance step:
/// `v_{n+1} = v_n + kappa * (theta - v_n^+) * dt + xi * sqrt(v_n^+ * dt) * z`.
#[inline]
pub fn full_truncation_variance_step(
    v: f64,
    kappa: f64,
    theta: f64,
    xi: f64,
    dt: f64,
    sqrt_dt: f64,
    z: f64,
) -> f64 {
    let v_pos = v.max(0.0);
    v + kappa * (theta - v_pos) * dt + xi * (v_pos.sqrt() * sqrt_dt) * z
}

/// Deterministic seeded European call Monte Carlo using Heston Full-Truncation Euler.
pub fn heston_full_truncation_call_mc(
    params: HestonFtParams,
    strike: f64,
    steps: usize,
    paths: usize,
    seed: u64,
) -> HestonFtResult {
    assert!(steps > 0 && paths > 0);
    let mut rng = Pcg64::new(seed as u128, 0xda3e39cb94b95bdb_u128);
    let dt = params.maturity / steps as f64;
    let sqrt_dt = dt.sqrt();
    let one_minus_rho2 = (1.0 - params.rho * params.rho).max(0.0).sqrt();
    let disc = (-params.rate * params.maturity).exp();
    let log_s0 = params.s0.ln();

    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    let mut trunc_hits: u64 = 0;

    for _ in 0..paths {
        let mut log_s = log_s0;
        let mut v = params.v0;
        for _ in 0..steps {
            let (z1, z2) = next_normal_pair(&mut rng);
            let zv = z1;
            let zs = params.rho * z1 + one_minus_rho2 * z2;

            let v_pos = v.max(0.0);
            if v_pos <= 0.0 {
                trunc_hits += 1;
            }
            log_s += (params.rate - 0.5 * v_pos) * dt + v_pos.sqrt() * sqrt_dt * zs;
            v = full_truncation_variance_step(
                v,
                params.kappa,
                params.theta,
                params.xi,
                dt,
                sqrt_dt,
                zv,
            );
        }
        let s_t = log_s.exp();
        let payoff = disc * (s_t - strike).max(0.0);
        sum += payoff;
        sum_sq += payoff * payoff;
    }

    let n = paths as f64;
    let mean = sum / n;
    let var = ((sum_sq / n) - mean * mean).max(0.0);
    let std_error = (var / n).sqrt();
    let truncation_rate = trunc_hits as f64 / (paths as f64 * steps as f64);

    HestonFtResult {
        price: mean,
        std_error,
        truncation_rate,
    }
}

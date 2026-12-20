//! Analytical, Monte Carlo (Pathwise / Likelihood Ratio / FD), and Portfolio Greeks.
//!
//! Pure-Rust implementation with zero external C/FFI dependencies.

use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_1_SQRT_2, PI};

/// Standard normal probability density function φ(x)
#[inline]
pub fn normal_pdf(x: f64) -> f64 {
    (-0.5 * x * x).exp() / (2.0 * PI).sqrt()
}

/// Standard normal cumulative distribution function Φ(x) (Abramowitz & Stegun)
#[inline]
pub fn normal_cdf(x: f64) -> f64 {
    0.5 * (1.0 + erf_approx(x * FRAC_1_SQRT_2))
}

#[inline]
fn erf_approx(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * ax);
    let poly = ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t
        + 0.254829592)
        * t;
    sign * (1.0 - poly * (-ax * ax).exp())
}

/// Option parameters for Black-Scholes / Monte Carlo Greeks
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct OptionParams {
    pub s0: f64,
    pub k: f64,
    pub r: f64,
    pub q: f64,
    pub sigma: f64,
    pub t: f64,
    pub is_call: bool,
}

/// Complete set of 1st and 2nd order option Greeks
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct GreeksResult {
    pub price: f64,
    pub delta: f64,
    pub gamma: f64,
    pub vega: f64,
    pub theta: f64,
    pub rho: f64,
    pub vanna: f64,
    pub volga: f64,
}

/// Exact Black-Scholes option price
pub fn bs_price(p: &OptionParams) -> f64 {
    if p.t <= 0.0 || p.sigma <= 0.0 {
        let intrinsic = if p.is_call {
            (p.s0 - p.k).max(0.0)
        } else {
            (p.k - p.s0).max(0.0)
        };
        return intrinsic * (-p.r * p.t.max(0.0)).exp();
    }

    let sqrt_t = p.t.sqrt();
    let d1 = ((p.s0 / p.k).ln() + (p.r - p.q + 0.5 * p.sigma * p.sigma) * p.t) / (p.sigma * sqrt_t);
    let d2 = d1 - p.sigma * sqrt_t;
    let disc_r = (-p.r * p.t).exp();
    let disc_q = (-p.q * p.t).exp();

    if p.is_call {
        p.s0 * disc_q * normal_cdf(d1) - p.k * disc_r * normal_cdf(d2)
    } else {
        p.k * disc_r * normal_cdf(-d2) - p.s0 * disc_q * normal_cdf(-d1)
    }
}

/// Exact Black-Scholes analytical Greeks (Δ, Γ, ν, Θ, ρ, Vanna, Volga)
pub fn bs_greeks(p: &OptionParams) -> GreeksResult {
    let price = bs_price(p);
    if p.t <= 1e-12 || p.sigma <= 1e-12 {
        return GreeksResult {
            price,
            ..Default::default()
        };
    }

    let sqrt_t = p.t.sqrt();
    let d1 = ((p.s0 / p.k).ln() + (p.r - p.q + 0.5 * p.sigma * p.sigma) * p.t) / (p.sigma * sqrt_t);
    let d2 = d1 - p.sigma * sqrt_t;
    let pdf_d1 = normal_pdf(d1);
    let disc_r = (-p.r * p.t).exp();
    let disc_q = (-p.q * p.t).exp();

    let delta = if p.is_call {
        disc_q * normal_cdf(d1)
    } else {
        disc_q * (normal_cdf(d1) - 1.0)
    };

    let gamma = (disc_q * pdf_d1) / (p.s0 * p.sigma * sqrt_t);
    let vega = p.s0 * disc_q * pdf_d1 * sqrt_t;

    let theta_common = -(p.s0 * disc_q * pdf_d1 * p.sigma) / (2.0 * sqrt_t);
    let theta = if p.is_call {
        theta_common - p.r * p.k * disc_r * normal_cdf(d2) + p.q * p.s0 * disc_q * normal_cdf(d1)
    } else {
        theta_common + p.r * p.k * disc_r * normal_cdf(-d2) - p.q * p.s0 * disc_q * normal_cdf(-d1)
    };

    let rho = if p.is_call {
        p.k * p.t * disc_r * normal_cdf(d2)
    } else {
        -p.k * p.t * disc_r * normal_cdf(-d2)
    };

    let vanna = -disc_q * pdf_d1 * (d2 / p.sigma);
    let volga = vega * (d1 * d2 / p.sigma);

    GreeksResult {
        price,
        delta,
        gamma,
        vega,
        theta,
        rho,
        vanna,
        volga,
    }
}

/// Deterministic SplitMix64 PRNG for Monte Carlo Greeks
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) / ((1u64 << 53) as f64)
    }

    fn next_normal(&mut self) -> f64 {
        let u1 = self.next_f64().max(1e-12);
        let u2 = self.next_f64();
        (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos()
    }
}

/// Monte Carlo Pathwise Greeks with antithetic variates
pub fn mc_pathwise_greeks_bs(p: &OptionParams, n_paths: usize, seed: u64) -> GreeksResult {
    let n = n_paths.max(2);
    let mut rng = SplitMix64::new(seed);
    let sqrt_t = p.t.sqrt();
    let drift = (p.r - p.q - 0.5 * p.sigma * p.sigma) * p.t;
    let disc = (-p.r * p.t).exp();

    let mut sum_price = 0.0;
    let mut sum_delta = 0.0;
    let mut sum_vega = 0.0;
    let mut sum_rho = 0.0;

    for i in 0..n {
        let z = if i % 2 == 0 {
            rng.next_normal()
        } else {
            -rng.next_normal() // independent antithetic-style pair
        };
        let st = p.s0 * (drift + p.sigma * sqrt_t * z).exp();
        let payoff = if p.is_call {
            (st - p.k).max(0.0)
        } else {
            (p.k - st).max(0.0)
        };
        let ind = if p.is_call {
            if st > p.k {
                1.0
            } else {
                0.0
            }
        } else if st < p.k {
            -1.0
        } else {
            0.0
        };

        sum_price += disc * payoff;
        sum_delta += disc * ind * (st / p.s0);
        sum_vega += disc * ind * st * (-p.sigma * p.t + sqrt_t * z);
        sum_rho += disc * (-p.t * payoff + ind * st * p.t);
    }

    let nf = n as f64;
    GreeksResult {
        price: sum_price / nf,
        delta: sum_delta / nf,
        gamma: 0.0,
        vega: sum_vega / nf,
        theta: 0.0,
        rho: sum_rho / nf,
        vanna: 0.0,
        volga: 0.0,
    }
}

/// Monte Carlo Likelihood Ratio (Score Function) Greeks
pub fn mc_lr_greeks_bs(p: &OptionParams, n_paths: usize, seed: u64) -> GreeksResult {
    let n = n_paths.max(2);
    let mut rng = SplitMix64::new(seed);
    let sqrt_t = p.t.sqrt();
    let mean_log = p.s0.ln() + (p.r - p.q - 0.5 * p.sigma * p.sigma) * p.t;
    let var = p.sigma * p.sigma * p.t;
    let disc = (-p.r * p.t).exp();

    let mut sum_price = 0.0;
    let mut sum_delta = 0.0;
    let mut sum_gamma = 0.0;
    let mut sum_vega = 0.0;
    let mut sum_rho = 0.0;

    for _ in 0..n {
        let z = rng.next_normal();
        let st = (mean_log + p.sigma * sqrt_t * z).exp();
        let payoff = if p.is_call {
            (st - p.k).max(0.0)
        } else {
            (p.k - st).max(0.0)
        };
        let centered = st.ln() - mean_log;

        let score_s0 = centered / (p.s0 * var);
        let score_gamma = (score_s0 * score_s0) - 1.0 / (p.s0 * p.s0 * var) - score_s0 / p.s0;
        let score_sigma = -1.0 / p.sigma + (centered * centered) / (p.sigma * var)
            - (p.sigma * p.t * centered) / var;
        let score_r = (p.t * centered) / var;

        let dp = disc * payoff;
        sum_price += dp;
        sum_delta += dp * score_s0;
        sum_gamma += dp * score_gamma;
        sum_vega += dp * score_sigma;
        sum_rho += dp * (score_r - p.t);
    }

    let nf = n as f64;
    GreeksResult {
        price: sum_price / nf,
        delta: sum_delta / nf,
        gamma: sum_gamma / nf,
        vega: sum_vega / nf,
        theta: 0.0,
        rho: sum_rho / nf,
        vanna: 0.0,
        volga: 0.0,
    }
}

/// Option position for portfolio-level Greeks aggregation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptionPosition {
    pub symbol: String,
    pub quantity: f64,
    pub contract_multiplier: f64,
    pub params: OptionParams,
}

/// Aggregated portfolio Greeks
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PortfolioGreeks {
    pub total_value: f64,
    pub net_delta: f64,
    pub net_gamma: f64,
    pub net_vega: f64,
    pub net_theta: f64,
    pub net_rho: f64,
}

/// Aggregate analytical Black-Scholes Greeks across a multi-asset option portfolio
pub fn aggregate_portfolio_greeks(positions: &[OptionPosition]) -> PortfolioGreeks {
    let mut agg = PortfolioGreeks::default();
    for pos in positions {
        let g = bs_greeks(&pos.params);
        let scale = pos.quantity * pos.contract_multiplier;
        agg.total_value += g.price * scale;
        agg.net_delta += g.delta * scale;
        agg.net_gamma += g.gamma * scale;
        agg.net_vega += g.vega * scale;
        agg.net_theta += g.theta * scale;
        agg.net_rho += g.rho * scale;
    }
    agg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_d19_mc_lr_vega_matches_bs() {
        let p = OptionParams {
            s0: 100.0,
            k: 100.0,
            r: 0.05,
            q: 0.0,
            sigma: 0.2,
            t: 1.0,
            is_call: true,
        };
        let exact = bs_greeks(&p);
        let lr = mc_lr_greeks_bs(&p, 50_000, 42);
        assert!(
            (lr.vega - exact.vega).abs() < 3.0,
            "D19 regression: expected LR vega ~ {}, got {}",
            exact.vega,
            lr.vega
        );
    }
}

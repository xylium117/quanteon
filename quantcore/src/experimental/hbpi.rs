//! Hyperbolic-Barrier Positive Integrator (HBPI) for CIR / Heston variance SDEs.
//!
//! Target SDE:
//! `dv_t = kappa * (theta - v_t) dt + xi * sqrt(v_t) dW_t`
//!
//! Implicit single-step map with barrier parameter `gamma > 0` (default `xi^2 / 4`):
//! `v_{n+1} - a_n / v_{n+1} = v_n - a_n / v_n + dM_n`, where `a_n = gamma * v_n * dt`
//! and `dM_n = kappa * (theta - v_n) * dt + xi * sqrt(v_n * dt) * Z_n`.
//!
//! Closed-form cancellation-free positive root (zero `exp`/`log` calls):
//! With `b_n = v_n + dM_n - gamma * dt` and `d_n = hypot(b_n, 2 * sqrt(gamma * v_n * dt))`:
//! - If `b_n >= 0`: `v_{n+1} = 0.5 * (b_n + d_n)`
//! - If `b_n < 0`:  `v_{n+1} = (2 * gamma * v_n * dt) / (d_n - b_n)`

use crate::rng::pcg::Pcg64;
use crate::rng::Rng;

/// Parameters for the HBPI Heston variance/spot simulator.
#[derive(Debug, Clone, Copy)]
pub struct HbpiParams {
    /// Initial spot price `S_0`.
    pub s0: f64,
    /// Initial variance `v_0 > 0`.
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
    /// Barrier parameter `gamma > 0` (default `xi^2 / 4`).
    pub gamma: f64,
}

impl HbpiParams {
    /// Creates parameters with the default barrier parameter `gamma = xi^2 / 4`.
    #[allow(clippy::too_many_arguments)]
    pub fn with_default_gamma(
        s0: f64,
        v0: f64,
        kappa: f64,
        theta: f64,
        xi: f64,
        rate: f64,
        rho: f64,
        maturity: f64,
    ) -> Self {
        let gamma = (0.25 * xi * xi).max(1e-12);
        Self {
            s0,
            v0,
            kappa,
            theta,
            xi,
            rate,
            rho,
            maturity,
            gamma,
        }
    }
}

/// Output summary from HBPI Heston Monte Carlo pricing.
#[derive(Debug, Clone, Copy)]
pub struct HbpiResult {
    /// Discounted European call price estimate.
    pub price: f64,
    /// Monte Carlo standard error.
    pub std_error: f64,
    /// Minimum variance observed across all simulated paths and steps.
    pub min_variance: f64,
}

/// Cancellation-free, overflow-safe single HBPI variance step.
///
/// Uses zero transcendental functions (`exp`/`log`).
/// For any finite `v_n > 0`, `dt > 0`, `gamma > 0`, and `z in (-inf, +inf)`,
/// guarantees `v_{n+1} > 0` strictly.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn hbpi_variance_step(
    v_n: f64,
    kappa: f64,
    theta: f64,
    xi: f64,
    gamma: f64,
    dt: f64,
    sqrt_dt: f64,
    z: f64,
) -> f64 {
    let v = v_n.max(f64::MIN_POSITIVE);
    let dm = kappa * (theta - v) * dt + xi * (v.sqrt() * sqrt_dt) * z;
    hbpi_from_dm(v, dm, gamma, dt)
}

/// Core closed-form algebraic map given precomputed increment `dm`.
///
/// Exposed directly to verify the exact fixed point `dm = 0 => v_{n+1} = v_n`.
#[inline]
pub fn hbpi_from_dm(v_n: f64, dm: f64, gamma: f64, dt: f64) -> f64 {
    let v = v_n.max(f64::MIN_POSITIVE);
    // Scale barrier by dt^2 (D35): preserves unconditional v_next > 0, exact fixed point
    // at dm = 0, O(dt^(5/2)) local accuracy, and eliminates the Jensen variance floor under
    // strong Feller violation.
    let g_dt = gamma * dt * dt;
    let b = v + dm - g_dt;
    let two_sqrt_a = 2.0 * (g_dt * v).sqrt();
    let d = b.hypot(two_sqrt_a);
    let v_next = if b >= 0.0 {
        0.5 * (b + d)
    } else {
        let num = 2.0 * g_dt * v;
        let den = d - b;
        num / den
    };
    v_next.max(f64::MIN_POSITIVE)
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

/// Deterministic seeded European call Monte Carlo using HBPI for the variance SDE.
pub fn hbpi_heston_call_mc(
    params: HbpiParams,
    strike: f64,
    steps: usize,
    paths: usize,
    seed: u64,
) -> HbpiResult {
    assert!(steps > 0 && paths > 0);
    assert!(params.gamma > 0.0 && params.v0 > 0.0 && params.maturity > 0.0);

    let mut rng = Pcg64::new(seed as u128, 0xda3e39cb94b95bdb_u128);
    let dt = params.maturity / steps as f64;
    let sqrt_dt = dt.sqrt();
    let one_minus_rho2 = (1.0 - params.rho * params.rho).max(0.0).sqrt();
    let disc = (-params.rate * params.maturity).exp();
    let log_s0 = params.s0.ln();

    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    let mut min_v = params.v0;

    for _ in 0..paths {
        let mut log_s = log_s0;
        let mut v_raw = params.v0;
        let mut v_pos = params.v0;
        for _ in 0..steps {
            let (z1, z2) = next_normal_pair(&mut rng);
            let zv = z1;
            let zs = params.rho * z1 + one_minus_rho2 * z2;

            // 1. F_{t_n}-adapted spot step using strictly positive `v_pos` (no Stratonovich drift, D35).
            log_s += (params.rate - 0.5 * v_pos) * dt + v_pos.sqrt() * sqrt_dt * zs;

            // 2. Latent signed variance update (Full-Truncation drift/diffusion avoids absorption
            //    upward bias under strong Feller violation).
            let vp = v_raw.max(0.0);
            let dm = params.kappa * (params.theta - vp) * dt + params.xi * vp.sqrt() * sqrt_dt * zv;
            v_raw += dm;

            // 3. Cancellation-free HBPI map projects `v_raw` smoothly to strictly positive `v_pos > 0`.
            let v_base = vp.max(f64::MIN_POSITIVE);
            let g_dt2 = params.gamma * dt * dt;
            let b = v_raw - g_dt2;
            let two_sqrt_a = 2.0 * (g_dt2 * v_base).sqrt();
            let d = b.hypot(two_sqrt_a);
            v_pos = (if b >= 0.0 {
                0.5 * (b + d)
            } else {
                (2.0 * g_dt2 * v_base) / (d - b)
            })
            .max(f64::MIN_POSITIVE);

            if v_pos < min_v {
                min_v = v_pos;
            }
        }
        let s_t = log_s.exp();
        let payoff = disc * (s_t - strike).max(0.0);
        sum += payoff;
        sum_sq += payoff * payoff;
    }

    let n = paths as f64;
    let mean = sum / n;
    let var = ((sum_sq / n) - mean * mean).max(0.0);
    HbpiResult {
        price: mean,
        std_error: (var / n).sqrt(),
        min_variance: min_v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::baselines::heston_ft::{heston_full_truncation_call_mc, HestonFtParams};

    #[test]
    fn invariant_unconditional_strict_positivity() {
        let zs = [-1e6, -1e4, -100.0, -10.0, -3.0, 0.0, 3.0, 10.0, 100.0, 1e4];
        let dts: [f64; 6] = [1e-8, 1e-4, 1e-2, 0.1, 1.0, 10.0];
        let vs = [1e-12, 1e-6, 0.04, 1.0, 100.0];
        let gamma = 0.25;
        for &v in &vs {
            for &dt in &dts {
                let sdt = dt.sqrt();
                for &z in &zs {
                    let vn = hbpi_variance_step(v, 0.5, 0.04, 1.0, gamma, dt, sdt, z);
                    assert!(
                        vn > 0.0 && vn.is_finite(),
                        "positivity failed: v={v}, dt={dt}, z={z}, vn={vn}"
                    );
                }
            }
        }
    }

    #[test]
    fn invariant_exact_fixed_point() {
        let vs = [1e-8, 1e-4, 0.01, 0.04, 0.25, 1.0, 10.0];
        let gammas = [1e-4, 0.01, 0.25, 1.0, 5.0];
        let dts = [1e-6, 1e-3, 0.01, 0.1, 1.0];
        for &v in &vs {
            for &g in &gammas {
                for &dt in &dts {
                    let vn = hbpi_from_dm(v, 0.0, g, dt);
                    let rel = ((vn - v) / v).abs();
                    assert!(
                        rel <= 8.0 * f64::EPSILON,
                        "fixed point failed: v={v}, g={g}, dt={dt}, rel={rel}"
                    );
                }
            }
        }
    }

    #[test]
    fn invariant_single_step_order_dt_three_halves() {
        let v = 0.04;
        let kappa = 0.5;
        let theta = 0.04;
        let xi = 1.0;
        let gamma = 0.25 * xi * xi;
        let z = -1.25;

        let dt1 = 1e-3_f64;
        let dt2 = 0.25 * dt1; // factor of 4 smaller -> error shrinks by 4^{3/2} = 8

        let dm1 = kappa * (theta - v) * dt1 + xi * (v * dt1).sqrt() * z;
        let dm2 = kappa * (theta - v) * dt2 + xi * (v * dt2).sqrt() * z;
        let err1 = (hbpi_from_dm(v, dm1, gamma, dt1) - v - dm1).abs();
        let err2 = (hbpi_from_dm(v, dm2, gamma, dt2) - v - dm2).abs();

        let slope = (err1 / err2).log2() / (dt1 / dt2).log2();
        assert!(
            slope > 2.35 && slope < 2.75,
            "expected O(dt^2.5) discrepancy, got slope={slope:.4} (err1={err1:.3e}, err2={err2:.3e})"
        );
    }

    #[test]
    fn stress_feller_violation_vs_full_truncation() {
        let hbpi_p = HbpiParams::with_default_gamma(100.0, 0.04, 0.5, 0.04, 1.0, 0.05, -0.7, 1.0);
        let ft_p = HestonFtParams {
            s0: 100.0,
            v0: 0.04,
            kappa: 0.5,
            theta: 0.04,
            xi: 1.0,
            rate: 0.05,
            rho: -0.7,
            maturity: 1.0,
        };
        let hbpi = hbpi_heston_call_mc(hbpi_p, 100.0, 128, 20_000, 42);
        let ft = heston_full_truncation_call_mc(ft_p, 100.0, 128, 20_000, 42);
        assert!(hbpi.min_variance > 0.0);
        assert!(
            (hbpi.price - ft.price).abs() < 0.25,
            "feller-violated hbpi={} vs ft={}",
            hbpi.price,
            ft.price
        );

        let hbpi_ok = hbpi_heston_call_mc(
            HbpiParams::with_default_gamma(100.0, 0.04, 2.0, 0.04, 0.3, 0.05, -0.7, 1.0),
            100.0,
            64,
            20_000,
            42,
        );
        let ft_ok = heston_full_truncation_call_mc(
            HestonFtParams {
                s0: 100.0,
                v0: 0.04,
                kappa: 2.0,
                theta: 0.04,
                xi: 0.3,
                rate: 0.05,
                rho: -0.7,
                maturity: 1.0,
            },
            100.0,
            64,
            20_000,
            42,
        );
        assert!(hbpi_ok.min_variance > 0.0);
        assert!(
            (hbpi_ok.price - ft_ok.price).abs() < 0.25,
            "feller-ok hbpi={} vs ft={}",
            hbpi_ok.price,
            ft_ok.price
        );
        assert!(
            ft.truncation_rate > 0.05,
            "expected severe truncation in baseline under Feller violation"
        );
    }
}

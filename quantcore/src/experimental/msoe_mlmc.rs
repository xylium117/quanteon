//! 3.1 Adaptive mSOE + Dual-Hierarchy Multilevel Monte Carlo (MLMC) for Rough Volatility.
//!
//! Approximates the rough Bergomi Volterra kernel `K(t) = t^{H - 1/2}` (`H in (0, 0.5)`)
//! via a Modified Sum-of-Exponentials (mSOE) Markovian lift of rank `M`:
//!   `K(t) ≈ sum_{k=1}^M w_k * exp(-x_k * t)`
//! dropping per-path complexity from `O(N^3)` (Cholesky) / `O(N log N)` (FFT) to `O(M * N)`.
//!
//! Dual-hierarchy MLMC simultaneously refines time step `dt_l = T / N_l` and kernel
//! rank `M_l` across levels `l = 0, ..., L`, coupling coarse and fine paths via exact
//! summation of fine Brownian increments.

use crate::rng::pcg::Pcg64;
use crate::rng::Rng;

/// mSOE Markovian exponential-sum approximation `(nodes, weights)` of `t^{H - 1/2}`.
#[derive(Debug, Clone)]
pub struct MsoeKernel {
    /// Positive decay rates `x_k > 0`.
    pub nodes: Vec<f64>,
    /// Positive quadrature weights `w_k > 0`.
    pub weights: Vec<f64>,
    /// Hurst parameter `H in (0, 0.5)`.
    pub hurst: f64,
}

impl MsoeKernel {
    /// Builds a geometric Laplace-quadrature mSOE approximation of rank `m` on `[dt_min, maturity]`.
    pub fn build(hurst: f64, maturity: f64, dt_min: f64, rank: usize) -> Self {
        let h = hurst.clamp(0.02, 0.48);
        let alpha = 0.5 - h;
        let m = rank.max(2);
        let r_min = (0.1 / maturity.max(1e-3)).max(1e-3);
        let r_max = (4.0 / dt_min.max(1e-4)).max(r_min * 10.0);
        let ratio = (r_max / r_min).powf(1.0 / ((m - 1) as f64));
        let log_ratio = ratio.ln();
        let inv_gamma = 1.0 / libm::tgamma(alpha);

        let mut nodes = Vec::with_capacity(m);
        let mut weights = Vec::with_capacity(m);
        for k in 0..m {
            let xk = r_min * ratio.powi(k as i32);
            let trap = if k == 0 || k == m - 1 { 0.5 } else { 1.0 };
            let wk = trap * xk.powf(alpha) * log_ratio * inv_gamma;
            nodes.push(xk);
            weights.push(wk);
        }
        Self {
            nodes,
            weights,
            hurst: h,
        }
    }

    /// Evaluates the mSOE kernel approximation at lag `t > 0`.
    pub fn eval(&self, t: f64) -> f64 {
        self.nodes
            .iter()
            .zip(self.weights.iter())
            .map(|(&x, &w)| w * (-x * t).exp())
            .sum()
    }
}

/// Configuration for dual-hierarchy mSOE-MLMC rough Bergomi pricing.
#[derive(Debug, Clone, Copy)]
pub struct MsoeMlmcConfig {
    /// Initial spot price `S_0`.
    pub s0: f64,
    /// Strike price `K`.
    pub strike: f64,
    /// Initial forward variance `xi_0`.
    pub xi0: f64,
    /// Hurst exponent `H in (0, 0.5)`.
    pub hurst: f64,
    /// Volatility of volatility `eta`.
    pub eta: f64,
    /// Spot-volatility correlation `rho`.
    pub rho: f64,
    /// Option maturity `T`.
    pub maturity: f64,
    /// Base (coarsest) time steps `N_0`.
    pub base_steps: usize,
    /// Time-step refinement factor between levels (typically 2).
    pub refine_factor: usize,
    /// Kernel rank schedule `[M_0, M_1, ..., M_L]`; length defines max levels `L + 1`.
    pub max_levels: usize,
    /// Coarsest kernel rank `M_0`.
    pub base_rank: usize,
    /// Target RMSE tolerance `epsilon`.
    pub target_rmse: f64,
    /// Deterministic PRNG seed.
    pub seed: u64,
}

/// Per-level diagnostics returned by the dual-hierarchy MLMC estimator.
#[derive(Debug, Clone, Copy)]
pub struct MlmcLevelStat {
    /// Level index `l`.
    pub level: usize,
    /// Time steps `N_l`.
    pub steps: usize,
    /// Kernel rank `M_l`.
    pub rank: usize,
    /// Number of coupled paths simulated at level `l`.
    pub paths: usize,
    /// Empirical mean of level correction `E[P_l - P_{l-1}]`.
    pub mean_diff: f64,
    /// Empirical variance of level correction `Var[P_l - P_{l-1}]`.
    pub var_diff: f64,
}

/// Result of dual-hierarchy mSOE-MLMC estimation.
#[derive(Debug, Clone)]
pub struct MsoeMlmcResult {
    /// Estimated call price.
    pub price: f64,
    /// Estimated statistical standard error `sqrt(sum_l V_l / N_l)`.
    pub std_error: f64,
    /// Total path-step-factor work proxy `sum_l N_l * steps_l * rank_l`.
    pub total_work: u64,
    /// Per-level breakdown.
    pub levels: Vec<MlmcLevelStat>,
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

fn simulate_payoff_from_increments(
    cfg: &MsoeMlmcConfig,
    kernel: &MsoeKernel,
    steps: usize,
    dw1: &[f64],
    dw2: &[f64],
    factors: &mut [f64],
    decays: &[f64],
) -> f64 {
    let dt = cfg.maturity / (steps as f64);
    let one_minus_rho2 = (1.0 - cfg.rho * cfg.rho).max(0.0).sqrt();
    let m = kernel.nodes.len();
    factors[..m].fill(0.0);

    let mut log_s = cfg.s0.ln();
    let half_eta2 = 0.5 * cfg.eta * cfg.eta;
    let sqrt_2h = (2.0 * cfg.hurst).sqrt();
    let mut v_prev = cfg.xi0;
    let mut var_y_t = 0.0;

    // Precompute exact discrete variance increment:
    //   y_t = sqrt(2H) * sum_k w_k * factor_k,  factor_k(i) = sum_{j=0}^{i-1} e^{-x_k (i-1-j) dt} dw1[j]
    // so Var(y_t) accumulates sum_{j=0}^{i-1} (sum_k w_k e^{-x_k j dt})^2 * dt * 2H.
    for i in 0..steps {
        let d_wv = dw1[i];
        let d_ws = cfg.rho * dw1[i] + one_minus_rho2 * dw2[i];

        // 1. Update spot using F_{t_i}-adapted left-endpoint variance `v_prev` (no anticipating drift).
        log_s += -0.5 * v_prev * dt + v_prev.sqrt() * d_ws;

        // 2. Advance Ornstein-Uhlenbeck kernel factors and exact discrete variance compensator.
        let mut y_t = 0.0;
        let mut k_lag = 0.0;
        for k in 0..m {
            let decay = decays[k];
            factors[k] = decay * factors[k] + d_wv;
            let wk = kernel.weights[k];
            y_t += wk * factors[k];
            k_lag += wk * decay.powi(i as i32);
        }
        y_t *= sqrt_2h;
        var_y_t += 2.0 * cfg.hurst * k_lag * k_lag * dt;
        v_prev = (cfg.xi0 * (cfg.eta * y_t - half_eta2 * var_y_t).exp()).clamp(1e-8, 25.0);
    }
    (log_s.exp() - cfg.strike).max(0.0)
}

/// Runs dual-hierarchy adaptive mSOE-MLMC for rough Bergomi European call pricing.
pub fn run_msoe_mlmc(cfg: MsoeMlmcConfig, pilot_paths: usize) -> MsoeMlmcResult {
    assert!(cfg.max_levels >= 1 && cfg.base_steps >= 1 && pilot_paths >= 16);
    let r = cfg.refine_factor.max(2);
    let mut rng = Pcg64::new(cfg.seed as u128, 0x9e3779b97f4a7c15_u128);

    let mut levels = Vec::with_capacity(cfg.max_levels);
    let mut total_work: u64 = 0;

    // Pilot pass to measure variance V_l and cost C_l at each level.
    let mut sum_diff = vec![0.0; cfg.max_levels];
    let mut sum_diff_sq = vec![0.0; cfg.max_levels];
    let mut counts = vec![0usize; cfg.max_levels];
    let mut steps_vec = Vec::with_capacity(cfg.max_levels);
    let mut ranks_vec = Vec::with_capacity(cfg.max_levels);
    let mut costs = Vec::with_capacity(cfg.max_levels);

    for l in 0..cfg.max_levels {
        let steps_f = cfg.base_steps * r.pow(l as u32);
        let rank_f = (cfg.base_rank + l * 2).min(24);
        steps_vec.push(steps_f);
        ranks_vec.push(rank_f);
        let dt_f = cfg.maturity / (steps_f as f64);
        let k_f = MsoeKernel::build(cfg.hurst, cfg.maturity, dt_f, rank_f);
        let decays_f: Vec<f64> = k_f.nodes.iter().map(|&x| (-x * dt_f).exp()).collect();
        let mut fac_f = vec![0.0; rank_f];

        let mut dw1_f = vec![0.0; steps_f];
        let mut dw2_f = vec![0.0; steps_f];
        let sqrt_dt_f = dt_f.sqrt();

        let (k_c_opt, decays_c_opt, steps_c, rank_c) = if l > 0 {
            let sc = steps_vec[l - 1];
            let rc = ranks_vec[l - 1];
            let dt_c = cfg.maturity / (sc as f64);
            let kc = MsoeKernel::build(cfg.hurst, cfg.maturity, dt_c, rc);
            let dc: Vec<f64> = kc.nodes.iter().map(|&x| (-x * dt_c).exp()).collect();
            (Some(kc), Some(dc), sc, rc)
        } else {
            (None, None, 0, 0)
        };
        let mut fac_c = vec![0.0; rank_c];
        let mut dw1_c = vec![0.0; steps_c];
        let mut dw2_c = vec![0.0; steps_c];

        for _ in 0..pilot_paths {
            let mut i = 0;
            while i < steps_f {
                let (z1, z2) = next_normal_pair(&mut rng);
                dw1_f[i] = sqrt_dt_f * z1;
                dw2_f[i] = sqrt_dt_f * z2;
                i += 1;
            }
            let pf = simulate_payoff_from_increments(
                &cfg, &k_f, steps_f, &dw1_f, &dw2_f, &mut fac_f, &decays_f,
            );
            let diff = if l == 0 {
                pf
            } else {
                for j in 0..steps_c {
                    let mut s1 = 0.0;
                    let mut s2 = 0.0;
                    for q in 0..r {
                        s1 += dw1_f[j * r + q];
                        s2 += dw2_f[j * r + q];
                    }
                    dw1_c[j] = s1;
                    dw2_c[j] = s2;
                }
                let pc = simulate_payoff_from_increments(
                    &cfg,
                    k_c_opt.as_ref().unwrap(),
                    steps_c,
                    &dw1_c,
                    &dw2_c,
                    &mut fac_c,
                    decays_c_opt.as_ref().unwrap(),
                );
                pf - pc
            };
            sum_diff[l] += diff;
            sum_diff_sq[l] += diff * diff;
            counts[l] += 1;
        }
        let c_l = (steps_f * rank_f + steps_c * rank_c) as f64;
        costs.push(c_l);
        total_work += (pilot_paths as u64) * (c_l as u64);
    }

    // Giles optimal sample allocation for target RMSE.
    let mut vars = vec![0.0; cfg.max_levels];
    let mut sum_sqrt_vc = 0.0;
    for l in 0..cfg.max_levels {
        let n = counts[l] as f64;
        let mean = sum_diff[l] / n;
        let var = ((sum_diff_sq[l] / n) - mean * mean).max(1e-12);
        vars[l] = var;
        sum_sqrt_vc += (var * costs[l]).sqrt();
    }

    // Cap extra samples per level to keep runtime bounded if target_rmse is very tight.
    let max_extra = pilot_paths * 4;
    let eps_sq_half = 0.5 * cfg.target_rmse * cfg.target_rmse;
    for l in 0..cfg.max_levels {
        let target_n = ((vars[l] / costs[l]).sqrt() * sum_sqrt_vc / eps_sq_half).ceil() as usize;
        let extra = target_n.saturating_sub(counts[l]).min(max_extra);
        if extra > 0 {
            let steps_f = steps_vec[l];
            let rank_f = ranks_vec[l];
            let dt_f = cfg.maturity / (steps_f as f64);
            let k_f = MsoeKernel::build(cfg.hurst, cfg.maturity, dt_f, rank_f);
            let decays_f: Vec<f64> = k_f.nodes.iter().map(|&x| (-x * dt_f).exp()).collect();
            let mut fac_f = vec![0.0; rank_f];
            let mut dw1_f = vec![0.0; steps_f];
            let mut dw2_f = vec![0.0; steps_f];
            let sqrt_dt_f = dt_f.sqrt();

            let (k_c_opt, decays_c_opt, steps_c, rank_c) = if l > 0 {
                let sc = steps_vec[l - 1];
                let rc = ranks_vec[l - 1];
                let dt_c = cfg.maturity / (sc as f64);
                let kc = MsoeKernel::build(cfg.hurst, cfg.maturity, dt_c, rc);
                let dc: Vec<f64> = kc.nodes.iter().map(|&x| (-x * dt_c).exp()).collect();
                (Some(kc), Some(dc), sc, rc)
            } else {
                (None, None, 0, 0)
            };
            let mut fac_c = vec![0.0; rank_c];
            let mut dw1_c = vec![0.0; steps_c];
            let mut dw2_c = vec![0.0; steps_c];

            for _ in 0..extra {
                for i in 0..steps_f {
                    let (z1, z2) = next_normal_pair(&mut rng);
                    dw1_f[i] = sqrt_dt_f * z1;
                    dw2_f[i] = sqrt_dt_f * z2;
                }
                let pf = simulate_payoff_from_increments(
                    &cfg, &k_f, steps_f, &dw1_f, &dw2_f, &mut fac_f, &decays_f,
                );
                let diff = if l == 0 {
                    pf
                } else {
                    for j in 0..steps_c {
                        let mut s1 = 0.0;
                        let mut s2 = 0.0;
                        for q in 0..r {
                            s1 += dw1_f[j * r + q];
                            s2 += dw2_f[j * r + q];
                        }
                        dw1_c[j] = s1;
                        dw2_c[j] = s2;
                    }
                    let pc = simulate_payoff_from_increments(
                        &cfg,
                        k_c_opt.as_ref().unwrap(),
                        steps_c,
                        &dw1_c,
                        &dw2_c,
                        &mut fac_c,
                        decays_c_opt.as_ref().unwrap(),
                    );
                    pf - pc
                };
                sum_diff[l] += diff;
                sum_diff_sq[l] += diff * diff;
                counts[l] += 1;
            }
            total_work += (extra as u64) * (costs[l] as u64);
        }
    }

    let mut price = 0.0;
    let mut total_var = 0.0;
    for l in 0..cfg.max_levels {
        let n = counts[l] as f64;
        let mean = sum_diff[l] / n;
        let var = ((sum_diff_sq[l] / n) - mean * mean).max(0.0);
        price += mean;
        total_var += var / n;
        levels.push(MlmcLevelStat {
            level: l,
            steps: steps_vec[l],
            rank: ranks_vec[l],
            paths: counts[l],
            mean_diff: mean,
            var_diff: var,
        });
    }

    MsoeMlmcResult {
        price,
        std_error: total_var.sqrt(),
        total_work,
        levels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_msoe_kernel_accuracy_and_dual_hierarchy_mlmc() {
        let k = MsoeKernel::build(0.1, 1.0, 1.0 / 64.0, 12);
        assert_eq!(k.nodes.len(), 12);
        assert!(k.nodes.iter().all(|&x| x > 0.0 && x.is_finite()));
        assert!(
            k.eval(0.25) > k.eval(0.75),
            "kernel must decay monotonically"
        );

        let res = run_msoe_mlmc(
            MsoeMlmcConfig {
                s0: 100.0,
                strike: 100.0,
                xi0: 0.04,
                hurst: 0.1,
                eta: 1.5,
                rho: -0.7,
                maturity: 0.5,
                base_steps: 8,
                refine_factor: 2,
                max_levels: 3,
                base_rank: 3,
                target_rmse: 0.05,
                seed: 42,
            },
            128,
        );
        assert!(res.price.is_finite() && res.price > 0.0);
        assert_eq!(res.levels.len(), 3);
        assert!(
            res.levels[2].var_diff < res.levels[0].var_diff,
            "fine MLMC correction variance ({}) should drop below level-0 payoff variance ({})",
            res.levels[2].var_diff,
            res.levels[0].var_diff
        );
    }
}

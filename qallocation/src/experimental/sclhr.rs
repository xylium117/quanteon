//! Skew-Convex Log-Hyperbolic Risk (SCLHR) Portfolio Optimizer.
//!
//! Objective over the probability simplex `Delta_n = { w >= 0, sum(w) = 1 }`:
//!   `min_{w in Delta_n} F(w) = (1/T) sum_{t=1}^T rho_{alpha,beta}(-w^T r_t) - lambda * w^T mu_hat`
//!
//! where for asymmetry parameters `alpha > beta > 0`:
//!   `rho_{alpha,beta}(L) = (1 / (alpha * beta)) * ln((beta * exp(alpha*L) + alpha * exp(-beta*L)) / (alpha + beta))`
//!
//! Solver: Nesterov Accelerated Projected Gradient (FISTA) with O'Donoghue–Candès
//! adaptive gradient restart, exact step size `eta = 1 / L_grad`, and exact
//! `O(n log n)` Duchi Euclidean simplex projection. Zero external LP/QP dependencies.

use crate::baselines::project_simplex_duchi;

/// Configuration for the SCLHR portfolio optimizer.
#[derive(Debug, Clone, Copy)]
pub struct SclhrConfig {
    /// Downside loss tail parameter `alpha > beta > 0`.
    pub alpha: f64,
    /// Upside gain saturation parameter `beta > 0`.
    pub beta: f64,
    /// Expected return reward weight `lambda >= 0`.
    pub lambda: f64,
    /// Maximum FISTA iterations.
    pub max_iters: usize,
    /// Relative stopping tolerance on projected gradient step `||w_{k+1} - w_k||_inf`.
    pub tol: f64,
}

impl Default for SclhrConfig {
    fn default() -> Self {
        Self {
            alpha: 4.0,
            beta: 1.0,
            lambda: 0.25,
            max_iters: 2000,
            tol: 1e-9,
        }
    }
}

/// Output from [`sclhr_optimize`].
#[derive(Debug, Clone)]
pub struct SclhrResult {
    /// Optimal simplex portfolio weights.
    pub weights: Vec<f64>,
    /// Final objective value `F(w)`.
    pub objective: f64,
    /// Number of FISTA iterations executed.
    pub iterations: usize,
    /// Number of adaptive momentum restarts triggered.
    pub restarts: usize,
    /// Analytical Lipschitz constant used for step size `eta = 1 / L_grad`.
    pub lipschitz_bound: f64,
}

/// Global curvature ceiling `M_{alpha,beta} = sup_L rho''(L) = (alpha + beta)^2 / (4 * alpha * beta)`.
#[inline]
pub fn sclhr_curvature_bound(alpha: f64, beta: f64) -> f64 {
    let s = alpha + beta;
    (s * s) / (4.0 * alpha * beta)
}

/// Overflow-safe log-sum-exp evaluation of `rho_{alpha,beta}(L)`.
#[inline]
pub fn rho_sclhr(loss: f64, alpha: f64, beta: f64) -> f64 {
    let a_l = alpha * loss;
    let nb_l = -beta * loss;
    let m = a_l.max(nb_l);
    let u = (a_l - m).exp();
    let v = (nb_l - m).exp();
    (m + (beta * u + alpha * v).ln() - (alpha + beta).ln()) / (alpha * beta)
}

/// Overflow-safe log-sum-exp evaluation of `rho'_{alpha,beta}(L)`.
#[inline]
pub fn rho_sclhr_deriv(loss: f64, alpha: f64, beta: f64) -> f64 {
    let a_l = alpha * loss;
    let nb_l = -beta * loss;
    let m = a_l.max(nb_l);
    let u = (a_l - m).exp();
    let v = (nb_l - m).exp();
    (u - v) / (beta * u + alpha * v)
}

/// Overflow-safe evaluation of `rho''_{alpha,beta}(L)`.
#[inline]
pub fn rho_sclhr_second_deriv(loss: f64, alpha: f64, beta: f64) -> f64 {
    let a_l = alpha * loss;
    let nb_l = -beta * loss;
    let m = a_l.max(nb_l);
    let u = (a_l - m).exp();
    let v = (nb_l - m).exp();
    let p = (beta * u) / (beta * u + alpha * v);
    let s = alpha + beta;
    (s * s / (alpha * beta)) * p * (1.0 - p)
}

/// Evaluates `F(y)` and its gradient `grad F(y)` into `grad_out` for row-major returns `R (T x n)`.
fn eval_obj_and_grad(
    returns_row_major: &[f64],
    t_len: usize,
    n: usize,
    mu: &[f64],
    y: &[f64],
    cfg: &SclhrConfig,
    grad_out: &mut [f64],
) -> f64 {
    let inv_t = 1.0 / (t_len as f64);
    let mut risk_sum = 0.0;
    grad_out.fill(0.0);

    for t in 0..t_len {
        let row = &returns_row_major[t * n..(t + 1) * n];
        let mut port_ret = 0.0;
        for j in 0..n {
            port_ret += row[j] * y[j];
        }
        let loss = -port_ret;
        risk_sum += rho_sclhr(loss, cfg.alpha, cfg.beta);
        let d_rho = rho_sclhr_deriv(loss, cfg.alpha, cfg.beta) * inv_t;
        // d/dw rho(-w^T r_t) = -rho'(L_t) * r_t
        for j in 0..n {
            grad_out[j] -= d_rho * row[j];
        }
    }

    let mut ret_term = 0.0;
    for j in 0..n {
        ret_term += y[j] * mu[j];
        grad_out[j] -= cfg.lambda * mu[j];
    }
    risk_sum * inv_t - cfg.lambda * ret_term
}

/// Solves SCLHR via FISTA with adaptive gradient restart and exact Duchi simplex projection.
///
/// - `returns_row_major`: flat `T x n` asset return matrix.
/// - `mu`: length-`n` expected return vector `mu_hat`.
/// - `init`: optional initial simplex point; defaults to equal-weight `1/n`.
pub fn sclhr_optimize(
    returns_row_major: &[f64],
    t_len: usize,
    n: usize,
    mu: &[f64],
    cfg: SclhrConfig,
    init: Option<&[f64]>,
) -> SclhrResult {
    assert!(cfg.alpha > cfg.beta && cfg.beta > 0.0);
    assert!(t_len > 0 && n > 0);
    assert_eq!(returns_row_major.len(), t_len * n);
    assert_eq!(mu.len(), n);

    // Analytical trace upper bound: L_grad = M_{alpha,beta} * (1/T) * sum_t ||r_t||_2^2
    let mut sum_norm_sq = 0.0;
    for t in 0..t_len {
        let row = &returns_row_major[t * n..(t + 1) * n];
        for &r in row {
            sum_norm_sq += r * r;
        }
    }
    let m_bound = sclhr_curvature_bound(cfg.alpha, cfg.beta);
    let lipschitz = (m_bound * sum_norm_sq / (t_len as f64)).max(1e-12);
    let step = 1.0 / lipschitz;

    let mut w = vec![1.0 / (n as f64); n];
    if let Some(w0) = init {
        assert_eq!(w0.len(), n);
        project_simplex_duchi(w0, &mut w);
    }
    let mut y = w.clone();
    let mut w_next = vec![0.0; n];
    let mut cand = vec![0.0; n];
    let mut grad = vec![0.0; n];

    let mut t_mom = 1.0_f64;
    let mut restarts = 0usize;
    let mut iters = 0usize;

    for k in 0..cfg.max_iters {
        iters = k + 1;
        let _ = eval_obj_and_grad(returns_row_major, t_len, n, mu, &y, &cfg, &mut grad);

        for j in 0..n {
            cand[j] = y[j] - step * grad[j];
        }
        project_simplex_duchi(&cand, &mut w_next);

        let mut max_delta = 0.0_f64;
        let mut restart_dot = 0.0_f64;
        for j in 0..n {
            let d = w_next[j] - w[j];
            let ad = d.abs();
            if ad > max_delta {
                max_delta = ad;
            }
            // O'Donoghue–Candès gradient restart criterion: (y_k - w_{k+1})^T (w_{k+1} - w_k) > 0
            restart_dot += (y[j] - w_next[j]) * d;
        }

        if restart_dot > 0.0 {
            t_mom = 1.0;
            restarts += 1;
            y.copy_from_slice(&w_next);
        } else {
            let t_next = 0.5 * (1.0 + (1.0 + 4.0 * t_mom * t_mom).sqrt());
            let beta_mom = (t_mom - 1.0) / t_next;
            for j in 0..n {
                y[j] = w_next[j] + beta_mom * (w_next[j] - w[j]);
            }
            t_mom = t_next;
        }

        w.copy_from_slice(&w_next);
        if max_delta < cfg.tol {
            break;
        }
    }

    // Re-evaluate final objective at the feasible iterate `w`
    let obj = eval_obj_and_grad(returns_row_major, t_len, n, mu, &w, &cfg, &mut grad);

    SclhrResult {
        weights: w,
        objective: obj,
        iterations: iters,
        restarts,
        lipschitz_bound: lipschitz,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg_next(state: &mut u64) -> f64 {
        *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((*state >> 11) as f64) / ((1u64 << 53) as f64)
    }

    #[test]
    fn invariant_local_taylor_expansion() {
        let alpha = 4.0;
        let beta = 1.0;
        for &l in &[-1e-3_f64, -5e-4, 5e-4, 1e-3] {
            let exact = rho_sclhr(l, alpha, beta);
            let taylor = 0.5 * l * l + ((alpha - beta) / 6.0) * l * l * l;
            assert!(
                (exact - taylor).abs() < 1e-11,
                "Taylor mismatch at L={l}: exact={exact:.3e}, taylor={taylor:.3e}"
            );
        }
    }

    #[test]
    fn invariant_asymmetric_gradient_limits_and_curvature_ceiling() {
        let alpha = 5.0;
        let beta = 1.25;
        let g_pos = rho_sclhr_deriv(1000.0, alpha, beta);
        let g_neg = rho_sclhr_deriv(-1000.0, alpha, beta);
        assert!((g_pos - 1.0 / beta).abs() < 1e-12);
        assert!((g_neg + 1.0 / alpha).abs() < 1e-12);
        assert!(g_pos > -g_neg);

        let l_star = (alpha / beta).ln() / (alpha + beta);
        let peak = rho_sclhr_second_deriv(l_star, alpha, beta);
        let bound = sclhr_curvature_bound(alpha, beta);
        assert!((peak - bound).abs() < 1e-12);
    }

    #[test]
    fn invariant_unique_convergence_from_random_simplex_inits() {
        let t_len = 80;
        let n = 8;
        let mut seed = 123456789u64;
        let mut returns = vec![0.0; t_len * n];
        for r in &mut returns {
            *r = (lcg_next(&mut seed) - 0.5) * 0.08;
        }
        let mu: Vec<f64> = (0..n).map(|i| 0.001 * (i as f64 + 1.0)).collect();
        let cfg = SclhrConfig {
            alpha: 4.0,
            beta: 1.0,
            lambda: 0.1,
            max_iters: 4000,
            tol: 1e-11,
        };

        let mut init1 = vec![0.0; n];
        init1[0] = 1.0;
        let mut init2 = vec![0.0; n];
        init2[n - 1] = 1.0;
        let mut init3 = vec![0.0; n];
        for x in &mut init3 {
            *x = lcg_next(&mut seed);
        }

        let r1 = sclhr_optimize(&returns, t_len, n, &mu, cfg, Some(&init1));
        let r2 = sclhr_optimize(&returns, t_len, n, &mu, cfg, Some(&init2));
        let r3 = sclhr_optimize(&returns, t_len, n, &mu, cfg, Some(&init3));

        for j in 0..n {
            assert!((r1.weights[j] - r2.weights[j]).abs() < 1e-6);
            assert!((r1.weights[j] - r3.weights[j]).abs() < 1e-6);
        }
        let sum: f64 = r1.weights.iter().sum();
        assert!((sum - 1.0).abs() < 1e-12);
        assert!(r1.weights.iter().all(|&w| w >= -1e-12));
    }
}

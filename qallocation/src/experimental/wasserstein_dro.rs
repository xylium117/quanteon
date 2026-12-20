//! 3.3 Certified High-Dimensional Wasserstein DRO Portfolio Optimizer.
//!
//! Order-1 Wasserstein Distributionally Robust Optimization over long-only
//! box-constrained simplex portfolios:
//!   `min_{w in W} { (1/T) sum_{t=1}^T (-w^T r_t) + delta * ||w||_* + 0.5 * gamma * ||w||_2^2 }`
//! using the polynomial-size supporting-hyperplane / dual-norm formulation with
//! an online adaptive ambiguity radius `delta_t` driven by cross-sectional return
//! dispersion.
//!
//! Solver: Warm-started Chambolle–Pock Primal-Dual Hybrid Gradient (PDHG) splitting
//! with an explicit, computable **primal–dual optimality-gap certificate**.

/// Configuration for the certified Wasserstein DRO portfolio optimizer.
#[derive(Debug, Clone, Copy)]
pub struct WassersteinDroConfig {
    /// Upper box bound per asset (`ub >= 1/n`).
    pub upper_bound: f64,
    /// L2 regularization weight `gamma >= 0` (ensures strong convexity and unique solution).
    pub l2_reg: f64,
    /// Optional fixed ambiguity radius; if `None`, computed adaptively from dispersion.
    pub fixed_delta: Option<f64>,
    /// Multiplier for adaptive ambiguity radius `delta_t = c * mad_t / sqrt(T)`.
    pub adaptive_scale: f64,
    /// Maximum PDHG iterations.
    pub max_iters: usize,
    /// Target primal–dual optimality gap certificate tolerance.
    pub gap_tol: f64,
}

impl Default for WassersteinDroConfig {
    fn default() -> Self {
        Self {
            upper_bound: 0.1,
            l2_reg: 0.5,
            fixed_delta: None,
            adaptive_scale: 1.0,
            max_iters: 1500,
            gap_tol: 1e-6,
        }
    }
}

/// Result returned by [`wasserstein_dro_solve`] including its optimality-gap certificate.
#[derive(Debug, Clone)]
pub struct WassersteinDroResult {
    /// Optimal long-only box-constrained simplex weights.
    pub weights: Vec<f64>,
    /// Ambiguity radius `delta` actually used.
    pub delta_used: f64,
    /// Certified primal objective value `P(w)`.
    pub primal_obj: f64,
    /// Certified dual objective lower bound `D(y)`.
    pub dual_obj: f64,
    /// Guaranteed optimality gap `P(w) - D(y) >= 0`.
    pub primal_dual_gap: f64,
    /// Number of PDHG iterations executed.
    pub iterations: usize,
}

/// Exact projection onto the capped simplex `{ w : 0 <= w_i <= ub, sum_i w_i = 1 }`
/// via bisection on the Lagrange multiplier (converges to `1e-13` in ~60 steps, `O(n)` per step).
pub fn project_capped_simplex(v: &[f64], ub: f64, out: &mut [f64]) {
    let n = v.len();
    assert_eq!(n, out.len());
    if n == 0 {
        return;
    }
    let cap = ub.max(1.0 / (n as f64));
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for &vi in v {
        if vi - cap < lo {
            lo = vi - cap;
        }
        if vi > hi {
            hi = vi;
        }
    }
    // Find lambda such that sum_i clamp(v_i - lambda, 0, cap) = 1.
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        let mut s = 0.0;
        for &vi in v {
            s += (vi - mid).clamp(0.0, cap);
        }
        if s > 1.0 {
            lo = mid;
        } else {
            hi = mid;
        }
        if (hi - lo).abs() < 1e-13 {
            break;
        }
    }
    let lam = 0.5 * (lo + hi);
    for i in 0..n {
        out[i] = (v[i] - lam).clamp(0.0, cap);
    }
}

/// Estimates the adaptive ambiguity radius `delta_t` from cross-sectional return dispersion
/// (`c * RMS_deviation / sqrt(T)`), requiring zero external state.
pub fn estimate_adaptive_delta(
    returns_row_major: &[f64],
    t_len: usize,
    n: usize,
    scale: f64,
) -> f64 {
    if t_len == 0 || n == 0 {
        return 0.0;
    }
    let inv_total = 1.0 / ((t_len * n) as f64);
    let mean: f64 = returns_row_major.iter().sum::<f64>() * inv_total;
    let mut var = 0.0;
    for &r in returns_row_major {
        let d = r - mean;
        var += d * d;
    }
    let std = (var * inv_total).sqrt();
    scale.max(0.0) * std / (t_len as f64).sqrt()
}

/// Solves order-1 Wasserstein DRO via warm-started PDHG (Chambolle–Pock) splitting
/// for `min_{w in W} c^T w + 0.5 * gamma * ||w||_2^2 + delta * ||w||_2`
/// where `c = -(1/T) sum_t r_t` and dual variable `y` satisfies `||y||_2 <= delta`.
///
/// The dual objective is exact:
///   `D(y) = min_{w in W} { (c + y)^T w + 0.5 * gamma * ||w||_2^2 }`
/// yielding a rigorous certified gap `P(w) - D(y) >= 0` at termination.
pub fn wasserstein_dro_solve(
    returns_row_major: &[f64],
    t_len: usize,
    n: usize,
    cfg: WassersteinDroConfig,
    warm_start: Option<&[f64]>,
) -> WassersteinDroResult {
    assert!(t_len > 0 && n > 0);
    assert_eq!(returns_row_major.len(), t_len * n);
    let gamma = cfg.l2_reg.max(1e-8);
    let delta = cfg.fixed_delta.unwrap_or_else(|| {
        estimate_adaptive_delta(returns_row_major, t_len, n, cfg.adaptive_scale)
    });
    let cap = cfg.upper_bound.max(1.0 / (n as f64));

    // Nominal loss gradient c = -mu_hat
    let mut c = vec![0.0; n];
    let inv_t = 1.0 / (t_len as f64);
    for t in 0..t_len {
        let row = &returns_row_major[t * n..(t + 1) * n];
        for j in 0..n {
            c[j] -= row[j] * inv_t;
        }
    }

    let mut w = vec![1.0 / (n as f64); n];
    if let Some(w0) = warm_start {
        assert_eq!(w0.len(), n);
        project_capped_simplex(w0, cap, &mut w);
    }
    let mut w_bar = w.clone();
    let mut w_next = vec![0.0; n];
    let mut y = vec![0.0; n];
    let mut cand = vec![0.0; n];
    let mut w_dual = vec![0.0; n];

    // Step sizes satisfying tau * sigma * ||I||^2 <= 1
    let tau = 0.5 / gamma.max(1.0);
    let sigma = 0.9 / tau;
    let inv_denom = 1.0 / (1.0 + tau * gamma);

    let mut primal_obj = 0.0;
    let mut dual_obj = f64::NEG_INFINITY;
    let mut gap = f64::INFINITY;
    let mut iters = 0usize;

    for k in 0..cfg.max_iters {
        iters = k + 1;

        // Dual ascent step + L2 ball projection: ||y||_2 <= delta
        let mut y_norm_sq = 0.0;
        for j in 0..n {
            y[j] += sigma * w_bar[j];
            y_norm_sq += y[j] * y[j];
        }
        let y_norm = y_norm_sq.sqrt();
        if y_norm > delta && y_norm > 0.0 {
            let s = delta / y_norm;
            for yj in &mut y {
                *yj *= s;
            }
        }

        // Primal descent step with exact proximal operator for (0.5*gamma*||w||^2 + I_W(w))
        for j in 0..n {
            cand[j] = (w[j] - tau * (c[j] + y[j])) * inv_denom;
        }
        project_capped_simplex(&cand, cap, &mut w_next);

        // Over-relaxation extrapolation: w_bar = 2 * w_{k+1} - w_k
        for j in 0..n {
            w_bar[j] = 2.0 * w_next[j] - w[j];
            w[j] = w_next[j];
        }

        // Evaluate certified primal-dual gap every 25 iterations (and on final iteration).
        if (k + 1) % 25 == 0 || k + 1 == cfg.max_iters {
            let mut cw = 0.0;
            let mut w_norm_sq = 0.0;
            for j in 0..n {
                cw += c[j] * w[j];
                w_norm_sq += w[j] * w[j];
                // Dual minimizer solves min_{u in W} (c + y)^T u + 0.5*gamma*||u||^2
                cand[j] = -(c[j] + y[j]) / gamma;
            }
            primal_obj = cw + delta * w_norm_sq.sqrt() + 0.5 * gamma * w_norm_sq;

            project_capped_simplex(&cand, cap, &mut w_dual);
            let mut d_val = 0.0;
            for j in 0..n {
                d_val += (c[j] + y[j]) * w_dual[j] + 0.5 * gamma * w_dual[j] * w_dual[j];
            }
            if d_val > dual_obj {
                dual_obj = d_val;
            }
            gap = (primal_obj - dual_obj).max(0.0);
            if gap <= cfg.gap_tol {
                break;
            }
        }
    }

    WassersteinDroResult {
        weights: w,
        delta_used: delta,
        primal_obj,
        dual_obj,
        primal_dual_gap: gap,
        iterations: iters,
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
    fn test_certified_gap_at_500_assets() {
        let t_len = 60;
        let n = 500;
        let mut seed = 987654321u64;
        let mut returns = vec![0.0; t_len * n];
        for r in &mut returns {
            *r = (lcg_next(&mut seed) - 0.5) * 0.06;
        }

        let res = wasserstein_dro_solve(
            &returns,
            t_len,
            n,
            WassersteinDroConfig {
                upper_bound: 0.05,
                l2_reg: 1.0,
                fixed_delta: None,
                adaptive_scale: 1.0,
                max_iters: 1000,
                gap_tol: 1e-5,
            },
            None,
        );

        let sum: f64 = res.weights.iter().sum();
        assert!((sum - 1.0).abs() < 1e-9);
        assert!(res
            .weights
            .iter()
            .all(|&w| (-1e-12..=0.05 + 1e-12).contains(&w)));
        assert!(
            res.primal_dual_gap <= 1e-4,
            "expected tight primal-dual gap at n=500, got {}",
            res.primal_dual_gap
        );
    }
}

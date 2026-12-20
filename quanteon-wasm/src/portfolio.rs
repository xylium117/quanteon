//! Zero-dependency pure-Rust portfolio optimization kernels compiled into
//! `quanteon-wasm` without pulling `tokio`, `qdata`, or native BLAS into WASM.
//!
//! Matches `qallocation::baselines::project_simplex_duchi`,
//! `qallocation::experimental::sclhr`, and `qallocation::experimental::wasserstein_dro`.

use serde::Serialize;

/// Exact `O(n log n)` Duchi et al. (2008) Euclidean projection onto the simplex.
pub fn project_simplex_duchi(v: &[f64]) -> Vec<f64> {
    let n = v.len();
    if n == 0 {
        return Vec::new();
    }
    let mut u = v.to_vec();
    u.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));

    let mut cssv = 0.0;
    let mut rho = 0usize;
    for (j, &uj) in u.iter().enumerate() {
        cssv += uj;
        let t = (cssv - 1.0) / ((j + 1) as f64);
        if uj > t {
            rho = j;
        }
    }
    let sum_top: f64 = u[..=rho].iter().sum();
    let theta = (sum_top - 1.0) / ((rho + 1) as f64);
    v.iter().map(|&x| (x - theta).max(0.0)).collect()
}

/// Exact projection onto the capped simplex `{ w : 0 <= w_i <= ub, sum_i w_i = 1 }`.
pub fn project_capped_simplex(v: &[f64], ub: f64, out: &mut [f64]) {
    let n = v.len();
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
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        let s: f64 = v.iter().map(|&vi| (vi - mid).clamp(0.0, cap)).sum();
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

#[derive(Debug, Clone, Serialize)]
pub struct SclhrWasmResult {
    pub weights: Vec<f64>,
    pub objective: f64,
    pub iterations: usize,
    pub restarts: usize,
    pub lipschitz_bound: f64,
}

#[inline]
fn rho_sclhr(loss: f64, alpha: f64, beta: f64) -> f64 {
    let a_l = alpha * loss;
    let nb_l = -beta * loss;
    let m = a_l.max(nb_l);
    let u = (a_l - m).exp();
    let v = (nb_l - m).exp();
    (m + (beta * u + alpha * v).ln() - (alpha + beta).ln()) / (alpha * beta)
}

#[inline]
fn rho_sclhr_deriv(loss: f64, alpha: f64, beta: f64) -> f64 {
    let a_l = alpha * loss;
    let nb_l = -beta * loss;
    let m = a_l.max(nb_l);
    let u = (a_l - m).exp();
    let v = (nb_l - m).exp();
    (u - v) / (beta * u + alpha * v)
}

#[allow(clippy::too_many_arguments)]
fn eval_sclhr(
    returns: &[f64],
    t_len: usize,
    n: usize,
    mu: &[f64],
    y: &[f64],
    alpha: f64,
    beta: f64,
    lambda: f64,
    grad: &mut [f64],
) -> f64 {
    let inv_t = 1.0 / (t_len as f64);
    let mut risk_sum = 0.0;
    grad.fill(0.0);
    for t in 0..t_len {
        let row = &returns[t * n..(t + 1) * n];
        let mut port_ret = 0.0;
        for j in 0..n {
            port_ret += row[j] * y[j];
        }
        let loss = -port_ret;
        risk_sum += rho_sclhr(loss, alpha, beta);
        let d_rho = rho_sclhr_deriv(loss, alpha, beta) * inv_t;
        for j in 0..n {
            grad[j] -= d_rho * row[j];
        }
    }
    let mut ret_term = 0.0;
    for j in 0..n {
        ret_term += y[j] * mu[j];
        grad[j] -= lambda * mu[j];
    }
    risk_sum * inv_t - lambda * ret_term
}

/// FISTA with adaptive gradient restart and exact Duchi simplex projection.
#[allow(clippy::too_many_arguments)]
pub fn sclhr_optimize(
    returns: &[f64],
    t_len: usize,
    n: usize,
    mu: &[f64],
    alpha: f64,
    beta: f64,
    lambda: f64,
    max_iters: usize,
    tol: f64,
) -> SclhrWasmResult {
    let m_bound = ((alpha + beta) * (alpha + beta)) / (4.0 * alpha * beta);
    let sum_norm_sq: f64 = returns.iter().map(|r| r * r).sum();
    let lipschitz = (m_bound * sum_norm_sq / (t_len as f64)).max(1e-12);
    let step = 1.0 / lipschitz;

    let mut w = vec![1.0 / (n as f64); n];
    let mut y = w.clone();
    let mut cand = vec![0.0; n];
    let mut grad = vec![0.0; n];

    let mut t_mom = 1.0_f64;
    let mut restarts = 0usize;
    let mut iters = 0usize;

    for k in 0..max_iters {
        iters = k + 1;
        let _ = eval_sclhr(returns, t_len, n, mu, &y, alpha, beta, lambda, &mut grad);
        for j in 0..n {
            cand[j] = y[j] - step * grad[j];
        }
        let w_next = project_simplex_duchi(&cand);

        let mut max_delta = 0.0_f64;
        let mut restart_dot = 0.0_f64;
        for j in 0..n {
            let d = w_next[j] - w[j];
            max_delta = max_delta.max(d.abs());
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
        w = w_next;
        if max_delta < tol {
            break;
        }
    }

    let obj = eval_sclhr(returns, t_len, n, mu, &w, alpha, beta, lambda, &mut grad);
    SclhrWasmResult {
        weights: w,
        objective: obj,
        iterations: iters,
        restarts,
        lipschitz_bound: lipschitz,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct WassersteinDroWasmResult {
    pub weights: Vec<f64>,
    pub delta_used: f64,
    pub primal_obj: f64,
    pub dual_obj: f64,
    pub primal_dual_gap: f64,
    pub iterations: usize,
}

/// Certified order-1 Wasserstein DRO over the capped simplex via PDHG.
#[allow(clippy::too_many_arguments)]
pub fn wasserstein_dro_solve(
    returns: &[f64],
    t_len: usize,
    n: usize,
    upper_bound: f64,
    l2_reg: f64,
    adaptive_scale: f64,
    max_iters: usize,
    gap_tol: f64,
) -> WassersteinDroWasmResult {
    let gamma = l2_reg.max(1e-8);
    let total = (t_len * n) as f64;
    let mean = returns.iter().sum::<f64>() / total;
    let std = (returns
        .iter()
        .map(|&r| (r - mean) * (r - mean))
        .sum::<f64>()
        / total)
        .sqrt();
    let delta = adaptive_scale.max(0.0) * std / (t_len as f64).sqrt();
    let cap = upper_bound.max(1.0 / (n as f64));

    let mut c = vec![0.0; n];
    let inv_t = 1.0 / (t_len as f64);
    for t in 0..t_len {
        let row = &returns[t * n..(t + 1) * n];
        for j in 0..n {
            c[j] -= row[j] * inv_t;
        }
    }

    let mut w = vec![1.0 / (n as f64); n];
    let mut w_bar = w.clone();
    let mut w_next = vec![0.0; n];
    let mut y = vec![0.0; n];
    let mut cand = vec![0.0; n];
    let mut w_dual = vec![0.0; n];

    let tau = 0.5 / gamma.max(1.0);
    let sigma = 0.9 / tau;
    let inv_denom = 1.0 / (1.0 + tau * gamma);

    let mut primal_obj = 0.0;
    let mut dual_obj = f64::NEG_INFINITY;
    let mut gap = f64::INFINITY;
    let mut iters = 0usize;

    for k in 0..max_iters {
        iters = k + 1;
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
        for j in 0..n {
            cand[j] = (w[j] - tau * (c[j] + y[j])) * inv_denom;
        }
        project_capped_simplex(&cand, cap, &mut w_next);
        for j in 0..n {
            w_bar[j] = 2.0 * w_next[j] - w[j];
            w[j] = w_next[j];
        }
        if (k + 1) % 25 == 0 || k + 1 == max_iters {
            let mut cw = 0.0;
            let mut w_norm_sq = 0.0;
            for j in 0..n {
                cw += c[j] * w[j];
                w_norm_sq += w[j] * w[j];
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
            if gap <= gap_tol {
                break;
            }
        }
    }

    WassersteinDroWasmResult {
        weights: w,
        delta_used: delta,
        primal_obj,
        dual_obj,
        primal_dual_gap: gap,
        iterations: iters,
    }
}

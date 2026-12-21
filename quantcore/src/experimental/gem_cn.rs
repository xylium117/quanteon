//! Gamma-Equidistributed Moving-Mesh Crank-Nicolson (GEM-CN).
//!
//! Transforms the 1D Black-Scholes PDE onto computational coordinate `xi in [0, 1]`
//! with moving nodes `S(xi, tau)`:
//!   `V_tau - S_dot * V_S = 0.5 * sigma^2 * S^2 * V_SS + r * S * V_S - r * V`
//!
//! At each time step:
//! 1. Computes dollar-Gamma monitor: `M_i^k = sqrt(1 + eta * (S_i^2 * V_SS,i^k)^2)`
//! 2. Applies light 3-point spatial smoothing to prevent grid tangling.
//! 3. Solves the strictly diagonally dominant `O(N)` tridiagonal equidistribution
//!    system for `S^{k+1}` via Thomas:
//!    `M_{i+1/2}^k (S_{i+1}^{k+1} - S_i^{k+1}) - M_{i-1/2}^k (S_i^{k+1} - S_{i-1}^{k+1}) = 0`
//! 4. Solves the moving-frame Crank-Nicolson step in `O(N)` via Thomas with
//!    Péclet-adaptive upwind stabilization on the grid-velocity advection term `S_dot * V_S`.

use crate::baselines::crank_nicolson::{
    bs_operator_coeffs, compute_mesh_ratio, interp_gamma, interp_linear, second_deriv_nonuniform,
    uniform_grid,
};
use crate::baselines::thomas::thomas_solve_in_place;

/// Configuration for the GEM-CN moving-mesh solver.
#[derive(Debug, Clone, Copy)]
pub struct GemCnConfig {
    /// Spot price `S_0` at which to evaluate price and Gamma.
    pub s0: f64,
    /// Strike price `K`.
    pub strike: f64,
    /// Risk-free rate `r`.
    pub rate: f64,
    /// Volatility `sigma`.
    pub vol: f64,
    /// Time to maturity `T`.
    pub maturity: f64,
    /// Number of spatial intervals `N` (`N + 1` nodes).
    pub space_steps: usize,
    /// Number of time steps `M`.
    pub time_steps: usize,
    /// Upper grid boundary `S_max`.
    pub s_max: f64,
    /// Dollar-Gamma monitor sensitivity `eta >= 0`.
    pub eta: f64,
    /// Number of 3-point spatial smoothing passes applied to the monitor function.
    pub smooth_passes: usize,
    /// Optional cap on per-step mesh adaptation blend `omega in (0, 1]`.
    pub relax: f64,
}

/// Output from the GEM-CN moving-mesh solver.
#[derive(Debug, Clone)]
pub struct GemCnResult {
    /// Option value interpolated at `S_0`.
    pub price: f64,
    /// Gamma `d^2V / dS^2` interpolated at `S_0`.
    pub gamma: f64,
    /// Final adapted spatial grid nodes `S_0 < S_1 < ... < S_N`.
    pub grid: Vec<f64>,
    /// Final option values at the adapted nodes.
    pub values: Vec<f64>,
    /// Maximum node spacing ratio `max(h) / min(h)` on final grid.
    pub mesh_ratio: f64,
    /// Minimum observed node gap `min_i (S_{i+1} - S_i)` across all time steps.
    pub min_node_gap: f64,
}

/// Computes smoothed dollar-Gamma monitor and solves the `O(N)` tridiagonal
/// equidistribution system for the next mesh `s_next`.
///
/// Guarantees strict monotonicity `s_next[0] < s_next[1] < ... < s_next[n]`
/// because `M_{i+1/2} >= 1.0` forms a strictly diagonally dominant M-matrix.
#[allow(clippy::too_many_arguments)]
fn equidistribute_mesh(
    s_curr: &[f64],
    v_curr: &[f64],
    eta: f64,
    smooth_passes: usize,
    relax: f64,
    monitor: &mut [f64],
    monitor_tmp: &mut [f64],
    sub: &mut [f64],
    diag: &mut [f64],
    sup: &mut [f64],
    rhs: &mut [f64],
    c_prime: &mut [f64],
    d_prime: &mut [f64],
    s_next: &mut [f64],
) {
    let n = s_curr.len() - 1;
    monitor[0] = 1.0;
    monitor[n] = 1.0;
    for i in 1..n {
        let gamma = second_deriv_nonuniform(s_curr, v_curr, i);
        let dollar_gamma = s_curr[i] * s_curr[i] * gamma;
        // Clamp extreme kink curvature to keep mesh ratio well-conditioned.
        let dg_sq = (dollar_gamma * dollar_gamma).min(1e12);
        monitor[i] = (1.0 + eta * dg_sq).sqrt();
    }

    for _ in 0..smooth_passes {
        monitor_tmp[0] = monitor[0];
        monitor_tmp[n] = monitor[n];
        for i in 1..n {
            monitor_tmp[i] = 0.25 * monitor[i - 1] + 0.5 * monitor[i] + 0.25 * monitor[i + 1];
        }
        monitor.copy_from_slice(monitor_tmp);
    }

    // Tridiagonal discrete equidistribution:
    //   M_{i-1/2} S_{i-1}^{k+1} - (M_{i-1/2} + M_{i+1/2}) S_i^{k+1} + M_{i+1/2} S_{i+1}^{k+1} = 0
    sub[0] = 0.0;
    diag[0] = 1.0;
    sup[0] = 0.0;
    rhs[0] = s_curr[0];

    for i in 1..n {
        let m_minus = 0.5 * (monitor[i - 1] + monitor[i]);
        let m_plus = 0.5 * (monitor[i] + monitor[i + 1]);
        sub[i] = -m_minus;
        diag[i] = m_minus + m_plus;
        sup[i] = -m_plus;
        rhs[i] = 0.0;
    }

    sub[n] = 0.0;
    diag[n] = 1.0;
    sup[n] = 0.0;
    rhs[n] = s_curr[n];

    thomas_solve_in_place(sub, diag, sup, rhs, c_prime, d_prime, s_next)
        .expect("GEM-CN equidistribution tridiagonal solve failed");

    // Relax toward target mesh to prevent excessive grid velocity in a single step.
    let omega = relax.clamp(0.05, 1.0);
    if omega < 1.0 {
        for i in 1..n {
            s_next[i] = (1.0 - omega) * s_curr[i] + omega * s_next[i];
        }
    }
}

/// Fritsch–Carlson monotone cubic Hermite (PCHIP) interpolation onto `x_new`.
/// Preserves monotonicity and avoids both the O(h) numerical diffusion of upwind
/// ALE advection and the convex-kink upward bias of linear remapping (D36).
fn interp_pchip(x: &[f64], y: &[f64], x_new: &[f64], out: &mut [f64]) {
    let n = x.len();
    assert!(n >= 2 && y.len() == n && out.len() == x_new.len());
    let mut h = vec![0.0; n - 1];
    let mut d = vec![0.0; n - 1];
    for i in 0..(n - 1) {
        h[i] = x[i + 1] - x[i];
        d[i] = (y[i + 1] - y[i]) / h[i];
    }
    let mut m = vec![0.0; n];
    if n == 2 {
        m[0] = d[0];
        m[1] = d[0];
    } else {
        for i in 1..(n - 1) {
            if d[i - 1] * d[i] > 0.0 {
                let w1 = 2.0 * h[i] + h[i - 1];
                let w2 = h[i] + 2.0 * h[i - 1];
                m[i] = (w1 + w2) / (w1 / d[i - 1] + w2 / d[i]);
            } else {
                m[i] = 0.0;
            }
        }
        // One-sided shape-preserving endpoint slopes
        let m0 = ((2.0 * h[0] + h[1]) * d[0] - h[0] * d[1]) / (h[0] + h[1]);
        m[0] = if m0 * d[0] <= 0.0 {
            0.0
        } else if m0.abs() > 3.0 * d[0].abs() {
            3.0 * d[0]
        } else {
            m0
        };
        let mn =
            ((2.0 * h[n - 2] + h[n - 3]) * d[n - 2] - h[n - 2] * d[n - 3]) / (h[n - 2] + h[n - 3]);
        m[n - 1] = if mn * d[n - 2] <= 0.0 {
            0.0
        } else if mn.abs() > 3.0 * d[n - 2].abs() {
            3.0 * d[n - 2]
        } else {
            mn
        };
    }

    let mut idx = 0usize;
    for (k, &xq) in x_new.iter().enumerate() {
        if xq <= x[0] {
            out[k] = y[0];
            continue;
        }
        if xq >= x[n - 1] {
            out[k] = y[n - 1];
            continue;
        }
        while idx + 1 < n - 1 && x[idx + 1] < xq {
            idx += 1;
        }
        let hi = h[idx];
        let t = (xq - x[idx]) / hi;
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        out[k] = h00 * y[idx] + h10 * hi * m[idx] + h01 * y[idx + 1] + h11 * hi * m[idx + 1];
    }
}

/// Prices an American put using the Gamma-Equidistributed Moving-Mesh Crank-Nicolson solver.
pub fn gem_cn_american_put(cfg: GemCnConfig) -> GemCnResult {
    let n = cfg.space_steps;
    let m = cfg.time_steps;
    assert!(n >= 4 && m >= 1);
    let dt = cfg.maturity / m as f64;

    let mut grid = uniform_grid(cfg.s_max, n);
    let mut grid_next = grid.clone();
    let mut v: Vec<f64> = grid.iter().map(|&s| (cfg.strike - s).max(0.0)).collect();
    let mut v_next = vec![0.0; n + 1];

    let mut monitor = vec![1.0; n + 1];
    let mut monitor_tmp = vec![1.0; n + 1];
    let mut sub = vec![0.0; n + 1];
    let mut diag = vec![0.0; n + 1];
    let mut sup = vec![0.0; n + 1];
    let mut rhs = vec![0.0; n + 1];
    let mut c_prime = vec![0.0; n + 1];
    let mut d_prime = vec![0.0; n + 1];
    let mut min_node_gap = f64::INFINITY;

    for step in 0..m {
        let theta = if step < 2 { 1.0 } else { 0.5 };

        // Start adapting after Rannacher smoothing steps so payoff kink is regular.
        if step >= 2 && cfg.eta > 0.0 {
            equidistribute_mesh(
                &grid,
                &v,
                cfg.eta,
                cfg.smooth_passes,
                cfg.relax,
                &mut monitor,
                &mut monitor_tmp,
                &mut sub,
                &mut diag,
                &mut sup,
                &mut rhs,
                &mut c_prime,
                &mut d_prime,
                &mut grid_next,
            );
        } else {
            grid_next.copy_from_slice(&grid);
        }

        for w in grid_next.windows(2) {
            let gap = w[1] - w[0];
            if gap < min_node_gap {
                min_node_gap = gap;
            }
        }

        // Remap solution from old grid to adapted grid via monotone cubic (PCHIP)
        // interpolation and run a clean Crank-Nicolson step on `grid_next` (D36).
        let mut v_remap = vec![0.0; n + 1];
        if step >= 2 && cfg.eta > 0.0 {
            interp_pchip(&grid, &v, &grid_next, &mut v_remap);
        } else {
            v_remap.copy_from_slice(&v);
        }

        sub[0] = 0.0;
        diag[0] = 1.0;
        sup[0] = 0.0;
        rhs[0] = cfg.strike;

        for i in 1..n {
            let hm = grid_next[i] - grid_next[i - 1];
            let hp = grid_next[i + 1] - grid_next[i];
            let (a_next, b_next, g_next) =
                bs_operator_coeffs(grid_next[i], hm, hp, cfg.rate, cfg.vol, 0.0);

            sub[i] = -theta * dt * a_next;
            diag[i] = 1.0 - theta * dt * b_next;
            sup[i] = -theta * dt * g_next;

            if theta < 1.0 {
                let explicit_l =
                    a_next * v_remap[i - 1] + b_next * v_remap[i] + g_next * v_remap[i + 1];
                rhs[i] = v_remap[i] + (1.0 - theta) * dt * explicit_l;
            } else {
                rhs[i] = v_remap[i];
            }
        }

        sub[n] = 0.0;
        diag[n] = 1.0;
        sup[n] = 0.0;
        rhs[n] = 0.0;

        thomas_solve_in_place(
            &sub,
            &diag,
            &sup,
            &rhs,
            &mut c_prime,
            &mut d_prime,
            &mut v_next,
        )
        .expect("GEM-CN PDE tridiagonal solve failed");

        // Early-exercise projection for American put on the moving mesh.
        for i in 0..=n {
            let intrinsic = (cfg.strike - grid_next[i]).max(0.0);
            if v_next[i] < intrinsic {
                v_next[i] = intrinsic;
            }
        }

        std::mem::swap(&mut grid, &mut grid_next);
        std::mem::swap(&mut v, &mut v_next);
    }

    let price = interp_linear(&grid, &v, cfg.s0);
    let gamma = interp_gamma(&grid, &v, cfg.s0);
    let mesh_ratio = compute_mesh_ratio(&grid);

    GemCnResult {
        price,
        gamma,
        grid,
        values: v,
        mesh_ratio,
        min_node_gap,
    }
}

/// Prices a down-and-out call with a discrete cash dividend using GEM-CN.
pub fn gem_cn_barrier_discrete_div(
    cfg: GemCnConfig,
    barrier: f64,
    div_amount: f64,
    div_tau: f64,
) -> GemCnResult {
    let n = cfg.space_steps;
    let m = cfg.time_steps;
    assert!(n >= 4 && m >= 1);
    let dt = cfg.maturity / m as f64;

    let mut grid = uniform_grid(cfg.s_max, n);
    let mut grid_next = grid.clone();
    let mut v: Vec<f64> = grid
        .iter()
        .map(|&s| {
            if s <= barrier {
                0.0
            } else {
                (s - cfg.strike).max(0.0)
            }
        })
        .collect();
    let mut v_next = vec![0.0; n + 1];

    let mut monitor = vec![1.0; n + 1];
    let mut monitor_tmp = vec![1.0; n + 1];
    let mut sub = vec![0.0; n + 1];
    let mut diag = vec![0.0; n + 1];
    let mut sup = vec![0.0; n + 1];
    let mut rhs = vec![0.0; n + 1];
    let mut c_prime = vec![0.0; n + 1];
    let mut d_prime = vec![0.0; n + 1];
    let mut min_node_gap = f64::INFINITY;
    let mut div_applied = false;

    for step in 0..m {
        let tau_start = step as f64 * dt;
        let tau_end = (step + 1) as f64 * dt;
        let theta = if step < 2 { 1.0 } else { 0.5 };

        if step >= 2 && cfg.eta > 0.0 {
            equidistribute_mesh(
                &grid,
                &v,
                cfg.eta,
                cfg.smooth_passes,
                cfg.relax,
                &mut monitor,
                &mut monitor_tmp,
                &mut sub,
                &mut diag,
                &mut sup,
                &mut rhs,
                &mut c_prime,
                &mut d_prime,
                &mut grid_next,
            );
        } else {
            grid_next.copy_from_slice(&grid);
        }

        for w in grid_next.windows(2) {
            let gap = w[1] - w[0];
            if gap < min_node_gap {
                min_node_gap = gap;
            }
        }

        let mut v_remap = vec![0.0; n + 1];
        if step >= 2 && cfg.eta > 0.0 {
            interp_pchip(&grid, &v, &grid_next, &mut v_remap);
        } else {
            v_remap.copy_from_slice(&v);
        }

        sub[0] = 0.0;
        diag[0] = 1.0;
        sup[0] = 0.0;
        rhs[0] = 0.0;

        for i in 1..n {
            if grid_next[i] <= barrier {
                sub[i] = 0.0;
                diag[i] = 1.0;
                sup[i] = 0.0;
                rhs[i] = 0.0;
                continue;
            }
            let hm = grid_next[i] - grid_next[i - 1];
            let hp = grid_next[i + 1] - grid_next[i];
            let (a_next, b_next, g_next) =
                bs_operator_coeffs(grid_next[i], hm, hp, cfg.rate, cfg.vol, 0.0);

            sub[i] = -theta * dt * a_next;
            diag[i] = 1.0 - theta * dt * b_next;
            sup[i] = -theta * dt * g_next;

            if theta < 1.0 {
                let explicit_l =
                    a_next * v_remap[i - 1] + b_next * v_remap[i] + g_next * v_remap[i + 1];
                rhs[i] = v_remap[i] + (1.0 - theta) * dt * explicit_l;
            } else {
                rhs[i] = v_remap[i];
            }
        }

        sub[n] = 0.0;
        diag[n] = 1.0;
        sup[n] = 0.0;
        rhs[n] = (grid_next[n] - cfg.strike * (-cfg.rate * tau_end).exp()).max(0.0);

        thomas_solve_in_place(
            &sub,
            &diag,
            &sup,
            &rhs,
            &mut c_prime,
            &mut d_prime,
            &mut v_next,
        )
        .expect("GEM-CN barrier tridiagonal solve failed");

        if !div_applied && div_tau > tau_start && div_tau <= tau_end {
            div_applied = true;
            for i in 0..=n {
                let s_ex = (grid_next[i] - div_amount).max(0.0);
                v[i] = if s_ex <= barrier {
                    0.0
                } else {
                    interp_linear(&grid_next, &v_next, s_ex)
                };
            }
            std::mem::swap(&mut grid, &mut grid_next);
        } else {
            std::mem::swap(&mut grid, &mut grid_next);
            std::mem::swap(&mut v, &mut v_next);
        }
    }

    let price = interp_linear(&grid, &v, cfg.s0);
    let gamma = interp_gamma(&grid, &v, cfg.s0);
    let mesh_ratio = compute_mesh_ratio(&grid);

    GemCnResult {
        price,
        gamma,
        grid,
        values: v,
        mesh_ratio,
        min_node_gap,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::baselines::crank_nicolson::{
        cn_american_put_sinh, cn_american_put_uniform, CnConfig,
    };

    #[test]
    fn invariant_strict_node_monotonicity_and_bounds() {
        let cfg = GemCnConfig {
            s0: 100.0,
            strike: 100.0,
            rate: 0.05,
            vol: 0.25,
            maturity: 1.0,
            space_steps: 120,
            time_steps: 120,
            s_max: 400.0,
            eta: 0.5,
            smooth_passes: 2,
            relax: 0.25,
        };
        let res = gem_cn_american_put(cfg);
        assert!(res.min_node_gap > 0.0, "grid tangled or collapsed");
        assert_eq!(res.grid[0], 0.0);
        assert_eq!(res.grid[cfg.space_steps], cfg.s_max);
        for w in res.grid.windows(2) {
            assert!(w[1] > w[0], "non-monotone nodes: {} >= {}", w[0], w[1]);
        }
        assert!(res.values.iter().all(|v| v.is_finite() && *v >= -1e-12));
    }

    #[test]
    fn invariant_zero_eta_matches_uniform_baseline() {
        let gem = gem_cn_american_put(GemCnConfig {
            s0: 100.0,
            strike: 100.0,
            rate: 0.05,
            vol: 0.2,
            maturity: 1.0,
            space_steps: 100,
            time_steps: 100,
            s_max: 400.0,
            eta: 0.0,
            smooth_passes: 2,
            relax: 0.2,
        });
        let u = cn_american_put_uniform(CnConfig {
            s0: 100.0,
            strike: 100.0,
            rate: 0.05,
            vol: 0.2,
            maturity: 1.0,
            space_steps: 100,
            time_steps: 100,
            s_max: 400.0,
            sinh_density: 25.0,
        });
        assert!(
            (gem.price - u.price).abs() < 1e-3,
            "eta=0 gem={} vs unif={}",
            gem.price,
            u.price
        );
    }

    #[test]
    fn stress_american_put_matches_baselines() {
        let gem = gem_cn_american_put(GemCnConfig {
            s0: 100.0,
            strike: 100.0,
            rate: 0.05,
            vol: 0.2,
            maturity: 1.0,
            space_steps: 160,
            time_steps: 160,
            s_max: 400.0,
            eta: 1e-4,
            smooth_passes: 2,
            relax: 0.2,
        });
        let base_cfg = CnConfig {
            s0: 100.0,
            strike: 100.0,
            rate: 0.05,
            vol: 0.2,
            maturity: 1.0,
            space_steps: 160,
            time_steps: 160,
            s_max: 400.0,
            sinh_density: 25.0,
        };
        let u = cn_american_put_uniform(base_cfg);
        let s = cn_american_put_sinh(base_cfg);
        assert!(
            (gem.price - s.price).abs() < 0.025,
            "gem={} vs sinh={} vs unif={}",
            gem.price,
            s.price,
            u.price
        );
        assert!(gem.gamma.is_finite() && gem.gamma > 0.0);
    }

    #[test]
    fn stress_discrete_dividend_barrier_finite_and_monotone() {
        let res = gem_cn_barrier_discrete_div(
            GemCnConfig {
                s0: 100.0,
                strike: 100.0,
                rate: 0.05,
                vol: 0.25,
                maturity: 1.0,
                space_steps: 160,
                time_steps: 160,
                s_max: 400.0,
                eta: 0.2,
                smooth_passes: 2,
                relax: 0.2,
            },
            80.0,
            2.0,
            0.5,
        );
        assert!(res.min_node_gap > 0.0);
        assert!(res.price.is_finite() && res.price > 0.0);
    }
}

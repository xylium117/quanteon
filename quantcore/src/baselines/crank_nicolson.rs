//! Reference static-grid Crank-Nicolson finite-difference baselines for 1D Black-Scholes PDEs.
//!
//! Includes uniform and `sinh`-stretched static grids solved via the `O(N)`
//! Thomas algorithm. These are standard textbook methods used strictly as
//! baselines against `experimental::gem_cn`.

use crate::baselines::thomas::thomas_solve_in_place;

/// Configuration for 1D Crank-Nicolson PDE solvers.
#[derive(Debug, Clone, Copy)]
pub struct CnConfig {
    /// Spot price `S_0` at which to evaluate the price and Gamma.
    pub s0: f64,
    /// Strike price `K`.
    pub strike: f64,
    /// Risk-free rate `r`.
    pub rate: f64,
    /// Volatility `sigma`.
    pub vol: f64,
    /// Time to maturity `T`.
    pub maturity: f64,
    /// Number of spatial intervals `N` (there are `N + 1` grid nodes).
    pub space_steps: usize,
    /// Number of time steps `M`.
    pub time_steps: usize,
    /// Upper grid boundary `S_max`.
    pub s_max: f64,
    /// Stretching parameter for `sinh` grid (smaller = tighter clustering near strike).
    pub sinh_density: f64,
}

/// Output from a 1D PDE solver.
#[derive(Debug, Clone)]
pub struct CnResult {
    /// Option value interpolated at `S_0`.
    pub price: f64,
    /// Dollar-free Gamma `d^2 V / dS^2` interpolated at `S_0`.
    pub gamma: f64,
    /// Final spatial grid nodes `S_0 < S_1 < ... < S_N`.
    pub grid: Vec<f64>,
    /// Final option values at the grid nodes.
    pub values: Vec<f64>,
    /// Maximum node-spacing ratio `max_i (S_{i+1} - S_i) / min_i (S_{i+1} - S_i)`.
    pub mesh_ratio: f64,
}

/// Builds a uniform grid on `[0, s_max]` with `n + 1` nodes.
pub fn uniform_grid(s_max: f64, n: usize) -> Vec<f64> {
    (0..=n).map(|i| s_max * (i as f64) / (n as f64)).collect()
}

/// Builds a `sinh`-stretched static grid clustered around `center` (typically strike `K`).
pub fn sinh_grid(s_max: f64, center: f64, density: f64, n: usize) -> Vec<f64> {
    let c = density.max(1e-3);
    let xi_min = (-center / c).asinh();
    let xi_max = ((s_max - center) / c).asinh();
    let mut grid = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let u = (i as f64) / (n as f64);
        let xi = xi_min + u * (xi_max - xi_min);
        let s = (center + c * xi.sinh()).clamp(0.0, s_max);
        grid.push(s);
    }
    grid[0] = 0.0;
    grid[n] = s_max;
    grid
}

/// Computes the mesh aspect ratio `max(h) / min(h)`.
pub fn compute_mesh_ratio(grid: &[f64]) -> f64 {
    let mut h_min = f64::INFINITY;
    let mut h_max = 0.0_f64;
    for w in grid.windows(2) {
        let h = w[1] - w[0];
        h_min = h_min.min(h);
        h_max = h_max.max(h);
    }
    if h_min > 0.0 {
        h_max / h_min
    } else {
        f64::INFINITY
    }
}

/// Linearly interpolates `(grid, values)` at `s0`.
pub fn interp_linear(grid: &[f64], values: &[f64], s0: f64) -> f64 {
    let n = grid.len();
    if s0 <= grid[0] {
        return values[0];
    }
    if s0 >= grid[n - 1] {
        return values[n - 1];
    }
    let idx = match grid.binary_search_by(|x| x.partial_cmp(&s0).unwrap()) {
        Ok(i) => return values[i],
        Err(i) => i,
    };
    let s_l = grid[idx - 1];
    let s_r = grid[idx];
    let w = (s0 - s_l) / (s_r - s_l);
    values[idx - 1] * (1.0 - w) + values[idx] * w
}

/// Evaluates discrete second derivative `V_SS` on a non-uniform grid at interior node `i`.
#[inline]
pub fn second_deriv_nonuniform(grid: &[f64], v: &[f64], i: usize) -> f64 {
    let hm = grid[i] - grid[i - 1];
    let hp = grid[i + 1] - grid[i];
    2.0 * (v[i + 1] / (hp * (hm + hp)) - v[i] / (hm * hp) + v[i - 1] / (hm * (hm + hp)))
}

/// Evaluates Gamma `d^2V/dS^2` interpolated at `s0`.
pub fn interp_gamma(grid: &[f64], values: &[f64], s0: f64) -> f64 {
    let n = grid.len();
    if n < 3 {
        return 0.0;
    }
    let idx = match grid.binary_search_by(|x| x.partial_cmp(&s0).unwrap()) {
        Ok(i) => i.clamp(1, n - 2),
        Err(i) => i.clamp(2, n - 2),
    };
    let g_l = second_deriv_nonuniform(grid, values, idx - 1);
    let g_r = second_deriv_nonuniform(grid, values, idx);
    let w = ((s0 - grid[idx - 1]) / (grid[idx] - grid[idx - 1])).clamp(0.0, 1.0);
    g_l * (1.0 - w) + g_r * w
}

/// Builds the Black-Scholes spatial operator coefficients `(alpha_i, beta_i, gamma_i)`
/// for `L V_i = alpha_i V_{i-1} + beta_i V_i + gamma_i V_{i+1}` on a possibly non-uniform grid,
/// with optional moving-frame velocity `s_dot` using upwind stabilization.
#[inline]
pub fn bs_operator_coeffs(
    s: f64,
    hm: f64,
    hp: f64,
    r: f64,
    sigma: f64,
    s_dot: f64,
) -> (f64, f64, f64) {
    let diff = 0.5 * sigma * sigma * s * s;
    let sum_h = hm + hp;
    // Diffusion term (exact 3-point formula on non-uniform grid)
    let mut alpha = 2.0 * diff / (hm * sum_h);
    let mut beta = -2.0 * diff / (hm * hp) - r;
    let mut gamma = 2.0 * diff / (hp * sum_h);

    // Total drift in moving frame: (r * S + S_dot) * V_S
    let drift = r * s + s_dot;
    let cell_peclet = drift.abs() * 0.5 * sum_h / (diff.max(1e-18));
    if cell_peclet <= 1.0 {
        // Central non-uniform first derivative
        let c_m = -hp / (hm * sum_h);
        let c_0 = (hp - hm) / (hm * hp);
        let c_p = hm / (hp * sum_h);
        alpha += drift * c_m;
        beta += drift * c_0;
        gamma += drift * c_p;
    } else if drift >= 0.0 {
        // Forward upwind
        beta -= drift / hp;
        gamma += drift / hp;
    } else {
        // Backward upwind
        alpha -= drift / hm;
        beta += drift / hm;
    }
    (alpha, beta, gamma)
}

fn solve_cn_american_put(cfg: CnConfig, grid: Vec<f64>) -> CnResult {
    let n = cfg.space_steps;
    let m = cfg.time_steps;
    let dt = cfg.maturity / m as f64;
    let mut v: Vec<f64> = grid.iter().map(|&s| (cfg.strike - s).max(0.0)).collect();
    let mut v_next = vec![0.0; n + 1];
    let mut sub = vec![0.0; n + 1];
    let mut diag = vec![0.0; n + 1];
    let mut sup = vec![0.0; n + 1];
    let mut rhs = vec![0.0; n + 1];
    let mut c_prime = vec![0.0; n + 1];
    let mut d_prime = vec![0.0; n + 1];

    // Precompute operator for static grid (use Rannacher 2 half-steps at k=0,1).
    let take_step = |dt_step: f64,
                     theta: f64,
                     tau_end: f64,
                     v_curr: &[f64],
                     v_out: &mut [f64],
                     sub: &mut [f64],
                     diag: &mut [f64],
                     sup: &mut [f64],
                     rhs: &mut [f64],
                     c_prime: &mut [f64],
                     d_prime: &mut [f64]| {
        diag[0] = 1.0;
        sup[0] = 0.0;
        sub[0] = 0.0;
        rhs[0] = cfg.strike * (-cfg.rate * tau_end).exp().max(1.0); // American put at S=0 is K
        rhs[0] = cfg.strike;

        for i in 1..n {
            let hm = grid[i] - grid[i - 1];
            let hp = grid[i + 1] - grid[i];
            let (a, b, g) = bs_operator_coeffs(grid[i], hm, hp, cfg.rate, cfg.vol, 0.0);
            sub[i] = -theta * dt_step * a;
            diag[i] = 1.0 - theta * dt_step * b;
            sup[i] = -theta * dt_step * g;
            let explicit_l = a * v_curr[i - 1] + b * v_curr[i] + g * v_curr[i + 1];
            rhs[i] = v_curr[i] + (1.0 - theta) * dt_step * explicit_l;
        }
        sub[n] = 0.0;
        diag[n] = 1.0;
        sup[n] = 0.0;
        rhs[n] = 0.0;

        thomas_solve_in_place(sub, diag, sup, rhs, c_prime, d_prime, v_out)
            .expect("static CN tridiagonal solve failed");
        // Immediate early-exercise projection for American put (penalty/projection baseline)
        for i in 0..=n {
            let intrinsic = (cfg.strike - grid[i]).max(0.0);
            if v_out[i] < intrinsic {
                v_out[i] = intrinsic;
            }
        }
    };

    for step in 0..m {
        let tau_end = (step + 1) as f64 * dt;
        if step < 2 {
            // Rannacher smoothing: two implicit Euler half-steps
            let mut mid = vec![0.0; n + 1];
            take_step(
                0.5 * dt,
                1.0,
                step as f64 * dt + 0.5 * dt,
                &v,
                &mut mid,
                &mut sub,
                &mut diag,
                &mut sup,
                &mut rhs,
                &mut c_prime,
                &mut d_prime,
            );
            take_step(
                0.5 * dt,
                1.0,
                tau_end,
                &mid,
                &mut v_next,
                &mut sub,
                &mut diag,
                &mut sup,
                &mut rhs,
                &mut c_prime,
                &mut d_prime,
            );
        } else {
            take_step(
                dt,
                0.5,
                tau_end,
                &v,
                &mut v_next,
                &mut sub,
                &mut diag,
                &mut sup,
                &mut rhs,
                &mut c_prime,
                &mut d_prime,
            );
        }
        std::mem::swap(&mut v, &mut v_next);
    }

    let price = interp_linear(&grid, &v, cfg.s0);
    let gamma = interp_gamma(&grid, &v, cfg.s0);
    let mesh_ratio = compute_mesh_ratio(&grid);
    CnResult {
        price,
        gamma,
        grid,
        values: v,
        mesh_ratio,
    }
}

fn solve_cn_barrier_discrete_div(
    cfg: CnConfig,
    grid: Vec<f64>,
    barrier: f64,
    div_amount: f64,
    div_tau: f64,
) -> CnResult {
    let n = cfg.space_steps;
    let m = cfg.time_steps;
    let dt = cfg.maturity / m as f64;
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
    let mut sub = vec![0.0; n + 1];
    let mut diag = vec![0.0; n + 1];
    let mut sup = vec![0.0; n + 1];
    let mut rhs = vec![0.0; n + 1];
    let mut c_prime = vec![0.0; n + 1];
    let mut d_prime = vec![0.0; n + 1];
    let mut div_applied = false;

    for step in 0..m {
        let tau_start = step as f64 * dt;
        let tau_end = (step + 1) as f64 * dt;
        let theta = if step < 2 { 1.0 } else { 0.5 };

        diag[0] = 1.0;
        sup[0] = 0.0;
        sub[0] = 0.0;
        rhs[0] = 0.0;

        for i in 1..n {
            if grid[i] <= barrier {
                sub[i] = 0.0;
                diag[i] = 1.0;
                sup[i] = 0.0;
                rhs[i] = 0.0;
                continue;
            }
            let hm = grid[i] - grid[i - 1];
            let hp = grid[i + 1] - grid[i];
            let (a, b, g) = bs_operator_coeffs(grid[i], hm, hp, cfg.rate, cfg.vol, 0.0);
            sub[i] = -theta * dt * a;
            diag[i] = 1.0 - theta * dt * b;
            sup[i] = -theta * dt * g;
            let explicit_l = a * v[i - 1] + b * v[i] + g * v[i + 1];
            rhs[i] = v[i] + (1.0 - theta) * dt * explicit_l;
        }
        sub[n] = 0.0;
        diag[n] = 1.0;
        sup[n] = 0.0;
        rhs[n] = (grid[n] - cfg.strike * (-cfg.rate * tau_end).exp()).max(0.0);

        thomas_solve_in_place(
            &sub,
            &diag,
            &sup,
            &rhs,
            &mut c_prime,
            &mut d_prime,
            &mut v_next,
        )
        .expect("static CN barrier solve failed");

        if !div_applied && div_tau > tau_start && div_tau <= tau_end {
            div_applied = true;
            for i in 0..=n {
                let s_ex = (grid[i] - div_amount).max(0.0);
                v[i] = if s_ex <= barrier {
                    0.0
                } else {
                    interp_linear(&grid, &v_next, s_ex)
                };
            }
        } else {
            std::mem::swap(&mut v, &mut v_next);
        }
    }

    let price = interp_linear(&grid, &v, cfg.s0);
    let gamma = interp_gamma(&grid, &v, cfg.s0);
    let mesh_ratio = compute_mesh_ratio(&grid);
    CnResult {
        price,
        gamma,
        grid,
        values: v,
        mesh_ratio,
    }
}

/// American put priced on a static uniform Crank-Nicolson grid.
pub fn cn_american_put_uniform(cfg: CnConfig) -> CnResult {
    let grid = uniform_grid(cfg.s_max, cfg.space_steps);
    solve_cn_american_put(cfg, grid)
}

/// American put priced on a static `sinh`-stretched Crank-Nicolson grid.
pub fn cn_american_put_sinh(cfg: CnConfig) -> CnResult {
    let grid = sinh_grid(cfg.s_max, cfg.strike, cfg.sinh_density, cfg.space_steps);
    solve_cn_american_put(cfg, grid)
}

/// Down-and-out call with a discrete cash dividend priced on a static uniform CN grid.
pub fn cn_barrier_discrete_div_uniform(
    cfg: CnConfig,
    barrier: f64,
    div_amount: f64,
    div_tau: f64,
) -> CnResult {
    let grid = uniform_grid(cfg.s_max, cfg.space_steps);
    solve_cn_barrier_discrete_div(cfg, grid, barrier, div_amount, div_tau)
}

/// Down-and-out call with a discrete cash dividend priced on a static `sinh` CN grid.
pub fn cn_barrier_discrete_div_sinh(
    cfg: CnConfig,
    barrier: f64,
    div_amount: f64,
    div_tau: f64,
) -> CnResult {
    let grid = sinh_grid(cfg.s_max, cfg.strike, cfg.sinh_density, cfg.space_steps);
    solve_cn_barrier_discrete_div(cfg, grid, barrier, div_amount, div_tau)
}

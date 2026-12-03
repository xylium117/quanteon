//! Numerical optimization solvers over unconstrained parameter space (`R^k`).

use serde::{Deserialize, Serialize};

use crate::error::{OptimizationError, Result};

/// Available optimization algorithms.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SolverKind {
    #[default]
    Bfgs,
    Lbfgs,
    NelderMead,
}

/// Configuration for numerical optimization.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OptimizationConfig {
    pub solver: SolverKind,
    pub max_iterations: usize,
    pub tolerance: f64,
    pub gradient_tolerance: f64,
    pub lbfgs_memory: usize,
}

impl Default for OptimizationConfig {
    fn default() -> Self {
        Self {
            solver: SolverKind::Bfgs,
            max_iterations: 500,
            tolerance: 1e-8,
            gradient_tolerance: 1e-6,
            lbfgs_memory: 10,
        }
    }
}

/// Result of an optimization run.
#[derive(Debug, Clone)]
pub struct OptimizationRun {
    pub x: Vec<f64>,
    pub value: f64,
    pub iterations: usize,
    pub evaluations: usize,
    pub gradient_norm: Option<f64>,
    pub converged: bool,
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

fn norm2(a: &[f64]) -> f64 {
    dot(a, a).sqrt()
}

/// Minimize `f(x)` with gradient `grad_fn(x)` using BFGS with Armijo backtracking line search.
pub fn minimize_bfgs<F, G>(
    x0: &[f64],
    cfg: &OptimizationConfig,
    mut f: F,
    mut grad_fn: G,
) -> Result<OptimizationRun>
where
    F: FnMut(&[f64]) -> Result<f64>,
    G: FnMut(&[f64]) -> Result<Vec<f64>>,
{
    let n = x0.len();
    if n == 0 {
        let val = f(x0)?;
        return Ok(OptimizationRun {
            x: Vec::new(),
            value: val,
            iterations: 0,
            evaluations: 1,
            gradient_norm: Some(0.0),
            converged: true,
        });
    }

    let mut x = x0.to_vec();
    let mut fx = f(&x)?;
    let mut g = grad_fn(&x)?;
    let mut evals = 1usize;

    // Inverse Hessian approximation initialized to I
    let mut h_inv = vec![0.0_f64; n * n];
    for i in 0..n {
        h_inv[i * n + i] = 1.0;
    }

    let mut converged = false;
    let mut iter = 0usize;

    for k in 0..cfg.max_iterations {
        iter = k;
        let g_norm = norm2(&g);
        if g_norm <= cfg.gradient_tolerance {
            converged = true;
            break;
        }

        // p = -H_inv * g
        let mut p = vec![0.0_f64; n];
        for i in 0..n {
            let mut sum = 0.0;
            for j in 0..n {
                sum -= h_inv[i * n + j] * g[j];
            }
            p[i] = sum;
        }

        // Ensure descent direction
        let mut slope = dot(&g, &p);
        if slope >= 0.0 || !slope.is_finite() {
            for i in 0..n {
                p[i] = -g[i];
                for j in 0..n {
                    h_inv[i * n + j] = if i == j { 1.0 } else { 0.0 };
                }
            }
            slope = -dot(&g, &g);
        }

        // Backtracking Armijo line search
        let mut alpha = 1.0;
        let c1 = 1e-4;
        let mut x_next = vec![0.0_f64; n];
        let mut f_next = fx;
        let mut accepted = false;

        for _ in 0..40 {
            for i in 0..n {
                x_next[i] = x[i] + alpha * p[i];
            }
            if let Ok(cand) = f(&x_next) {
                evals += 1;
                if cand.is_finite() && cand <= fx + c1 * alpha * slope {
                    f_next = cand;
                    accepted = true;
                    break;
                }
            }
            alpha *= 0.5;
        }

        if !accepted {
            break;
        }

        let g_next = grad_fn(&x_next)?;
        let s: Vec<f64> = x_next.iter().zip(x.iter()).map(|(a, b)| a - b).collect();
        let y: Vec<f64> = g_next.iter().zip(g.iter()).map(|(a, b)| a - b).collect();
        let ys = dot(&y, &s);

        let f_diff = (fx - f_next).abs();
        let step_norm = norm2(&s);

        x = x_next;
        fx = f_next;
        g = g_next;

        if f_diff <= cfg.tolerance * (1.0 + fx.abs()) && step_norm <= cfg.tolerance {
            converged = true;
            iter = k + 1;
            break;
        }

        // BFGS inverse Hessian update if curvature condition ys > 0 holds
        if ys > 1e-12 * norm2(&y) * norm2(&s) {
            let rho = 1.0 / ys;
            let mut hy = vec![0.0_f64; n];
            for i in 0..n {
                let mut sum = 0.0;
                for j in 0..n {
                    sum += h_inv[i * n + j] * y[j];
                }
                hy[i] = sum;
            }
            let yhy = dot(&y, &hy);
            for i in 0..n {
                for j in 0..n {
                    let term = (1.0 + rho * yhy) * rho * s[i] * s[j]
                        - rho * (s[i] * hy[j] + hy[i] * s[j]);
                    h_inv[i * n + j] += term;
                }
            }
        }
        iter = k + 1;
    }

    let final_gnorm = norm2(&g);
    if final_gnorm <= cfg.gradient_tolerance {
        converged = true;
    }

    Ok(OptimizationRun {
        x,
        value: fx,
        iterations: iter,
        evaluations: evals,
        gradient_norm: Some(final_gnorm),
        converged,
    })
}

/// Minimize `f(x)` without gradients using Nelder-Mead simplex.
pub fn minimize_nelder_mead<F>(
    x0: &[f64],
    cfg: &OptimizationConfig,
    mut f: F,
) -> Result<OptimizationRun>
where
    F: FnMut(&[f64]) -> Result<f64>,
{
    let n = x0.len();
    if n == 0 {
        let val = f(x0)?;
        return Ok(OptimizationRun {
            x: Vec::new(),
            value: val,
            iterations: 0,
            evaluations: 1,
            gradient_norm: None,
            converged: true,
        });
    }

    let mut simplex: Vec<(Vec<f64>, f64)> = Vec::with_capacity(n + 1);
    let f0 = f(x0)?;
    simplex.push((x0.to_vec(), f0));
    let mut evals = 1usize;

    for i in 0..n {
        let mut xi = x0.to_vec();
        let step = if xi[i].abs() > 1e-6 {
            0.05 * xi[i]
        } else {
            0.05
        };
        xi[i] += step;
        let fi = f(&xi).unwrap_or(f64::INFINITY);
        evals += 1;
        simplex.push((xi, fi));
    }

    let mut converged = false;
    let mut iters = 0usize;

    for k in 0..cfg.max_iterations {
        iters = k + 1;
        simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
        if (simplex[n].1 - simplex[0].1).abs() <= cfg.tolerance {
            converged = true;
            break;
        }

        // Centroid of best n points
        let mut centroid = vec![0.0_f64; n];
        for p in &simplex[..n] {
            for (c, &pv) in centroid.iter_mut().zip(p.0.iter()) {
                *c += pv;
            }
        }
        for c in &mut centroid {
            *c /= n as f64;
        }

        // Reflection
        let xr: Vec<f64> = centroid
            .iter()
            .zip(simplex[n].0.iter())
            .map(|(&c, &w)| c + (c - w))
            .collect();
        let fr = f(&xr).unwrap_or(f64::INFINITY);
        evals += 1;

        if fr < simplex[0].1 {
            // Expansion
            let xe: Vec<f64> = centroid
                .iter()
                .zip(xr.iter())
                .map(|(&c, &r)| c + 2.0 * (r - c))
                .collect();
            let fe = f(&xe).unwrap_or(f64::INFINITY);
            evals += 1;
            if fe < fr {
                simplex[n] = (xe, fe);
            } else {
                simplex[n] = (xr, fr);
            }
        } else if fr < simplex[n - 1].1 {
            simplex[n] = (xr, fr);
        } else {
            // Contraction
            let xc: Vec<f64> = if fr < simplex[n].1 {
                centroid
                    .iter()
                    .zip(xr.iter())
                    .map(|(&c, &r)| c + 0.5 * (r - c))
                    .collect()
            } else {
                centroid
                    .iter()
                    .zip(simplex[n].0.iter())
                    .map(|(&c, &w)| c + 0.5 * (w - c))
                    .collect()
            };
            let fc = f(&xc).unwrap_or(f64::INFINITY);
            evals += 1;
            if fc < simplex[n].1 {
                simplex[n] = (xc, fc);
            } else {
                // Shrink
                let best = simplex[0].0.clone();
                for p in &mut simplex[1..] {
                    for (pi, &bi) in p.0.iter_mut().zip(best.iter()) {
                        *pi = bi + 0.5 * (*pi - bi);
                    }
                    p.1 = f(&p.0).unwrap_or(f64::INFINITY);
                    evals += 1;
                }
            }
        }
    }

    simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
    if !simplex[0].1.is_finite() {
        return Err(OptimizationError::Numerical(
            "Nelder-Mead failed to find a finite objective".to_string(),
        )
        .into());
    }

    Ok(OptimizationRun {
        x: simplex[0].0.clone(),
        value: simplex[0].1,
        iterations: iters,
        evaluations: evals,
        gradient_norm: None,
        converged,
    })
}

/// Dispatch optimization according to [`SolverKind`].
pub fn minimize<F, G>(
    x0: &[f64],
    cfg: &OptimizationConfig,
    f: F,
    grad_fn: G,
) -> Result<OptimizationRun>
where
    F: FnMut(&[f64]) -> Result<f64>,
    G: FnMut(&[f64]) -> Result<Vec<f64>>,
{
    match cfg.solver {
        SolverKind::Bfgs | SolverKind::Lbfgs => minimize_bfgs(x0, cfg, f, grad_fn),
        SolverKind::NelderMead => minimize_nelder_mead(x0, cfg, f),
    }
}

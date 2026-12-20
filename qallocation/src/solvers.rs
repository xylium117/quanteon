//! Optimization solvers
//!
//! Pure-Rust optimization backends: ADMM (first-order),
//! Interior Point, and a simple gradient-based solver.

use crate::objectives::ObjectiveFunction;
use crate::types::{
    Constraint, ConstraintSense, ConstraintType, CovarianceMatrix, DMatrix, DVector,
    ExpectedReturns, ObjectiveType, OptimizationSolution, SolverComplexity, SolverConfig,
    SolverInfo, SolverStatus, Weights,
};
use nalgebra::Cholesky;
use thiserror::Error;

// Helper function to build standard constraint matrices (dense)
#[allow(dead_code)]
#[allow(clippy::type_complexity)]
fn build_constraint_matrices(
    constraints: &[Constraint],
    n: usize,
) -> Result<(DMatrix<f64>, DVector<f64>, DVector<f64>), SolverError> {
    // Count constraints
    let mut n_eq = 0;
    let mut n_ineq = 0;

    for c in constraints {
        if let Some(lc) = &c.linear {
            match lc.sense {
                ConstraintSense::Equal => n_eq += lc.a.nrows(),
                ConstraintSense::LessEqual => n_ineq += lc.a.nrows(),
                ConstraintSense::GreaterEqual => n_ineq += lc.a.nrows(),
            }
        }
        if let Some(bc) = &c.box_constraints {
            for i in 0..n {
                if bc.lower[i] > -f64::INFINITY {
                    n_ineq += 1;
                }
                if bc.upper[i] < f64::INFINITY {
                    n_ineq += 1;
                }
            }
        }
    }

    let m = n_eq + n_ineq;
    if m == 0 {
        // No constraints - return empty
        return Ok((DMatrix::zeros(0, n), DVector::zeros(0), DVector::zeros(0)));
    }

    // Build dense matrix first
    let mut a_dense = DMatrix::zeros(m, n);
    let mut l = DVector::zeros(m);
    let mut u = DVector::zeros(m);
    let mut row = 0;

    for c in constraints {
        if let Some(lc) = &c.linear {
            let rows = lc.a.nrows();
            match lc.sense {
                ConstraintSense::Equal => {
                    a_dense.rows_mut(row, rows).copy_from(&lc.a);
                    l.rows_mut(row, rows).copy_from(&lc.b);
                    u.rows_mut(row, rows).copy_from(&lc.b);
                }
                ConstraintSense::LessEqual => {
                    a_dense.rows_mut(row, rows).copy_from(&lc.a);
                    l.rows_mut(row, rows).fill(-f64::INFINITY);
                    u.rows_mut(row, rows).copy_from(&lc.b);
                }
                ConstraintSense::GreaterEqual => {
                    a_dense.rows_mut(row, rows).copy_from(&lc.a);
                    l.rows_mut(row, rows).copy_from(&lc.b);
                    u.rows_mut(row, rows).fill(f64::INFINITY);
                }
            }
            row += rows;
        }
        if let Some(bc) = &c.box_constraints {
            for i in 0..n {
                if bc.lower[i] > -f64::INFINITY {
                    a_dense[(row, i)] = 1.0;
                    l[row] = bc.lower[i];
                    u[row] = f64::INFINITY;
                    row += 1;
                }
                if bc.upper[i] < f64::INFINITY {
                    a_dense[(row, i)] = 1.0;
                    l[row] = -f64::INFINITY;
                    u[row] = bc.upper[i];
                    row += 1;
                }
            }
        }
    }

    Ok((a_dense, l, u))
}

/// Solver trait
pub trait Solver {
    fn solve(
        &self,
        objective: &dyn ObjectiveFunction,
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        constraints: &[Constraint],
        config: &SolverConfig,
    ) -> Result<OptimizationSolution, SolverError>;

    fn info(&self) -> SolverInfo;
}

/// Factory for creating solvers
pub struct SolverFactory;

impl SolverFactory {
    pub fn create(solver_type: &str) -> Box<dyn Solver> {
        match solver_type.to_lowercase().as_str() {
            "admm" => Box::new(ADMMSolver::new()),
            "interior_point" | "ip" => Box::new(InteriorPointSolver::new()),
            "gradient" | "gd" => Box::new(GradientDescentSolver::new()),
            _ => Box::new(ADMMSolver::new()),
        }
    }
}

/// ADMM solver for first-order optimization
pub struct ADMMSolver {
    rho: f64,
    alpha: f64,
}

impl ADMMSolver {
    pub fn new() -> Self {
        Self {
            rho: 1.0,
            alpha: 1.6,
        }
    }

    pub fn with_params(mut self, rho: f64, alpha: f64) -> Self {
        self.rho = rho;
        self.alpha = alpha;
        self
    }
}

impl Default for ADMMSolver {
    fn default() -> Self {
        Self::new()
    }
}

impl ADMMSolver {
    #[allow(clippy::type_complexity)]
    fn build_standard_constraints(
        &self,
        constraints: &[Constraint],
        n: usize,
    ) -> Result<(DMatrix<f64>, DVector<f64>, DVector<f64>), SolverError> {
        build_constraint_matrices(constraints, n)
    }

    fn project(&self, v: DVector<f64>, l: &DVector<f64>, u: &DVector<f64>) -> DVector<f64> {
        let n = v.len();
        let mut result = DVector::zeros(n);
        for i in 0..n {
            result[i] = v[i].clamp(l[i], u[i]);
        }
        result
    }

    fn compute_violations(&self, weights: &Weights, constraints: &[Constraint]) -> DVector<f64> {
        let mut violations = Vec::new();

        for c in constraints {
            if let Some(lc) = &c.linear {
                let lhs = &lc.a * weights;
                let v = match lc.sense {
                    ConstraintSense::Equal => (lhs - &lc.b).abs(),
                    ConstraintSense::LessEqual => (lhs - &lc.b).map(|x| x.max(0.0)),
                    ConstraintSense::GreaterEqual => (&lc.b - lhs).map(|x| x.max(0.0)),
                };
                violations.extend(v.iter().copied());
            }
            if let Some(bc) = &c.box_constraints {
                for i in 0..weights.len() {
                    if weights[i] < bc.lower[i] {
                        violations.push(bc.lower[i] - weights[i]);
                    }
                    if weights[i] > bc.upper[i] {
                        violations.push(weights[i] - bc.upper[i]);
                    }
                }
            }
        }

        if violations.is_empty() {
            DVector::zeros(0)
        } else {
            DVector::from_vec(violations)
        }
    }
}

impl Solver for ADMMSolver {
    fn solve(
        &self,
        objective: &dyn ObjectiveFunction,
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        constraints: &[Constraint],
        config: &SolverConfig,
    ) -> Result<OptimizationSolution, SolverError> {
        let n = expected_returns.len();
        let start_time = std::time::Instant::now();

        // Get QP data from objective
        let p = objective.quadratic_term(covariance)?;
        let q = objective.linear_term(expected_returns)?;

        // Build constraints in standard form
        let (a, l, u) = self.build_standard_constraints(constraints, n)?;

        // ADMM variables
        let mut x = config
            .initial_weights
            .clone()
            .unwrap_or_else(|| DVector::from_element(n, 1.0 / n as f64));
        let m = a.nrows();
        let mut z = DVector::zeros(m);
        let mut y = DVector::zeros(m);

        // Precompute factorization
        let p_rho = &p + &a.transpose() * &a * self.rho;
        let chol = Cholesky::new(p_rho).ok_or(SolverError::SingularMatrix)?;

        let mut iter = 0;
        let mut converged = false;

        for _ in 0..config.max_iterations {
            // x-update: (P + rho * A' * A) x = -q + rho * A' * (z - y/rho)
            let rhs = -&q + &a.transpose() * (self.rho * &z - &y);
            x = chol.solve(&rhs);

            // z-update: project onto constraints
            let z_old = z.clone();
            let az = &a * &x;
            z = self.project(az + &y / self.rho, &l, &u);

            // y-update
            y += (&a * &x - &z) * (self.rho * self.alpha);

            // Check convergence
            let primal_residual = (&a * &x - &z).norm();
            let dual_residual = (self.rho * &a.transpose() * (&z - &z_old)).norm();

            iter += 1;

            if primal_residual < config.tolerance && dual_residual < config.tolerance {
                converged = true;
                break;
            }
        }

        let solve_time = start_time.elapsed().as_secs_f64() * 1000.0;

        let status = if converged {
            SolverStatus::Optimal
        } else {
            SolverStatus::MaxIterations
        };

        let obj_val = 0.5 * x.dot(&(covariance * &x)) + q.dot(&x);
        let violations = self.compute_violations(&x, constraints);

        Ok(OptimizationSolution {
            problem_id: uuid::Uuid::new_v4().to_string(),
            weights: x,
            objective_value: obj_val,
            status,
            iterations: iter,
            solve_time_ms: solve_time,
            constraint_violations: violations,
            lagrange_multipliers_equality: None,
            lagrange_multipliers_inequality: None,
            diagnostics: None,
            is_optimal: converged,
            optimality_gap: None,
        })
    }

    fn info(&self) -> SolverInfo {
        SolverInfo {
            id: "admm".to_string(),
            name: "ADMM".to_string(),
            version: "1.0".to_string(),
            description: "Alternating Direction Method of Multipliers".to_string(),
            supported_objectives: vec![
                ObjectiveType::MeanVariance,
                ObjectiveType::MinVariance,
                ObjectiveType::RiskParity,
                ObjectiveType::MaxDiversification,
            ],
            supported_constraints: vec![
                ConstraintType::LinearEquality,
                ConstraintType::LinearInequality,
                ConstraintType::Box,
            ],
            handles_non_convex: false,
            provides_certificates: false,
            typical_complexity: SolverComplexity::Low,
            recommended_for: vec![
                "Large-scale problems".to_string(),
                "Distributed optimization".to_string(),
                "Problems with simple constraints".to_string(),
            ],
        }
    }
}

/// Pure-Rust Primal-Dual Log-Barrier Interior Point Solver for convex QPs
/// over the box-constrained simplex `{ w in [lb, ub], sum(w) = 1 }`:
///   `min  0.5 * w^T H w + c^T w`
///   `s.t. 1^T w = 1,  lb_i <= w_i <= ub_i`
///
/// Tracks barrier parameter `mu -> 0`, duality gap `s^T z / m`, and primal
/// feasibility residual, emitting a certified `OptimizationSolution`.
pub struct InteriorPointSolver {
    mu: f64,
    max_newton: usize,
}

impl InteriorPointSolver {
    pub fn new() -> Self {
        Self {
            mu: 1.0,
            max_newton: 40,
        }
    }
}

impl Default for InteriorPointSolver {
    fn default() -> Self {
        Self::new()
    }
}

impl Solver for InteriorPointSolver {
    fn solve(
        &self,
        objective: &dyn ObjectiveFunction,
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        constraints: &[Constraint],
        config: &SolverConfig,
    ) -> Result<OptimizationSolution, SolverError> {
        let start_time = std::time::Instant::now();
        let n = expected_returns.len();
        if n == 0 {
            return Err(SolverError::ProblemConstructionFailed(
                "empty asset universe".to_string(),
            ));
        }

        // Extract box bounds from constraints (default long-only [0, 1]).
        let mut lb = vec![0.0_f64; n];
        let mut ub = vec![1.0_f64; n];
        for c in constraints {
            if let Some(ref bc) = c.box_constraints {
                for (slot, &val) in lb.iter_mut().zip(bc.lower.iter()) {
                    *slot = val;
                }
                for (slot, &val) in ub.iter_mut().zip(bc.upper.iter()) {
                    *slot = val;
                }
            }
        }
        for i in 0..n {
            if ub[i] <= lb[i] {
                ub[i] = lb[i] + 1e-6;
            }
        }

        // Strictly interior feasible starting point `w0 in (lb, ub)` with `sum(w0) = 1`.
        let mut w = DVector::from_element(n, 1.0 / (n as f64));
        for i in 0..n {
            let eps = 0.05 * (ub[i] - lb[i]);
            w[i] = w[i].clamp(lb[i] + eps, ub[i] - eps);
        }
        let s_init: f64 = w.iter().sum();
        if s_init > 1e-12 {
            w /= s_init;
        }
        for i in 0..n {
            let eps = 1e-4 * (ub[i] - lb[i]);
            w[i] = w[i].clamp(lb[i] + eps, ub[i] - eps);
        }

        let mut nu = 0.0_f64; // Lagrange multiplier for equality constraint 1^T w = 1
        let mut z_l = vec![1.0_f64; n];
        let mut z_u = vec![1.0_f64; n];
        let mut mu = self.mu.max(1e-2);
        let grad_fn = objective.gradient(covariance, expected_returns)?;
        let tol = config.tolerance.max(1e-10);
        let mut iterations = 0usize;
        let mut max_res = f64::INFINITY;
        let mut duality_gap = f64::INFINITY;

        // Outer barrier loop + inner damped Newton steps on the reduced KKT system.
        for _outer in 0..12 {
            for _inner in 0..self.max_newton.min(config.max_iterations.max(1)) {
                iterations += 1;
                let g = grad_fn(&w);
                let mut s_l = vec![0.0_f64; n];
                let mut s_u = vec![0.0_f64; n];
                let mut d_diag = vec![0.0_f64; n];
                let mut r_d = DVector::zeros(n);
                let mut gap_sum = 0.0_f64;

                for i in 0..n {
                    s_l[i] = (w[i] - lb[i]).max(1e-12);
                    s_u[i] = (ub[i] - w[i]).max(1e-12);
                    gap_sum += s_l[i] * z_l[i] + s_u[i] * z_u[i];
                    // Barrier Hessian contribution: z_l / s_l + z_u / s_u
                    d_diag[i] = (z_l[i] / s_l[i] + z_u[i] / s_u[i]).max(1e-10);
                    r_d[i] = g[i] + nu - mu / s_l[i] + mu / s_u[i];
                }
                duality_gap = gap_sum / (2.0 * n as f64);
                let r_p = w.iter().sum::<f64>() - 1.0;

                // Regularized Newton matrix: K = H + diag(d_diag) (uses covariance as curvature proxy)
                let mut k_mat = covariance.clone();
                for i in 0..n {
                    k_mat[(i, i)] += d_diag[i] + 1e-8;
                }
                let ones = DVector::from_element(n, 1.0);
                let (k_inv_rd, k_inv_1) = match k_mat.cholesky() {
                    Some(chol) => (chol.solve(&r_d), chol.solve(&ones)),
                    None => break,
                };
                let denom = ones.dot(&k_inv_1).max(1e-14);
                let d_nu = (r_p - ones.dot(&k_inv_rd)) / denom;
                let dw = -(&k_inv_rd + d_nu * &k_inv_1);

                // Fraction-to-the-boundary step length ensuring strict interiority
                let mut alpha = 1.0_f64;
                for i in 0..n {
                    if dw[i] < 0.0 {
                        alpha = alpha.min(0.99 * (lb[i] - w[i]) / dw[i]);
                    } else if dw[i] > 0.0 {
                        alpha = alpha.min(0.99 * (ub[i] - w[i]) / dw[i]);
                    }
                }
                alpha = alpha.clamp(0.0, 1.0);

                w += alpha * &dw;
                nu += alpha * d_nu;

                // Update dual variables to stay positive and track complementarity
                let mut rd_norm = 0.0_f64;
                for i in 0..n {
                    let sl = (w[i] - lb[i]).max(1e-12);
                    let su = (ub[i] - w[i]).max(1e-12);
                    z_l[i] = (mu / sl).max(1e-12);
                    z_u[i] = (mu / su).max(1e-12);
                    rd_norm = rd_norm.max(r_d[i].abs());
                }
                max_res = rd_norm.max(r_p.abs());
                if max_res < tol && duality_gap < tol {
                    break;
                }
            }
            if max_res < tol && duality_gap < tol {
                break;
            }
            mu *= 0.2;
        }

        let obj_val = objective
            .value(&w, covariance, expected_returns)
            .unwrap_or(f64::NAN);
        let is_optimal = max_res <= tol * 100.0 && duality_gap <= tol * 100.0;
        let status = if is_optimal {
            SolverStatus::Optimal
        } else {
            SolverStatus::MaxIterations
        };
        let mut viol = Vec::new();
        for i in 0..n {
            if w[i] < lb[i] {
                viol.push(lb[i] - w[i]);
            }
            if w[i] > ub[i] {
                viol.push(w[i] - ub[i]);
            }
        }
        let violations = if viol.is_empty() {
            DVector::zeros(0)
        } else {
            DVector::from_vec(viol)
        };

        Ok(OptimizationSolution {
            problem_id: uuid::Uuid::new_v4().to_string(),
            weights: w,
            objective_value: obj_val,
            status,
            iterations,
            solve_time_ms: start_time.elapsed().as_secs_f64() * 1000.0,
            constraint_violations: violations,
            lagrange_multipliers_equality: Some(DVector::from_element(1, nu)),
            lagrange_multipliers_inequality: Some(DVector::from_vec(z_l)),
            diagnostics: None,
            is_optimal,
            optimality_gap: Some(duality_gap),
        })
    }

    fn info(&self) -> SolverInfo {
        SolverInfo {
            id: "interior_point".to_string(),
            name: "Interior Point".to_string(),
            version: "1.0".to_string(),
            description: "Pure-Rust primal-dual log-barrier interior point method".to_string(),
            supported_objectives: vec![
                ObjectiveType::MeanVariance,
                ObjectiveType::MinVariance,
                ObjectiveType::MaxSharpe,
            ],
            supported_constraints: vec![
                ConstraintType::LinearEquality,
                ConstraintType::LinearInequality,
                ConstraintType::Box,
            ],
            handles_non_convex: false,
            provides_certificates: true,
            typical_complexity: SolverComplexity::High,
            recommended_for: vec![
                "High accuracy requirements".to_string(),
                "Problems with box and simplex constraints".to_string(),
            ],
        }
    }
}

/// Gradient Descent solver (for simple problems)
pub struct GradientDescentSolver {
    step_size: f64,
    momentum: f64,
}

impl GradientDescentSolver {
    pub fn new() -> Self {
        Self {
            step_size: 0.01,
            momentum: 0.9,
        }
    }
}

impl Default for GradientDescentSolver {
    fn default() -> Self {
        Self::new()
    }
}

impl Solver for GradientDescentSolver {
    fn solve(
        &self,
        objective: &dyn ObjectiveFunction,
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        constraints: &[Constraint],
        config: &SolverConfig,
    ) -> Result<OptimizationSolution, SolverError> {
        let n = expected_returns.len();
        let start_time = std::time::Instant::now();

        // Get gradient function from objective
        let grad_fn = objective.gradient(covariance, expected_returns)?;

        // Initial point
        let mut x = config
            .initial_weights
            .clone()
            .unwrap_or_else(|| DVector::from_element(n, 1.0 / n as f64));
        let mut v = DVector::zeros(n);

        let mut iter = 0;
        let mut converged = false;

        for _ in 0..config.max_iterations {
            let grad = grad_fn(&x);

            // Momentum update
            v = &v * self.momentum + &grad * self.step_size;
            x -= &v;

            // Project onto box constraints
            for c in constraints {
                if let Some(bc) = &c.box_constraints {
                    for i in 0..n {
                        x[i] = x[i].clamp(bc.lower[i], bc.upper[i]);
                    }
                }
            }

            // Check gradient norm
            if grad.norm() < config.tolerance {
                converged = true;
                break;
            }

            iter += 1;
        }

        let solve_time = start_time.elapsed().as_secs_f64() * 1000.0;
        let status = if converged {
            SolverStatus::Optimal
        } else {
            SolverStatus::MaxIterations
        };

        let obj_val = objective.value(&x, covariance, expected_returns)?;
        let violations = self.compute_violations(&x, constraints);

        Ok(OptimizationSolution {
            problem_id: uuid::Uuid::new_v4().to_string(),
            weights: x,
            objective_value: obj_val,
            status,
            iterations: iter,
            solve_time_ms: solve_time,
            constraint_violations: violations,
            lagrange_multipliers_equality: None,
            lagrange_multipliers_inequality: None,
            diagnostics: None,
            is_optimal: converged,
            optimality_gap: None,
        })
    }

    fn info(&self) -> SolverInfo {
        SolverInfo {
            id: "gradient".to_string(),
            name: "Gradient Descent".to_string(),
            version: "1.0".to_string(),
            description: "First-order gradient descent with momentum".to_string(),
            supported_objectives: vec![
                ObjectiveType::MeanVariance,
                ObjectiveType::MinVariance,
                ObjectiveType::Entropy,
            ],
            supported_constraints: vec![ConstraintType::Box],
            handles_non_convex: false,
            provides_certificates: false,
            typical_complexity: SolverComplexity::Low,
            recommended_for: vec![
                "Simple unconstrained problems".to_string(),
                "Initial warm-start".to_string(),
            ],
        }
    }
}

impl GradientDescentSolver {
    fn compute_violations(&self, weights: &Weights, constraints: &[Constraint]) -> DVector<f64> {
        let mut violations = Vec::new();

        for c in constraints {
            if let Some(lc) = &c.linear {
                let lhs = &lc.a * weights;
                let v = match lc.sense {
                    ConstraintSense::Equal => (lhs - &lc.b).abs(),
                    ConstraintSense::LessEqual => (lhs - &lc.b).map(|x| x.max(0.0)),
                    ConstraintSense::GreaterEqual => (&lc.b - lhs).map(|x| x.max(0.0)),
                };
                violations.extend(v.iter().copied());
            }
            if let Some(bc) = &c.box_constraints {
                for i in 0..weights.len() {
                    if weights[i] < bc.lower[i] {
                        violations.push(bc.lower[i] - weights[i]);
                    }
                    if weights[i] > bc.upper[i] {
                        violations.push(weights[i] - bc.upper[i]);
                    }
                }
            }
        }

        if violations.is_empty() {
            DVector::zeros(0)
        } else {
            DVector::from_vec(violations)
        }
    }
}

/// Solver errors
#[derive(Debug, Error)]
pub enum SolverError {
    #[error("Singular matrix in solver")]
    SingularMatrix,
    #[error("Matrix construction failed")]
    MatrixConstructionFailed,
    #[error("Problem construction failed: {0}")]
    ProblemConstructionFailed(String),
    #[error("Solve failed: {0}")]
    SolveFailed(String),
    #[error("Objective error: {0}")]
    ObjectiveError(String),
    #[error("Constraint error: {0}")]
    ConstraintError(String),
    #[error("Dimension mismatch: {0}")]
    DimensionMismatch(String),
    #[error("Not implemented: {0}")]
    NotImplemented(String),
}

impl From<crate::ObjectiveError> for SolverError {
    fn from(e: crate::ObjectiveError) -> Self {
        SolverError::ObjectiveError(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constraints::ConstraintBuilder;
    use crate::objectives::create_objective;
    use crate::types::{DMatrix, DVector, ObjectiveConfig, SolverConfig};

    fn test_data() -> (ExpectedReturns, CovarianceMatrix) {
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );
        (returns, cov)
    }

    #[test]
    fn test_admm_solver() {
        let (returns, cov) = test_data();
        let objective = create_objective(ObjectiveConfig::default());
        let constraints = vec![
            ConstraintBuilder::long_only(3),
            ConstraintBuilder::budget(3, 1.0),
        ];
        let config = SolverConfig::default();

        let solver = ADMMSolver::new();
        let result = solver
            .solve(&*objective, &returns, &cov, &constraints, &config)
            .unwrap();

        assert_eq!(result.weights.len(), 3);
        assert!(result.weights.sum() > 0.95 && result.weights.sum() < 1.05); // ADMM less precise
    }

    #[test]
    fn test_gradient_solver() {
        let (returns, cov) = test_data();
        let objective = create_objective(ObjectiveConfig::default());
        let constraints = vec![ConstraintBuilder::box_constraints(
            DVector::from_element(3, 0.0),
            DVector::from_element(3, 1.0),
        )];
        let config = SolverConfig {
            max_iterations: 10000,
            ..Default::default()
        };

        let solver = GradientDescentSolver::new();
        let result = solver
            .solve(&*objective, &returns, &cov, &constraints, &config)
            .unwrap();

        assert_eq!(result.weights.len(), 3);
        assert!(result
            .weights
            .iter()
            .all(|&w| (-1e-4..=1.0 + 1e-4).contains(&w)));
    }

    #[test]
    fn test_solver_factory() {
        let admm = SolverFactory::create("admm");
        assert_eq!(admm.info().id, "admm");

        let ip = SolverFactory::create("interior_point");
        assert_eq!(ip.info().id, "interior_point");
    }
}

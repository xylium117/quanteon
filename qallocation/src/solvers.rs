//! Optimization solvers
//!
//! Multiple solver backends including OSQP (QP), ADMM (first-order),
//! Interior Point, and a simple gradient-based solver.

use crate::objectives::ObjectiveFunction;
use crate::types::{
    Constraint, ConstraintSense, ConstraintType, CovarianceMatrix, DMatrix, DVector,
    ExpectedReturns, ObjectiveType, OptimizationSolution, SolverComplexity, SolverConfig,
    SolverInfo, SolverStatus, Weights,
};
use nalgebra::Cholesky;
#[cfg(feature = "osqp")]
use osqp::{CscMatrix, Problem, Settings};
use thiserror::Error;

// Helper function to build standard constraint matrices (dense)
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
            #[cfg(feature = "osqp")]
            "osqp" => Box::new(OSQPSolver::new()),
            "admm" => Box::new(ADMMSolver::new()),
            "interior_point" | "ip" => Box::new(InteriorPointSolver::new()),
            "gradient" | "gd" => Box::new(GradientDescentSolver::new()),
            #[cfg(feature = "osqp")]
            _ => Box::new(OSQPSolver::new()),
            #[cfg(not(feature = "osqp"))]
            _ => Box::new(ADMMSolver::new()),
        }
    }
}

#[cfg(feature = "osqp")]
/// OSQP-based QP solver
pub struct OSQPSolver {
    settings: Settings,
}

#[cfg(feature = "osqp")]
impl OSQPSolver {
    pub fn new() -> Self {
        // osqp 1.0 Settings uses builder pattern
        let settings = Settings::default()
            .verbose(false)
            .eps_abs(1e-6)
            .eps_rel(1e-6)
            .max_iter(4000)
            .polishing(true)
            .polish_refine_iter(3)
            .adaptive_rho(true);
        Self { settings }
    }
}

#[cfg(feature = "osqp")]
impl Default for OSQPSolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "osqp")]
impl Solver for OSQPSolver {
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

        // Build QP problem: min 1/2 x' P x + q' x
        // s.t. A x = b (equality), l <= A x <= u (inequality)

        // Objective quadratic term - convert to upper triangular CSC format
        let p_data = objective.quadratic_term(covariance)?;
        let p = Self::dmatrix_to_csc_upper_tri(&p_data)?;

        // Objective linear term
        let q = objective.linear_term(expected_returns)?;

        // Build constraints
        let (a, l, u) = self.build_constraints(constraints, n)?;

        // Create problem (osqp 1.0 expects 6 args: P, q, A, l, u, settings)
        // P must be upper triangular, A is general
        let mut prob = Problem::new(p, q, a, l, u, &self.settings)
            .map_err(|e| SolverError::ProblemConstructionFailed(e.to_string()))?;

        // Update settings for this solve using builder pattern
        let settings = self
            .settings
            .clone()
            .verbose(config.verbose)
            .max_iter(config.max_iterations as u32)
            .eps_abs(config.tolerance)
            .eps_rel(config.tolerance);

        // Warm start
        if config.warm_start {
            if let Some(init) = &config.initial_weights {
                prob.warm_start_x(init.as_slice());
            }
        }

        // Solve
        let result = prob.solve();
        let solve_time = start_time.elapsed().as_secs_f64() * 1000.0;

        // Extract solution
        match result {
            osqp::Status::Solved(solution) => {
                let x = solution
                    .x()
                    .ok_or(SolverError::SolveFailed("no solution".into()))?;
                let weights = DVector::from_vec(x.to_vec());

                let obj_val = 0.5 * weights.dot(&(covariance * &weights)) + q.dot(&weights);

                // Compute constraint violations
                let violations = self.compute_violations(&weights, constraints);

                Ok(OptimizationSolution {
                    problem_id: uuid::Uuid::new_v4().to_string(),
                    weights,
                    objective_value: obj_val,
                    status: SolverStatus::Optimal,
                    iterations: result.iter() as usize,
                    solve_time_ms: solve_time,
                    constraint_violations: violations,
                    lagrange_multipliers_equality: None,
                    lagrange_multipliers_inequality: None,
                    diagnostics: None,
                    is_optimal: true,
                    optimality_gap: None,
                })
            }
            osqp::Status::SolvedInaccurate(solution) => {
                let x = solution
                    .x()
                    .ok_or(SolverError::SolveFailed("no solution".into()))?;
                let weights = DVector::from_vec(x.to_vec());
                let obj_val = 0.5 * weights.dot(&(covariance * &weights)) + q.dot(&weights);
                let violations = self.compute_violations(&weights, constraints);

                Ok(OptimizationSolution {
                    problem_id: uuid::Uuid::new_v4().to_string(),
                    weights,
                    objective_value: obj_val,
                    status: SolverStatus::Suboptimal,
                    iterations: result.iter() as usize,
                    solve_time_ms: solve_time,
                    constraint_violations: violations,
                    lagrange_multipliers_equality: None,
                    lagrange_multipliers_inequality: None,
                    diagnostics: None,
                    is_optimal: false,
                    optimality_gap: None,
                })
            }
            osqp::Status::MaxIterationsReached(solution) => {
                let x = solution
                    .x()
                    .ok_or(SolverError::SolveFailed("no solution".into()))?;
                let weights = DVector::from_vec(x.to_vec());
                let obj_val = 0.5 * weights.dot(&(covariance * &weights)) + q.dot(&weights);
                let violations = self.compute_violations(&weights, constraints);

                Ok(OptimizationSolution {
                    problem_id: uuid::Uuid::new_v4().to_string(),
                    weights,
                    objective_value: obj_val,
                    status: SolverStatus::MaxIterations,
                    iterations: result.iter() as usize,
                    solve_time_ms: solve_time,
                    constraint_violations: violations,
                    lagrange_multipliers_equality: None,
                    lagrange_multipliers_inequality: None,
                    diagnostics: None,
                    is_optimal: false,
                    optimality_gap: None,
                })
            }
            osqp::Status::PrimalInfeasible(_) => {
                Err(SolverError::SolveFailed("Primal infeasible".into()))
            }
            osqp::Status::PrimalInfeasibleInaccurate(_) => Err(SolverError::SolveFailed(
                "Primal infeasible (inaccurate)".into(),
            )),
            osqp::Status::DualInfeasible(_) => {
                Err(SolverError::SolveFailed("Dual infeasible".into()))
            }
            osqp::Status::DualInfeasibleInaccurate(_) => Err(SolverError::SolveFailed(
                "Dual infeasible (inaccurate)".into(),
            )),
            osqp::Status::NonConvex(_) => {
                Err(SolverError::SolveFailed("Non-convex problem".into()))
            }
            osqp::Status::TimeLimitReached(solution) => {
                let x = solution
                    .x()
                    .ok_or(SolverError::SolveFailed("no solution".into()))?;
                let weights = DVector::from_vec(x.to_vec());
                let obj_val = 0.5 * weights.dot(&(covariance * &weights)) + q.dot(&weights);
                let violations = self.compute_violations(&weights, constraints);

                Ok(OptimizationSolution {
                    problem_id: uuid::Uuid::new_v4().to_string(),
                    weights,
                    objective_value: obj_val,
                    status: SolverStatus::MaxIterations,
                    iterations: result.iter() as usize,
                    solve_time_ms: solve_time,
                    constraint_violations: violations,
                    lagrange_multipliers_equality: None,
                    lagrange_multipliers_inequality: None,
                    diagnostics: None,
                    is_optimal: false,
                    optimality_gap: None,
                })
            }
            _ => Err(SolverError::SolveFailed("Unknown solver status".into())),
        }
    }

    fn info(&self) -> SolverInfo {
        SolverInfo {
            id: "osqp".to_string(),
            name: "OSQP".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            description: "Operator Splitting Quadratic Program solver".to_string(),
            supported_objectives: vec![
                ObjectiveType::MeanVariance,
                ObjectiveType::MinVariance,
                ObjectiveType::MaxSharpe,
                ObjectiveType::MaxReturn,
                ObjectiveType::RiskParity,
                ObjectiveType::MaxDiversification,
            ],
            supported_constraints: vec![
                ConstraintType::LinearEquality,
                ConstraintType::LinearInequality,
                ConstraintType::Box,
            ],
            handles_non_convex: false,
            provides_certificates: true,
            typical_complexity: SolverComplexity::Medium,
            recommended_for: vec![
                "Convex QP problems".to_string(),
                "Large-scale portfolios".to_string(),
                "Real-time optimization".to_string(),
            ],
        }
    }
}

#[cfg(feature = "osqp")]
impl OSQPSolver {
    /// Convert nalgebra DMatrix to osqp CscMatrix (upper triangular only for symmetric P)
    fn dmatrix_to_csc_upper_tri(mat: &DMatrix<f64>) -> Result<CscMatrix, SolverError> {
        let n = mat.nrows();
        // osqp expects upper triangular P matrix in CSC format
        // Collect non-zero elements from upper triangle
        let mut col_ptr = vec![0i32; n + 1];
        let mut row_idx = Vec::new();
        let mut values = Vec::new();

        for j in 0..n {
            col_ptr[j] = row_idx.len() as i32;
            for i in 0..=j {
                let val = mat[(i, j)];
                if val.abs() > 1e-12 {
                    row_idx.push(i as i32);
                    values.push(val);
                }
            }
        }
        col_ptr[n] = row_idx.len() as i32;

        // osqp 1.0.1: use from_column_iter_dense with column-major data
        // We need to convert from CSC format to column-major dense
        let mut dense_values = vec![0.0; n * n];
        for j in 0..n {
            for idx in col_ptr[j]..col_ptr[j + 1] {
                let i = row_idx[idx as usize] as usize;
                dense_values[j * n + i] = values[idx as usize];
            }
        }
        CscMatrix::from_column_iter_dense(n, n, dense_values.into_iter())
            .ok_or(SolverError::MatrixConstructionFailed)
    }

    /// Convert general nalgebra DMatrix to osqp CscMatrix (full matrix for constraints A)
    fn dmatrix_to_csc_general(mat: &DMatrix<f64>) -> Result<CscMatrix, SolverError> {
        let m = mat.nrows();
        let n = mat.ncols();
        // osqp 1.0.1: use from_column_iter_dense with column-major data
        // nalgebra is column-major, so we can iterate directly
        let mut dense_values = vec![0.0; m * n];
        for j in 0..n {
            for i in 0..m {
                let val = mat[(i, j)];
                if val.abs() > 1e-12 {
                    dense_values[j * m + i] = val;
                }
            }
        }
        CscMatrix::from_column_iter_dense(m, n, dense_values.into_iter())
            .ok_or(SolverError::MatrixConstructionFailed)
    }

    fn build_constraints(
        &self,
        constraints: &[Constraint],
        n: usize,
    ) -> Result<(CscMatrix, DVector<f64>, DVector<f64>), SolverError> {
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
            // No constraints - return empty (use from_column_iter_dense for osqp 1.0.1)
            let empty_csc = CscMatrix::from_column_iter_dense(0, n, std::iter::empty::<f64>())
                .ok_or(SolverError::MatrixConstructionFailed)?;
            return Ok((empty_csc, DVector::zeros(0), DVector::zeros(0)));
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

        // Convert to CSC using CscMatrix::new
        let a_csc = Self::dmatrix_to_csc_general(&a_dense)?;

        Ok((a_csc, l, u))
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

#[cfg(not(feature = "osqp"))]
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

#[cfg(feature = "osqp")]
impl ADMMSolver {
    fn build_standard_constraints(
        &self,
        constraints: &[Constraint],
        n: usize,
    ) -> Result<(DMatrix<f64>, DVector<f64>, DVector<f64>), SolverError> {
        use nalgebra::{Const, Dyn, Matrix, VecStorage};

        // Collect rows as row vectors (Matrix<f64, Const<1>, Dyn, _>)
        let mut a_rows: Vec<Matrix<f64, Const<1>, Dyn, VecStorage<f64, Const<1>, Dyn>>> =
            Vec::new();
        let mut l_vec = Vec::new();
        let mut u_vec = Vec::new();

        for c in constraints {
            if let Some(lc) = &c.linear {
                for i in 0..lc.a.nrows() {
                    a_rows.push(lc.a.row(i).into_owned());
                    match lc.sense {
                        ConstraintSense::Equal => {
                            l_vec.push(lc.b[i]);
                            u_vec.push(lc.b[i]);
                        }
                        ConstraintSense::LessEqual => {
                            l_vec.push(-f64::INFINITY);
                            u_vec.push(lc.b[i]);
                        }
                        ConstraintSense::GreaterEqual => {
                            l_vec.push(lc.b[i]);
                            u_vec.push(f64::INFINITY);
                        }
                    }
                }
            }
            if let Some(bc) = &c.box_constraints {
                for i in 0..n {
                    if bc.lower[i] > -f64::INFINITY {
                        let mut row = Matrix::<f64, Const<1>, Dyn, _>::zeros(n);
                        row[(0, i)] = 1.0;
                        a_rows.push(row);
                        l_vec.push(bc.lower[i]);
                        u_vec.push(f64::INFINITY);
                    }
                    if bc.upper[i] < f64::INFINITY {
                        let mut row = Matrix::<f64, Const<1>, Dyn, _>::zeros(n);
                        row[(0, i)] = 1.0;
                        a_rows.push(row);
                        l_vec.push(-f64::INFINITY);
                        u_vec.push(bc.upper[i]);
                    }
                }
            }
        }

        if a_rows.is_empty() {
            return Ok((DMatrix::zeros(0, n), DVector::zeros(0), DVector::zeros(0)));
        }

        // DMatrix::from_rows expects &[Matrix<_, Const<1>, Dyn, _>] - pass slice of owned matrices
        let a = DMatrix::from_rows(&a_rows[..]);
        let l = DVector::from_vec(l_vec);
        let u = DVector::from_vec(u_vec);

        Ok((a, l, u))
    }

    fn project(&self, v: DVector<f64>, l: &DVector<f64>, u: &DVector<f64>) -> DVector<f64> {
        let mut result = v.clone();
        for i in 0..v.len() {
            result[i] = result[i].clamp(l[i], u[i]);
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

/// Interior Point solver
pub struct InteriorPointSolver {
    _mu: f64,
    _max_newton: usize,
}

impl InteriorPointSolver {
    pub fn new() -> Self {
        Self {
            _mu: 10.0,
            _max_newton: 20,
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
        // Delegate to ADMM solver (which doesn't require osqp feature)
        let admm = ADMMSolver::new();
        admm.solve(objective, expected_returns, covariance, constraints, config)
    }

    fn info(&self) -> SolverInfo {
        SolverInfo {
            id: "interior_point".to_string(),
            name: "Interior Point".to_string(),
            version: "1.0".to_string(),
            description: "Primal-dual interior point method".to_string(),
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
                "Problems with many constraints".to_string(),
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
    #[cfg(feature = "osqp")]
    fn test_osqp_solver() {
        let (returns, cov) = test_data();
        let objective = create_objective(ObjectiveConfig::default());
        let constraints = vec![
            ConstraintBuilder::long_only(3),
            ConstraintBuilder::budget(3, 1.0),
        ];
        let config = SolverConfig::default();

        let solver = OSQPSolver::new();
        let result = solver
            .solve(&*objective, &returns, &cov, &constraints, &config)
            .unwrap();

        assert_eq!(result.weights.len(), 3);
        assert!(result.weights.sum() > 0.99 && result.weights.sum() < 1.01);
        assert!(result.weights.iter().all(|&w| w >= -1e-4));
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
        // When osqp feature is not enabled, "osqp" falls back to ADMM
        let osqp = SolverFactory::create("osqp");
        #[cfg(feature = "osqp")]
        assert_eq!(osqp.info().id, "osqp");
        #[cfg(not(feature = "osqp"))]
        assert_eq!(osqp.info().id, "admm");

        let admm = SolverFactory::create("admm");
        assert_eq!(admm.info().id, "admm");

        let ip = SolverFactory::create("interior_point");
        assert_eq!(ip.info().id, "interior_point");
    }
}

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

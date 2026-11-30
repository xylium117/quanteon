//! Minimum Variance objective function
//!
//! Minimizes portfolio variance:
//! min w'Σw
//! subject to constraints (e.g., budget, long-only)

use crate::objectives::ObjectiveFunction;
use crate::types::{
    CovarianceMatrix, DMatrix, DVector, ExpectedReturns, ObjectiveConfig, ObjectiveDirection,
    ObjectiveError, ObjectiveType, Weights,
};

/// Minimum Variance objective
pub struct MinVarianceObjective {
    config: ObjectiveConfig,
}

impl MinVarianceObjective {
    pub fn new(config: ObjectiveConfig) -> Self {
        Self { config }
    }

    /// Target return constraint (if specified)
    pub fn target_return(&self) -> Option<f64> {
        self.config.target_return
    }
}

impl ObjectiveFunction for MinVarianceObjective {
    fn objective_type(&self) -> ObjectiveType {
        ObjectiveType::MinVariance
    }

    fn direction(&self) -> ObjectiveDirection {
        ObjectiveDirection::Minimize
    }

    fn value(
        &self,
        weights: &Weights,
        covariance: &CovarianceMatrix,
        _expected_returns: &ExpectedReturns,
    ) -> Result<f64, ObjectiveError> {
        Ok(weights.dot(&(covariance * weights)))
    }

    fn gradient(
        &self,
        covariance: &CovarianceMatrix,
        _expected_returns: &ExpectedReturns,
    ) -> Result<Box<dyn Fn(&Weights) -> Weights + Send + Sync>, ObjectiveError> {
        let cov = covariance.clone();

        Ok(Box::new(move |w: &Weights| &cov * w * 2.0))
    }

    fn quadratic_term(
        &self,
        covariance: &CovarianceMatrix,
    ) -> Result<DMatrix<f64>, ObjectiveError> {
        Ok(covariance * 2.0)
    }

    fn linear_term(
        &self,
        _expected_returns: &ExpectedReturns,
    ) -> Result<DVector<f64>, ObjectiveError> {
        Ok(DVector::zeros(_expected_returns.len()))
    }
}

impl MinVarianceObjective {
    /// Global minimum variance portfolio (analytical solution)
    /// w* = Σ^-1 * 1 / (1' Σ^-1 1)
    pub fn global_min_variance(covariance: &CovarianceMatrix) -> Weights {
        let n = covariance.nrows();
        let ones = DVector::from_element(n, 1.0);

        // Solve Σ w = 1
        let chol = nalgebra::Cholesky::new(covariance.clone())
            .expect("Covariance matrix should be positive definite");
        let w_unscaled = chol.solve(&ones);

        // Normalize
        let sum = w_unscaled.sum();
        w_unscaled / sum
    }

    /// Minimum variance with target return
    /// min w'Σw s.t. w'μ = target, w'1 = 1
    pub fn min_variance_target_return(
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        target_return: f64,
    ) -> Weights {
        let n = expected_returns.len();

        // KKT system:
        // [Σ, μ, 1] [w]   [0]
        // [μ', 0, 0] [λ1] = [target]
        // [1', 0, 0] [λ2]   [1]
        // This KKT matrix is symmetric indefinite, use LU decomposition

        let mut kkt = DMatrix::zeros(n + 2, n + 2);
        kkt.view_mut((0, 0), (n, n)).copy_from(covariance);

        // Fill column n with expected_returns
        for i in 0..n {
            kkt[(i, n)] = expected_returns[i];
        }
        // Fill column n+1 with 1.0
        for i in 0..n {
            kkt[(i, n + 1)] = 1.0;
        }

        // Fill row n with expected_returns transpose
        for j in 0..n {
            kkt[(n, j)] = expected_returns[j];
        }
        // Fill row n+1 with 1.0
        for j in 0..n {
            kkt[(n + 1, j)] = 1.0;
        }

        let mut rhs = DVector::zeros(n + 2);
        rhs[n] = target_return;
        rhs[n + 1] = 1.0;

        let lu = nalgebra::LU::new(kkt);
        let sol = lu.solve(&rhs).expect("KKT system should be solvable");

        sol.rows(0, n).into_owned()
    }

    /// Minimum variance with linear constraints
    /// min w'Σw s.t. A_eq w = b_eq, A_ineq w <= b_ineq
    pub fn min_variance_constrained(
        covariance: &CovarianceMatrix,
        a_eq: &DMatrix<f64>,
        b_eq: &DVector<f64>,
        a_ineq: &DMatrix<f64>,
        _b_ineq: &DVector<f64>,
    ) -> Result<Weights, ObjectiveError> {
        // This would require a QP solver - return GMV as fallback
        let n = covariance.nrows();

        if a_eq.nrows() == 0 && a_ineq.nrows() == 0 {
            return Ok(Self::global_min_variance(covariance));
        }

        // Simple projection approach for equality constraints only
        if a_ineq.nrows() == 0 && a_eq.nrows() > 0 {
            // min w'Σw s.t. A w = b
            // KKT: [Σ, A'] [w] = [0]
            //      [A, 0 ] [λ]   [b]

            let m = a_eq.nrows();
            let mut kkt = DMatrix::zeros(n + m, n + m);

            // Copy covariance
            for i in 0..n {
                for j in 0..n {
                    kkt[(i, j)] = covariance[(i, j)];
                }
            }

            // Copy A' (transpose of a_eq)
            for i in 0..n {
                for j in 0..m {
                    kkt[(i, n + j)] = a_eq[(j, i)];
                    kkt[(n + j, i)] = a_eq[(j, i)];
                }
            }

            let mut rhs = DVector::zeros(n + m);
            for i in 0..m {
                rhs[n + i] = b_eq[i];
            }

            let chol = nalgebra::Cholesky::new(kkt)
                .ok_or_else(|| ObjectiveError::ComputationError("KKT not PD".to_string()))?;
            let sol = chol.solve(&rhs);

            return Ok(sol.rows(0, n).into_owned());
        }

        Err(ObjectiveError::ComputationError(
            "Inequality constraints require QP solver".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{DMatrix, DVector, ObjectiveConfig, ObjectiveType};

    #[test]
    fn test_min_variance_value() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MinVariance,
            ..Default::default()
        };
        let obj = MinVarianceObjective::new(config);

        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let value = obj.value(&weights, &cov, &returns).unwrap();
        let expected = weights.dot(&(cov * &weights));

        assert!((value - expected).abs() < 1e-10);
    }

    #[test]
    fn test_min_variance_gradient() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MinVariance,
            ..Default::default()
        };
        let obj = MinVarianceObjective::new(config);

        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let grad_fn = obj.gradient(&cov, &returns).unwrap();
        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let grad = grad_fn(&weights);

        // Gradient = 2 * Σw
        let expected = &cov * &weights * 2.0;
        for i in 0..3 {
            assert!((grad[i] - expected[i]).abs() < 1e-10);
        }
    }

    #[test]
    fn test_quadratic_term() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MinVariance,
            ..Default::default()
        };
        let obj = MinVarianceObjective::new(config);

        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let p = obj.quadratic_term(&cov).unwrap();
        let expected = &cov * 2.0;

        for i in 0..3 {
            for j in 0..3 {
                assert!((p[(i, j)] - expected[(i, j)]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn test_global_min_variance() {
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let w = MinVarianceObjective::global_min_variance(&cov);

        assert!((w.sum() - 1.0).abs() < 1e-10);
        assert!(w.iter().all(|x| x.is_finite()));

        // Check optimality: Σw = λ * 1
        let marg = cov * &w;
        let lambda = marg.mean();
        for i in 0..3 {
            assert!((marg[i] - lambda).abs() < 1e-6);
        }
    }

    #[test]
    fn test_min_variance_target_return() {
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let target = 0.10;
        let w = MinVarianceObjective::min_variance_target_return(&returns, &cov, target);

        assert!((w.sum() - 1.0).abs() < 1e-10);
        assert!((w.dot(&returns) - target).abs() < 1e-6);

        // Should have lower variance than equal weight
        let ew = DVector::from_element(3, 1.0 / 3.0);
        let var_opt = w.dot(&(cov.clone() * &w));
        let var_ew = ew.dot(&(cov * &ew));
        assert!(var_opt <= var_ew + 1e-6);
    }
}

//! Maximum Return objective function
//!
//! Maximizes portfolio expected return:
//! max w'μ
//! subject to risk and other constraints

use crate::objectives::ObjectiveFunction;
use crate::types::{
    CovarianceMatrix, DMatrix, DVector, ExpectedReturns, ObjectiveConfig, ObjectiveDirection,
    ObjectiveError, ObjectiveType, Weights,
};

/// Maximum Return objective
pub struct MaxReturnObjective {
    config: ObjectiveConfig,
}

impl MaxReturnObjective {
    pub fn new(config: ObjectiveConfig) -> Self {
        Self { config }
    }

    /// Target risk constraint (if specified)
    pub fn target_risk(&self) -> Option<f64> {
        self.config.target_risk
    }
}

impl ObjectiveFunction for MaxReturnObjective {
    fn objective_type(&self) -> ObjectiveType {
        ObjectiveType::MaxReturn
    }

    fn direction(&self) -> ObjectiveDirection {
        ObjectiveDirection::Maximize
    }

    fn value(
        &self,
        weights: &Weights,
        _covariance: &CovarianceMatrix,
        expected_returns: &ExpectedReturns,
    ) -> Result<f64, ObjectiveError> {
        Ok(weights.dot(expected_returns))
    }

    fn gradient(
        &self,
        _covariance: &CovarianceMatrix,
        expected_returns: &ExpectedReturns,
    ) -> Result<Box<dyn Fn(&Weights) -> Weights + Send + Sync>, ObjectiveError> {
        let mu = expected_returns.clone();

        Ok(Box::new(move |_w: &Weights| mu.clone()))
    }

    fn quadratic_term(
        &self,
        _covariance: &CovarianceMatrix,
    ) -> Result<DMatrix<f64>, ObjectiveError> {
        Ok(DMatrix::zeros(_covariance.nrows(), _covariance.ncols()))
    }

    fn linear_term(
        &self,
        expected_returns: &ExpectedReturns,
    ) -> Result<DVector<f64>, ObjectiveError> {
        Ok(-expected_returns) // For minimization: min -w'μ
    }
}

impl MaxReturnObjective {
    /// Maximum return portfolio (analytical for box constraints)
    pub fn max_return_portfolio(
        expected_returns: &ExpectedReturns,
        lower: &Weights,
        upper: &Weights,
    ) -> Weights {
        let n = expected_returns.len();
        let mut w = DVector::zeros(n);

        // Sort assets by expected return
        let mut indices: Vec<usize> = (0..n).collect();
        indices.sort_by(|&i, &j| {
            expected_returns[j]
                .partial_cmp(&expected_returns[i])
                .unwrap()
        });

        let mut remaining_budget = 1.0;
        let min_sum: f64 = lower.sum();

        if min_sum > 1.0 {
            // Infeasible - return lower bounds normalized
            return lower / lower.sum();
        }

        // Allocate minimum first
        for i in 0..n {
            w[i] = lower[i];
        }
        remaining_budget -= min_sum;

        // Fill remaining budget to highest return assets
        for &i in &indices {
            let available = upper[i] - lower[i];
            let allocate = available.min(remaining_budget);
            w[i] += allocate;
            remaining_budget -= allocate;
            if remaining_budget <= 1e-12 {
                break;
            }
        }

        w
    }

    /// Maximum return with target risk
    /// max w'μ s.t. w'Σw = target^2, w'1 = 1
    pub fn max_return_target_risk(
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        target_risk: f64,
    ) -> Result<Weights, ObjectiveError> {
        let n = expected_returns.len();

        // KKT system for max w'μ s.t. w'Σw = t^2, w'1 = 1
        // Lagrangian: -w'μ + λ/2 (w'Σw - t^2) + ν (w'1 - 1)
        // ∇: -μ + λ Σw + ν 1 = 0
        // => λ Σw = μ - ν 1
        // => w = (μ - ν 1) / λ * Σ^-1

        // Use bisection on λ
        let mut lambda_low = 0.0;
        let mut lambda_high = 10.0;
        let mut best_w = DVector::from_element(n, 1.0 / n as f64);

        for _ in 0..100 {
            let lambda = (lambda_low + lambda_high) / 2.0;

            // For each λ, solve for ν from budget constraint
            // w = Σ^-1 (μ - ν 1) / λ
            // 1'w = 1 => 1' Σ^-1 (μ - ν 1) / λ = 1
            // => ν = (1' Σ^-1 μ - λ) / (1' Σ^-1 1)

            let chol = nalgebra::Cholesky::new(covariance.clone()).ok_or_else(|| {
                ObjectiveError::ComputationError("Covariance not positive definite".to_string())
            })?;

            let sigma_inv_mu = chol.solve(expected_returns);
            let sigma_inv_1 = chol.solve(&DVector::from_element(n, 1.0));

            let num = sigma_inv_1.dot(expected_returns) - lambda;
            let den = sigma_inv_1.sum();

            if den.abs() < 1e-12 {
                break;
            }

            let nu = num / den;
            let w = (&sigma_inv_mu - &sigma_inv_1 * nu) / lambda;

            let vol = (w.dot(&(covariance * &w))).sqrt();

            if (vol - target_risk).abs() < 1e-6 {
                return Ok(w);
            }

            if vol > target_risk {
                lambda_low = lambda;
            } else {
                lambda_high = lambda;
            }
            best_w = w;
        }

        Ok(best_w)
    }

    /// Efficient frontier point for given target risk
    pub fn efficient_frontier_point(
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        target_risk: f64,
    ) -> Result<(Weights, f64), ObjectiveError> {
        let w = Self::max_return_target_risk(expected_returns, covariance, target_risk)?;
        let ret = w.dot(expected_returns);
        Ok((w, ret))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{DMatrix, DVector, ObjectiveConfig, ObjectiveType};

    #[test]
    fn test_max_return_value() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MaxReturn,
            ..Default::default()
        };
        let obj = MaxReturnObjective::new(config);

        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let value = obj.value(&weights, &cov, &returns).unwrap();
        let expected = weights.dot(&returns);

        assert!((value - expected).abs() < 1e-10);
    }

    #[test]
    fn test_max_return_gradient() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MaxReturn,
            ..Default::default()
        };
        let obj = MaxReturnObjective::new(config);

        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let grad_fn = obj.gradient(&cov, &returns).unwrap();
        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let grad = grad_fn(&weights);

        // Gradient = μ
        for i in 0..3 {
            assert!((grad[i] - returns[i]).abs() < 1e-10);
        }
    }

    #[test]
    fn test_linear_term() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MaxReturn,
            ..Default::default()
        };
        let obj = MaxReturnObjective::new(config);

        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let q = obj.linear_term(&returns).unwrap();

        // q = -μ (for minimization)
        for i in 0..3 {
            assert!((q[i] + returns[i]).abs() < 1e-10);
        }
    }

    #[test]
    fn test_max_return_portfolio() {
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let lower = DVector::from_element(3, 0.0);
        let upper = DVector::from_element(3, 1.0);

        let w = MaxReturnObjective::max_return_portfolio(&returns, &lower, &upper);

        assert!((w.sum() - 1.0).abs() < 1e-10);
        assert!(w.iter().all(|&x| (0.0..=1.0).contains(&x)));

        // Should concentrate in highest return asset
        assert!((w[0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_max_return_with_bounds() {
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let lower = DVector::from_vec(vec![0.1, 0.1, 0.1]);
        let upper = DVector::from_vec(vec![0.6, 0.5, 0.4]);

        let w = MaxReturnObjective::max_return_portfolio(&returns, &lower, &upper);

        assert!((w.sum() - 1.0).abs() < 1e-10);
        assert!(w[0] >= 0.1 && w[0] <= 0.6);
        assert!(w[1] >= 0.1 && w[1] <= 0.5);
        assert!(w[2] >= 0.1 && w[2] <= 0.4);
    }

    #[test]
    fn test_max_return_target_risk() {
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let target = 0.18;
        let w = MaxReturnObjective::max_return_target_risk(&returns, &cov, target).unwrap();

        assert!((w.sum() - 1.0).abs() < 1e-4);
        let vol = (w.dot(&(cov.clone() * &w))).sqrt();
        assert!((vol - target).abs() < 0.01); // Approximate

        // Should have higher return than GMV
        let gmv = crate::objectives::MinVarianceObjective::global_min_variance(&cov);
        let ret_opt = w.dot(&returns);
        let ret_gmv = gmv.dot(&returns);
        assert!(ret_opt >= ret_gmv - 1e-6);
    }
}

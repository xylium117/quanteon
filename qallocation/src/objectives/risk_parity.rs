//! Risk Parity objective function
//!
//! Risk parity aims to equalize risk contributions across assets:
//! min sum_i (RC_i - RC_avg)^2
//! where RC_i = w_i * (Σw)_i is the risk contribution of asset i

use crate::objectives::ObjectiveFunction;
use crate::types::{
    CovarianceMatrix, DMatrix, DVector, ExpectedReturns, ObjectiveConfig, ObjectiveDirection,
    ObjectiveError, ObjectiveType, Weights,
};

/// Risk Parity objective
pub struct RiskParityObjective {
    _config: ObjectiveConfig,
    /// Target risk contributions (optional, defaults to equal)
    target_contributions: Option<DVector<f64>>,
}

impl RiskParityObjective {
    pub fn new(config: ObjectiveConfig) -> Self {
        Self {
            _config: config,
            target_contributions: None,
        }
    }

    pub fn with_targets(mut self, targets: DVector<f64>) -> Self {
        self.target_contributions = Some(targets);
        self
    }
}

impl ObjectiveFunction for RiskParityObjective {
    fn objective_type(&self) -> ObjectiveType {
        ObjectiveType::RiskParity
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
        let n = weights.len();

        // Risk contributions
        let marg_risk = covariance * weights;
        let risk_contrib = weights.component_mul(&marg_risk);
        let total_risk = risk_contrib.sum();

        // Target contributions
        let targets = if let Some(t) = &self.target_contributions {
            t.clone()
        } else {
            DVector::from_element(n, total_risk / n as f64)
        };

        // Sum of squared deviations
        let diff = &risk_contrib - &targets;
        Ok(diff.dot(&diff))
    }

    fn gradient(
        &self,
        covariance: &CovarianceMatrix,
        _expected_returns: &ExpectedReturns,
    ) -> Result<Box<dyn Fn(&Weights) -> Weights + Send + Sync>, ObjectiveError> {
        let cov = covariance.clone();
        let targets = self.target_contributions.clone();

        Ok(Box::new(move |w: &Weights| {
            let n = w.len();
            let marg = &cov * w;
            let rc = w.component_mul(&marg);
            let total_rc = rc.sum();

            let t = if let Some(ref targets) = targets {
                targets.clone()
            } else {
                DVector::from_element(n, total_rc / n as f64)
            };

            // Gradient of sum_i (RC_i - t_i)^2
            // d/dw_j sum_i (w_i * (Σw)_i - t_i)^2
            // = 2 * sum_i (RC_i - t_i) * d(RC_i)/dw_j
            // d(RC_i)/dw_j = Σ_ij * w_i + Σ_ii * δ_ij (for diagonal)
            // Actually: RC_i = w_i * sum_k Σ_ik w_k
            // d(RC_i)/dw_j = Σ_ij * w_i + δ_ij * sum_k Σ_ik w_k
            //             = Σ_ij * w_i + δ_ij * marg_i

            let mut grad = DVector::zeros(n);
            let diff = &rc - &t;

            for j in 0..n {
                let mut sum = 0.0;
                for i in 0..n {
                    let d_rc = cov[(i, j)] * w[i] + if i == j { marg[i] } else { 0.0 };
                    sum += diff[i] * d_rc;
                }
                grad[j] = 2.0 * sum;
            }

            grad
        }))
    }

    fn quadratic_term(
        &self,
        covariance: &CovarianceMatrix,
    ) -> Result<DMatrix<f64>, ObjectiveError> {
        // Risk parity is not quadratic - return approximation
        // Near equal weights, can approximate
        Ok(DMatrix::zeros(covariance.nrows(), covariance.ncols()))
    }

    fn linear_term(
        &self,
        _expected_returns: &ExpectedReturns,
    ) -> Result<DVector<f64>, ObjectiveError> {
        Ok(DVector::zeros(_expected_returns.len()))
    }
}

impl RiskParityObjective {
    /// Budget-constrained risk parity using iterative scaling
    pub fn budget_risk_parity(
        covariance: &CovarianceMatrix,
        budget: f64,
        max_iter: usize,
        tol: f64,
    ) -> Weights {
        let n = covariance.nrows();
        let mut w = DVector::from_element(n, budget / n as f64);

        for _ in 0..max_iter {
            let marg = covariance * &w;
            let rc = w.component_mul(&marg);
            let total_rc = rc.sum();
            let target = total_rc / n as f64;

            // Update weights proportionally
            for i in 0..n {
                if rc[i] > 0.0 {
                    w[i] *= (target / rc[i]).sqrt();
                }
            }

            // Renormalize to budget
            w *= budget / w.sum();

            // Check convergence
            let max_dev = (&rc - DVector::from_element(n, target)).abs().max();
            if max_dev < tol {
                break;
            }
        }

        w
    }

    /// Risk budgeting with custom risk budgets
    pub fn risk_budgeting(
        covariance: &CovarianceMatrix,
        risk_budgets: &DVector<f64>,
        max_iter: usize,
        tol: f64,
    ) -> Weights {
        let n = covariance.nrows();
        let mut w = DVector::from_element(n, 1.0 / n as f64);

        for _ in 0..max_iter {
            let marg = covariance * &w;
            let rc = w.component_mul(&marg);

            // Update weights to match risk budgets
            for i in 0..n {
                if rc[i] > 0.0 {
                    w[i] *= (risk_budgets[i] / rc[i]).sqrt();
                }
            }

            // Normalize to sum to 1
            let sum_w = w.sum();
            if sum_w > 0.0 {
                w /= sum_w;
            }

            // Check convergence
            let max_dev = (&rc - risk_budgets).abs().max();
            if max_dev < tol {
                break;
            }
        }

        // Final normalization
        let sum_w = w.sum();
        if sum_w > 0.0 {
            w /= sum_w;
        }

        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{DMatrix, DVector, ObjectiveConfig, ObjectiveType};

    #[test]
    fn test_risk_parity_value() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::RiskParity,
            ..Default::default()
        };
        let obj = RiskParityObjective::new(config);

        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let value = obj.value(&weights, &cov, &returns).unwrap();
        assert!(value >= 0.0);
        assert!(value.is_finite());
    }

    #[test]
    fn test_risk_parity_gradient() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::RiskParity,
            ..Default::default()
        };
        let obj = RiskParityObjective::new(config);

        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let grad_fn = obj.gradient(&cov, &returns).unwrap();
        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let grad = grad_fn(&weights);

        assert_eq!(grad.len(), 3);
        assert!(grad.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn test_budget_risk_parity() {
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let w = RiskParityObjective::budget_risk_parity(&cov, 1.0, 1000, 1e-8);

        assert!((w.sum() - 1.0).abs() < 1e-6);
        assert!(w.iter().all(|&x| x > 0.0));

        // Check equal risk contributions
        let marg = cov * &w;
        let rc = w.component_mul(&marg);
        let target = rc.mean();

        for i in 0..3 {
            assert!((rc[i] - target).abs() < 1e-4);
        }
    }

    #[test]
    fn test_risk_budgeting() {
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );
        let budgets = DVector::from_vec(vec![0.5, 0.3, 0.2]);

        let w = RiskParityObjective::risk_budgeting(&cov, &budgets, 1000, 1e-8);

        assert!((w.sum() - 1.0).abs() < 1e-6);
        assert!(w.iter().all(|&x| x > 0.0));

        // Check risk contributions match budgets
        let marg = cov * &w;
        let rc = w.component_mul(&marg);
        let total = rc.sum();

        for i in 0..3 {
            assert!((rc[i] / total - budgets[i]).abs() < 1e-3);
        }
    }
}

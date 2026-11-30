//! Mean-Variance objective function
//!
//! Classic Markowitz mean-variance optimization:
//! max w'μ - (λ/2) w'Σw
//! or min (λ/2) w'Σw - w'μ

use crate::objectives::ObjectiveFunction;
use crate::types::{
    CovarianceMatrix, DMatrix, DVector, ExpectedReturns, ObjectiveConfig, ObjectiveDirection,
    ObjectiveError, ObjectiveType, Weights,
};

/// Mean-Variance objective
pub struct MeanVarianceObjective {
    config: ObjectiveConfig,
}

impl MeanVarianceObjective {
    pub fn new(config: ObjectiveConfig) -> Self {
        Self { config }
    }

    /// Risk aversion parameter
    pub fn risk_aversion(&self) -> f64 {
        self.config.risk_aversion.unwrap_or(1.0)
    }
}

impl ObjectiveFunction for MeanVarianceObjective {
    fn objective_type(&self) -> ObjectiveType {
        ObjectiveType::MeanVariance
    }

    fn direction(&self) -> ObjectiveDirection {
        ObjectiveDirection::Maximize
    }

    fn value(
        &self,
        weights: &Weights,
        covariance: &CovarianceMatrix,
        expected_returns: &ExpectedReturns,
    ) -> Result<f64, ObjectiveError> {
        let lambda = self.risk_aversion();
        let port_return = weights.dot(expected_returns);
        let port_variance = weights.dot(&(covariance * weights));
        Ok(port_return - 0.5 * lambda * port_variance)
    }

    fn gradient(
        &self,
        covariance: &CovarianceMatrix,
        expected_returns: &ExpectedReturns,
    ) -> Result<Box<dyn Fn(&Weights) -> Weights + Send + Sync>, ObjectiveError> {
        let lambda = self.risk_aversion();
        let cov = covariance.clone();
        let mu = expected_returns.clone();

        Ok(Box::new(move |w: &Weights| &mu - &cov * w * lambda))
    }

    fn quadratic_term(
        &self,
        covariance: &CovarianceMatrix,
    ) -> Result<DMatrix<f64>, ObjectiveError> {
        let lambda = self.risk_aversion();
        Ok(covariance * lambda)
    }

    fn linear_term(
        &self,
        expected_returns: &ExpectedReturns,
    ) -> Result<DVector<f64>, ObjectiveError> {
        Ok(-expected_returns)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{DMatrix, DVector, ObjectiveConfig, ObjectiveType};

    #[test]
    fn test_mean_variance() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MeanVariance,
            risk_aversion: Some(2.0),
            ..Default::default()
        };
        let obj = MeanVarianceObjective::new(config);

        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let value = obj.value(&weights, &cov, &returns).unwrap();
        let expected_ret = weights.dot(&returns);
        let expected_var = weights.dot(&(cov * &weights));
        let expected = expected_ret - 0.5 * 2.0 * expected_var;

        assert!((value - expected).abs() < 1e-10);
    }

    #[test]
    fn test_gradient() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MeanVariance,
            risk_aversion: Some(1.0),
            ..Default::default()
        };
        let obj = MeanVarianceObjective::new(config);

        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let grad_fn = obj.gradient(&cov, &returns).unwrap();
        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let grad = grad_fn(&weights);

        // Gradient should be μ - λΣw
        let expected = &returns - &cov * &weights * 1.0;
        for i in 0..3 {
            assert!((grad[i] - expected[i]).abs() < 1e-10);
        }
    }

    #[test]
    fn test_quadratic_term() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MeanVariance,
            risk_aversion: Some(2.5),
            ..Default::default()
        };
        let obj = MeanVarianceObjective::new(config);

        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let p = obj.quadratic_term(&cov).unwrap();
        let expected = &cov * 2.5;

        for i in 0..3 {
            for j in 0..3 {
                assert!((p[(i, j)] - expected[(i, j)]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn test_linear_term() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MeanVariance,
            risk_aversion: Some(1.0),
            ..Default::default()
        };
        let obj = MeanVarianceObjective::new(config);

        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let q = obj.linear_term(&returns).unwrap();

        // q = -μ
        for i in 0..3 {
            assert!((q[i] + returns[i]).abs() < 1e-10);
        }
    }
}

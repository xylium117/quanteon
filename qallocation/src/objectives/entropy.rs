//! Entropy regularization objective function
//!
//! Entropy-regularized optimization adds a negative entropy term
//! to encourage diversification:
//! max w'μ - (λ/2) w'Σw + γ * H(w)
//! where H(w) = -sum w_i log w_i is the Shannon entropy

use crate::objectives::ObjectiveFunction;
use crate::types::{
    CovarianceMatrix, DMatrix, DVector, ExpectedReturns, ObjectiveConfig, ObjectiveDirection,
    ObjectiveError, ObjectiveType, Weights,
};

/// Entropy-regularized objective
pub struct EntropyObjective {
    config: ObjectiveConfig,
}

impl EntropyObjective {
    pub fn new(config: ObjectiveConfig) -> Self {
        Self { config }
    }

    /// Entropy regularization parameter
    pub fn entropy_weight(&self) -> f64 {
        self.config
            .custom_params
            .as_ref()
            .and_then(|p| p.get("entropy_weight"))
            .copied()
            .unwrap_or(0.01)
    }

    /// Risk aversion parameter
    pub fn risk_aversion(&self) -> f64 {
        self.config.risk_aversion.unwrap_or(1.0)
    }

    /// Compute entropy
    pub fn entropy(weights: &Weights) -> f64 {
        -weights
            .iter()
            .filter(|&&w| w > 1e-12)
            .map(|&w| w * w.ln())
            .sum::<f64>()
    }
}

impl ObjectiveFunction for EntropyObjective {
    fn objective_type(&self) -> ObjectiveType {
        ObjectiveType::Entropy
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
        let gamma = self.entropy_weight();

        let port_return = weights.dot(expected_returns);
        let port_variance = weights.dot(&(covariance * weights));
        let ent = Self::entropy(weights);

        Ok(port_return - 0.5 * lambda * port_variance + gamma * ent)
    }

    fn gradient(
        &self,
        covariance: &CovarianceMatrix,
        expected_returns: &ExpectedReturns,
    ) -> Result<Box<dyn Fn(&Weights) -> Weights + Send + Sync>, ObjectiveError> {
        let lambda = self.risk_aversion();
        let gamma = self.entropy_weight();
        let cov = covariance.clone();
        let mu = expected_returns.clone();

        Ok(Box::new(move |w: &Weights| {
            let n = w.len();
            let mut grad = &mu - &cov * w * lambda;

            // Entropy gradient: -γ * (log(w) + 1)
            for i in 0..n {
                if w[i] > 1e-12 {
                    grad[i] -= gamma * (w[i].ln() + 1.0);
                }
            }

            grad
        }))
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

impl EntropyObjective {
    /// Solve entropy-regularized problem analytically (for box constraints)
    /// w* = softmax((μ - λΣw) / γ) - not directly solvable, use iterative
    pub fn solve_entropy_regularized(
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        risk_aversion: f64,
        entropy_weight: f64,
        max_iter: usize,
        tol: f64,
    ) -> Weights {
        let n = expected_returns.len();
        let mut w = DVector::from_element(n, 1.0 / n as f64);

        for _ in 0..max_iter {
            let marg = covariance * &w;
            let logits = (expected_returns - &marg * risk_aversion) / entropy_weight;

            // Softmax
            let max_logit = logits.max();
            let exp_logits = logits.map(|x| (x - max_logit).exp());
            let new_w = &exp_logits / exp_logits.sum();

            if (&new_w - &w).norm() < tol {
                return new_w;
            }
            w = new_w;
        }

        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{DMatrix, DVector, ObjectiveConfig, ObjectiveType};

    #[test]
    fn test_entropy_value() {
        let mut config = ObjectiveConfig {
            objective_type: ObjectiveType::Entropy,
            risk_aversion: Some(1.0),
            ..Default::default()
        };
        config.custom_params = Some({
            let mut m = std::collections::HashMap::new();
            m.insert("entropy_weight".to_string(), 0.01);
            m
        });

        let obj = EntropyObjective::new(config);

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
        let ent = EntropyObjective::entropy(&weights);
        let expected = expected_ret - 0.5 * 1.0 * expected_var + 0.01 * ent;

        assert!((value - expected).abs() < 1e-10);
    }

    #[test]
    fn test_entropy_gradient() {
        let mut config = ObjectiveConfig {
            objective_type: ObjectiveType::Entropy,
            risk_aversion: Some(1.0),
            ..Default::default()
        };
        config.custom_params = Some({
            let mut m = std::collections::HashMap::new();
            m.insert("entropy_weight".to_string(), 0.01);
            m
        });

        let obj = EntropyObjective::new(config);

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
    fn test_entropy() {
        let weights = DVector::from_vec(vec![0.5, 0.5]);
        let ent = EntropyObjective::entropy(&weights);
        assert!((ent - std::f64::consts::LN_2).abs() < 1e-10); // ln(2)

        let uniform = DVector::from_vec(vec![0.25, 0.25, 0.25, 0.25]);
        let ent_uniform = EntropyObjective::entropy(&uniform);
        // Entropy = -sum(w_i * ln(w_i)) = -4 * 0.25 * ln(0.25) = ln(4)
        assert!((ent_uniform - (4.0_f64).ln()).abs() < 1e-10);
    }

    #[test]
    fn test_solve_entropy_regularized() {
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let w = EntropyObjective::solve_entropy_regularized(&returns, &cov, 1.0, 0.01, 1000, 1e-8);

        assert!((w.sum() - 1.0).abs() < 1e-6);
        assert!(w.iter().all(|&x| x > 0.0));

        // Should be more diversified than mean-variance
        let ent = EntropyObjective::entropy(&w);
        let ew = DVector::from_element(3, 1.0 / 3.0);
        let ent_ew = EntropyObjective::entropy(&ew);
        assert!(ent > ent_ew * 0.5); // Some entropy
    }
}

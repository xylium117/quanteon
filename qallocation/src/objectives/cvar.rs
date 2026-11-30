//! CVaR (Conditional Value at Risk) objective function
//!
//! CVaR optimization using Rockafellar-Uryasev formulation:
//! min_{w, z} z + 1/(1-α) * E[max(-w'r - z, 0)]
//! where α is the confidence level (e.g., 0.95)

use crate::objectives::ObjectiveFunction;
use crate::types::{
    CovarianceMatrix, DMatrix, DVector, ExpectedReturns, ObjectiveConfig, ObjectiveDirection,
    ObjectiveError, ObjectiveType, Weights,
};
use statrs::distribution::{ContinuousCDF, Normal};

/// Local VaR function (empirical quantile)
fn var(data: &[f64], alpha: f64) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut sorted = data.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let idx = ((1.0 - alpha) * sorted.len() as f64).ceil() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// CVaR objective using sample returns
pub struct CVaRObjective {
    config: ObjectiveConfig,
    /// Sample returns for CVaR calculation (T x N)
    returns_history: Option<DMatrix<f64>>,
}

impl CVaRObjective {
    pub fn new(config: ObjectiveConfig) -> Self {
        Self {
            config,
            returns_history: None,
        }
    }

    pub fn with_history(mut self, history: DMatrix<f64>) -> Self {
        self.returns_history = Some(history);
        self
    }

    /// Confidence level (e.g., 0.95 for 95% CVaR)
    pub fn confidence_level(&self) -> f64 {
        self.config.confidence_level.unwrap_or(0.95)
    }

    /// Compute CVaR from portfolio returns
    fn cvar_from_returns(&self, portfolio_returns: &DVector<f64>) -> f64 {
        let alpha = self.confidence_level();
        let returns_slice: Vec<f64> = portfolio_returns.iter().copied().collect();
        let var = Self::quantile(&returns_slice, 1.0 - alpha);
        let tail: Vec<f64> = returns_slice
            .iter()
            .filter(|&&r| r <= var)
            .copied()
            .collect();
        if tail.is_empty() {
            var
        } else {
            -Self::mean(&tail)
        }
    }

    fn mean(data: &[f64]) -> f64 {
        if data.is_empty() {
            return 0.0;
        }
        data.iter().sum::<f64>() / data.len() as f64
    }

    fn quantile(data: &[f64], q: f64) -> f64 {
        if data.is_empty() {
            return 0.0;
        }
        let mut sorted = data.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let idx = (q * (sorted.len() - 1) as f64).round() as usize;
        sorted[idx.min(sorted.len() - 1)]
    }
}

impl ObjectiveFunction for CVaRObjective {
    fn objective_type(&self) -> ObjectiveType {
        ObjectiveType::CVaR
    }

    fn direction(&self) -> ObjectiveDirection {
        ObjectiveDirection::Minimize
    }

    fn value(
        &self,
        weights: &Weights,
        covariance: &CovarianceMatrix,
        expected_returns: &ExpectedReturns,
    ) -> Result<f64, ObjectiveError> {
        if let Some(history) = &self.returns_history {
            let portfolio_returns = history * weights;
            let port_vec: Vec<f64> = portfolio_returns.iter().copied().collect();
            let port_dv = DVector::from_vec(port_vec);
            Ok(self.cvar_from_returns(&port_dv))
        } else {
            // Approximate CVaR using Gaussian assumption
            let mu = weights.dot(expected_returns);
            let sigma = (weights.dot(&(covariance * weights))).sqrt();
            let alpha = self.confidence_level();
            let normal = Normal::new(0.0, 1.0)
                .map_err(|e| ObjectiveError::ComputationError(e.to_string()))?;
            let z = ContinuousCDF::inverse_cdf(&normal, 1.0 - alpha);
            // CVaR = μ + σ * φ(z) / (1-α)
            let phi_z = (-z * z / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt();
            Ok(-mu + sigma * phi_z / (1.0 - alpha))
        }
    }

    fn gradient(
        &self,
        covariance: &CovarianceMatrix,
        expected_returns: &ExpectedReturns,
    ) -> Result<Box<dyn Fn(&Weights) -> Weights + Send + Sync>, ObjectiveError> {
        let cov = covariance.clone();
        let mu = expected_returns.clone();
        let history = self.returns_history.clone();
        let alpha = self.confidence_level();

        Ok(Box::new(move |w: &Weights| {
            if let Some(ref hist) = history {
                let port_returns = hist * w;
                let port_vec: Vec<f64> = port_returns.iter().copied().collect();
                let var = var(&port_vec, 1.0 - alpha);

                // Subgradient of CVaR
                let mut grad = DVector::zeros(w.len());
                let mut count = 0;
                for (t, &r) in port_vec.iter().enumerate() {
                    if r <= var {
                        for i in 0..w.len() {
                            grad[i] -= hist[(t, i)];
                        }
                        count += 1;
                    }
                }
                if count > 0 {
                    grad /= count as f64 * (1.0 - alpha);
                }
                grad
            } else {
                // Gaussian approximation gradient
                let sigma = (w.dot(&(&cov * w))).sqrt();
                let normal = Normal::new(0.0, 1.0).unwrap();
                let z = ContinuousCDF::inverse_cdf(&normal, 1.0 - alpha);
                let phi_z = (-z * z / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt();
                let scale = phi_z / ((1.0 - alpha) * sigma.max(1e-8));
                &cov * w * scale - &mu
            }
        }))
    }

    fn quadratic_term(
        &self,
        covariance: &CovarianceMatrix,
    ) -> Result<DMatrix<f64>, ObjectiveError> {
        // CVaR is not quadratic - return zero for QP compatibility
        Ok(DMatrix::zeros(covariance.nrows(), covariance.ncols()))
    }

    fn linear_term(
        &self,
        expected_returns: &ExpectedReturns,
    ) -> Result<DVector<f64>, ObjectiveError> {
        // Not quadratic, return zero
        Ok(DVector::zeros(expected_returns.len()))
    }
}

impl CVaRObjective {
    /// Reformulate as LP for exact solution
    /// Returns (c, A, b) for: min c'x s.t. Ax = b, x >= 0
    /// Variables: [w+, w-, z, u_1, ..., u_T]
    pub fn to_lp_form(&self, history: &DMatrix<f64>) -> (DVector<f64>, DMatrix<f64>, DVector<f64>) {
        let n = history.ncols();
        let t = history.nrows();
        let alpha = self.confidence_level();

        // Variables: w+ (n), w- (n), z (1), u (t)
        let n_vars = 2 * n + 1 + t;

        // Objective: min z + 1/((1-α)T) * sum(u)
        let mut c = DVector::zeros(n_vars);
        c[2 * n] = 1.0; // z
        for i in 0..t {
            c[2 * n + 1 + i] = 1.0 / ((1.0 - alpha) * t as f64);
        }

        // Constraints:
        // 1. w+ - w- = w (budget handled separately)
        // 2. -r_t'(w+ - w-) - z <= u_t for all t
        // 3. u_t >= 0

        let mut a = DMatrix::zeros(t, n_vars);
        let mut b = DVector::zeros(t);

        for i in 0..t {
            for j in 0..n {
                a[(i, j)] = -history[(i, j)]; // w+
                a[(i, n + j)] = history[(i, j)]; // w-
            }
            a[(i, 2 * n)] = -1.0; // z
            a[(i, 2 * n + 1 + i)] = 1.0; // u_i
            b[i] = 0.0;
        }

        (c, a, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{DMatrix, DVector, ObjectiveConfig, ObjectiveType};

    #[test]
    fn test_cvar_gaussian() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::CVaR,
            confidence_level: Some(0.95),
            ..Default::default()
        };
        let obj = CVaRObjective::new(config);

        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let value = obj.value(&weights, &cov, &returns).unwrap();
        assert!(value.is_finite());
        assert!(value > 0.0);
    }

    #[test]
    fn test_cvar_historical() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::CVaR,
            confidence_level: Some(0.95),
            ..Default::default()
        };

        // Generate sample history
        let history_data = vec![
            0.01, 0.02, 0.015, 0.02, 0.01, 0.01, -0.01, 0.03, 0.02, 0.015, 0.01, 0.005, 0.02,
            -0.01, 0.01,
        ];
        let mut history = DMatrix::zeros(100, 3);
        for (i, &val) in history_data.iter().cycle().take(300).enumerate() {
            history[(i / 3, i % 3)] = val;
        }

        let obj = CVaRObjective::new(config).with_history(history);

        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let value = obj.value(&weights, &cov, &returns).unwrap();
        assert!(value.is_finite());
    }

    #[test]
    fn test_cvar_gradient() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::CVaR,
            confidence_level: Some(0.95),
            ..Default::default()
        };

        let history = DMatrix::from_row_slice(
            10,
            3,
            &[
                0.01, 0.02, 0.015, 0.02, 0.01, 0.01, -0.01, 0.03, 0.02, 0.015, 0.01, 0.005, 0.02,
                -0.01, 0.01, 0.01, 0.02, -0.01, 0.03, 0.01, 0.02, -0.02, 0.01, 0.01, 0.01, 0.015,
                0.005, 0.02, 0.005, 0.01,
            ],
        );

        let obj = CVaRObjective::new(config).with_history(history);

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
}

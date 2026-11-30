//! Maximum Diversification objective function
//!
//! Maximizes the diversification ratio:
//! DR = (w' * σ) / sqrt(w' * Σ * w)
//! where σ is the vector of asset volatilities

use crate::objectives::ObjectiveFunction;
use crate::types::{
    CovarianceMatrix, DMatrix, DVector, ExpectedReturns, ObjectiveConfig, ObjectiveDirection,
    ObjectiveError, ObjectiveType, Weights,
};

/// Maximum Diversification objective
pub struct MaxDiversificationObjective {
    _config: ObjectiveConfig,
}

impl MaxDiversificationObjective {
    pub fn new(config: ObjectiveConfig) -> Self {
        Self { _config: config }
    }

    /// Compute diversification ratio
    pub fn diversification_ratio(weights: &Weights, covariance: &CovarianceMatrix) -> f64 {
        let vol_vector = covariance.diagonal().map(f64::sqrt);
        let weighted_vol = weights.dot(&vol_vector);
        let port_vol = (weights.dot(&(covariance * weights))).sqrt();

        if port_vol > 0.0 {
            weighted_vol / port_vol
        } else {
            1.0
        }
    }
}

impl ObjectiveFunction for MaxDiversificationObjective {
    fn objective_type(&self) -> ObjectiveType {
        ObjectiveType::MaxDiversification
    }

    fn direction(&self) -> ObjectiveDirection {
        ObjectiveDirection::Maximize
    }

    fn value(
        &self,
        weights: &Weights,
        covariance: &CovarianceMatrix,
        _expected_returns: &ExpectedReturns,
    ) -> Result<f64, ObjectiveError> {
        Ok(Self::diversification_ratio(weights, covariance))
    }

    fn gradient(
        &self,
        covariance: &CovarianceMatrix,
        _expected_returns: &ExpectedReturns,
    ) -> Result<Box<dyn Fn(&Weights) -> Weights + Send + Sync>, ObjectiveError> {
        let cov = covariance.clone();

        Ok(Box::new(move |w: &Weights| {
            let n = w.len();
            let vol_vec = cov.diagonal().map(f64::sqrt);
            let weighted_vol = w.dot(&vol_vec);
            let port_var = w.dot(&(&cov * w));
            let port_vol = port_var.sqrt().max(1e-12);

            // DR = (w'σ) / sqrt(w'Σw)
            // ∇DR = [σ * sqrt(w'Σw) - (w'σ) * Σw / sqrt(w'Σw)] / (w'Σw)
            //       = [σ * port_vol - (w'σ) * marg / port_vol] / port_var
            let marg = &cov * w;
            let mut grad = DVector::zeros(n);

            for i in 0..n {
                grad[i] = (vol_vec[i] * port_vol - weighted_vol * marg[i] / port_vol) / port_var;
            }

            grad
        }))
    }

    fn quadratic_term(
        &self,
        covariance: &CovarianceMatrix,
    ) -> Result<DMatrix<f64>, ObjectiveError> {
        // Max diversification is not quadratic - use approximation
        // Near optimum, can use quadratic approximation
        Ok(DMatrix::zeros(covariance.nrows(), covariance.ncols()))
    }

    fn linear_term(
        &self,
        _expected_returns: &ExpectedReturns,
    ) -> Result<DVector<f64>, ObjectiveError> {
        Ok(DVector::zeros(_expected_returns.len()))
    }
}

impl MaxDiversificationObjective {
    /// Compute the most diversified portfolio using iterative method
    pub fn most_diversified_portfolio(
        covariance: &CovarianceMatrix,
        max_iter: usize,
        tol: f64,
    ) -> Weights {
        let n = covariance.nrows();
        let vol_vec = covariance.diagonal().map(f64::sqrt);

        // Start with inverse volatility weighting
        let mut w = vol_vec.map(|v| 1.0 / v.max(1e-8));
        w /= w.sum();

        for _ in 0..max_iter {
            let marg = covariance * &w;
            let port_var = w.dot(&marg);
            let _port_vol = port_var.sqrt().max(1e-12);
            let _weighted_vol = w.dot(&vol_vec);

            // Update: w ∝ Σ^-1 * σ / DR
            // Actually using the gradient ascent direction
            let mut new_w = DVector::zeros(n);
            for i in 0..n {
                new_w[i] = vol_vec[i] / marg[i].max(1e-12);
            }
            new_w /= new_w.sum();

            // Check convergence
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
    fn test_max_div_value() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MaxDiversification,
            ..Default::default()
        };
        let obj = MaxDiversificationObjective::new(config);

        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let value = obj.value(&weights, &cov, &returns).unwrap();
        assert!(value >= 1.0);
        assert!(value.is_finite());
    }

    #[test]
    fn test_max_div_gradient() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MaxDiversification,
            ..Default::default()
        };
        let obj = MaxDiversificationObjective::new(config);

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
    fn test_most_diversified_portfolio() {
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let w = MaxDiversificationObjective::most_diversified_portfolio(&cov, 1000, 1e-8);

        assert!((w.sum() - 1.0).abs() < 1e-6);
        assert!(w.iter().all(|&x| x >= 0.0));

        // Check that it's more diversified than equal weight
        let ew = DVector::from_element(3, 1.0 / 3.0);
        let dr_opt = MaxDiversificationObjective::diversification_ratio(&w, &cov);
        let dr_ew = MaxDiversificationObjective::diversification_ratio(&ew, &cov);

        assert!(dr_opt >= dr_ew - 1e-6);
    }

    #[test]
    fn test_diversification_ratio() {
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );
        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);

        let dr = MaxDiversificationObjective::diversification_ratio(&weights, &cov);
        assert!(dr >= 1.0);

        // Perfect correlation -> DR = 1
        let perfect_cov = DMatrix::from_row_slice(2, 2, &[0.04, 0.02, 0.02, 0.01]);
        let w_perfect = DVector::from_vec(vec![0.5, 0.5]);
        let dr_perfect =
            MaxDiversificationObjective::diversification_ratio(&w_perfect, &perfect_cov);
        assert!((dr_perfect - 1.0).abs() < 1e-6);
    }
}

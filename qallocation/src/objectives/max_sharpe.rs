//! Maximum Sharpe Ratio objective function
//!
//! Maximizes the Sharpe ratio:
//! SR = (w'μ - r_f) / sqrt(w'Σw)
//! Can be solved as a QP by fixing target return or risk

use crate::objectives::{MinVarianceObjective, ObjectiveFunction};
use crate::types::{
    CovarianceMatrix, DMatrix, DVector, ExpectedReturns, ObjectiveConfig, ObjectiveDirection,
    ObjectiveError, ObjectiveType, Weights,
};

/// Maximum Sharpe Ratio objective
pub struct MaxSharpeObjective {
    config: ObjectiveConfig,
}

impl MaxSharpeObjective {
    pub fn new(config: ObjectiveConfig) -> Self {
        Self { config }
    }

    /// Risk-free rate
    pub fn risk_free_rate(&self) -> f64 {
        self.config
            .custom_params
            .as_ref()
            .and_then(|p| p.get("risk_free_rate"))
            .copied()
            .unwrap_or(0.02)
    }

    /// Target risk (for constrained formulation)
    pub fn target_risk(&self) -> Option<f64> {
        self.config.target_risk
    }
}

impl ObjectiveFunction for MaxSharpeObjective {
    fn objective_type(&self) -> ObjectiveType {
        ObjectiveType::MaxSharpe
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
        let rf = self.risk_free_rate();
        let port_return = weights.dot(expected_returns);
        let port_vol = (weights.dot(&(covariance * weights))).sqrt();

        if port_vol > 0.0 {
            Ok((port_return - rf) / port_vol)
        } else {
            Ok(0.0)
        }
    }

    fn gradient(
        &self,
        covariance: &CovarianceMatrix,
        expected_returns: &ExpectedReturns,
    ) -> Result<Box<dyn Fn(&Weights) -> Weights + Send + Sync>, ObjectiveError> {
        let rf = self.risk_free_rate();
        let cov = covariance.clone();
        let mu = expected_returns.clone();

        Ok(Box::new(move |w: &Weights| {
            let excess = &mu - DVector::from_element(w.len(), rf);
            let port_return = w.dot(&excess) + rf;
            let port_var = w.dot(&(&cov * w));
            let port_vol = port_var.sqrt().max(1e-12);
            let sharpe = (port_return - rf) / port_vol;
            let marg = &cov * w;

            // Gradient of Sharpe ratio
            // ∇SR = [excess * σ - (w'excess) * Σw / σ] / σ^2
            //     = [excess * σ - (SR * σ) * marg / σ] / σ^2
            //     = [excess * σ - SR * marg] / σ^2
            let mut grad = DVector::zeros(w.len());
            for i in 0..w.len() {
                grad[i] = (excess[i] * port_vol - sharpe * marg[i]) / port_var;
            }

            grad
        }))
    }

    fn quadratic_term(
        &self,
        covariance: &CovarianceMatrix,
    ) -> Result<DMatrix<f64>, ObjectiveError> {
        // Max Sharpe is not quadratic - return approximation
        // Can be formulated as min w'Σw s.t. w'μ = target
        Ok(DMatrix::zeros(covariance.nrows(), covariance.ncols()))
    }

    fn linear_term(
        &self,
        _expected_returns: &ExpectedReturns,
    ) -> Result<DVector<f64>, ObjectiveError> {
        Ok(DVector::zeros(_expected_returns.len()))
    }
}

impl MaxSharpeObjective {
    /// Solve max Sharpe as QP: min w'Σw s.t. w'(μ - rf) = 1
    /// Then rescale to sum to 1
    pub fn solve_max_sharpe_qp(
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        risk_free_rate: f64,
    ) -> Weights {
        let n = expected_returns.len();
        let excess = expected_returns - DVector::from_element(n, risk_free_rate);

        // Solve: min w'Σw s.t. w'excess = 1
        // KKT: [Σ, excess; excess', 0] [w; λ] = [0; 1]
        // This KKT matrix is symmetric indefinite, use LU decomposition

        let mut kkt = DMatrix::zeros(n + 1, n + 1);
        // Copy covariance
        for i in 0..n {
            for j in 0..n {
                kkt[(i, j)] = covariance[(i, j)];
            }
        }
        // Copy excess vector to column n
        for i in 0..n {
            kkt[(i, n)] = excess[i];
        }
        // Copy excess transpose to row n
        for j in 0..n {
            kkt[(n, j)] = excess[j];
        }

        let mut rhs = DVector::zeros(n + 1);
        rhs[n] = 1.0;

        // Solve using LU (works for symmetric indefinite matrices)
        let lu = nalgebra::LU::new(kkt);
        let sol = lu.solve(&rhs).expect("KKT system should be solvable");

        let mut w = sol.rows(0, n).into_owned();

        // Rescale to sum to 1
        if w.sum() != 0.0 {
            w /= w.sum();
        }

        w
    }

    /// Solve with target risk constraint
    /// Returns min variance portfolio for given target risk on efficient frontier
    pub fn solve_target_risk(
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        target_risk: f64,
    ) -> Weights {
        let n = expected_returns.len();

        // First, find the min and max return portfolios to bracket the efficient frontier
        let min_var_w = MinVarianceObjective::global_min_variance(covariance);
        let min_var_vol = (min_var_w.dot(&(covariance * &min_var_w))).sqrt();

        // If target risk is below minimum variance, return min variance portfolio
        if target_risk <= min_var_vol {
            return min_var_w;
        }

        // Max return portfolio (within reasonable bounds)
        // Use large risk aversion to approximate max return
        let max_ret_w = {
            let kkt = covariance * 1e-6;
            if let Some(c) = nalgebra::Cholesky::new(kkt) {
                let mut w = c.solve(expected_returns);
                w /= w.sum();
                w
            } else {
                DVector::from_element(n, 1.0 / n as f64)
            }
        };
        let max_ret_vol = (max_ret_w.dot(&(covariance * &max_ret_w))).sqrt();

        // If target risk exceeds max return portfolio risk, return max return portfolio
        if target_risk >= max_ret_vol {
            return max_ret_w;
        }

        // Use bisection on target return to find portfolio with target risk
        let min_ret = min_var_w.dot(expected_returns);
        let max_ret = max_ret_w.dot(expected_returns);
        let mut ret_low = min_ret;
        let mut ret_high = max_ret;
        let mut best_w = min_var_w;

        for _ in 0..50 {
            let target_ret = (ret_low + ret_high) / 2.0;
            let w = MinVarianceObjective::min_variance_target_return(
                expected_returns,
                covariance,
                target_ret,
            );
            let vol = (w.dot(&(covariance * &w))).sqrt();

            if (vol - target_risk).abs() < 1e-6 {
                return w;
            }

            if vol > target_risk {
                ret_high = target_ret;
            } else {
                ret_low = target_ret;
            }
            best_w = w;
        }

        best_w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{DMatrix, DVector, ObjectiveConfig, ObjectiveType};

    #[test]
    fn test_max_sharpe_value() {
        let mut config = ObjectiveConfig {
            objective_type: ObjectiveType::MaxSharpe,
            ..Default::default()
        };
        config.custom_params = Some({
            let mut m = std::collections::HashMap::new();
            m.insert("risk_free_rate".to_string(), 0.02);
            m
        });

        let obj = MaxSharpeObjective::new(config);

        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let value = obj.value(&weights, &cov, &returns).unwrap();

        let excess_ret = weights.dot(&returns) - 0.02;
        let vol = (weights.dot(&(cov * &weights))).sqrt();
        let expected = excess_ret / vol;

        assert!((value - expected).abs() < 1e-10);
    }

    #[test]
    fn test_max_sharpe_gradient() {
        let mut config = ObjectiveConfig {
            objective_type: ObjectiveType::MaxSharpe,
            ..Default::default()
        };
        config.custom_params = Some({
            let mut m = std::collections::HashMap::new();
            m.insert("risk_free_rate".to_string(), 0.02);
            m
        });

        let obj = MaxSharpeObjective::new(config);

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
    fn test_solve_max_sharpe_qp() {
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let w = MaxSharpeObjective::solve_max_sharpe_qp(&returns, &cov, 0.02);

        assert!((w.sum() - 1.0).abs() < 1e-6);
        assert!(w.iter().all(|x| x.is_finite()));

        // Check it's a valid portfolio
        let sharpe = (w.dot(&returns) - 0.02) / (w.dot(&(cov * &w))).sqrt();
        assert!(sharpe > 0.0);
    }

    #[test]
    fn test_solve_target_risk() {
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let target_risk = 0.15;
        let w = MaxSharpeObjective::solve_target_risk(&returns, &cov, target_risk);

        assert!((w.sum() - 1.0).abs() < 1e-4);
        assert!(w.iter().all(|&x| x.is_finite()));
        let vol = (w.dot(&(cov * &w))).sqrt();
        assert!(vol > 0.0);
        assert!(vol.is_finite());
        // Just verify it produces a reasonable portfolio on the efficient frontier
    }
}

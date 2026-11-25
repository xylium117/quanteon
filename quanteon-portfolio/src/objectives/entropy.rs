//! Entropy Regularization Objective
//!
//! Maximizes entropy of portfolio weights: -Σ w_i log(w_i)
//! Used for regularization and diversification

use crate::types::*;
use crate::objectives::utils::*;
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Debug;

/// Entropy Regularization Objective
/// Maximizes: τ * H(w) where H(w) = -Σ w_i log(w_i)
/// Temperature parameter τ controls strength of regularization
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntropyObjective {
    id: String,
    name: String,
    temperature: f64,
    config: ObjectiveConfig,
}

impl EntropyObjective {
    /// Create a new entropy objective with given temperature
    pub fn new(temperature: f64) -> Self {
        assert!(temperature > 0.0, "Temperature must be positive");
        let mut custom_params = HashMap::new();
        custom_params.insert("temperature".to_string(), temperature);

        Self {
            id: "entropy".to_string(),
            name: "Entropy Regularization".to_string(),
            temperature,
            config: ObjectiveConfig {
                objective_type: ObjectiveType::Entropy,
                custom_params: Some(custom_params),
                ..Default::default()
            },
        }
    }

    /// Get the temperature parameter
    pub fn temperature(&self) -> f64 { self.temperature }
}

impl Default for EntropyObjective {
    fn default() -> Self { Self::new(1.0) }
}

impl ObjectiveFunction for EntropyObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::Entropy }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, _expected_returns: &ExpectedReturns, _covariance: &CovarianceMatrix) -> f64 {
        self.temperature * portfolio_entropy(weights)
    }

    fn gradient(&self, weights: &Weights, _expected_returns: &ExpectedReturns, _covariance: &CovarianceMatrix) -> Weights {
        self.temperature * entropy_gradient(weights)
    }

    fn hessian(&self, weights: &Weights, _expected_returns: &ExpectedReturns, _covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        Some(self.temperature * entropy_hessian(weights))
    }

    fn is_convex(&self) -> bool {
        // Negative entropy is convex, so maximizing entropy is concave
        false
    }

    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}

impl EntropyObjective {
    /// Create from config
    pub fn from_config(config: &ObjectiveConfig) -> Self {
        let temperature = config.custom_params.as_ref()
            .and_then(|p| p.get("temperature"))
            .copied()
            .unwrap_or(1.0);
        Self::new(temperature)
    }
}

/// Entropy-regularized Mean-Variance Objective
/// Maximizes: w'μ - λ/2 * w'Σw + τ * H(w)
/// Combines mean-variance optimization with entropy regularization
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntropyRegularizedMeanVarianceObjective {
    id: String,
    name: String,
    risk_aversion: f64,
    temperature: f64,
    config: ObjectiveConfig,
}

impl EntropyRegularizedMeanVarianceObjective {
    /// Create entropy-regularized mean-variance objective
    pub fn new(risk_aversion: f64, temperature: f64) -> Self {
        assert!(risk_aversion > 0.0, "Risk aversion must be positive");
        assert!(temperature >= 0.0, "Temperature must be non-negative");

        let mut custom_params = HashMap::new();
        custom_params.insert("risk_aversion".to_string(), risk_aversion);
        custom_params.insert("temperature".to_string(), temperature);

        Self {
            id: "entropy_regularized_mean_variance".to_string(),
            name: "Entropy-Regularized Mean-Variance".to_string(),
            risk_aversion,
            temperature,
            config: ObjectiveConfig {
                objective_type: ObjectiveType::Custom,
                risk_aversion: Some(risk_aversion),
                custom_params: Some(custom_params),
                ..Default::default()
            },
        }
    }
}

impl ObjectiveFunction for EntropyRegularizedMeanVarianceObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::Custom }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        // Mean-variance term
        let ret = portfolio_return(weights, expected_returns);
        let var = portfolio_variance(weights, covariance);

        // Entropy term
        let entropy = portfolio_entropy(weights);

        ret - 0.5 * self.risk_aversion * var + self.temperature * entropy
    }

    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let n = weights.len();
        let mut grad = DVector::zeros(n);

        // Return gradient: μ
        grad += expected_returns;

        // Variance gradient: -λ * Σw
        let var_grad = variance_gradient(weights, covariance);
        grad -= self.risk_aversion * var_grad;

        // Entropy gradient: τ * (-log(w) - 1)
        let ent_grad = entropy_gradient(weights);
        grad += self.temperature * ent_grad;

        grad
    }

    fn hessian(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        let n = weights.len();
        let mut hess = -self.risk_aversion * variance_hessian(covariance);

        // Entropy hessian: -τ * diag(1/w)
        let ent_hess = entropy_hessian(weights);
        hess += self.temperature * ent_hess;

        Some(hess)
    }

    fn is_convex(&self) -> bool {
        // The negative of this objective is convex if risk_aversion > 0
        self.risk_aversion > 0.0
    }

    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}

/// Tsallis Entropy Objective (generalization of Shannon entropy)
/// Tsallis entropy: (1 - Σ w_i^q) / (q - 1) for q > 0, q ≠ 1
/// As q → 1, converges to Shannon entropy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TsallisEntropyObjective {
    id: String,
    name: String,
    q: f64,
    config: ObjectiveConfig,
}

impl TsallisEntropyObjective {
    /// Create Tsallis entropy objective
    pub fn new(q: f64) -> Self {
        assert!(q > 0.0, "q must be positive");

        let mut custom_params = HashMap::new();
        custom_params.insert("q".to_string(), q);

        Self {
            id: "tsallis_entropy".to_string(),
            name: format!("Tsallis Entropy (q={})", q),
            q,
            config: ObjectiveConfig {
                objective_type: ObjectiveType::Entropy,
                custom_params: Some(custom_params),
                ..Default::default()
            },
        }
    }
}

impl ObjectiveFunction for TsallisEntropyObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::Entropy }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, _expected_returns: &ExpectedReturns, _covariance: &CovarianceMatrix) -> f64 {
        let n = weights.len();

        if (self.q - 1.0).abs() < 1e-10 {
            // Limit case: Shannon entropy
            return portfolio_entropy(weights);
        }

        let mut sum = 0.0;
        for i in 0..n {
            let w = weights[i];
            if w > 0.0 {
                sum += w.powf(self.q);
            }
        }
        (1.0 - sum) / (self.q - 1.0)
    }

    fn gradient(&self, weights: &Weights, _expected_returns: &ExpectedReturns, _covariance: &CovarianceMatrix) -> Weights {
        let n = weights.len();
        let mut grad = DVector::zeros(n);

        if (self.q - 1.0).abs() < 1e-10 {
            // Shannon entropy gradient
            for i in 0..n {
                let w = weights[i];
                if w > 0.0 {
                    grad[i] = -(w.ln() + 1.0);
                }
            }
            return grad;
        }

        // Tsallis entropy gradient: -q * w_i^(q-1) / (q - 1)
        for i in 0..n {
            let w = weights[i];
            if w > 0.0 {
                grad[i] = -self.q * w.powf(self.q - 1.0) / (self.q - 1.0);
            }
        }

        grad
    }

    fn hessian(&self, weights: &Weights, _expected_returns: &ExpectedReturns, _covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        let n = weights.len();
        let mut hess = DMatrix::zeros(n, n);

        if (self.q - 1.0).abs() < 1e-10 {
            // Shannon entropy hessian
            for i in 0..n {
                let w = weights[i];
                if w > 0.0 {
                    hess[(i, i)] = -1.0 / w;
                }
            }
            return Some(hess);
        }

        // Tsallis entropy hessian: -q * (q-1) * w_i^(q-2) / (q-1) = -q * w_i^(q-2)
        for i in 0..n {
            let w = weights[i];
            if w > 0.0 {
                hess[(i, i)] = -self.q * w.powf(self.q - 2.0);
            }
        }

        Some(hess)
    }

    fn is_convex(&self) -> bool {
        // Tsallis entropy is concave for q > 0
        false
    }

    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}

/// Combined Entropy + Risk Parity Objective
/// Encourages both diversification (entropy) and equal risk contributions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntropyRiskParityObjective {
    id: String,
    name: String,
    entropy_weight: f64,
    risk_parity_weight: f64,
    config: ObjectiveConfig,
}

impl EntropyRiskParityObjective {
    /// Create entropy + risk parity objective
    pub fn new(entropy_weight: f64, risk_parity_weight: f64) -> Self {
        let mut custom_params = HashMap::new();
        custom_params.insert("entropy_weight".to_string(), entropy_weight);
        custom_params.insert("risk_parity_weight".to_string(), risk_parity_weight);

        Self {
            id: "entropy_risk_parity".to_string(),
            name: "Entropy + Risk Parity".to_string(),
            entropy_weight,
            risk_parity_weight,
            config: ObjectiveConfig {
                objective_type: ObjectiveType::Custom,
                custom_params: Some(custom_params),
                ..Default::default()
            },
        }
    }
}

impl ObjectiveFunction for EntropyRiskParityObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::Custom }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        let n = weights.len();

        // Entropy term
        let entropy = portfolio_entropy(weights);

        // Risk parity term (negative sum of squared deviations)
        let port_var = portfolio_variance(weights, covariance);

        if port_var == 0.0 {
            return self.entropy_weight * entropy;
        }

        let rc = risk_contributions(weights, covariance);
        let target_rc = 1.0 / n as f64;

        let mut risk_parity_obj = 0.0;
        for i in 0..n {
            let diff = rc[i] - target_rc;
            risk_parity_obj -= diff * diff;
        }

        self.entropy_weight * entropy + self.risk_parity_weight * risk_parity_obj
    }

    fn gradient(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let n = weights.len();
        let mut grad = DVector::zeros(n);

        // Entropy gradient
        let ent_grad = entropy_gradient(weights);
        grad += self.entropy_weight * ent_grad;

        // Risk parity gradient
        let port_var = portfolio_variance(weights, covariance);
        if port_var > 0.0 {
            let rc = risk_contributions(weights, covariance);
            let sigma_w = covariance * weights;
            let target_rc = 1.0 / n as f64;

            for k in 0..n {
                let mut sum = 0.0;
                for i in 0..n {
                    let diff = rc[i] - target_rc;
                    if diff == 0.0 { continue; }

                    // ∂RC_i/∂w_k
                    let delta_ik = if i == k { 1.0 } else { 0.0 };
                    let term1 = (delta_ik * sigma_w[i] + weights[i] * covariance[(i, k)]) / port_var;
                    let term2 = 2.0 * rc[i] * sigma_w[k] / port_var;
                    let drc_dwk = term1 - term2;

                    sum += -2.0 * self.risk_parity_weight * diff * drc_dwk;
                }
                grad[k] += sum;
            }
        }

        grad
    }

    fn hessian(&self, _weights: &Weights, _expected_returns: &ExpectedReturns, _covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        // Complex - skip for now
        None
    }

    fn is_convex(&self) -> bool { false }
    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}
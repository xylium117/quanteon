//! Alternative Risk Premia: Factor Models, Optimization & Rolling Backtesting

use crate::graph::hrp_allocation;
use crate::robust::project_box_simplex;
use crate::types::{CovarianceMatrix, DMatrix, ExpectedReturns, Weights};
use nalgebra::DVector;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskPremiaStrategy {
    FactorTilt,
    MultiFactor,
    RiskParity,
    MinimumVariance,
    MaximumDiversification,
    FactorMomentum,
    FactorValue,
    FactorCarry,
    FactorQuality,
    FactorLowVol,
}

#[derive(Debug, Clone)]
pub struct FactorModelSpec {
    pub factor_names: Vec<String>,
    /// Asset loadings B: [n_assets x n_factors]
    pub loadings: DMatrix<f64>,
    /// Factor covariance Sigma_F: [n_factors x n_factors]
    pub factor_covariance: DMatrix<f64>,
    /// Idiosyncratic variance D: `[n_assets]`
    pub idiosyncratic_variance: DVector<f64>,
    /// Factor expected returns mu_F: `[n_factors]`
    pub factor_returns: DVector<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactorTimingSignal {
    pub factor: String,
    pub expected_return: f64,
    pub signal_strength: f64,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskPremiaConfig {
    pub strategy: RiskPremiaStrategy,
    pub target_exposures: Vec<f64>,
    pub risk_aversion: f64,
    pub linear_cost_bps: f64,
    pub min_weight: f64,
    pub max_weight: f64,
    pub max_turnover: Option<f64>,
    pub excluded_assets: Vec<String>,
    pub rebalance_frequency: usize,
    pub estimation_window: usize,
}

impl Default for RiskPremiaConfig {
    fn default() -> Self {
        Self {
            strategy: RiskPremiaStrategy::MultiFactor,
            target_exposures: vec![],
            risk_aversion: 1.0,
            linear_cost_bps: 10.0,
            min_weight: 0.0,
            max_weight: 1.0,
            max_turnover: None,
            excluded_assets: vec![],
            rebalance_frequency: 20,
            estimation_window: 60,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RiskPremiaResult {
    pub weights: Weights,
    pub factor_exposures: Vec<f64>,
    pub systematic_risk: f64,
    pub idiosyncratic_risk: f64,
    pub total_risk: f64,
    pub expected_return: f64,
    pub sharpe_ratio: f64,
    pub turnover: f64,
    pub implementation_cost: f64,
}

/// Build full asset covariance matrix: Sigma = B * Sigma_F * B^T + D
pub fn build_factor_covariance(model: &FactorModelSpec) -> CovarianceMatrix {
    let mut cov = &model.loadings * &model.factor_covariance * model.loadings.transpose();
    for i in 0..cov.nrows().min(model.idiosyncratic_variance.len()) {
        cov[(i, i)] += model.idiosyncratic_variance[i];
    }
    cov
}

/// Decompose portfolio risk into systematic, idiosyncratic, and total risk
pub fn decompose_portfolio_risk(
    weights: &Weights,
    model: &FactorModelSpec,
) -> (f64, f64, f64, Vec<f64>) {
    let beta = model.loadings.transpose() * weights;
    let sys_var = beta.dot(&(&model.factor_covariance * &beta)).max(0.0);
    let mut idio_var = 0.0;
    for i in 0..weights.len().min(model.idiosyncratic_variance.len()) {
        idio_var += weights[i] * weights[i] * model.idiosyncratic_variance[i];
    }
    idio_var = idio_var.max(0.0);
    let total_risk = (sys_var + idio_var).sqrt();
    (
        sys_var.sqrt(),
        idio_var.sqrt(),
        total_risk,
        beta.iter().copied().collect(),
    )
}

/// Alternative Risk Premia Optimizer
pub struct RiskPremiaOptimizer;

impl RiskPremiaOptimizer {
    pub fn optimize(
        model: &FactorModelSpec,
        config: &RiskPremiaConfig,
        prev_weights: Option<&Weights>,
        signals: &[FactorTimingSignal],
        asset_names: Option<&[String]>,
    ) -> RiskPremiaResult {
        let n = model.loadings.nrows();
        if n == 0 {
            return RiskPremiaResult {
                weights: DVector::zeros(0),
                factor_exposures: vec![],
                systematic_risk: 0.0,
                idiosyncratic_risk: 0.0,
                total_risk: 0.0,
                expected_return: 0.0,
                sharpe_ratio: 0.0,
                turnover: 0.0,
                implementation_cost: 0.0,
            };
        }

        let w0 = prev_weights
            .cloned()
            .unwrap_or_else(|| DVector::from_element(n, 1.0 / (n as f64)));

        let cov = build_factor_covariance(model);
        let mut eff_f_ret = model.factor_returns.clone();
        for sig in signals {
            if let Some(idx) = model.factor_names.iter().position(|f| f == &sig.factor) {
                eff_f_ret[idx] += sig.expected_return * sig.signal_strength * sig.confidence;
            }
        }
        let mu: ExpectedReturns = &model.loadings * &eff_f_ret;

        let mut w = match config.strategy {
            RiskPremiaStrategy::RiskParity => hrp_allocation(&cov),
            _ => {
                let mut curr = w0.clone();
                let step = 0.05;
                let k = model.loadings.ncols();
                let target = &config.target_exposures;
                let has_target = !target.is_empty() && k > 0;

                for _ in 0..120 {
                    let mut grad = &mu - config.risk_aversion * (&cov * &curr);
                    if has_target {
                        let exp = model.loadings.transpose() * &curr;
                        let mut diff = DVector::zeros(k);
                        for j in 0..k.min(target.len()) {
                            diff[j] = exp[j] - target[j];
                        }
                        grad -= 2.0 * (&model.loadings * diff);
                    }
                    let cand = &curr + step * grad;
                    curr = Self::apply_constraints(&cand, &w0, config, asset_names);
                }
                curr
            }
        };

        w = Self::apply_constraints(&w, &w0, config, asset_names);

        let (sys_risk, idio_risk, total_risk, factor_exposures) =
            decompose_portfolio_risk(&w, model);
        let expected_return = w.dot(&mu);
        let sharpe_ratio = if total_risk > 1e-12 {
            expected_return / total_risk
        } else {
            0.0
        };

        let mut turnover = 0.0;
        for i in 0..n {
            turnover += (w[i] - w0[i]).abs();
        }
        turnover *= 0.5;
        let implementation_cost = turnover * 2.0 * (config.linear_cost_bps / 10_000.0);

        RiskPremiaResult {
            weights: w,
            factor_exposures,
            systematic_risk: sys_risk,
            idiosyncratic_risk: idio_risk,
            total_risk,
            expected_return,
            sharpe_ratio,
            turnover,
            implementation_cost,
        }
    }

    fn apply_constraints(
        cand: &DVector<f64>,
        prev: &DVector<f64>,
        config: &RiskPremiaConfig,
        asset_names: Option<&[String]>,
    ) -> Weights {
        let n = cand.len();
        let excluded: HashSet<&str> = config.excluded_assets.iter().map(|s| s.as_str()).collect();
        let mut adjusted = cand.clone();
        if let Some(names) = asset_names {
            for i in 0..n.min(names.len()) {
                if excluded.contains(names[i].as_str()) {
                    adjusted[i] = 0.0;
                }
            }
        }
        let mut w = project_box_simplex(&adjusted, config.min_weight, config.max_weight);
        if let Some(names) = asset_names {
            for i in 0..n.min(names.len()) {
                if excluded.contains(names[i].as_str()) {
                    w[i] = 0.0;
                }
            }
            let s = w.sum();
            if s > 1e-12 {
                w /= s;
            }
        }

        if let Some(max_to) = config.max_turnover {
            let mut to = 0.0;
            for i in 0..n {
                to += (w[i] - prev[i]).abs();
            }
            to *= 0.5;
            if to > max_to && to > 1e-12 {
                let scale = max_to / to;
                for i in 0..n {
                    let is_excl = asset_names
                        .and_then(|names| names.get(i))
                        .map(|nm| excluded.contains(nm.as_str()))
                        .unwrap_or(false);
                    w[i] = if is_excl {
                        0.0
                    } else {
                        prev[i] + scale * (w[i] - prev[i])
                    };
                }
                let s = w.sum();
                if s > 1e-12 {
                    w /= s;
                }
            }
        }
        w
    }
}

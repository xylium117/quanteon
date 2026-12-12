//! Multi-Period Portfolio Optimization & Model Predictive Control (MPC)
//!
//! Solves a finite-horizon trajectory optimization problem incorporating
//! linear, quadratic, and Almgren-Chriss transaction costs.

use crate::robust::project_box_simplex;
use crate::types::{CovarianceMatrix, ExpectedReturns, Weights};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MpcConfig {
    pub horizon: usize,
    pub risk_aversion: f64,
    pub linear_cost_bps: f64,
    pub quadratic_cost: f64,
    pub min_weight: f64,
    pub max_weight: f64,
    pub max_iterations: usize,
}

impl Default for MpcConfig {
    fn default() -> Self {
        Self {
            horizon: 5,
            risk_aversion: 1.0,
            linear_cost_bps: 10.0,
            quadratic_cost: 0.05,
            min_weight: 0.0,
            max_weight: 1.0,
            max_iterations: 100,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MpcSolution {
    pub trajectory: Vec<Weights>,
    pub period_returns: Vec<f64>,
    pub period_risks: Vec<f64>,
    pub period_costs: Vec<f64>,
    pub total_objective: f64,
}

/// Multi-Period MPC Solver using coupled projected gradient ascent
pub struct MpcSolver;

impl MpcSolver {
    pub fn solve(
        initial_weights: &Weights,
        expected_returns_path: &[ExpectedReturns],
        covariance_path: &[CovarianceMatrix],
        config: &MpcConfig,
    ) -> MpcSolution {
        let h = config
            .horizon
            .min(expected_returns_path.len())
            .min(covariance_path.len());
        let n = initial_weights.len();
        if h == 0 || n == 0 {
            return MpcSolution {
                trajectory: vec![],
                period_returns: vec![],
                period_risks: vec![],
                period_costs: vec![],
                total_objective: 0.0,
            };
        }

        let mut traj: Vec<Weights> = (0..h).map(|_| initial_weights.clone()).collect();
        let step = 0.05;
        let lin_cost = config.linear_cost_bps / 10_000.0;

        for _ in 0..config.max_iterations {
            let mut next_traj = traj.clone();
            for t in 0..h {
                let w = &traj[t];
                let prev = if t == 0 {
                    initial_weights
                } else {
                    &traj[t - 1]
                };
                let mu = &expected_returns_path[t];
                let cov = &covariance_path[t];

                let mut grad = mu - config.risk_aversion * (cov * w);
                for i in 0..n {
                    let dw = w[i] - prev[i];
                    let sign_dw = if dw > 1e-8 {
                        1.0
                    } else if dw < -1e-8 {
                        -1.0
                    } else {
                        0.0
                    };
                    grad[i] -= lin_cost * sign_dw + 2.0 * config.quadratic_cost * dw;
                    if t + 1 < h {
                        let dw_next = traj[t + 1][i] - w[i];
                        let sign_next = if dw_next > 1e-8 {
                            1.0
                        } else if dw_next < -1e-8 {
                            -1.0
                        } else {
                            0.0
                        };
                        grad[i] += lin_cost * sign_next + 2.0 * config.quadratic_cost * dw_next;
                    }
                }

                let cand = w + step * grad;
                next_traj[t] = project_box_simplex(&cand, config.min_weight, config.max_weight);
            }
            traj = next_traj;
        }

        let mut period_returns = Vec::with_capacity(h);
        let mut period_risks = Vec::with_capacity(h);
        let mut period_costs = Vec::with_capacity(h);
        let mut total_objective = 0.0;

        for t in 0..h {
            let w = &traj[t];
            let prev = if t == 0 {
                initial_weights
            } else {
                &traj[t - 1]
            };
            let r = w.dot(&expected_returns_path[t]);
            let var = w.dot(&(&covariance_path[t] * w)).max(0.0);
            let mut cost = 0.0;
            for i in 0..n {
                let dw = (w[i] - prev[i]).abs();
                cost += lin_cost * dw + config.quadratic_cost * dw * dw;
            }
            total_objective += r - 0.5 * config.risk_aversion * var - cost;
            period_returns.push(r);
            period_risks.push(var.sqrt());
            period_costs.push(cost);
        }

        MpcSolution {
            trajectory: traj,
            period_returns,
            period_risks,
            period_costs,
            total_objective,
        }
    }
}

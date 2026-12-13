//! `qnt portfolio` — Portfolio Optimization, HRP, and Greeks (`qallocation` + `qvizz`).

use crate::ui::{emit, render_qvizz_xy, RunContext};
use crate::Result;
use clap::{Args, Subcommand};
use qallocation::{bs_greeks, hrp_allocation, types::DMatrix, OptionParams};
use qvizz::ChartType;
use serde::Serialize;
use std::path::PathBuf;

/// Portfolio optimization & Greeks commands (`qallocation`).
#[derive(Subcommand, Debug)]
pub enum PortfolioCmd {
    /// Compute Hierarchical Risk Parity (HRP) portfolio weights
    Hrp(HrpArgs),
    /// Compute 1st & 2nd order analytical Black-Scholes Greeks
    Greeks(GreeksArgs),
}

#[derive(Args, Debug)]
pub struct HrpArgs {
    /// Optional qvizz allocation chart (.svg or .html)
    #[arg(long)]
    pub plot: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct GreeksArgs {
    #[arg(long, default_value = "100.0")]
    pub spot: f64,
    #[arg(long, default_value = "100.0")]
    pub strike: f64,
    #[arg(long, default_value = "0.05")]
    pub rate: f64,
    #[arg(long, default_value = "0.0")]
    pub dividend: f64,
    #[arg(long, default_value = "0.20")]
    pub vol: f64,
    #[arg(long, default_value = "1.0")]
    pub maturity: f64,
    #[arg(long, default_value = "false")]
    pub put: bool,
}

#[derive(Serialize)]
struct HrpOut {
    assets: Vec<String>,
    weights: Vec<f64>,
    weight_sum: f64,
    chart: Option<String>,
}

#[derive(Serialize)]
struct GreeksOut {
    price: f64,
    delta: f64,
    gamma: f64,
    vega: f64,
    theta: f64,
    rho: f64,
}

impl PortfolioCmd {
    pub fn run(&self, ctx: &RunContext) -> Result<()> {
        match self {
            PortfolioCmd::Hrp(a) => {
                // 4-asset multi-class covariance matrix (Equities, Bonds, Tech, Gold)
                let cov = DMatrix::from_row_slice(
                    4,
                    4,
                    &[
                        0.040, 0.005, 0.032, 0.002, 0.005, 0.010, 0.004, 0.003, 0.032, 0.004,
                        0.062, 0.001, 0.002, 0.003, 0.001, 0.022,
                    ],
                );
                let w = hrp_allocation(&cov);
                let weights: Vec<f64> = w.iter().copied().collect();
                let weight_sum: f64 = weights.iter().sum();

                let chart = if let Some(p) = &a.plot {
                    let xs: Vec<f64> = (1..=weights.len()).map(|i| i as f64).collect();
                    Some(render_qvizz_xy(
                        ctx,
                        p,
                        ChartType::Line,
                        "Hierarchical Risk Parity (HRP) Allocation",
                        xs,
                        weights.clone(),
                        "Asset Index (1=EQ, 2=BOND, 3=TECH, 4=GOLD)",
                        "Weight",
                        "dark",
                    )?)
                } else {
                    None
                };

                emit(
                    ctx,
                    &HrpOut {
                        assets: vec![
                            "Equities".into(),
                            "Bonds".into(),
                            "Tech".into(),
                            "Gold".into(),
                        ],
                        weights,
                        weight_sum,
                        chart,
                    },
                )
            }
            PortfolioCmd::Greeks(a) => {
                let g = bs_greeks(&OptionParams {
                    s0: a.spot,
                    k: a.strike,
                    r: a.rate,
                    q: a.dividend,
                    sigma: a.vol,
                    t: a.maturity,
                    is_call: !a.put,
                });
                emit(
                    ctx,
                    &GreeksOut {
                        price: g.price,
                        delta: g.delta,
                        gamma: g.gamma,
                        vega: g.vega,
                        theta: g.theta,
                        rho: g.rho,
                    },
                )
            }
        }
    }
}

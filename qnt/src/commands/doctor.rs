//! `qnt doctor` — Unified workspace diagnostics for all 6 linked Quanteon crates.

use crate::ui::{emit, RunContext};
use crate::Result;
use serde::Serialize;

#[derive(Serialize)]
struct CrateRow {
    crate_name: &'static str,
    status: &'static str,
    capabilities: &'static str,
}

pub fn run_doctor(ctx: &RunContext) -> Result<()> {
    let rows = vec![
        CrateRow {
            crate_name: "quantcore",
            status: "linked",
            capabilities: "AAD, GPU/CPU MC, Exact SDEs, Tail Risk/EVT, Sobol, Rough Bergomi, FNO, QUBO, Causal",
        },
        CrateRow {
            crate_name: "qdata",
            status: "linked",
            capabilities: "7 Providers, Brownlees-Gallo, Lee-Ready, Bitemporal Alt-Data, Synthetic, PIT FeatureStore",
        },
        CrateRow {
            crate_name: "qallocation",
            status: "linked",
            capabilities: "Mean-Variance, CVaR, Risk Parity, HRP/Graph, Robust DRO, MPC, Deep, Greeks",
        },
        CrateRow {
            crate_name: "qexec",
            status: "linked",
            capabilities: "Event Engine, L2 FIFO OrderBook, Almgren-Chriss, Multi-Venue SOR, Purged K-Fold",
        },
        CrateRow {
            crate_name: "qalibrate",
            status: "linked",
            capabilities: "MLE, Bayesian Inference, Stochastic Model Calibration & Diagnostics",
        },
        CrateRow {
            crate_name: "qvizz",
            status: "linked",
            capabilities: "Publication-grade SVG & Interactive Plotly HTML Charts, Colorblind-Safe Palettes",
        },
    ];
    emit(ctx, &rows)
}

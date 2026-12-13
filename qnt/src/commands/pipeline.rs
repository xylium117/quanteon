//! `qnt pipeline` — Unified End-to-End Quantitative Pipeline linking ALL 6 Quanteon crates:
//! `qdata` -> `quantcore` -> `qallocation` -> `qexec` -> `qalibrate` -> `qvizz`.

use crate::ui::{emit, render_qvizz_xy, sparkline, status, RunContext};
use crate::Result;
use clap::Args;
use qallocation::{hrp_allocation, types::DMatrix};
use qdata::fabric::{brownlees_gallo_filter, generate_synthetic_gbm};
use qexec::microstructure::{almgren_chriss_schedule, purged_kfold_splits};
use quantcore::compute::aad::black_scholes_call_aad;
use quantcore::risk::tail_risk_summary;
use qvizz::ChartType;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct PipelineArgs {
    /// Number of daily price steps to simulate in qdata
    #[arg(long, default_value = "120")]
    pub steps: usize,
    /// Deterministic seed
    #[arg(long, default_value = "42")]
    pub seed: u64,
    /// Optional directory to export qvizz SVG charts
    #[arg(long)]
    pub plot_dir: Option<PathBuf>,
}

#[derive(Serialize)]
struct PipelineReport {
    qdata_bars: usize,
    qdata_clean_kept: usize,
    qdata_sparkline: String,
    quantcore_var95: f64,
    quantcore_cvar95: f64,
    quantcore_aad_delta: f64,
    qallocation_hrp_weights: Vec<f64>,
    qexec_almgren_slices: usize,
    qexec_purged_folds: usize,
    qalibrate_version: String,
    qvizz_charts: Vec<String>,
}

pub fn run_pipeline(args: &PipelineArgs, ctx: &RunContext) -> Result<()> {
    status(
        ctx,
        "pipeline",
        "Running unified 6-crate Quanteon workflow...",
    );

    // 1. qdata: generate synthetic series & clean with Brownlees-Gallo
    let prices = generate_synthetic_gbm(100.0, 0.08, 0.22, 1.0 / 252.0, args.steps, args.seed);
    let mask = brownlees_gallo_filter(&prices, 3, 2.0);
    let kept = mask.iter().filter(|&&k| k).count();
    let returns: Vec<f64> = prices.windows(2).map(|w| (w[1] / w[0]).ln()).collect();

    // 2. quantcore: coherent tail risk & reverse-mode AAD Greeks
    let risk = tail_risk_summary(&returns, 0.95);
    let last_spot = *prices.last().unwrap_or(&100.0);
    let aad = black_scholes_call_aad(last_spot, 100.0, 0.05, 0.22, 1.0);

    // 3. qallocation: Hierarchical Risk Parity (HRP) weights
    let cov = DMatrix::from_row_slice(
        3,
        3,
        &[0.04, 0.01, 0.005, 0.01, 0.03, 0.004, 0.005, 0.004, 0.015],
    );
    let hrp: Vec<f64> = hrp_allocation(&cov).iter().copied().collect();

    // 4. qexec: Almgren-Chriss execution schedule & Purged K-Fold validation
    let sched = almgren_chriss_schedule(25_000.0, 12, 1e-6, 0.02, 0.01, 1.0);
    let folds = purged_kfold_splits(returns.len().max(20), 5, 2);

    // 5. qalibrate: linked calibration engine metadata
    let qal_ver = format!("{:?}", qalibrate::OptimizationConfig::default().solver);

    // 6. qvizz: optional SVG visualization export
    let mut charts = Vec::new();
    if let Some(dir) = &args.plot_dir {
        let xs: Vec<f64> = (0..prices.len()).map(|i| i as f64).collect();
        charts.push(render_qvizz_xy(
            ctx,
            &dir.join("pipeline_prices.svg"),
            ChartType::Line,
            "Quanteon Pipeline — Price Trajectory",
            xs,
            prices.clone(),
            "Day",
            "Price",
            "dark",
        )?);
        let bins: Vec<f64> = (1..=sched.len()).map(|i| i as f64).collect();
        charts.push(render_qvizz_xy(
            ctx,
            &dir.join("pipeline_execution.svg"),
            ChartType::Line,
            "Quanteon Pipeline — Almgren-Chriss Schedule",
            bins,
            sched.clone(),
            "Slice",
            "Shares",
            "dark",
        )?);
    }

    emit(
        ctx,
        &PipelineReport {
            qdata_bars: prices.len(),
            qdata_clean_kept: kept,
            qdata_sparkline: sparkline(&prices, 32),
            quantcore_var95: risk.var_historical,
            quantcore_cvar95: risk.cvar_historical,
            quantcore_aad_delta: aad.delta,
            qallocation_hrp_weights: hrp,
            qexec_almgren_slices: sched.len(),
            qexec_purged_folds: folds.len(),
            qalibrate_version: qal_ver,
            qvizz_charts: charts,
        },
    )
}

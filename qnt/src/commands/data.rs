//! `qnt data` — Market Data Fabric (`qdata` + `qvizz`).

use crate::ui::{emit, render_qvizz_xy, sparkline, RunContext};
use crate::Result;
use clap::{Args, Subcommand};
use qdata::fabric::{
    brownlees_gallo_filter, generate_hawkes_timestamps, generate_merton_jump_diffusion,
    generate_synthetic_gbm, lee_ready_classify, stationary_block_bootstrap, AltDataPoint,
    BitemporalAltStore, FeatureStore,
};
use qvizz::ChartType;
use serde::Serialize;
use std::path::PathBuf;

/// Market data fabric commands (`qdata`).
#[derive(Subcommand, Debug)]
pub enum DataCmd {
    /// Generate deterministic synthetic market data (GBM, Merton, Hawkes, Block Bootstrap)
    Synthetic(SyntheticArgs),
    /// Run microstructure cleaning (Brownlees-Gallo outlier filter & Lee-Ready classification)
    Clean,
    /// Demonstrate zero-look-ahead PIT Feature Store & Bitemporal Alt-Data Store
    Pit,
}

#[derive(Args, Debug)]
pub struct SyntheticArgs {
    #[arg(long, default_value = "100.0")]
    pub spot: f64,
    #[arg(long, default_value = "120")]
    pub steps: usize,
    #[arg(long, default_value = "42")]
    pub seed: u64,
    #[arg(long)]
    pub plot: Option<PathBuf>,
}

#[derive(Serialize)]
struct SyntheticOut {
    steps: usize,
    gbm_terminal: f64,
    merton_terminal: f64,
    hawkes_events: usize,
    bootstrap_len: usize,
    gbm_sparkline: String,
    chart: Option<String>,
}

#[derive(Serialize)]
struct CleanOut {
    input_ticks: usize,
    outliers_removed: usize,
    lee_ready_above_mid: String,
    lee_ready_below_mid: String,
}

#[derive(Serialize)]
struct PitOut {
    alt_points_as_of_2500: usize,
    alt_points_as_of_5500: usize,
    pit_feature_as_of_1500: Option<f64>,
    pit_feature_as_of_3000: Option<f64>,
}

impl DataCmd {
    pub fn run(&self, ctx: &RunContext) -> Result<()> {
        match self {
            DataCmd::Synthetic(a) => {
                let dt = 1.0 / 252.0;
                let gbm = generate_synthetic_gbm(a.spot, 0.06, 0.2, dt, a.steps, a.seed);
                let merton = generate_merton_jump_diffusion(
                    a.spot, 0.06, 0.2, 2.0, -0.02, 0.04, dt, a.steps, a.seed,
                );
                let hawkes = generate_hawkes_timestamps(1.2, 0.5, 1.8, 10.0, a.seed);
                let boot = stationary_block_bootstrap(&gbm, 40, 5.0, a.seed);
                let chart = if let Some(p) = &a.plot {
                    let xs: Vec<f64> = (0..gbm.len()).map(|i| i as f64).collect();
                    Some(render_qvizz_xy(
                        ctx,
                        p,
                        ChartType::Line,
                        "Synthetic GBM Price Series (qdata)",
                        xs,
                        gbm.clone(),
                        "Step",
                        "Price",
                        "dark",
                    )?)
                } else {
                    None
                };
                emit(
                    ctx,
                    &SyntheticOut {
                        steps: a.steps,
                        gbm_terminal: *gbm.last().unwrap_or(&a.spot),
                        merton_terminal: *merton.last().unwrap_or(&a.spot),
                        hawkes_events: hawkes.len(),
                        bootstrap_len: boot.len(),
                        gbm_sparkline: sparkline(&gbm, 36),
                        chart,
                    },
                )
            }
            DataCmd::Clean => {
                let ticks = [100.0, 100.2, 100.1, 285.0, 100.3, 100.2, 99.9];
                let mask = brownlees_gallo_filter(&ticks, 2, 0.5);
                let removed = mask.iter().filter(|&&keep| !keep).count();
                emit(
                    ctx,
                    &CleanOut {
                        input_ticks: ticks.len(),
                        outliers_removed: removed,
                        lee_ready_above_mid: format!(
                            "{:?}",
                            lee_ready_classify(100.05, 100.0, 100.02, None)
                        ),
                        lee_ready_below_mid: format!(
                            "{:?}",
                            lee_ready_classify(99.98, 100.0, 100.02, None)
                        ),
                    },
                )
            }
            DataCmd::Pit => {
                let mut alt = BitemporalAltStore::new();
                alt.insert(AltDataPoint {
                    symbol: "AAPL".into(),
                    metric: "sentiment".into(),
                    event_time_ms: 1000,
                    knowledge_time_ms: 1500,
                    value: 0.4,
                });
                alt.insert(AltDataPoint {
                    symbol: "AAPL".into(),
                    metric: "sentiment".into(),
                    event_time_ms: 2000,
                    knowledge_time_ms: 5000,
                    value: 0.9,
                });
                let mut fs = FeatureStore::new();
                fs.put("AAPL", "mom20", 1000, 0.045);
                fs.put("AAPL", "mom20", 3000, 0.082);
                emit(
                    ctx,
                    &PitOut {
                        alt_points_as_of_2500: alt.query_as_of("AAPL", "sentiment", 2500).len(),
                        alt_points_as_of_5500: alt.query_as_of("AAPL", "sentiment", 5500).len(),
                        pit_feature_as_of_1500: fs.get_as_of("AAPL", "mom20", 1500),
                        pit_feature_as_of_3000: fs.get_as_of("AAPL", "mom20", 3000),
                    },
                )
            }
        }
    }
}

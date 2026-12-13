//! `qnt viz` — Publication-grade SVG & Interactive Plotly HTML Visualizations (`qvizz`).

use crate::ui::{emit, render_qvizz_xy, RunContext};
use crate::Result;
use clap::{Args, Subcommand};
use qvizz::{ChartType, Palette};
use rand::rngs::StdRng;
use rand::SeedableRng;
use serde::Serialize;
use std::path::PathBuf;

/// Visualization commands powered by `qvizz`.
#[derive(Subcommand, Debug)]
pub enum VizCmd {
    /// Generate a full gallery of qvizz SVG & HTML charts into an output directory
    Showcase(ShowcaseArgs),
    /// List available colorblind-safe qvizz palettes
    Palettes,
}

#[derive(Args, Debug)]
pub struct ShowcaseArgs {
    /// Output directory for generated SVG/HTML charts
    #[arg(short, long, default_value = "./qvizz_out")]
    pub dir: PathBuf,
    /// Render interactive Plotly HTML instead of static SVG
    #[arg(long)]
    pub html: bool,
}

#[derive(Serialize)]
struct ShowcaseOut {
    directory: String,
    format: String,
    charts: Vec<String>,
}

#[derive(Serialize)]
struct PaletteRow {
    name: String,
    colors: usize,
}

impl VizCmd {
    pub fn run(&self, ctx: &RunContext) -> Result<()> {
        match self {
            VizCmd::Showcase(a) => {
                let ext = if a.html { "html" } else { "svg" };
                let mut charts = Vec::new();

                // 1. AAD Delta Profile
                let xs: Vec<f64> = (0..=40).map(|i| 60.0 + 2.0 * i as f64).collect();
                let ys: Vec<f64> = xs
                    .iter()
                    .map(|&s| {
                        quantcore::compute::aad::black_scholes_call_aad(s, 100.0, 0.05, 0.2, 1.0)
                            .delta
                    })
                    .collect();
                charts.push(render_qvizz_xy(
                    ctx,
                    &a.dir.join(format!("01_aad_delta.{ext}")),
                    ChartType::Line,
                    "Reverse-Mode AAD Option Delta",
                    xs,
                    ys,
                    "Spot Price",
                    "Delta",
                    "dark",
                )?);

                // 2. Rough Bergomi Spot Path
                let mut rng = StdRng::seed_from_u64(42);
                let (sp, _) = quantcore::advanced::simulate_rough_bergomi(
                    quantcore::advanced::RoughBergomiConfig {
                        s0: 100.0,
                        xi0: 0.04,
                        hurst: 0.1,
                        eta: 1.5,
                        rho: -0.7,
                        num_factors: 8,
                    },
                    1.0,
                    100,
                    &mut rng,
                );
                let ts: Vec<f64> = (0..sp.len()).map(|i| i as f64 / 100.0).collect();
                charts.push(render_qvizz_xy(
                    ctx,
                    &a.dir.join(format!("02_rough_bergomi.{ext}")),
                    ChartType::Line,
                    "Spectral-Markovian Rough Bergomi Path",
                    ts,
                    sp,
                    "Time (Years)",
                    "Spot Price",
                    "dark",
                )?);

                // 3. Almgren-Chriss Execution Schedule
                let sched = qexec::microstructure::almgren_chriss_schedule(
                    50_000.0, 20, 1e-6, 0.02, 0.01, 1.0,
                );
                let bins: Vec<f64> = (1..=sched.len()).map(|i| i as f64).collect();
                charts.push(render_qvizz_xy(
                    ctx,
                    &a.dir.join(format!("03_almgren_chriss.{ext}")),
                    ChartType::Line,
                    "Almgren-Chriss Optimal Execution Schedule",
                    bins,
                    sched,
                    "Time Slice",
                    "Shares",
                    "dark",
                )?);

                emit(
                    ctx,
                    &ShowcaseOut {
                        directory: a.dir.display().to_string(),
                        format: ext.to_uppercase(),
                        charts,
                    },
                )
            }
            VizCmd::Palettes => {
                let rows = vec![
                    PaletteRow {
                        name: "Okabe-Ito (Colorblind-Safe)".into(),
                        colors: Palette::builtin("okabe_ito")
                            .map(|p| p.colors.len())
                            .unwrap_or(8),
                    },
                    PaletteRow {
                        name: "Viridis".into(),
                        colors: Palette::builtin("viridis")
                            .map(|p| p.colors.len())
                            .unwrap_or(8),
                    },
                ];
                emit(ctx, &rows)
            }
        }
    }
}

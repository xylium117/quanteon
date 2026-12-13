//! `qnt core` — Quantitative computing, AAD, GPU Monte Carlo, Exact SDEs, Tail Risk,
//! Sensitivity Analysis, and Frontier Research (`quantcore` + `qvizz`).

use crate::ui::{emit, render_qvizz_xy, sparkline, RunContext};
use crate::Result;
use clap::{Args, Subcommand};
use num_complex::Complex64;
use quantcore::advanced::{
    double_ml_ate, fno_spectral_conv_1d, martingale_neural_sde_path, mps_contract_amplitude,
    notears_acyclicity, path_signature_level2, pearl_do_intervention, simulate_rough_bergomi,
    solve_qubo_sqa, RoughBergomiConfig,
};
use quantcore::compute::aad::black_scholes_call_aad;
use quantcore::compute::gpu::GpuExecutor;
use quantcore::compute::sde::{sample_fbm_cholesky, ExactCir, HestonModel};
use quantcore::risk::{fit_gpd_pot, tail_risk_summary};
use quantcore::sensitivity::{oat_tornado, sobol_saltelli_indices};
use qvizz::ChartType;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serde::Serialize;
use std::path::PathBuf;

/// Core quantitative engine commands (`quantcore`).
#[derive(Subcommand, Debug)]
pub enum CoreCmd {
    /// Reverse-mode AAD Black-Scholes option price & Greeks
    Aad(AadArgs),
    /// GPU/CPU-fallback Monte Carlo GBM simulation
    GpuMc(GpuMcArgs),
    /// Exact Heston & fractional Brownian motion SDE simulation
    Sde(SdeArgs),
    /// Coherent Tail Risk (VaR, CVaR, Cornish-Fisher, Hill, EVT GPD)
    Risk(RiskArgs),
    /// Sobol-Saltelli & OAT Tornado global sensitivity analysis
    Sensitivity(SensitivityArgs),
    /// Frontier research (Rough Bergomi, Signatures, FNO, Neural SDE, QUBO SQA, MPS, Causal)
    Advanced(AdvancedArgs),
}

#[derive(Args, Debug)]
pub struct AadArgs {
    #[arg(long, default_value = "100.0")]
    pub spot: f64,
    #[arg(long, default_value = "100.0")]
    pub strike: f64,
    #[arg(long, default_value = "0.05")]
    pub rate: f64,
    #[arg(long, default_value = "0.20")]
    pub vol: f64,
    #[arg(long, default_value = "1.0")]
    pub maturity: f64,
    /// Optional qvizz chart path (.svg or .html)
    #[arg(long)]
    pub plot: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct GpuMcArgs {
    #[arg(short = 'n', long, default_value = "50000")]
    pub paths: usize,
    #[arg(long, default_value = "100.0")]
    pub spot: f64,
    #[arg(long, default_value = "0.05")]
    pub drift: f64,
    #[arg(long, default_value = "0.20")]
    pub vol: f64,
    #[arg(long, default_value = "1.0")]
    pub maturity: f64,
    #[arg(long, default_value = "42")]
    pub seed: u64,
    #[arg(long)]
    pub plot: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct SdeArgs {
    #[arg(long, default_value = "100.0")]
    pub spot: f64,
    #[arg(long, default_value = "0.05")]
    pub rate: f64,
    #[arg(long, default_value = "-0.70")]
    pub rho: f64,
    #[arg(long, default_value = "0.15")]
    pub hurst: f64,
    #[arg(long, default_value = "80")]
    pub steps: usize,
    #[arg(long, default_value = "42")]
    pub seed: u64,
    #[arg(long)]
    pub plot: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct RiskArgs {
    #[arg(long, default_value = "0.95")]
    pub confidence: f64,
    #[arg(short = 'n', long, default_value = "2000")]
    pub samples: usize,
    #[arg(long, default_value = "42")]
    pub seed: u64,
    #[arg(long)]
    pub plot: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct SensitivityArgs {
    #[arg(short = 'n', long, default_value = "1000")]
    pub samples: usize,
    #[arg(long, default_value = "42")]
    pub seed: u64,
}

#[derive(Args, Debug)]
pub struct AdvancedArgs {
    #[arg(long, default_value = "0.10")]
    pub hurst: f64,
    #[arg(long, default_value = "60")]
    pub steps: usize,
    #[arg(long, default_value = "42")]
    pub seed: u64,
    #[arg(long)]
    pub plot: Option<PathBuf>,
}

#[derive(Serialize)]
struct AadOut {
    price: f64,
    delta: f64,
    vega: f64,
    rho: f64,
    theta: f64,
    chart: Option<String>,
}

#[derive(Serialize)]
struct GpuMcOut {
    backend: String,
    paths: usize,
    mean: f64,
    std_dev: f64,
    min: f64,
    max: f64,
    elapsed_ms: f64,
    chart: Option<String>,
}

#[derive(Serialize)]
struct SdeOut {
    steps: usize,
    heston_terminal_spot: f64,
    heston_terminal_var: f64,
    fbm_terminal: f64,
    sparkline: String,
    chart: Option<String>,
}

#[derive(Serialize)]
struct RiskOut {
    confidence: f64,
    var_historical: f64,
    var_parametric: f64,
    var_cornish_fisher: f64,
    cvar_historical: f64,
    hill_index: f64,
    gpd_shape: f64,
    gpd_scale: f64,
    chart: Option<String>,
}

#[derive(Serialize)]
struct SensitivityOut {
    sobol_first_order: Vec<f64>,
    sobol_total_order: Vec<f64>,
    tornado_top_index: usize,
    tornado_top_swing: f64,
}

#[derive(Serialize)]
struct AdvancedOut {
    rbergomi_terminal_spot: f64,
    rbergomi_sparkline: String,
    path_signature_dim: usize,
    fno_output_len: usize,
    neural_sde_terminal: f64,
    qubo_best_bits: Vec<u8>,
    qubo_energy: f64,
    mps_amplitude: f64,
    notears_dag_penalty: f64,
    dml_ate: f64,
    pearl_do_outcome: Vec<f64>,
    chart: Option<String>,
}

impl CoreCmd {
    pub fn run(&self, ctx: &RunContext) -> Result<()> {
        match self {
            CoreCmd::Aad(a) => {
                let g = black_scholes_call_aad(a.spot, a.strike, a.rate, a.vol, a.maturity);
                let chart = if let Some(p) = &a.plot {
                    let xs: Vec<f64> = (0..=40).map(|i| a.spot * (0.6 + 0.02 * i as f64)).collect();
                    let ys: Vec<f64> = xs
                        .iter()
                        .map(|&s| {
                            black_scholes_call_aad(s, a.strike, a.rate, a.vol, a.maturity).delta
                        })
                        .collect();
                    Some(render_qvizz_xy(
                        ctx,
                        p,
                        ChartType::Line,
                        "Reverse-Mode AAD Delta Profile",
                        xs,
                        ys,
                        "Spot (S)",
                        "Delta (∂V/∂S)",
                        "dark",
                    )?)
                } else {
                    None
                };
                emit(
                    ctx,
                    &AadOut {
                        price: g.price,
                        delta: g.delta,
                        vega: g.vega,
                        rho: g.rho,
                        theta: g.theta,
                        chart,
                    },
                )
            }
            CoreCmd::GpuMc(a) => {
                let exec = GpuExecutor::default();
                let caps = exec.capabilities();
                let r =
                    exec.run_gbm_monte_carlo(a.paths, a.spot, a.drift, a.vol, a.maturity, a.seed);
                let chart = if let Some(p) = &a.plot {
                    let ns = [500usize, 1000, 2500, 5000, 10_000, a.paths.max(10_000)];
                    let xs: Vec<f64> = ns.iter().map(|&n| n as f64).collect();
                    let ys: Vec<f64> = ns
                        .iter()
                        .map(|&n| {
                            exec.run_gbm_monte_carlo(n, a.spot, a.drift, a.vol, a.maturity, a.seed)
                                .mean
                        })
                        .collect();
                    Some(render_qvizz_xy(
                        ctx,
                        p,
                        ChartType::Line,
                        "GPU/CPU Monte Carlo Mean Convergence",
                        xs,
                        ys,
                        "Paths (N)",
                        "Mean E[S_T]",
                        "dark",
                    )?)
                } else {
                    None
                };
                emit(
                    ctx,
                    &GpuMcOut {
                        backend: caps.backend_name,
                        paths: r.count,
                        mean: r.mean,
                        std_dev: r.std_dev,
                        min: r.min,
                        max: r.max,
                        elapsed_ms: r.elapsed_ms,
                        chart,
                    },
                )
            }
            CoreCmd::Sde(a) => {
                let mut rng = StdRng::seed_from_u64(a.seed);
                let model = HestonModel {
                    s0: a.spot,
                    rate: a.rate,
                    rho: a.rho,
                    cir: ExactCir {
                        v0: 0.04,
                        kappa: 2.0,
                        theta: 0.04,
                        xi: 0.3,
                    },
                };
                let (sp, vp) = model.sample_path(1.0, a.steps, &mut rng);
                let fbm = sample_fbm_cholesky(a.hurst, 1.0, a.steps.min(64), &mut rng);
                let chart = if let Some(p) = &a.plot {
                    let xs: Vec<f64> = (0..sp.len())
                        .map(|i| i as f64 / a.steps.max(1) as f64)
                        .collect();
                    Some(render_qvizz_xy(
                        ctx,
                        p,
                        ChartType::Line,
                        "Broadie-Kaya Exact Heston Trajectory",
                        xs,
                        sp.clone(),
                        "Time (Years)",
                        "Spot Price",
                        "dark",
                    )?)
                } else {
                    None
                };
                emit(
                    ctx,
                    &SdeOut {
                        steps: a.steps,
                        heston_terminal_spot: *sp.last().unwrap_or(&a.spot),
                        heston_terminal_var: *vp.last().unwrap_or(&0.04),
                        fbm_terminal: *fbm.last().unwrap_or(&0.0),
                        sparkline: sparkline(&sp, 36),
                        chart,
                    },
                )
            }
            CoreCmd::Risk(a) => {
                let exec = GpuExecutor::default();
                let normals = exec.generate_normals(a.samples.max(50), a.seed);
                let returns: Vec<f64> = normals.iter().map(|&z| 0.0003 + 0.015 * z).collect();
                let s = tail_risk_summary(&returns, a.confidence);
                let gpd = fit_gpd_pot(&returns, s.var_historical);
                let chart = if let Some(p) = &a.plot {
                    let mut sorted = returns.clone();
                    sorted.sort_by(|x, y| x.total_cmp(y));
                    let xs: Vec<f64> = (0..sorted.len())
                        .map(|i| i as f64 / sorted.len() as f64)
                        .collect();
                    Some(render_qvizz_xy(
                        ctx,
                        p,
                        ChartType::Line,
                        "Empirical Return Quantile Function",
                        xs,
                        sorted,
                        "Quantile",
                        "Return",
                        "dark",
                    )?)
                } else {
                    None
                };
                emit(
                    ctx,
                    &RiskOut {
                        confidence: s.confidence,
                        var_historical: s.var_historical,
                        var_parametric: s.var_parametric,
                        var_cornish_fisher: s.var_cornish_fisher,
                        cvar_historical: s.cvar_historical,
                        hill_index: s.hill_index,
                        gpd_shape: gpd.shape,
                        gpd_scale: gpd.scale,
                        chart,
                    },
                )
            }
            CoreCmd::Sensitivity(a) => {
                let mut rng = StdRng::seed_from_u64(a.seed);
                let bounds = [(0.0, 1.0), (0.0, 1.0), (0.0, 1.0)];
                let model = |x: &[f64]| 3.0 * x[0] + 1.5 * x[1] + 0.5 * x[2];
                let idx = sobol_saltelli_indices(model, &bounds, a.samples, &mut rng);
                let bars = oat_tornado(model, &[0.5, 0.5, 0.5], &bounds);
                emit(
                    ctx,
                    &SensitivityOut {
                        sobol_first_order: idx.first_order,
                        sobol_total_order: idx.total_order,
                        tornado_top_index: bars[0].index,
                        tornado_top_swing: bars[0].swing,
                    },
                )
            }
            CoreCmd::Advanced(a) => {
                let mut rng = StdRng::seed_from_u64(a.seed);
                let (sp, _) = simulate_rough_bergomi(
                    RoughBergomiConfig {
                        s0: 100.0,
                        xi0: 0.04,
                        hurst: a.hurst,
                        eta: 1.5,
                        rho: -0.7,
                        num_factors: 8,
                    },
                    1.0,
                    a.steps,
                    &mut rng,
                );
                let sig = path_signature_level2(&[vec![0.0, 0.0], vec![1.0, 2.0], vec![2.0, 3.0]]);
                let fno =
                    fno_spectral_conv_1d(&[1.0, 0.5, -0.5, -1.0], &[Complex64::new(1.0, 0.0); 2]);
                let nsde =
                    martingale_neural_sde_path(100.0, 0.05, &[-1.2, 0.1, 0.05], 1.0, 40, &mut rng);
                let qubo = solve_qubo_sqa(&[-2.0, 5.0, 5.0, -3.0], 2, 6, 80, &mut rng);
                let id2 = vec![1.0, 0.0, 0.0, 1.0];
                let mps = mps_contract_amplitude(
                    &[([id2.clone(), id2.clone()], 2), ([id2.clone(), id2], 2)],
                    &[0, 1],
                );
                let dag = notears_acyclicity(&[0.0, 1.0, 0.0, 0.0], 2);
                let z: Vec<f64> = (0..40).map(|i| i as f64 * 0.1).collect();
                let t: Vec<f64> = z
                    .iter()
                    .enumerate()
                    .map(|(i, &zi)| zi + (i % 4) as f64)
                    .collect();
                let y: Vec<f64> = z
                    .iter()
                    .zip(t.iter())
                    .map(|(&zi, &ti)| 2.5 * ti - 0.8 * zi)
                    .collect();
                let ate = double_ml_ate(&t, &y, &z);
                let do_out = pearl_do_intervention(&[0.0, 2.5, 0.0, 0.0], 2, &[0.0, 0.0], 0, 3.0);

                let chart = if let Some(p) = &a.plot {
                    let xs: Vec<f64> = (0..sp.len())
                        .map(|i| i as f64 / a.steps.max(1) as f64)
                        .collect();
                    Some(render_qvizz_xy(
                        ctx,
                        p,
                        ChartType::Line,
                        "Spectral-Markovian Rough Bergomi Spot Path",
                        xs,
                        sp.clone(),
                        "Time (Years)",
                        "Spot Price",
                        "dark",
                    )?)
                } else {
                    None
                };

                emit(
                    ctx,
                    &AdvancedOut {
                        rbergomi_terminal_spot: *sp.last().unwrap_or(&100.0),
                        rbergomi_sparkline: sparkline(&sp, 36),
                        path_signature_dim: sig.len(),
                        fno_output_len: fno.len(),
                        neural_sde_terminal: *nsde.last().unwrap_or(&100.0),
                        qubo_best_bits: qubo.bits,
                        qubo_energy: qubo.energy,
                        mps_amplitude: mps,
                        notears_dag_penalty: dag,
                        dml_ate: ate,
                        pearl_do_outcome: do_out,
                        chart,
                    },
                )
            }
        }
    }
}

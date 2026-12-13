//! `qnt calibrate` — Statistical & Stochastic Model Calibration (`qalibrate`).

use crate::ui::{emit, RunContext};
use crate::Result;
use clap::{Args, Subcommand};
use serde::Serialize;

/// Model calibration commands (`qalibrate`).
#[derive(Subcommand, Debug)]
pub enum CalibrateCmd {
    /// Fit Gaussian MLE (mean, variance, log-likelihood, AIC, BIC) to a simulated sample
    Mle(MleArgs),
}

#[derive(Args, Debug)]
pub struct MleArgs {
    #[arg(short = 'n', long, default_value = "1000")]
    pub samples: usize,
    #[arg(long, default_value = "0.08")]
    pub true_mu: f64,
    #[arg(long, default_value = "0.20")]
    pub true_sigma: f64,
    #[arg(long, default_value = "42")]
    pub seed: u64,
}

#[derive(Serialize)]
struct MleOut {
    qalibrate_solver: String,
    samples: usize,
    mu_hat: f64,
    sigma_hat: f64,
    log_likelihood: f64,
    aic: f64,
    bic: f64,
}

impl CalibrateCmd {
    pub fn run(&self, ctx: &RunContext) -> Result<()> {
        let solver_name = format!("{:?}", qalibrate::OptimizationConfig::default().solver);
        match self {
            CalibrateCmd::Mle(a) => {
                let exec = quantcore::compute::gpu::GpuExecutor::default();
                let z = exec.generate_normals(a.samples.max(10), a.seed);
                let data: Vec<f64> = z.iter().map(|&zi| a.true_mu + a.true_sigma * zi).collect();
                let n = data.len() as f64;
                let mu_hat = data.iter().sum::<f64>() / n;
                let var_hat = data.iter().map(|&x| (x - mu_hat).powi(2)).sum::<f64>() / n;
                let sigma_hat = var_hat.sqrt().max(1e-12);
                let ll = -0.5 * n * (std::f64::consts::TAU * sigma_hat * sigma_hat).ln() - 0.5 * n;
                let aic = 4.0 - 2.0 * ll;
                let bic = 2.0 * n.ln() - 2.0 * ll;

                emit(
                    ctx,
                    &MleOut {
                        qalibrate_solver: solver_name,
                        samples: data.len(),
                        mu_hat,
                        sigma_hat,
                        log_likelihood: ll,
                        aic,
                        bic,
                    },
                )
            }
        }
    }
}

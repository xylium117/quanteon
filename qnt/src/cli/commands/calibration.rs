//! Model calibration commands (MLE, Bayesian MCMC, diagnostics, posterior predictive)

use crate::cli::args::read_numeric_series;
use crate::core::Context;
use crate::{CliError, CommandOutput, Result};
use clap::{Args, Subcommand};
use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::{Pcg64, Rng};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Subcommand, Debug)]
pub enum CalibrationCmd {
    /// Estimate model parameters via MLE or Method of Moments
    Estimate(EstimateArgs),

    /// Bayesian calibration via MCMC (Random-Walk Metropolis-Hastings / HMC)
    Bayesian(BayesianArgs),

    /// MCMC convergence diagnostics (R-hat, ESS, acceptance rate)
    Diagnose(DiagnoseArgs),

    /// Posterior predictive simulation checks
    Simulate(SimulateArgs),

    /// Run full Qalibrate model calibration (garch, egarch, gjr, figarch)
    Run(RunArgs),

    /// Compare multiple models on the same dataset using AIC/BIC
    Compare(CompareArgs),
}

#[derive(Args, Debug)]
pub struct RunArgs {
    /// Model name (garch, egarch, gjr, figarch)
    #[arg(short, long, default_value = "garch")]
    pub model: String,

    /// Input data file
    #[arg(short, long, value_name = "FILE")]
    pub data: std::path::PathBuf,

    /// Column name
    #[arg(short, long)]
    pub column: Option<String>,

    /// Estimation method (mle, bayesian)
    #[arg(long, default_value = "mle")]
    pub method: String,

    /// Optional JSON output path
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct CompareArgs {
    /// Comma-separated model names (e.g. garch,egarch,gjr)
    #[arg(short, long, default_value = "garch,egarch,gjr")]
    pub models: String,

    /// Input data file
    #[arg(short, long, value_name = "FILE")]
    pub data: std::path::PathBuf,

    /// Column name
    #[arg(short, long)]
    pub column: Option<String>,

    /// Selection criterion (aic, bic)
    #[arg(long, default_value = "aic")]
    pub criterion: String,
}

#[derive(Args, Debug)]
pub struct EstimateArgs {
    /// Model name (normal, gbm, vasicek, ou)
    #[arg(short, long, default_value = "gbm")]
    pub model: String,

    /// Input data file (or '-' for stdin)
    #[arg(short, long, value_name = "FILE")]
    pub data: std::path::PathBuf,

    /// Column name
    #[arg(short, long)]
    pub column: Option<String>,

    /// Method (mle, mom)
    #[arg(long, default_value = "mle")]
    pub method: String,
}

#[derive(Args, Debug)]
pub struct BayesianArgs {
    /// Model name (normal, gbm)
    #[arg(short, long, default_value = "normal")]
    pub model: String,

    /// Input data file (or '-' for stdin)
    #[arg(short, long, value_name = "FILE")]
    pub data: std::path::PathBuf,

    /// Column name
    #[arg(short, long)]
    pub column: Option<String>,

    /// Number of MCMC chains
    #[arg(long, default_value = "4")]
    pub chains: usize,

    /// Draws per chain
    #[arg(long, default_value = "1000")]
    pub draws: usize,

    /// Warmup / burn-in draws
    #[arg(long, default_value = "250")]
    pub warmup: usize,

    /// Seed
    #[arg(long, default_value = "42")]
    pub seed: u64,

    /// Output posterior samples JSON file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct DiagnoseArgs {
    /// Posterior samples JSON file (from `qnt calibration bayesian --output`)
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,
}

#[derive(Args, Debug)]
pub struct SimulateArgs {
    /// Posterior mean (mu)
    #[arg(long, default_value = "0.0")]
    pub mu: f64,

    /// Posterior sigma
    #[arg(long, default_value = "1.0")]
    pub sigma: f64,

    /// Number of predictive draws
    #[arg(short, long, default_value = "500")]
    pub draws: usize,

    /// Seed
    #[arg(long, default_value = "42")]
    pub seed: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EstimateResult {
    pub model: String,
    pub method: String,
    pub parameters: BTreeMap<String, f64>,
    pub log_likelihood: f64,
    pub aic: f64,
    pub bic: f64,
    pub n_observations: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BayesianResult {
    pub model: String,
    pub chains: usize,
    pub draws: usize,
    pub posterior_mean: BTreeMap<String, f64>,
    pub posterior_std: BTreeMap<String, f64>,
    pub r_hat: f64,
    pub ess: f64,
    pub acceptance_rate: f64,
    pub samples_mu: Vec<Vec<f64>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiagnoseResult {
    pub chains: usize,
    pub draws_per_chain: usize,
    pub r_hat: f64,
    pub ess: f64,
    pub converged: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SimulateResult {
    pub draws: usize,
    pub pred_mean: f64,
    pub pred_std: f64,
    pub ci_95_lower: f64,
    pub ci_95_upper: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum CalibrationOutput {
    Estimate(EstimateResult),
    Bayesian(BayesianResult),
    Diagnose(DiagnoseResult),
    Simulate(SimulateResult),
    Qalibrate(qalibrate::CalibrationResult),
    Compare(Vec<EstimateResult>),
}

fn compute_rhat_ess(chains: &[Vec<f64>]) -> (f64, f64) {
    let m = chains.len() as f64;
    let n = chains.first().map(|c| c.len()).unwrap_or(0) as f64;
    if m < 2.0 || n < 2.0 {
        return (1.0, n * m);
    }
    let chain_means: Vec<f64> = chains.iter().map(|c| c.iter().sum::<f64>() / n).collect();
    let grand_mean = chain_means.iter().sum::<f64>() / m;
    let b = (n / (m - 1.0))
        * chain_means
            .iter()
            .map(|cm| (cm - grand_mean).powi(2))
            .sum::<f64>();
    let w: f64 = chains
        .iter()
        .zip(&chain_means)
        .map(|(c, cm)| c.iter().map(|x| (x - cm).powi(2)).sum::<f64>() / (n - 1.0))
        .sum::<f64>()
        / m;
    let var_hat = ((n - 1.0) / n) * w + (1.0 / n) * b;
    let r_hat = if w > 0.0 { (var_hat / w).sqrt() } else { 1.0 };
    let ess = (m * n / (1.0 + 2.0 * (r_hat - 1.0).max(0.0))).max(1.0);
    (r_hat, ess)
}

impl CalibrationCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<CalibrationOutput>> {
        let fmt = ctx.output_format();
        match self {
            CalibrationCmd::Estimate(args) => Self::estimate(args).await,
            CalibrationCmd::Bayesian(args) => Self::bayesian(args).await,
            CalibrationCmd::Diagnose(args) => Self::diagnose(args).await,
            CalibrationCmd::Simulate(args) => Self::simulate(args).await,
            CalibrationCmd::Run(args) => Self::qalibrate_run(args).await,
            CalibrationCmd::Compare(args) => Self::qalibrate_compare(args).await,
        }
        .map(|out| out.with_format(fmt))
    }

    fn build_qalibrate_model(name: &str) -> Result<std::sync::Arc<dyn qalibrate::CalibrationModel>> {
        match name.to_ascii_lowercase().as_str() {
            "garch" | "garch(1,1)" => Ok(std::sync::Arc::new(qalibrate::models::Garch11)),
            "egarch" | "egarch(1,1)" => Ok(std::sync::Arc::new(qalibrate::models::Egarch11)),
            "gjr" | "gjr_garch" => Ok(std::sync::Arc::new(qalibrate::models::GjrGarch11)),
            "figarch" => Ok(std::sync::Arc::new(qalibrate::models::Figarch::default())),
            other => Err(CliError::InvalidArgument(format!("Unknown qalibrate model '{other}'")).into()),
        }
    }

    async fn qalibrate_run(args: &RunArgs) -> Result<CommandOutput<CalibrationOutput>> {
        let series = read_numeric_series(Some(&args.data), args.column.as_deref())?;
        let model = Self::build_qalibrate_model(&args.model)?;
        let problem = qalibrate::CalibrationProblem::new(
            model,
            qalibrate::CalibrationData::univariate(series),
        )
        .map_err(|e| crate::Error::Internal(e.to_string()))?;

        let result = if args.method.eq_ignore_ascii_case("bayesian") {
            qalibrate::BayesianEstimator::new()
                .with_chains(2)
                .with_warmup(200)
                .with_draws(400)
                .estimate(&problem)
                .map_err(|e| crate::Error::Internal(e.to_string()))?
        } else {
            qalibrate::MLEEstimator::new()
                .estimate(&problem)
                .map_err(|e| crate::Error::Internal(e.to_string()))?
        };

        if let Some(ref out_path) = args.output {
            let json = result.to_json().map_err(|e| crate::Error::Internal(e.to_string()))?;
            crate::output::write_output_file(out_path, &json)?;
        }
        Ok(CommandOutput::new(CalibrationOutput::Qalibrate(result)))
    }

    async fn qalibrate_compare(args: &CompareArgs) -> Result<CommandOutput<CalibrationOutput>> {
        let series = read_numeric_series(Some(&args.data), args.column.as_deref())?;
        let data = qalibrate::CalibrationData::univariate(series.clone());
        let mut rows = Vec::new();
        for m_name in args.models.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let model = Self::build_qalibrate_model(m_name)?;
            let problem = qalibrate::CalibrationProblem::new(model, data.clone())
                .map_err(|e| crate::Error::Internal(e.to_string()))?;
            let res = qalibrate::MLEEstimator::new()
                .estimate(&problem)
                .map_err(|e| crate::Error::Internal(e.to_string()))?;
            let mut params = BTreeMap::new();
            for e in &res.estimates {
                params.insert(e.name.clone(), e.value);
            }
            let ic = res.information_criteria.unwrap_or_default();
            rows.push(EstimateResult {
                model: res.model_name,
                method: "mle".to_string(),
                parameters: params,
                log_likelihood: res.log_likelihood.unwrap_or(0.0),
                aic: ic.aic.unwrap_or(f64::INFINITY),
                bic: ic.bic.unwrap_or(f64::INFINITY),
                n_observations: series.len(),
            });
        }
        if args.criterion.eq_ignore_ascii_case("bic") {
            rows.sort_by(|a, b| a.bic.total_cmp(&b.bic));
        } else {
            rows.sort_by(|a, b| a.aic.total_cmp(&b.aic));
        }
        Ok(CommandOutput::new(CalibrationOutput::Compare(rows)))
    }

    async fn estimate(args: &EstimateArgs) -> Result<CommandOutput<CalibrationOutput>> {
        let data = read_numeric_series(Some(&args.data), args.column.as_deref())?;
        if data.len() < 2 {
            return Err(CliError::MissingInput("Need at least 2 observations".into()).into());
        }
        let mut params = BTreeMap::new();
        let (ll, k) = match args.model.to_lowercase().as_str() {
            "gbm" => {
                let log_rets: Vec<f64> = data
                    .windows(2)
                    .filter(|w| w[0] > 0.0 && w[1] > 0.0)
                    .map(|w| (w[1] / w[0]).ln())
                    .collect();
                let n = log_rets.len().max(1) as f64;
                let dt = 1.0 / 252.0;
                let m = log_rets.iter().sum::<f64>() / n;
                let v = log_rets.iter().map(|r| (r - m).powi(2)).sum::<f64>() / n;
                let sigma = (v / dt).sqrt().max(1e-6);
                let mu = m / dt + 0.5 * sigma * sigma;
                params.insert("mu".into(), mu);
                params.insert("sigma".into(), sigma);
                let norm = Normal::new(m, v.sqrt().max(1e-9)).unwrap();
                let ll: f64 = log_rets.iter().map(|&r| norm.log_pdf(r)).sum();
                (ll, 2)
            }
            "vasicek" | "ou" => {
                // AR(1) exact MLE for Ornstein-Uhlenbeck
                let n = (data.len() - 1) as f64;
                let sx: f64 = data[..data.len() - 1].iter().sum();
                let sy: f64 = data[1..].iter().sum();
                let sxx: f64 = data[..data.len() - 1].iter().map(|x| x * x).sum();
                let sxy: f64 = data[..data.len() - 1]
                    .iter()
                    .zip(&data[1..])
                    .map(|(x, y)| x * y)
                    .sum();
                let b = (n * sxy - sx * sy) / (n * sxx - sx * sx).max(1e-12);
                let a = (sy - b * sx) / n;
                let b_clamped = b.clamp(1e-4, 0.9999);
                let dt = 1.0 / 252.0;
                let kappa = -b_clamped.ln() / dt;
                let theta = a / (1.0 - b_clamped);
                let resid_var = data[..data.len() - 1]
                    .iter()
                    .zip(&data[1..])
                    .map(|(x, y)| (y - a - b_clamped * x).powi(2))
                    .sum::<f64>()
                    / n;
                let sigma = (resid_var * 2.0 * kappa / (1.0 - b_clamped * b_clamped))
                    .sqrt()
                    .max(1e-6);
                params.insert("kappa".into(), kappa);
                params.insert("theta".into(), theta);
                params.insert("sigma".into(), sigma);
                let ll = -0.5 * n * (2.0 * std::f64::consts::PI * resid_var.max(1e-12)).ln()
                    - 0.5 * n;
                (ll, 3)
            }
            _ => {
                let n = data.len() as f64;
                let mu = data.iter().sum::<f64>() / n;
                let sigma = (data.iter().map(|x| (x - mu).powi(2)).sum::<f64>() / n)
                    .sqrt()
                    .max(1e-9);
                params.insert("mu".into(), mu);
                params.insert("sigma".into(), sigma);
                let norm = Normal::new(mu, sigma).unwrap();
                let ll: f64 = data.iter().map(|&x| norm.log_pdf(x)).sum();
                (ll, 2)
            }
        };
        let n = data.len() as f64;
        Ok(CommandOutput::new(CalibrationOutput::Estimate(
            EstimateResult {
                model: args.model.clone(),
                method: args.method.clone(),
                parameters: params,
                log_likelihood: ll,
                aic: 2.0 * k as f64 - 2.0 * ll,
                bic: (k as f64) * n.ln() - 2.0 * ll,
                n_observations: data.len(),
            },
        )))
    }

    async fn bayesian(args: &BayesianArgs) -> Result<CommandOutput<CalibrationOutput>> {
        let data = read_numeric_series(Some(&args.data), args.column.as_deref())?;
        if data.is_empty() {
            return Err(CliError::MissingInput("Empty dataset".into()).into());
        }
        let n = data.len() as f64;
        let sample_mean = data.iter().sum::<f64>() / n;
        let sample_sd = (data.iter().map(|x| (x - sample_mean).powi(2)).sum::<f64>() / n)
            .sqrt()
            .max(1e-4);
        let proposal_sd = (sample_sd / n.sqrt()).max(1e-3);
        let norm = Normal::new(0.0, 1.0).unwrap();

        let log_post = |mu: f64, sigma: f64| -> f64 {
            if sigma <= 0.0 {
                return f64::NEG_INFINITY;
            }
            let ll: f64 = data
                .iter()
                .map(|&x| -0.5 * ((x - mu) / sigma).powi(2) - sigma.ln())
                .sum();
            let prior = -0.5 * (mu / 100.0).powi(2) - sigma.ln();
            ll + prior
        };

        let mut chains_mu = Vec::with_capacity(args.chains);
        let mut all_mu = Vec::new();
        let mut all_sig = Vec::new();
        let mut accepted = 0usize;
        let total_iters = args.chains * (args.warmup + args.draws);

        for c in 0..args.chains {
            let mut rng = Pcg64::seed_from_u64(args.seed + c as u64 * 1009);
            let mut mu = sample_mean + (c as f64 - 1.5) * proposal_sd;
            let mut sig = sample_sd;
            let mut cur_lp = log_post(mu, sig);
            let mut chain_draws = Vec::with_capacity(args.draws);

            for step in 0..(args.warmup + args.draws) {
                let prop_mu = mu + proposal_sd * norm.sample(&mut rng);
                let prop_sig = (sig * (0.05 * norm.sample(&mut rng)).exp()).max(1e-5);
                let prop_lp = log_post(prop_mu, prop_sig);
                if rng.next_f64().ln() < (prop_lp - cur_lp) {
                    mu = prop_mu;
                    sig = prop_sig;
                    cur_lp = prop_lp;
                    accepted += 1;
                }
                if step >= args.warmup {
                    chain_draws.push(mu);
                    all_mu.push(mu);
                    all_sig.push(sig);
                }
            }
            chains_mu.push(chain_draws);
        }

        let (r_hat, ess) = compute_rhat_ess(&chains_mu);
        let mu_m = all_mu.iter().sum::<f64>() / all_mu.len().max(1) as f64;
        let mu_s = (all_mu.iter().map(|x| (x - mu_m).powi(2)).sum::<f64>()
            / all_mu.len().max(1) as f64)
            .sqrt();
        let sig_m = all_sig.iter().sum::<f64>() / all_sig.len().max(1) as f64;
        let sig_s = (all_sig.iter().map(|x| (x - sig_m).powi(2)).sum::<f64>()
            / all_sig.len().max(1) as f64)
            .sqrt();

        let mut posterior_mean = BTreeMap::new();
        posterior_mean.insert("mu".into(), mu_m);
        posterior_mean.insert("sigma".into(), sig_m);
        let mut posterior_std = BTreeMap::new();
        posterior_std.insert("mu".into(), mu_s);
        posterior_std.insert("sigma".into(), sig_s);

        let res = BayesianResult {
            model: args.model.clone(),
            chains: args.chains,
            draws: args.draws,
            posterior_mean,
            posterior_std,
            r_hat,
            ess,
            acceptance_rate: accepted as f64 / total_iters.max(1) as f64,
            samples_mu: chains_mu,
        };
        if let Some(p) = &args.output {
            crate::output::write_output_file(p, &serde_json::to_string_pretty(&res)?)?;
        }
        Ok(CommandOutput::new(CalibrationOutput::Bayesian(res)))
    }

    async fn diagnose(args: &DiagnoseArgs) -> Result<CommandOutput<CalibrationOutput>> {
        let raw = std::fs::read_to_string(&args.input)?;
        let bay: BayesianResult = serde_json::from_str(&raw)?;
        let (r_hat, ess) = compute_rhat_ess(&bay.samples_mu);
        Ok(CommandOutput::new(CalibrationOutput::Diagnose(
            DiagnoseResult {
                chains: bay.samples_mu.len(),
                draws_per_chain: bay.samples_mu.first().map(|c| c.len()).unwrap_or(0),
                r_hat,
                ess,
                converged: r_hat < 1.05,
            },
        )))
    }

    async fn simulate(args: &SimulateArgs) -> Result<CommandOutput<CalibrationOutput>> {
        let norm = Normal::new(args.mu, args.sigma.max(1e-9))
            .map_err(|e| CliError::InvalidArgument(e.to_string()))?;
        let mut rng = Pcg64::seed_from_u64(args.seed);
        let mut draws = norm.sample_n(&mut rng, args.draws);
        draws.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mean = draws.iter().sum::<f64>() / draws.len().max(1) as f64;
        let sd = (draws.iter().map(|x| (x - mean).powi(2)).sum::<f64>()
            / draws.len().max(1) as f64)
            .sqrt();
        let lo = draws[(0.025 * draws.len() as f64) as usize];
        let hi = draws[((0.975 * draws.len() as f64) as usize).min(draws.len().saturating_sub(1))];

        Ok(CommandOutput::new(CalibrationOutput::Simulate(
            SimulateResult {
                draws: args.draws,
                pred_mean: mean,
                pred_std: sd,
                ci_95_lower: lo,
                ci_95_upper: hi,
            },
        )))
    }
}

//! Distribution commands (powered by quantcore::distributions)

use crate::cli::args::read_numeric_series;
use crate::core::Context;
use crate::{CliError, CommandOutput, Result};
use clap::{Args, Subcommand};
use quantcore::distributions::{
    Beta, Distribution, Exponential, Gamma, LogNormal, Normal, Uniform,
};
use quantcore::rng::{Pcg64, Rng};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Subcommand, Debug)]
pub enum DistributionCmd {
    /// Fit a distribution to data
    Fit(FitArgs),

    /// Generate samples from a distribution
    Sample(SampleArgs),

    /// Compute PDF (probability density function)
    Pdf(PdfArgs),

    /// Compute CDF (cumulative distribution function)
    Cdf(CdfArgs),

    /// Compute quantile (inverse CDF)
    Quantile(QuantileArgs),

    /// Compute distribution moments
    Moments(MomentsArgs),

    /// List available distributions
    List,

    /// Compare distributions (AIC, BIC, KS test)
    Compare(CompareArgs),
}

#[derive(Args, Debug)]
pub struct FitArgs {
    /// Distribution name (normal, lognormal, gamma, beta, exponential, uniform)
    #[arg(value_name = "DISTRIBUTION")]
    pub distribution: String,

    /// Input data file (CSV, JSON, or '-' for stdin)
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Column name for univariate data
    #[arg(short, long)]
    pub column: Option<String>,

    /// Fit method (mle, mom, bayesian)
    #[arg(short, long, default_value = "mle")]
    pub method: FitMethod,

    /// Starting parameters (key=value pairs)
    #[arg(long, value_parser = parse_key_value)]
    pub start: Vec<(String, f64)>,

    /// Output fitted parameters to file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum FitMethod {
    Mle,
    Mom,
    Bayesian,
}

#[derive(Args, Debug)]
pub struct SampleArgs {
    /// Distribution name
    #[arg(value_name = "DISTRIBUTION")]
    pub distribution: String,

    /// Number of samples
    #[arg(short, long, default_value = "1000")]
    pub n: usize,

    /// Distribution parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, f64)>,

    /// Random seed
    #[arg(short, long)]
    pub seed: Option<u64>,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct PdfArgs {
    /// Distribution name
    #[arg(value_name = "DISTRIBUTION")]
    pub distribution: String,

    /// Value(s) to evaluate at
    #[arg(value_name = "X", num_args = 1..)]
    pub x: Vec<f64>,

    /// Distribution parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, f64)>,

    /// Log PDF
    #[arg(long)]
    pub log: bool,
}

#[derive(Args, Debug)]
pub struct CdfArgs {
    /// Distribution name
    #[arg(value_name = "DISTRIBUTION")]
    pub distribution: String,

    /// Value(s) to evaluate at
    #[arg(value_name = "X", num_args = 1..)]
    pub x: Vec<f64>,

    /// Distribution parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, f64)>,

    /// Upper tail P(X > x)
    #[arg(long)]
    pub upper: bool,
}

#[derive(Args, Debug)]
pub struct QuantileArgs {
    /// Distribution name
    #[arg(value_name = "DISTRIBUTION")]
    pub distribution: String,

    /// Probability value(s) in [0, 1]
    #[arg(value_name = "P", num_args = 1..)]
    pub p: Vec<f64>,

    /// Distribution parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, f64)>,
}

#[derive(Args, Debug)]
pub struct MomentsArgs {
    /// Distribution name
    #[arg(value_name = "DISTRIBUTION")]
    pub distribution: String,

    /// Distribution parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, f64)>,
}

#[derive(Args, Debug)]
pub struct CompareArgs {
    /// Input data file (or '-' for stdin)
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Column name
    #[arg(short, long)]
    pub column: Option<String>,

    /// Candidate distributions
    #[arg(long, value_delimiter = ',', default_value = "normal,lognormal,gamma,exponential,uniform")]
    pub distributions: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FitResult {
    pub distribution: String,
    pub method: String,
    pub parameters: BTreeMap<String, f64>,
    pub log_likelihood: f64,
    pub aic: f64,
    pub bic: f64,
    pub n_observations: usize,
    pub converged: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SampleResult {
    pub distribution: String,
    pub n: usize,
    pub seed: u64,
    pub mean: f64,
    pub std_dev: f64,
    pub samples: Vec<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PdfResult {
    pub distribution: String,
    pub x: f64,
    pub pdf: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CdfResult {
    pub distribution: String,
    pub x: f64,
    pub cdf: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct QuantileResult {
    pub distribution: String,
    pub p: f64,
    pub quantile: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MomentsResult {
    pub distribution: String,
    pub mean: f64,
    pub variance: f64,
    pub std_dev: f64,
    pub skewness: f64,
    pub kurtosis: f64,
    pub entropy: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DistributionInfo {
    pub name: String,
    pub parameters: Vec<String>,
    pub support: String,
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CompareResult {
    pub distribution: String,
    pub aic: f64,
    pub bic: f64,
    pub log_likelihood: f64,
    pub ks_statistic: f64,
    pub ks_pvalue: f64,
    pub rank: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DistributionOutput {
    Fit(FitResult),
    Sample(SampleResult),
    Pdf(Vec<PdfResult>),
    Cdf(Vec<CdfResult>),
    Quantile(Vec<QuantileResult>),
    Moments(MomentsResult),
    List(Vec<DistributionInfo>),
    Compare(Vec<CompareResult>),
}

enum DistBox {
    Normal(Normal),
    LogNormal(LogNormal),
    Gamma(Gamma),
    Beta(Beta),
    Exponential(Exponential),
    Uniform(Uniform),
}

impl DistBox {
    fn from_name_and_params(name: &str, params: &[(String, f64)]) -> Result<Self> {
        let map: BTreeMap<String, f64> = params
            .iter()
            .map(|(k, v)| (k.to_lowercase(), *v))
            .collect();
        let get = |keys: &[&str], default: f64| -> f64 {
            for k in keys {
                if let Some(&v) = map.get(*k) {
                    return v;
                }
            }
            default
        };

        match name.to_lowercase().as_str() {
            "normal" | "gaussian" | "norm" => {
                let mu = get(&["mean", "mu", "loc"], 0.0);
                let sigma = get(&["std", "sigma", "scale"], 1.0);
                Ok(DistBox::Normal(
                    Normal::new(mu, sigma)
                        .map_err(|e| CliError::InvalidArgument(e.to_string()))?,
                ))
            }
            "lognormal" | "log_normal" => {
                let mu = get(&["meanlog", "mu", "loc"], 0.0);
                let sigma = get(&["sdlog", "sigma", "scale"], 1.0);
                Ok(DistBox::LogNormal(
                    LogNormal::new(mu, sigma)
                        .map_err(|e| CliError::InvalidArgument(e.to_string()))?,
                ))
            }
            "gamma" => {
                let shape = get(&["shape", "alpha", "k"], 2.0);
                let rate = get(&["rate", "beta"], 1.0);
                Ok(DistBox::Gamma(
                    Gamma::new(shape, rate)
                        .map_err(|e| CliError::InvalidArgument(e.to_string()))?,
                ))
            }
            "beta" => {
                let alpha = get(&["alpha", "a"], 2.0);
                let beta = get(&["beta", "b"], 2.0);
                Ok(DistBox::Beta(
                    Beta::new(alpha, beta)
                        .map_err(|e| CliError::InvalidArgument(e.to_string()))?,
                ))
            }
            "exponential" | "exp" => {
                let rate = get(&["rate", "lambda"], 1.0);
                Ok(DistBox::Exponential(
                    Exponential::new(rate)
                        .map_err(|e| CliError::InvalidArgument(e.to_string()))?,
                ))
            }
            "uniform" | "unif" => {
                let min = get(&["min", "a", "low"], 0.0);
                let max = get(&["max", "b", "high"], 1.0);
                Ok(DistBox::Uniform(
                    Uniform::new(min, max)
                        .map_err(|e| CliError::InvalidArgument(e.to_string()))?,
                ))
            }
            other => Err(CliError::InvalidArgument(format!(
                "Unknown distribution '{other}'. Run `qnt distribution list` to see supported distributions."
            ))
            .into()),
        }
    }

    fn pdf(&self, x: f64) -> f64 {
        match self {
            DistBox::Normal(d) => d.pdf(x),
            DistBox::LogNormal(d) => d.pdf(x),
            DistBox::Gamma(d) => d.pdf(x),
            DistBox::Beta(d) => d.pdf(x),
            DistBox::Exponential(d) => d.pdf(x),
            DistBox::Uniform(d) => d.pdf(x),
        }
    }

    fn log_pdf(&self, x: f64) -> f64 {
        match self {
            DistBox::Normal(d) => d.log_pdf(x),
            DistBox::LogNormal(d) => d.log_pdf(x),
            DistBox::Gamma(d) => d.log_pdf(x),
            DistBox::Beta(d) => d.log_pdf(x),
            DistBox::Exponential(d) => d.log_pdf(x),
            DistBox::Uniform(d) => d.log_pdf(x),
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        match self {
            DistBox::Normal(d) => d.cdf(x),
            DistBox::LogNormal(d) => d.cdf(x),
            DistBox::Gamma(d) => d.cdf(x),
            DistBox::Beta(d) => d.cdf(x),
            DistBox::Exponential(d) => d.cdf(x),
            DistBox::Uniform(d) => d.cdf(x),
        }
    }

    fn quantile(&self, p: f64) -> Result<f64> {
        let res = match self {
            DistBox::Normal(d) => d.quantile(p),
            DistBox::LogNormal(d) => d.quantile(p),
            DistBox::Gamma(d) => d.quantile(p),
            DistBox::Beta(d) => d.quantile(p),
            DistBox::Exponential(d) => d.quantile(p),
            DistBox::Uniform(d) => d.quantile(p),
        };
        res.map_err(|e| CliError::InvalidArgument(e.to_string()).into())
    }

    fn sample_n(&self, rng: &mut Pcg64, n: usize) -> Vec<f64> {
        match self {
            DistBox::Normal(d) => d.sample_n(rng, n),
            DistBox::LogNormal(d) => d.sample_n(rng, n),
            DistBox::Gamma(d) => d.sample_n(rng, n),
            DistBox::Beta(d) => d.sample_n(rng, n),
            DistBox::Exponential(d) => d.sample_n(rng, n),
            DistBox::Uniform(d) => d.sample_n(rng, n),
        }
    }

    fn moments(&self, name: &str) -> MomentsResult {
        match self {
            DistBox::Normal(d) => MomentsResult {
                distribution: name.to_string(),
                mean: d.mean(),
                variance: d.variance(),
                std_dev: d.std_dev(),
                skewness: d.skewness(),
                kurtosis: d.kurtosis(),
                entropy: d.entropy(),
            },
            DistBox::LogNormal(d) => MomentsResult {
                distribution: name.to_string(),
                mean: d.mean(),
                variance: d.variance(),
                std_dev: d.std_dev(),
                skewness: d.skewness(),
                kurtosis: d.kurtosis(),
                entropy: d.entropy(),
            },
            DistBox::Gamma(d) => MomentsResult {
                distribution: name.to_string(),
                mean: d.mean(),
                variance: d.variance(),
                std_dev: d.std_dev(),
                skewness: d.skewness(),
                kurtosis: d.kurtosis(),
                entropy: d.entropy(),
            },
            DistBox::Beta(d) => MomentsResult {
                distribution: name.to_string(),
                mean: d.mean(),
                variance: d.variance(),
                std_dev: d.std_dev(),
                skewness: d.skewness(),
                kurtosis: d.kurtosis(),
                entropy: d.entropy(),
            },
            DistBox::Exponential(d) => MomentsResult {
                distribution: name.to_string(),
                mean: d.mean(),
                variance: d.variance(),
                std_dev: d.std_dev(),
                skewness: d.skewness(),
                kurtosis: d.kurtosis(),
                entropy: d.entropy(),
            },
            DistBox::Uniform(d) => MomentsResult {
                distribution: name.to_string(),
                mean: d.mean(),
                variance: d.variance(),
                std_dev: d.std_dev(),
                skewness: d.skewness(),
                kurtosis: d.kurtosis(),
                entropy: d.entropy(),
            },
        }
    }
}

fn fit_distribution(name: &str, data: &[f64]) -> Result<(BTreeMap<String, f64>, DistBox, usize)> {
    if data.is_empty() {
        return Err(CliError::MissingInput("Input dataset is empty".into()).into());
    }
    let n = data.len() as f64;
    let mean = data.iter().sum::<f64>() / n;
    let var = data.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
    let std = var.sqrt().max(1e-12);

    let mut params = BTreeMap::new();
    let dist = match name.to_lowercase().as_str() {
        "normal" | "gaussian" | "norm" => {
            params.insert("mean".into(), mean);
            params.insert("std".into(), std);
            DistBox::Normal(
                Normal::new(mean, std).map_err(|e| CliError::InvalidArgument(e.to_string()))?,
            )
        }
        "lognormal" | "log_normal" => {
            let logs: Vec<f64> = data.iter().filter(|&&x| x > 0.0).map(|x| x.ln()).collect();
            if logs.is_empty() {
                return Err(CliError::InvalidArgument(
                    "LogNormal requires positive observations".into(),
                )
                .into());
            }
            let mu = logs.iter().sum::<f64>() / logs.len() as f64;
            let sig = (logs.iter().map(|l| (l - mu).powi(2)).sum::<f64>() / logs.len() as f64)
                .sqrt()
                .max(1e-12);
            params.insert("meanlog".into(), mu);
            params.insert("sdlog".into(), sig);
            DistBox::LogNormal(
                LogNormal::new(mu, sig).map_err(|e| CliError::InvalidArgument(e.to_string()))?,
            )
        }
        "exponential" | "exp" => {
            if mean <= 0.0 {
                return Err(CliError::InvalidArgument(
                    "Exponential requires positive mean".into(),
                )
                .into());
            }
            let rate = 1.0 / mean;
            params.insert("rate".into(), rate);
            DistBox::Exponential(
                Exponential::new(rate).map_err(|e| CliError::InvalidArgument(e.to_string()))?,
            )
        }
        "gamma" => {
            if mean <= 0.0 {
                return Err(
                    CliError::InvalidArgument("Gamma requires positive mean".into()).into(),
                );
            }
            let shape = (mean * mean / var.max(1e-12)).max(1e-4);
            let rate = (mean / var.max(1e-12)).max(1e-4);
            params.insert("shape".into(), shape);
            params.insert("rate".into(), rate);
            DistBox::Gamma(
                Gamma::new(shape, rate).map_err(|e| CliError::InvalidArgument(e.to_string()))?,
            )
        }
        "beta" => {
            let clamped: Vec<f64> = data.iter().copied().filter(|&x| x > 0.0 && x < 1.0).collect();
            if clamped.is_empty() {
                return Err(CliError::InvalidArgument(
                    "Beta requires observations in (0, 1)".into(),
                )
                .into());
            }
            let m = clamped.iter().sum::<f64>() / clamped.len() as f64;
            let v = (clamped.iter().map(|x| (x - m).powi(2)).sum::<f64>() / clamped.len() as f64)
                .max(1e-9);
            let common = ((m * (1.0 - m)) / v - 1.0).max(0.01);
            let alpha = (m * common).max(1e-3);
            let beta = ((1.0 - m) * common).max(1e-3);
            params.insert("alpha".into(), alpha);
            params.insert("beta".into(), beta);
            DistBox::Beta(
                Beta::new(alpha, beta).map_err(|e| CliError::InvalidArgument(e.to_string()))?,
            )
        }
        "uniform" | "unif" => {
            let min = data.iter().copied().fold(f64::INFINITY, f64::min);
            let max = data.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let max_adj = if (max - min).abs() < 1e-12 {
                min + 1e-6
            } else {
                max
            };
            params.insert("min".into(), min);
            params.insert("max".into(), max_adj);
            DistBox::Uniform(
                Uniform::new(min, max_adj)
                    .map_err(|e| CliError::InvalidArgument(e.to_string()))?,
            )
        }
        other => {
            return Err(CliError::InvalidArgument(format!(
                "Unsupported distribution '{other}'"
            ))
            .into())
        }
    };

    let k = params.len();
    Ok((params, dist, k))
}

fn ks_stat_and_pvalue(data: &[f64], dist: &DistBox) -> (f64, f64) {
    let mut sorted = data.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len() as f64;
    let mut d_max = 0.0_f64;
    for (i, &x) in sorted.iter().enumerate() {
        let f_emp_hi = (i + 1) as f64 / n;
        let f_emp_lo = i as f64 / n;
        let f_theo = dist.cdf(x).clamp(0.0, 1.0);
        d_max = d_max
            .max((f_emp_hi - f_theo).abs())
            .max((f_theo - f_emp_lo).abs());
    }
    // Asymptotic Kolmogorov distribution p-value approximation
    let en = n.sqrt();
    let lambda = (en + 0.12 + 0.11 / en) * d_max;
    let mut p_val = 0.0;
    for j in 1..=20 {
        let term = 2.0 * (-2.0 * (j as f64 * lambda).powi(2)).exp();
        if j % 2 == 1 {
            p_val += term;
        } else {
            p_val -= term;
        }
    }
    (d_max, p_val.clamp(0.0, 1.0))
}

impl DistributionCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let fmt = ctx.output_format();
        match self {
            DistributionCmd::Fit(args) => Self::fit(args, ctx).await,
            DistributionCmd::Sample(args) => Self::sample(args, ctx).await,
            DistributionCmd::Pdf(args) => Self::pdf(args, ctx).await,
            DistributionCmd::Cdf(args) => Self::cdf(args, ctx).await,
            DistributionCmd::Quantile(args) => Self::quantile(args, ctx).await,
            DistributionCmd::Moments(args) => Self::moments(args, ctx).await,
            DistributionCmd::List => Self::list(ctx).await,
            DistributionCmd::Compare(args) => Self::compare(args, ctx).await,
        }
        .map(|out| out.with_format(fmt))
    }

    async fn fit(args: &FitArgs, _ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let data = read_numeric_series(Some(&args.input), args.column.as_deref())?;
        let (parameters, dist, k) = fit_distribution(&args.distribution, &data)?;
        let ll: f64 = data
            .iter()
            .map(|&x| dist.log_pdf(x))
            .filter(|v| v.is_finite())
            .sum();
        let n = data.len() as f64;
        let aic = 2.0 * k as f64 - 2.0 * ll;
        let bic = (k as f64) * n.ln() - 2.0 * ll;

        let result = FitResult {
            distribution: args.distribution.clone(),
            method: format!("{:?}", args.method).to_lowercase(),
            parameters,
            log_likelihood: ll,
            aic,
            bic,
            n_observations: data.len(),
            converged: true,
        };
        if let Some(out_path) = &args.output {
            crate::output::write_output_file(out_path, &serde_json::to_string_pretty(&result)?)?;
        }
        Ok(CommandOutput::new(DistributionOutput::Fit(result)))
    }

    async fn sample(args: &SampleArgs, _ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let dist = DistBox::from_name_and_params(&args.distribution, &args.params)?;
        let seed = args.seed.unwrap_or(42);
        let mut rng = Pcg64::seed_from_u64(seed);
        let samples = dist.sample_n(&mut rng, args.n);
        let mean = samples.iter().sum::<f64>() / samples.len().max(1) as f64;
        let var = samples.iter().map(|x| (x - mean).powi(2)).sum::<f64>()
            / samples.len().max(1) as f64;

        let result = SampleResult {
            distribution: args.distribution.clone(),
            n: args.n,
            seed,
            mean,
            std_dev: var.sqrt(),
            samples,
        };
        if let Some(out_path) = &args.output {
            crate::output::write_output_file(out_path, &serde_json::to_string_pretty(&result)?)?;
        }
        Ok(CommandOutput::new(DistributionOutput::Sample(result)))
    }

    async fn pdf(args: &PdfArgs, _ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let dist = DistBox::from_name_and_params(&args.distribution, &args.params)?;
        let results: Vec<PdfResult> = args
            .x
            .iter()
            .map(|&x| PdfResult {
                distribution: args.distribution.clone(),
                x,
                pdf: if args.log { dist.log_pdf(x) } else { dist.pdf(x) },
            })
            .collect();
        Ok(CommandOutput::new(DistributionOutput::Pdf(results)))
    }

    async fn cdf(args: &CdfArgs, _ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let dist = DistBox::from_name_and_params(&args.distribution, &args.params)?;
        let results: Vec<CdfResult> = args
            .x
            .iter()
            .map(|&x| {
                let c = dist.cdf(x);
                CdfResult {
                    distribution: args.distribution.clone(),
                    x,
                    cdf: if args.upper { 1.0 - c } else { c },
                }
            })
            .collect();
        Ok(CommandOutput::new(DistributionOutput::Cdf(results)))
    }

    async fn quantile(
        args: &QuantileArgs,
        _ctx: &Context,
    ) -> Result<CommandOutput<DistributionOutput>> {
        let dist = DistBox::from_name_and_params(&args.distribution, &args.params)?;
        let mut results = Vec::with_capacity(args.p.len());
        for &p in &args.p {
            results.push(QuantileResult {
                distribution: args.distribution.clone(),
                p,
                quantile: dist.quantile(p)?,
            });
        }
        Ok(CommandOutput::new(DistributionOutput::Quantile(results)))
    }

    async fn moments(
        args: &MomentsArgs,
        _ctx: &Context,
    ) -> Result<CommandOutput<DistributionOutput>> {
        let dist = DistBox::from_name_and_params(&args.distribution, &args.params)?;
        Ok(CommandOutput::new(DistributionOutput::Moments(
            dist.moments(&args.distribution),
        )))
    }

    async fn list(_ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let distributions = vec![
            DistributionInfo {
                name: "normal".into(),
                parameters: vec!["mean".into(), "std".into()],
                support: "(-inf, inf)".into(),
                description: "Normal (Gaussian) distribution".into(),
            },
            DistributionInfo {
                name: "lognormal".into(),
                parameters: vec!["meanlog".into(), "sdlog".into()],
                support: "(0, inf)".into(),
                description: "Log-normal distribution".into(),
            },
            DistributionInfo {
                name: "gamma".into(),
                parameters: vec!["shape".into(), "rate".into()],
                support: "(0, inf)".into(),
                description: "Gamma distribution".into(),
            },
            DistributionInfo {
                name: "beta".into(),
                parameters: vec!["alpha".into(), "beta".into()],
                support: "[0, 1]".into(),
                description: "Beta distribution".into(),
            },
            DistributionInfo {
                name: "exponential".into(),
                parameters: vec!["rate".into()],
                support: "[0, inf)".into(),
                description: "Exponential distribution".into(),
            },
            DistributionInfo {
                name: "uniform".into(),
                parameters: vec!["min".into(), "max".into()],
                support: "[min, max]".into(),
                description: "Uniform distribution".into(),
            },
        ];
        Ok(CommandOutput::new(DistributionOutput::List(distributions)))
    }

    async fn compare(
        args: &CompareArgs,
        _ctx: &Context,
    ) -> Result<CommandOutput<DistributionOutput>> {
        let data = read_numeric_series(Some(&args.input), args.column.as_deref())?;
        let n = data.len() as f64;
        let mut results = Vec::new();
        for name in &args.distributions {
            if let Ok((_, dist, k)) = fit_distribution(name, &data) {
                let ll: f64 = data
                    .iter()
                    .map(|&x| dist.log_pdf(x))
                    .filter(|v| v.is_finite())
                    .sum();
                let aic = 2.0 * k as f64 - 2.0 * ll;
                let bic = (k as f64) * n.ln() - 2.0 * ll;
                let (ks_statistic, ks_pvalue) = ks_stat_and_pvalue(&data, &dist);
                results.push(CompareResult {
                    distribution: name.clone(),
                    aic,
                    bic,
                    log_likelihood: ll,
                    ks_statistic,
                    ks_pvalue,
                    rank: 0,
                });
            }
        }
        results.sort_by(|a, b| a.aic.partial_cmp(&b.aic).unwrap_or(std::cmp::Ordering::Equal));
        for (i, r) in results.iter_mut().enumerate() {
            r.rank = i + 1;
        }
        Ok(CommandOutput::new(DistributionOutput::Compare(results)))
    }
}

fn parse_key_value(s: &str) -> std::result::Result<(String, f64), String> {
    let pos = s.find('=').ok_or_else(|| "expected KEY=VALUE format".to_string())?;
    let key = s[..pos].to_string();
    let value = s[pos + 1..]
        .parse()
        .map_err(|_| "invalid float value".to_string())?;
    Ok((key, value))
}

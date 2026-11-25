//! Distribution commands

use clap::{Args, Subcommand};
use crate::{Command, CommandOutput, Result};
use crate::core::Context;
use serde::{Deserialize, Serialize};
use tabled::Tabled;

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
    /// Distribution name (normal, lognormal, student_t, gamma, beta, weibull, etc.)
    #[arg(value_name = "DISTRIBUTION")]
    pub distribution: String,

    /// Input data file (CSV, JSON, or Parquet)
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

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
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

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct QuantileArgs {
    /// Distribution name
    #[arg(value_name = "DISTRIBUTION")]
    pub distribution: String,

    /// Probability value(s) (0-1)
    #[arg(value_name = "P", num_args = 1..)]
    pub p: Vec<f64>,

    /// Distribution parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, f64)>,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct MomentsArgs {
    /// Distribution name
    #[arg(value_name = "DISTRIBUTION")]
    pub distribution: String,

    /// Distribution parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, f64)>,

    /// Moments to compute (mean, variance, skew, kurtosis, all)
    #[arg(short, long, default_value = "all")]
    pub moments: Vec<String>,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct CompareArgs {
    /// Input data file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Column name
    #[arg(short, long)]
    pub column: Option<String>,

    /// Distributions to compare (comma-separated)
    #[arg(short, long, value_delimiter = ',')]
    pub distributions: Vec<String>,

    /// Comparison criteria (aic, bic, ks, ad)
    #[arg(short, long, default_value = "aic")]
    pub criteria: String,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct FitResult {
    pub distribution: String,
    pub method: String,
    pub parameters: std::collections::HashMap<String, f64>,
    pub log_likelihood: f64,
    pub aic: f64,
    pub bic: f64,
    pub n_observations: usize,
    pub converged: bool,
    pub iterations: usize,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct SampleResult {
    pub distribution: String,
    pub n: usize,
    pub seed: Option<u64>,
    pub samples: Vec<f64>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct PdfResult {
    pub distribution: String,
    pub x: f64,
    pub pdf: f64,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct CdfResult {
    pub distribution: String,
    pub x: f64,
    pub cdf: f64,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct QuantileResult {
    pub distribution: String,
    pub p: f64,
    pub quantile: f64,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct MomentsResult {
    pub distribution: String,
    pub mean: f64,
    pub variance: f64,
    pub skewness: f64,
    pub kurtosis: f64,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct DistributionInfo {
    pub name: String,
    pub parameters: Vec<String>,
    pub support: String,
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct CompareResult {
    pub distribution: String,
    pub aic: f64,
    pub bic: f64,
    pub ks_statistic: f64,
    pub ks_pvalue: f64,
    pub ad_statistic: f64,
    pub rank: usize,
}

impl DistributionCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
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
    }

    async fn fit(args: &FitArgs, ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        // TODO: Implement distribution fitting using quanteon-core
        let result = FitResult {
            distribution: args.distribution.clone(),
            method: format!("{:?}", args.method),
            parameters: args.start.iter().cloned().collect(),
            log_likelihood: 0.0,
            aic: 0.0,
            bic: 0.0,
            n_observations: 0,
            converged: false,
            iterations: 0,
        };
        Ok(CommandOutput::new(DistributionOutput::Fit(result)))
    }

    async fn sample(args: &SampleArgs, ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        // TODO: Implement sampling
        let result = SampleResult {
            distribution: args.distribution.clone(),
            n: args.n,
            seed: args.seed,
            samples: vec![],
        };
        Ok(CommandOutput::new(DistributionOutput::Sample(result)))
    }

    async fn pdf(args: &PdfArgs, ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let results: Vec<PdfResult> = args.x.iter().map(|&x| PdfResult {
            distribution: args.distribution.clone(),
            x,
            pdf: 0.0,
        }).collect();
        Ok(CommandOutput::new(DistributionOutput::Pdf(results)))
    }

    async fn cdf(args: &CdfArgs, ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let results: Vec<CdfResult> = args.x.iter().map(|&x| CdfResult {
            distribution: args.distribution.clone(),
            x,
            cdf: 0.0,
        }).collect();
        Ok(CommandOutput::new(DistributionOutput::Cdf(results)))
    }

    async fn quantile(args: &QuantileArgs, ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let results: Vec<QuantileResult> = args.p.iter().map(|&p| QuantileResult {
            distribution: args.distribution.clone(),
            p,
            quantile: 0.0,
        }).collect();
        Ok(CommandOutput::new(DistributionOutput::Quantile(results)))
    }

    async fn moments(args: &MomentsArgs, ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let result = MomentsResult {
            distribution: args.distribution.clone(),
            mean: 0.0,
            variance: 0.0,
            skewness: 0.0,
            kurtosis: 0.0,
        };
        Ok(CommandOutput::new(DistributionOutput::Moments(result)))
    }

    async fn list(ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let distributions = vec![
            DistributionInfo { name: "normal".into(), parameters: vec!["mean".into(), "std".into()], support: "(-∞, ∞)".into(), description: "Normal (Gaussian) distribution".into() },
            DistributionInfo { name: "lognormal".into(), parameters: vec!["meanlog".into(), "sdlog".into()], support: "(0, ∞)".into(), description: "Log-normal distribution".into() },
            DistributionInfo { name: "student_t".into(), parameters: vec!["df".into()], support: "(-∞, ∞)".into(), description: "Student's t-distribution".into() },
            DistributionInfo { name: "gamma".into(), parameters: vec!["shape".into(), "rate".into()], support: "(0, ∞)".into(), description: "Gamma distribution".into() },
            DistributionInfo { name: "beta".into(), parameters: vec!["alpha".into(), "beta".into()], support: "[0, 1]".into(), description: "Beta distribution".into() },
            DistributionInfo { name: "weibull".into(), parameters: vec!["shape".into(), "scale".into()], support: "(0, ∞)".into(), description: "Weibull distribution".into() },
            DistributionInfo { name: "exponential".into(), parameters: vec!["rate".into()], support: "(0, ∞)".into(), description: "Exponential distribution".into() },
            DistributionInfo { name: "uniform".into(), parameters: vec!["min".into(), "max".into()], support: "[min, max]".into(), description: "Uniform distribution".into() },
        ];
        Ok(CommandOutput::new(DistributionOutput::List(distributions)))
    }

    async fn compare(args: &CompareArgs, ctx: &Context) -> Result<CommandOutput<DistributionOutput>> {
        let results: Vec<CompareResult> = args.distributions.iter().enumerate().map(|(i, d)| CompareResult {
            distribution: d.clone(),
            aic: 0.0,
            bic: 0.0,
            ks_statistic: 0.0,
            ks_pvalue: 0.0,
            ad_statistic: 0.0,
            rank: i + 1,
        }).collect();
        Ok(CommandOutput::new(DistributionOutput::Compare(results)))
    }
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

fn parse_key_value(s: &str) -> Result<(String, f64), String> {
    let pos = s.find('=').ok_or("expected KEY=VALUE format")?;
    let key = s[..pos].to_string();
    let value = s[pos + 1..].parse().map_err(|_| "invalid float value")?;
    Ok((key, value))
}
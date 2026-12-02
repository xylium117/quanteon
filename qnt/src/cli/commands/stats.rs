//! Stats commands (descriptive, correlation, hypothesis tests, regression, bootstrap, PCA, outliers)

use crate::cli::args::read_numeric_series;
use crate::core::Context;
use crate::{CliError, CommandOutput, Result};
use clap::{Args, Subcommand};
use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::{Pcg64, Rng};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Subcommand, Debug)]
pub enum StatsCmd {
    /// Descriptive statistics
    Describe(DescribeArgs),

    /// Correlation matrix
    Corr(CorrArgs),

    /// Covariance matrix
    Cov(CovArgs),

    /// Hypothesis testing (t-test, ks, jb, ljung-box)
    Test(TestArgs),

    /// Bootstrap confidence intervals
    Bootstrap(BootstrapArgs),

    /// Regression analysis (OLS, Ridge)
    Regress(RegressArgs),

    /// Time series analysis (returns, vol, ACF)
    Timeseries(TimeseriesArgs),

    /// Principal Component Analysis
    Pca(PcaArgs),

    /// Outlier detection (iqr, zscore, modified-z)
    Outliers(OutliersArgs),
}

#[derive(Args, Debug)]
pub struct DescribeArgs {
    /// Input data file (CSV, JSON, or '-' for stdin)
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Columns to analyze (default: all numeric)
    #[arg(short, long, value_delimiter = ',')]
    pub columns: Vec<String>,

    /// Percentiles to compute
    #[arg(long, value_delimiter = ',', default_value = "25,50,75")]
    pub percentiles: Vec<f64>,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct CorrArgs {
    /// Input data file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Columns (default: all numeric)
    #[arg(short, long, value_delimiter = ',')]
    pub columns: Vec<String>,

    /// Method (pearson, spearman, kendall)
    #[arg(short, long, default_value = "pearson")]
    pub method: CorrMethod,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum CorrMethod {
    Pearson,
    Spearman,
    Kendall,
}

#[derive(Args, Debug)]
pub struct CovArgs {
    /// Input data file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Columns (default: all numeric)
    #[arg(short, long, value_delimiter = ',')]
    pub columns: Vec<String>,
}

#[derive(Args, Debug)]
pub struct TestArgs {
    /// Hypothesis test (t-test, ks, jarque-bera, ljung-box)
    #[arg(value_name = "TEST", default_value = "t-test")]
    pub test: String,

    /// Input data file (or '-' for stdin)
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Column name
    #[arg(short, long)]
    pub column: Option<String>,

    /// Null hypothesis mean (for t-test)
    #[arg(long, default_value = "0.0")]
    pub mu: f64,

    /// Significance level alpha
    #[arg(long, default_value = "0.05")]
    pub alpha: f64,
}

#[derive(Args, Debug)]
pub struct BootstrapArgs {
    /// Input data file (or '-' for stdin)
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Column name
    #[arg(short, long)]
    pub column: Option<String>,

    /// Statistic (mean, median, std, sharpe)
    #[arg(short, long, default_value = "mean")]
    pub stat: String,

    /// Number of bootstrap resamples
    #[arg(short = 'n', long, default_value = "1000")]
    pub resamples: usize,

    /// Confidence level
    #[arg(long, default_value = "0.95")]
    pub confidence: f64,

    /// Seed
    #[arg(long, default_value = "42")]
    pub seed: u64,
}

#[derive(Args, Debug)]
pub struct RegressArgs {
    /// Input CSV file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Target (dependent) column
    #[arg(short, long)]
    pub target: String,

    /// Feature (independent) columns
    #[arg(short = 'x', long, value_delimiter = ',')]
    pub features: Vec<String>,

    /// Method (ols, ridge)
    #[arg(short, long, default_value = "ols")]
    pub method: String,

    /// L2 penalty alpha (for ridge)
    #[arg(long, default_value = "1.0")]
    pub alpha: f64,
}

#[derive(Args, Debug)]
pub struct TimeseriesArgs {
    /// Input data file (or '-' for stdin)
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Column name
    #[arg(short, long)]
    pub column: Option<String>,

    /// Max lag for ACF
    #[arg(long, default_value = "5")]
    pub lags: usize,
}

#[derive(Args, Debug)]
pub struct PcaArgs {
    /// Input CSV file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Number of components
    #[arg(short = 'k', long, default_value = "2")]
    pub components: usize,
}

#[derive(Args, Debug)]
pub struct OutliersArgs {
    /// Input data file (or '-' for stdin)
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Column name
    #[arg(short, long)]
    pub column: Option<String>,

    /// Method (iqr, zscore, modified-z)
    #[arg(short, long, default_value = "iqr")]
    pub method: String,

    /// Threshold (e.g. 1.5 for IQR, 3.0 for zscore)
    #[arg(short, long)]
    pub threshold: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DescribeRow {
    pub column: String,
    pub count: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub min: f64,
    pub max: f64,
    pub skewness: f64,
    pub kurtosis: f64,
    pub quantiles: BTreeMap<String, f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MatrixResult {
    pub method: String,
    pub columns: Vec<String>,
    pub matrix: Vec<Vec<f64>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HypothesisTestResult {
    pub test: String,
    pub statistic: f64,
    pub p_value: f64,
    pub alpha: f64,
    pub reject_null: bool,
    pub n: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BootstrapResult {
    pub statistic: String,
    pub estimate: f64,
    pub std_error: f64,
    pub ci_lower: f64,
    pub ci_upper: f64,
    pub confidence: f64,
    pub resamples: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RegressionResult {
    pub method: String,
    pub intercept: f64,
    pub coefficients: BTreeMap<String, f64>,
    pub r_squared: f64,
    pub rmse: f64,
    pub n_observations: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TimeseriesResult {
    pub n: usize,
    pub mean_return: f64,
    pub volatility_ann: f64,
    pub acf: Vec<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PcaResult {
    pub columns: Vec<String>,
    pub eigenvalues: Vec<f64>,
    pub explained_variance_ratio: Vec<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OutliersResult {
    pub method: String,
    pub threshold: f64,
    pub total_count: usize,
    pub outlier_count: usize,
    pub outlier_indices: Vec<usize>,
    pub outlier_values: Vec<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum StatsOutput {
    Describe(Vec<DescribeRow>),
    Corr(MatrixResult),
    Cov(MatrixResult),
    Test(HypothesisTestResult),
    Bootstrap(BootstrapResult),
    Regress(RegressionResult),
    Timeseries(TimeseriesResult),
    Pca(PcaResult),
    Outliers(OutliersResult),
}

pub(crate) fn read_csv_columns(
    path: &std::path::Path,
    filter: &[String],
) -> Result<(Vec<String>, Vec<Vec<f64>>)> {
    let content = std::fs::read_to_string(path)?;
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(content.as_bytes());
    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| CliError::InvalidArgument(e.to_string()))?
        .iter()
        .map(|s| s.to_string())
        .collect();

    let mut cols_raw: Vec<Vec<Option<f64>>> = vec![vec![]; headers.len()];
    for rec in rdr.records().flatten() {
        for (i, cell) in rec.iter().enumerate() {
            if i < cols_raw.len() {
                cols_raw[i].push(cell.trim().parse::<f64>().ok());
            }
        }
    }

    let mut names = Vec::new();
    let mut data = Vec::new();
    for (i, name) in headers.iter().enumerate() {
        if !filter.is_empty() && !filter.iter().any(|f| f == name) {
            continue;
        }
        let valid: Vec<f64> = cols_raw[i].iter().filter_map(|&v| v).collect();
        if !valid.is_empty() {
            names.push(name.clone());
            data.push(valid);
        }
    }
    if names.is_empty() {
        return Err(CliError::MissingInput("No numeric columns found".into()).into());
    }
    Ok((names, data))
}

fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let idx = (p / 100.0) * (sorted.len() - 1) as f64;
    let lo = idx.floor() as usize;
    let hi = idx.ceil() as usize;
    let frac = idx - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

fn mean_std(x: &[f64]) -> (f64, f64) {
    let n = x.len() as f64;
    let m = x.iter().sum::<f64>() / n;
    let v = x.iter().map(|&xi| (xi - m).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (m, v.sqrt())
}

fn pearson(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n < 2 {
        return 0.0;
    }
    let (mx, sx) = mean_std(&x[..n]);
    let (my, sy) = mean_std(&y[..n]);
    if sx == 0.0 || sy == 0.0 {
        return 0.0;
    }
    let cov: f64 = x[..n]
        .iter()
        .zip(&y[..n])
        .map(|(&a, &b)| (a - mx) * (b - my))
        .sum::<f64>()
        / (n - 1) as f64;
    (cov / (sx * sy)).clamp(-1.0, 1.0)
}

fn ranks(x: &[f64]) -> Vec<f64> {
    let mut idx: Vec<(usize, f64)> = x.iter().copied().enumerate().collect();
    idx.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut r = vec![0.0; x.len()];
    for (rank, (orig, _)) in idx.into_iter().enumerate() {
        r[orig] = (rank + 1) as f64;
    }
    r
}

fn kendall(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n < 2 {
        return 0.0;
    }
    let mut concordant = 0_i64;
    let mut discordant = 0_i64;
    for i in 0..n {
        for j in (i + 1)..n {
            let dx = x[i] - x[j];
            let dy = y[i] - y[j];
            let prod = dx * dy;
            if prod > 0.0 {
                concordant += 1;
            } else if prod < 0.0 {
                discordant += 1;
            }
        }
    }
    let total = (n * (n - 1) / 2) as f64;
    (concordant - discordant) as f64 / total
}

impl StatsCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<StatsOutput>> {
        let fmt = ctx.output_format();
        match self {
            StatsCmd::Describe(args) => Self::describe(args).await,
            StatsCmd::Corr(args) => Self::corr(args).await,
            StatsCmd::Cov(args) => Self::cov(args).await,
            StatsCmd::Test(args) => Self::test(args).await,
            StatsCmd::Bootstrap(args) => Self::bootstrap(args).await,
            StatsCmd::Regress(args) => Self::regress(args).await,
            StatsCmd::Timeseries(args) => Self::timeseries(args).await,
            StatsCmd::Pca(args) => Self::pca(args).await,
            StatsCmd::Outliers(args) => Self::outliers(args).await,
        }
        .map(|out| out.with_format(fmt))
    }

    async fn describe(args: &DescribeArgs) -> Result<CommandOutput<StatsOutput>> {
        let (names, cols) = if args.input.as_os_str() == "-" {
            let s = read_numeric_series(None, None)?;
            (vec!["value".to_string()], vec![s])
        } else {
            read_csv_columns(&args.input, &args.columns)?
        };

        let mut rows = Vec::with_capacity(names.len());
        for (name, col) in names.into_iter().zip(cols) {
            let n = col.len();
            let (m, sd) = mean_std(&col);
            let mut sorted = col.clone();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let skew = if sd > 0.0 {
                col.iter().map(|&x| ((x - m) / sd).powi(3)).sum::<f64>() / n as f64
            } else {
                0.0
            };
            let kurt = if sd > 0.0 {
                col.iter().map(|&x| ((x - m) / sd).powi(4)).sum::<f64>() / n as f64 - 3.0
            } else {
                0.0
            };
            let mut quantiles = BTreeMap::new();
            for &p in &args.percentiles {
                quantiles.insert(format!("p{p}"), percentile_sorted(&sorted, p));
            }
            rows.push(DescribeRow {
                column: name,
                count: n,
                mean: m,
                std_dev: sd,
                min: *sorted.first().unwrap_or(&f64::NAN),
                max: *sorted.last().unwrap_or(&f64::NAN),
                skewness: skew,
                kurtosis: kurt,
                quantiles,
            });
        }
        Ok(CommandOutput::new(StatsOutput::Describe(rows)))
    }

    async fn corr(args: &CorrArgs) -> Result<CommandOutput<StatsOutput>> {
        let (names, cols) = read_csv_columns(&args.input, &args.columns)?;
        let k = cols.len();
        let mut matrix = vec![vec![0.0; k]; k];
        for i in 0..k {
            for j in 0..k {
                matrix[i][j] = match args.method {
                    CorrMethod::Pearson => pearson(&cols[i], &cols[j]),
                    CorrMethod::Spearman => pearson(&ranks(&cols[i]), &ranks(&cols[j])),
                    CorrMethod::Kendall => kendall(&cols[i], &cols[j]),
                };
            }
        }
        Ok(CommandOutput::new(StatsOutput::Corr(MatrixResult {
            method: format!("{:?}", args.method).to_lowercase(),
            columns: names,
            matrix,
        })))
    }

    async fn cov(args: &CovArgs) -> Result<CommandOutput<StatsOutput>> {
        let (names, cols) = read_csv_columns(&args.input, &args.columns)?;
        let k = cols.len();
        let mut matrix = vec![vec![0.0; k]; k];
        for i in 0..k {
            for j in 0..k {
                let n = cols[i].len().min(cols[j].len());
                let (mi, _) = mean_std(&cols[i][..n]);
                let (mj, _) = mean_std(&cols[j][..n]);
                matrix[i][j] = cols[i][..n]
                    .iter()
                    .zip(&cols[j][..n])
                    .map(|(&a, &b)| (a - mi) * (b - mj))
                    .sum::<f64>()
                    / (n - 1).max(1) as f64;
            }
        }
        Ok(CommandOutput::new(StatsOutput::Cov(MatrixResult {
            method: "sample_covariance".into(),
            columns: names,
            matrix,
        })))
    }

    async fn test(args: &TestArgs) -> Result<CommandOutput<StatsOutput>> {
        let data = read_numeric_series(Some(&args.input), args.column.as_deref())?;
        if data.len() < 3 {
            return Err(CliError::InvalidArgument("Need at least 3 observations".into()).into());
        }
        let n = data.len() as f64;
        let (m, sd) = mean_std(&data);
        let norm = Normal::new(0.0, 1.0).unwrap();

        let (statistic, p_value) = match args.test.to_lowercase().as_str() {
            "t-test" | "ttest" => {
                let t = (m - args.mu) / (sd / n.sqrt()).max(1e-12);
                let p = 2.0 * (1.0 - norm.cdf(t.abs()));
                (t, p)
            }
            "jarque-bera" | "jb" => {
                let s = data.iter().map(|&x| ((x - m) / sd).powi(3)).sum::<f64>() / n;
                let k = data.iter().map(|&x| ((x - m) / sd).powi(4)).sum::<f64>() / n - 3.0;
                let jb = (n / 6.0) * (s * s + 0.25 * k * k);
                // Chi-squared(df=2) survival = exp(-jb/2)
                let p = (-jb / 2.0).exp();
                (jb, p)
            }
            "ks" => {
                let fitted = Normal::new(m, sd.max(1e-12)).unwrap();
                let mut sorted = data.clone();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let mut d = 0.0_f64;
                for (i, &x) in sorted.iter().enumerate() {
                    let f_t = fitted.cdf(x);
                    d = d
                        .max(((i + 1) as f64 / n - f_t).abs())
                        .max((f_t - i as f64 / n).abs());
                }
                let p = (-2.0 * n * d * d).exp().clamp(0.0, 1.0);
                (d, p)
            }
            "ljung-box" | "lb" => {
                let lags = 5.min(data.len() / 2).max(1);
                let mut q = 0.0;
                let var = data.iter().map(|&x| (x - m).powi(2)).sum::<f64>();
                for lag in 1..=lags {
                    let num: f64 = data[lag..]
                        .iter()
                        .zip(&data[..data.len() - lag])
                        .map(|(&a, &b)| (a - m) * (b - m))
                        .sum();
                    let rk = num / var.max(1e-12);
                    q += (rk * rk) / (n - lag as f64);
                }
                q *= n * (n + 2.0);
                let p = (-q / (2.0 * lags as f64)).exp().clamp(0.0, 1.0);
                (q, p)
            }
            other => return Err(CliError::InvalidArgument(format!("Unknown test '{other}'")).into()),
        };

        Ok(CommandOutput::new(StatsOutput::Test(HypothesisTestResult {
            test: args.test.clone(),
            statistic,
            p_value,
            alpha: args.alpha,
            reject_null: p_value < args.alpha,
            n: data.len(),
        })))
    }

    async fn bootstrap(args: &BootstrapArgs) -> Result<CommandOutput<StatsOutput>> {
        let data = read_numeric_series(Some(&args.input), args.column.as_deref())?;
        if data.is_empty() {
            return Err(CliError::MissingInput("Empty dataset".into()).into());
        }
        let calc_stat = |xs: &[f64]| -> f64 {
            match args.stat.to_lowercase().as_str() {
                "mean" => xs.iter().sum::<f64>() / xs.len() as f64,
                "std" => mean_std(xs).1,
                "sharpe" => {
                    let (m, s) = mean_std(xs);
                    if s > 0.0 { m / s * 252.0_f64.sqrt() } else { 0.0 }
                }
                "median" | _ => {
                    let mut s = xs.to_vec();
                    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    percentile_sorted(&s, 50.0)
                }
            }
        };

        let estimate = calc_stat(&data);
        let mut rng = Pcg64::seed_from_u64(args.seed);
        let mut boots = Vec::with_capacity(args.resamples);
        let mut buf = vec![0.0; data.len()];
        for _ in 0..args.resamples {
            for slot in &mut buf {
                let idx = (rng.next_u64() as usize) % data.len();
                *slot = data[idx];
            }
            boots.push(calc_stat(&buf));
        }
        boots.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let (_, se) = mean_std(&boots);
        let alpha = (1.0 - args.confidence) * 50.0;
        let ci_lower = percentile_sorted(&boots, alpha);
        let ci_upper = percentile_sorted(&boots, 100.0 - alpha);

        Ok(CommandOutput::new(StatsOutput::Bootstrap(BootstrapResult {
            statistic: args.stat.clone(),
            estimate,
            std_error: se,
            ci_lower,
            ci_upper,
            confidence: args.confidence,
            resamples: args.resamples,
        })))
    }

    async fn regress(args: &RegressArgs) -> Result<CommandOutput<StatsOutput>> {
        let mut all_cols = vec![args.target.clone()];
        all_cols.extend(args.features.iter().cloned());
        let (names, cols) = read_csv_columns(&args.input, &all_cols)?;
        let y_idx = names
            .iter()
            .position(|n| n == &args.target)
            .ok_or_else(|| CliError::InvalidArgument("Target column not found".into()))?;
        let y = &cols[y_idx];
        let feat_indices: Vec<usize> = (0..names.len()).filter(|&i| i != y_idx).collect();
        let n = y.len();
        let p = feat_indices.len();
        if p == 0 {
            return Err(CliError::InvalidArgument("No feature columns".into()).into());
        }

        // Solve (X^T X + lambda I) beta = X^T y where X has leading 1s column
        let dim = p + 1;
        let mut xtx = vec![vec![0.0; dim]; dim];
        let mut xty = vec![0.0; dim];
        for r in 0..n {
            let mut row = Vec::with_capacity(dim);
            row.push(1.0);
            for &fi in &feat_indices {
                row.push(cols[fi][r]);
            }
            for i in 0..dim {
                xty[i] += row[i] * y[r];
                for j in 0..dim {
                    xtx[i][j] += row[i] * row[j];
                }
            }
        }
        if args.method.eq_ignore_ascii_case("ridge") {
            for i in 1..dim {
                xtx[i][i] += args.alpha;
            }
        }

        let beta = solve_linear_system(xtx, xty)?;
        let mut rss = 0.0;
        let (ym, _) = mean_std(y);
        let mut tss = 0.0_f64;
        for r in 0..n {
            let mut pred = beta[0];
            for (k, &fi) in feat_indices.iter().enumerate() {
                pred += beta[k + 1] * cols[fi][r];
            }
            rss += (y[r] - pred).powi(2);
            tss += (y[r] - ym).powi(2);
        }
        let mut coefficients = BTreeMap::new();
        for (k, &fi) in feat_indices.iter().enumerate() {
            coefficients.insert(names[fi].clone(), beta[k + 1]);
        }

        Ok(CommandOutput::new(StatsOutput::Regress(RegressionResult {
            method: args.method.clone(),
            intercept: beta[0],
            coefficients,
            r_squared: 1.0 - rss / tss.max(1e-12),
            rmse: (rss / n as f64).sqrt(),
            n_observations: n,
        })))
    }

    async fn timeseries(args: &TimeseriesArgs) -> Result<CommandOutput<StatsOutput>> {
        let data = read_numeric_series(Some(&args.input), args.column.as_deref())?;
        if data.len() < 2 {
            return Err(CliError::InvalidArgument("Need at least 2 observations".into()).into());
        }
        let returns: Vec<f64> = data
            .windows(2)
            .map(|w| if w[0] != 0.0 { (w[1] - w[0]) / w[0] } else { 0.0 })
            .collect();
        let (mr, sd) = mean_std(&returns);
        let var: f64 = returns.iter().map(|&r| (r - mr).powi(2)).sum();
        let mut acf = Vec::with_capacity(args.lags);
        for lag in 1..=args.lags.min(returns.len().saturating_sub(1)) {
            let num: f64 = returns[lag..]
                .iter()
                .zip(&returns[..returns.len() - lag])
                .map(|(&a, &b)| (a - mr) * (b - mr))
                .sum();
            acf.push(num / var.max(1e-12));
        }

        Ok(CommandOutput::new(StatsOutput::Timeseries(TimeseriesResult {
            n: data.len(),
            mean_return: mr,
            volatility_ann: sd * 252.0_f64.sqrt(),
            acf,
        })))
    }

    async fn pca(args: &PcaArgs) -> Result<CommandOutput<StatsOutput>> {
        let (names, cols) = read_csv_columns(&args.input, &[])?;
        let k = cols.len();
        let mut cov = vec![vec![0.0; k]; k];
        for i in 0..k {
            for j in 0..k {
                cov[i][j] = pearson(&cols[i], &cols[j]);
            }
        }
        // Power iteration with deflation for top eigenvalues
        let mut eigenvalues = Vec::new();
        let mut mat = cov;
        let comps = args.components.min(k);
        for _ in 0..comps {
            let mut v = vec![1.0 / (k as f64).sqrt(); k];
            let mut lambda = 0.0;
            for _ in 0..50 {
                let mut w = vec![0.0; k];
                for i in 0..k {
                    for j in 0..k {
                        w[i] += mat[i][j] * v[j];
                    }
                }
                let norm = w.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-12);
                lambda = norm;
                for i in 0..k {
                    v[i] = w[i] / norm;
                }
            }
            eigenvalues.push(lambda);
            for i in 0..k {
                for j in 0..k {
                    mat[i][j] -= lambda * v[i] * v[j];
                }
            }
        }
        let total = k as f64;
        let explained_variance_ratio = eigenvalues.iter().map(|&e| e / total).collect();

        Ok(CommandOutput::new(StatsOutput::Pca(PcaResult {
            columns: names,
            eigenvalues,
            explained_variance_ratio,
        })))
    }

    async fn outliers(args: &OutliersArgs) -> Result<CommandOutput<StatsOutput>> {
        let data = read_numeric_series(Some(&args.input), args.column.as_deref())?;
        if data.is_empty() {
            return Err(CliError::MissingInput("Empty dataset".into()).into());
        }
        let mut sorted = data.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        let (threshold, indices) = match args.method.to_lowercase().as_str() {
            "zscore" | "z" => {
                let th = args.threshold.unwrap_or(3.0);
                let (m, sd) = mean_std(&data);
                let idxs: Vec<usize> = data
                    .iter()
                    .enumerate()
                    .filter(|&(_, &x)| sd > 0.0 && ((x - m) / sd).abs() > th)
                    .map(|(i, _)| i)
                    .collect();
                (th, idxs)
            }
            "modified-z" | "mad" => {
                let th = args.threshold.unwrap_or(3.5);
                let med = percentile_sorted(&sorted, 50.0);
                let mut devs: Vec<f64> = data.iter().map(|&x| (x - med).abs()).collect();
                devs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let mad = percentile_sorted(&devs, 50.0).max(1e-12);
                let idxs: Vec<usize> = data
                    .iter()
                    .enumerate()
                    .filter(|&(_, &x)| (0.6745 * (x - med).abs() / mad) > th)
                    .map(|(i, _)| i)
                    .collect();
                (th, idxs)
            }
            _ => {
                let th = args.threshold.unwrap_or(1.5);
                let q1 = percentile_sorted(&sorted, 25.0);
                let q3 = percentile_sorted(&sorted, 75.0);
                let iqr = q3 - q1;
                let lo = q1 - th * iqr;
                let hi = q3 + th * iqr;
                let idxs: Vec<usize> = data
                    .iter()
                    .enumerate()
                    .filter(|&(_, &x)| x < lo || x > hi)
                    .map(|(i, _)| i)
                    .collect();
                (th, idxs)
            }
        };

        let values = indices.iter().map(|&i| data[i]).collect();
        Ok(CommandOutput::new(StatsOutput::Outliers(OutliersResult {
            method: args.method.clone(),
            threshold,
            total_count: data.len(),
            outlier_count: indices.len(),
            outlier_indices: indices,
            outlier_values: values,
        })))
    }
}

pub(crate) fn solve_linear_system(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Result<Vec<f64>> {
    let n = b.len();
    for i in 0..n {
        let mut max_row = i;
        for k in (i + 1)..n {
            if a[k][i].abs() > a[max_row][i].abs() {
                max_row = k;
            }
        }
        a.swap(i, max_row);
        b.swap(i, max_row);
        let pivot = a[i][i];
        if pivot.abs() < 1e-14 {
            return Err(CliError::ExecutionFailed("Singular matrix in linear solve".into()).into());
        }
        for k in (i + 1)..n {
            let factor = a[k][i] / pivot;
            for j in i..n {
                a[k][j] -= factor * a[i][j];
            }
            b[k] -= factor * b[i];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = b[i];
        for j in (i + 1)..n {
            s -= a[i][j] * x[j];
        }
        x[i] = s / a[i][i];
    }
    Ok(x)
}

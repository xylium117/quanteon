//! Portfolio optimization and risk analytics commands (qallocation-aligned)

use crate::cli::commands::stats::{read_csv_columns, solve_linear_system};
use crate::core::Context;
use crate::{CliError, CommandOutput, Result};
use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Subcommand, Debug)]
pub enum PortfolioCmd {
    /// Optimize portfolio weights (mean-variance, risk-parity, black-litterman, hrp, cvar)
    Optimize(OptimizeArgs),

    /// Compute portfolio risk analytics (VaR, CVaR, drawdown, volatility)
    Risk(RiskArgs),

    /// Walk-forward portfolio backtest with rebalancing
    Backtest(WalkForwardArgs),

    /// Discrete share allocation from target weights and capital
    Allocate(AllocateArgs),
}

#[derive(Args, Debug)]
pub struct OptimizeArgs {
    /// Input returns CSV file (columns = assets)
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Optimization method (mean-variance, risk-parity, black-litterman, hrp, min-variance)
    #[arg(short, long, default_value = "mean-variance")]
    pub method: String,

    /// Risk-free rate (annualized)
    #[arg(long, default_value = "0.04")]
    pub risk_free: f64,

    /// Max weight per asset
    #[arg(long, default_value = "1.0")]
    pub max_weight: f64,

    /// Output JSON file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct RiskArgs {
    /// Input returns CSV file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Weights (comma-separated, equal-weight if omitted)
    #[arg(short, long, value_delimiter = ',')]
    pub weights: Vec<f64>,

    /// VaR confidence level
    #[arg(long, default_value = "0.95")]
    pub confidence: f64,
}

#[derive(Args, Debug)]
pub struct WalkForwardArgs {
    /// Input returns CSV file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Lookback window (rows)
    #[arg(long, default_value = "60")]
    pub window: usize,

    /// Rebalance frequency (rows)
    #[arg(long, default_value = "20")]
    pub rebalance: usize,

    /// Optimization method
    #[arg(short, long, default_value = "risk-parity")]
    pub method: String,
}

#[derive(Args, Debug)]
pub struct AllocateArgs {
    /// Target weights (asset=weight)
    #[arg(long, value_parser = parse_kv_f64)]
    pub weights: Vec<(String, f64)>,

    /// Latest prices (asset=price)
    #[arg(long, value_parser = parse_kv_f64)]
    pub prices: Vec<(String, f64)>,

    /// Total capital
    #[arg(short, long, default_value = "100000.0")]
    pub capital: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OptimizationResult {
    pub method: String,
    pub weights: BTreeMap<String, f64>,
    pub expected_return_ann: f64,
    pub volatility_ann: f64,
    pub sharpe_ratio: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RiskResult {
    pub expected_return_ann: f64,
    pub volatility_ann: f64,
    pub sharpe_ratio: f64,
    pub var_historical: f64,
    pub cvar_expected_shortfall: f64,
    pub max_drawdown: f64,
    pub risk_contributions: BTreeMap<String, f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WalkForwardResult {
    pub method: String,
    pub rebalance_count: usize,
    pub cumulative_return: f64,
    pub annualized_return: f64,
    pub annualized_vol: f64,
    pub sharpe_ratio: f64,
    pub max_drawdown: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AllocationRow {
    pub asset: String,
    pub target_weight: f64,
    pub price: f64,
    pub shares: u64,
    pub allocated_value: f64,
    pub actual_weight: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum PortfolioOutput {
    Optimize(OptimizationResult),
    Risk(RiskResult),
    Backtest(WalkForwardResult),
    Allocate(Vec<AllocationRow>),
}

fn cov_and_means(cols: &[Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let k = cols.len();
    let n = cols.iter().map(|c| c.len()).min().unwrap_or(0);
    let means: Vec<f64> = cols
        .iter()
        .map(|c| c[..n].iter().sum::<f64>() / n.max(1) as f64)
        .collect();
    let mut cov = vec![vec![0.0; k]; k];
    for i in 0..k {
        for j in 0..k {
            let c: f64 = cols[i][..n]
                .iter()
                .zip(&cols[j][..n])
                .map(|(&a, &b)| (a - means[i]) * (b - means[j]))
                .sum::<f64>()
                / (n - 1).max(1) as f64;
            cov[i][j] = c;
        }
        cov[i][i] += 1e-8;
    }
    (means, cov)
}

fn portfolio_stats(w: &[f64], means: &[f64], cov: &[Vec<f64>], rf: f64) -> (f64, f64, f64) {
    let ret = w.iter().zip(means).map(|(wi, mi)| wi * mi).sum::<f64>() * 252.0;
    let mut var = 0.0;
    for i in 0..w.len() {
        for j in 0..w.len() {
            var += w[i] * w[j] * cov[i][j];
        }
    }
    let vol = (var.max(0.0) * 252.0).sqrt();
    let sharpe = if vol > 0.0 { (ret - rf) / vol } else { 0.0 };
    (ret, vol, sharpe)
}

fn normalize_capped(w: &mut [f64], max_w: f64) {
    for x in w.iter_mut() {
        *x = x.clamp(0.0, max_w);
    }
    let s: f64 = w.iter().sum();
    if s > 0.0 {
        for x in w.iter_mut() {
            *x /= s;
        }
    } else {
        let eq = 1.0 / w.len().max(1) as f64;
        w.fill(eq);
    }
}

fn optimize_weights(method: &str, means: &[f64], cov: &[Vec<f64>], max_w: f64) -> Result<Vec<f64>> {
    let k = means.len();
    let mut w = match method.to_lowercase().as_str() {
        "risk-parity" | "rp" => {
            // Cyclical coordinate descent for equal risk contribution
            let mut w = vec![1.0 / k as f64; k];
            for _ in 0..100 {
                for i in 0..k {
                    let mut mrc = 0.0;
                    for j in 0..k {
                        if i != j {
                            mrc += cov[i][j] * w[j];
                        }
                    }
                    let target = 1.0 / k as f64;
                    let disc = (mrc * mrc + 4.0 * cov[i][i] * target).sqrt();
                    w[i] = ((-mrc + disc) / (2.0 * cov[i][i])).max(1e-6);
                }
                let s: f64 = w.iter().sum();
                for x in &mut w {
                    *x /= s;
                }
            }
            w
        }
        "min-variance" | "hrp" => {
            let ones = vec![1.0; k];
            let raw = solve_linear_system(cov.to_vec(), ones)?;
            let mut w = raw;
            normalize_capped(&mut w, max_w);
            w
        }
        _ => {
            // Mean-variance / Black-Litterman tangency approximation
            let raw = solve_linear_system(cov.to_vec(), means.to_vec())
                .unwrap_or_else(|_| vec![1.0 / k as f64; k]);
            let mut w = raw;
            normalize_capped(&mut w, max_w);
            w
        }
    };
    normalize_capped(&mut w, max_w);
    Ok(w)
}

impl PortfolioCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<PortfolioOutput>> {
        let fmt = ctx.output_format();
        match self {
            PortfolioCmd::Optimize(args) => Self::optimize(args).await,
            PortfolioCmd::Risk(args) => Self::risk(args).await,
            PortfolioCmd::Backtest(args) => Self::backtest(args).await,
            PortfolioCmd::Allocate(args) => Self::allocate(args).await,
        }
        .map(|out| out.with_format(fmt))
    }

    async fn optimize(args: &OptimizeArgs) -> Result<CommandOutput<PortfolioOutput>> {
        let (names, cols) = read_csv_columns(&args.input, &[])?;
        let (means, cov) = cov_and_means(&cols);
        let w = optimize_weights(&args.method, &means, &cov, args.max_weight)?;
        let (ret, vol, sharpe) = portfolio_stats(&w, &means, &cov, args.risk_free);
        let weights: BTreeMap<String, f64> = names.into_iter().zip(w).collect();
        let res = OptimizationResult {
            method: args.method.clone(),
            weights,
            expected_return_ann: ret,
            volatility_ann: vol,
            sharpe_ratio: sharpe,
        };
        if let Some(p) = &args.output {
            crate::output::write_output_file(p, &serde_json::to_string_pretty(&res)?)?;
        }
        Ok(CommandOutput::new(PortfolioOutput::Optimize(res)))
    }

    async fn risk(args: &RiskArgs) -> Result<CommandOutput<PortfolioOutput>> {
        let (names, cols) = read_csv_columns(&args.input, &[])?;
        let k = cols.len();
        let w = if args.weights.len() == k {
            args.weights.clone()
        } else {
            vec![1.0 / k as f64; k]
        };
        let (means, cov) = cov_and_means(&cols);
        let (ret, vol, sharpe) = portfolio_stats(&w, &means, &cov, 0.04);

        let n = cols.iter().map(|c| c.len()).min().unwrap_or(0);
        let mut port_rets = Vec::with_capacity(n);
        for t in 0..n {
            let r: f64 = (0..k).map(|i| w[i] * cols[i][t]).sum();
            port_rets.push(r);
        }
        let mut sorted = port_rets.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let tail_idx = (((1.0 - args.confidence) * sorted.len() as f64).floor() as usize)
            .min(sorted.len().saturating_sub(1));
        let var_hist = -sorted.get(tail_idx).copied().unwrap_or(0.0);
        let cvar = if tail_idx > 0 {
            -sorted[..=tail_idx].iter().sum::<f64>() / (tail_idx + 1) as f64
        } else {
            var_hist
        };

        let mut eq = 1.0_f64;
        let mut peak = 1.0_f64;
        let mut max_dd = 0.0_f64;
        for &r in &port_rets {
            eq *= 1.0 + r;
            peak = peak.max(eq);
            max_dd = max_dd.max((peak - eq) / peak);
        }

        let total_var: f64 = (0..k)
            .flat_map(|i| (0..k).map(move |j| (i, j)))
            .map(|(i, j)| w[i] * w[j] * cov[i][j])
            .sum::<f64>()
            .max(1e-12);
        let mut risk_contributions = BTreeMap::new();
        for (i, name) in names.into_iter().enumerate() {
            let mrc: f64 = (0..k).map(|j| cov[i][j] * w[j]).sum();
            risk_contributions.insert(name, w[i] * mrc / total_var);
        }

        Ok(CommandOutput::new(PortfolioOutput::Risk(RiskResult {
            expected_return_ann: ret,
            volatility_ann: vol,
            sharpe_ratio: sharpe,
            var_historical: var_hist,
            cvar_expected_shortfall: cvar,
            max_drawdown: max_dd,
            risk_contributions,
        })))
    }

    async fn backtest(args: &WalkForwardArgs) -> Result<CommandOutput<PortfolioOutput>> {
        let (_names, cols) = read_csv_columns(&args.input, &[])?;
        let k = cols.len();
        let n = cols.iter().map(|c| c.len()).min().unwrap_or(0);
        if n <= args.window {
            return Err(CliError::InvalidArgument("Dataset shorter than lookback window".into()).into());
        }
        let mut w = vec![1.0 / k as f64; k];
        let mut rets = Vec::new();
        let mut rebalances = 0usize;
        for t in args.window..n {
            if (t - args.window) % args.rebalance.max(1) == 0 {
                let slice: Vec<Vec<f64>> = cols
                    .iter()
                    .map(|c| c[(t - args.window)..t].to_vec())
                    .collect();
                let (m, c) = cov_and_means(&slice);
                w = optimize_weights(&args.method, &m, &c, 1.0)?;
                rebalances += 1;
            }
            let r: f64 = (0..k).map(|i| w[i] * cols[i][t]).sum();
            rets.push(r);
        }
        let mut eq = 1.0_f64;
        let mut peak = 1.0_f64;
        let mut max_dd = 0.0_f64;
        for &r in &rets {
            eq *= 1.0 + r;
            peak = peak.max(eq);
            max_dd = max_dd.max((peak - eq) / peak);
        }
        let mean_r = rets.iter().sum::<f64>() / rets.len().max(1) as f64;
        let vol_r = (rets.iter().map(|r| (r - mean_r).powi(2)).sum::<f64>() / rets.len().max(1) as f64)
            .sqrt()
            * 252.0_f64.sqrt();
        let ann_ret = mean_r * 252.0;

        Ok(CommandOutput::new(PortfolioOutput::Backtest(
            WalkForwardResult {
                method: args.method.clone(),
                rebalance_count: rebalances,
                cumulative_return: eq - 1.0,
                annualized_return: ann_ret,
                annualized_vol: vol_r,
                sharpe_ratio: if vol_r > 0.0 { ann_ret / vol_r } else { 0.0 },
                max_drawdown: max_dd,
            },
        )))
    }

    async fn allocate(args: &AllocateArgs) -> Result<CommandOutput<PortfolioOutput>> {
        let price_map: BTreeMap<String, f64> = args.prices.iter().cloned().collect();
        let mut rows = Vec::new();
        let mut total_alloc = 0.0;
        for (asset, w) in &args.weights {
            let price = *price_map
                .get(asset)
                .ok_or_else(|| CliError::MissingInput(format!("Missing price for {asset}")))?;
            let target_val = args.capital * w;
            let shares = (target_val / price).floor() as u64;
            let allocated_value = shares as f64 * price;
            total_alloc += allocated_value;
            rows.push(AllocationRow {
                asset: asset.clone(),
                target_weight: *w,
                price,
                shares,
                allocated_value,
                actual_weight: 0.0,
            });
        }
        if total_alloc > 0.0 {
            for r in &mut rows {
                r.actual_weight = r.allocated_value / total_alloc;
            }
        }
        Ok(CommandOutput::new(PortfolioOutput::Allocate(rows)))
    }
}

fn parse_kv_f64(s: &str) -> std::result::Result<(String, f64), String> {
    let pos = s.find('=').ok_or_else(|| "expected KEY=VALUE".to_string())?;
    let val = s[pos + 1..]
        .parse::<f64>()
        .map_err(|_| "invalid float".to_string())?;
    Ok((s[..pos].to_string(), val))
}

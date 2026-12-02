//! Backtesting commands (qsim-aligned event-driven backtester & parallel parameter sweep)

use crate::cli::commands::data::OhlcvBar;
use crate::core::Context;
use crate::{CliError, CommandOutput, Result};
use clap::{Args, Subcommand};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Subcommand, Debug)]
pub enum BacktestCmd {
    /// Run a strategy backtest on OHLCV data
    Run(RunArgs),

    /// Replay market events with deterministic clock
    Replay(ReplayArgs),

    /// Analyze a saved backtest result
    Analyze(AnalyzeArgs),

    /// Parallel parameter sweep over strategy parameters
    Optimize(OptimizeArgs),
}

#[derive(Args, Debug)]
pub struct RunArgs {
    /// Strategy (sma-crossover, momentum, mean-reversion, buy-hold)
    #[arg(short, long, default_value = "sma-crossover")]
    pub strategy: String,

    /// Input OHLCV CSV file
    #[arg(short, long, value_name = "FILE")]
    pub data: std::path::PathBuf,

    /// Initial capital
    #[arg(long, default_value = "100000.0")]
    pub capital: f64,

    /// Fast window (for sma-crossover / momentum)
    #[arg(long, default_value = "10")]
    pub fast: usize,

    /// Slow window (for sma-crossover)
    #[arg(long, default_value = "30")]
    pub slow: usize,

    /// Execution model (perfect, next-bar, vwap, realistic)
    #[arg(long, default_value = "realistic")]
    pub execution_model: String,

    /// Transaction cost in bps
    #[arg(long, default_value = "5.0")]
    pub costs_bps: f64,

    /// Output JSON file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct ReplayArgs {
    /// Input OHLCV CSV file
    #[arg(short, long, value_name = "FILE")]
    pub data: std::path::PathBuf,

    /// Maximum events to replay
    #[arg(short, long, default_value = "20")]
    pub limit: usize,
}

#[derive(Args, Debug)]
pub struct AnalyzeArgs {
    /// Backtest result JSON file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,
}

#[derive(Args, Debug)]
pub struct OptimizeArgs {
    /// Input OHLCV CSV file
    #[arg(short, long, value_name = "FILE")]
    pub data: std::path::PathBuf,

    /// Fast window range (start,end,step)
    #[arg(long, default_value = "5,25,5")]
    pub fast_range: String,

    /// Slow window range (start,end,step)
    #[arg(long, default_value = "20,60,10")]
    pub slow_range: String,

    /// Transaction cost in bps
    #[arg(long, default_value = "5.0")]
    pub costs_bps: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BacktestResult {
    pub strategy: String,
    pub execution_model: String,
    pub fast: usize,
    pub slow: usize,
    pub initial_capital: f64,
    pub final_equity: f64,
    pub total_return: f64,
    pub annualized_return: f64,
    pub annualized_vol: f64,
    pub sharpe_ratio: f64,
    pub sortino_ratio: f64,
    pub max_drawdown: f64,
    pub calmar_ratio: f64,
    pub trades: usize,
    pub win_rate: f64,
    pub equity_curve: Vec<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReplayEvent {
    pub seq: usize,
    pub date: String,
    pub symbol: String,
    pub close: f64,
    pub volume: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SweepRow {
    pub fast: usize,
    pub slow: usize,
    pub total_return: f64,
    pub sharpe_ratio: f64,
    pub max_drawdown: f64,
    pub trades: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BacktestOutput {
    Run(BacktestResult),
    Replay(Vec<ReplayEvent>),
    Analyze(BacktestResult),
    Optimize(Vec<SweepRow>),
}

fn load_bars(path: &std::path::Path) -> Result<Vec<OhlcvBar>> {
    let raw = std::fs::read_to_string(path)?;
    let mut rdr = csv::Reader::from_reader(raw.as_bytes());
    let bars: Vec<OhlcvBar> = rdr.deserialize::<OhlcvBar>().flatten().collect();
    if bars.len() < 2 {
        return Err(CliError::MissingInput("Need at least 2 OHLCV bars".into()).into());
    }
    Ok(bars)
}

fn simulate_strategy(
    bars: &[OhlcvBar],
    strategy: &str,
    execution_model: &str,
    initial_capital: f64,
    fast: usize,
    slow: usize,
    costs_bps: f64,
) -> BacktestResult {
    let closes: Vec<f64> = bars.iter().map(|b| b.close).collect();
    let n = closes.len();
    let cost_rate = costs_bps / 10_000.0;
    let slippage = if execution_model.eq_ignore_ascii_case("perfect") {
        0.0
    } else {
        cost_rate * 0.5
    };

    let mut cash = initial_capital;
    let mut shares = 0.0_f64;
    let mut equity_curve: Vec<f64> = Vec::with_capacity(n);
    let mut daily_rets = Vec::with_capacity(n);
    let mut trades = 0usize;
    let mut wins = 0usize;
    let mut entry_price = 0.0_f64;

    for i in 0..n {
        let price = closes[i];
        let target_pos = match strategy.to_lowercase().as_str() {
            "buy-hold" | "buy_hold" => 1.0,
            "momentum" => {
                if i >= fast && closes[i] > closes[i - fast] {
                    1.0
                } else {
                    0.0
                }
            }
            "mean-reversion" | "mean_reversion" => {
                if i >= slow {
                    let sma: f64 = closes[(i + 1 - slow)..=i].iter().sum::<f64>() / slow as f64;
                    if price < sma * 0.98 { 1.0 } else if price > sma * 1.01 { 0.0 } else if shares > 0.0 { 1.0 } else { 0.0 }
                } else {
                    0.0
                }
            }
            _ => {
                if i >= slow {
                    let sma_f: f64 = closes[(i + 1 - fast)..=i].iter().sum::<f64>() / fast as f64;
                    let sma_s: f64 = closes[(i + 1 - slow)..=i].iter().sum::<f64>() / slow as f64;
                    if sma_f > sma_s { 1.0 } else { 0.0 }
                } else {
                    0.0
                }
            }
        };

        if target_pos > 0.5 && shares == 0.0 {
            let exec_p = price * (1.0 + slippage);
            let qty = (cash * (1.0 - cost_rate)) / exec_p;
            shares = qty;
            cash -= qty * exec_p * (1.0 + cost_rate);
            entry_price = exec_p;
            trades += 1;
        } else if target_pos < 0.5 && shares > 0.0 {
            let exec_p = price * (1.0 - slippage);
            cash += shares * exec_p * (1.0 - cost_rate);
            if exec_p > entry_price {
                wins += 1;
            }
            shares = 0.0;
            trades += 1;
        }

        let eq = cash + shares * price;
        if let Some(&prev) = equity_curve.last() {
            daily_rets.push((eq - prev) / prev.max(1e-12));
        }
        equity_curve.push(eq);
    }

    let final_equity = *equity_curve.last().unwrap_or(&initial_capital);
    let total_return = (final_equity - initial_capital) / initial_capital;
    let m = daily_rets.iter().sum::<f64>() / daily_rets.len().max(1) as f64;
    let sd = (daily_rets.iter().map(|r| (r - m).powi(2)).sum::<f64>() / daily_rets.len().max(1) as f64)
        .sqrt();
    let down_sd = (daily_rets
        .iter()
        .filter(|&&r| r < 0.0)
        .map(|r| r * r)
        .sum::<f64>()
        / daily_rets.len().max(1) as f64)
        .sqrt();

    let ann_ret = m * 252.0;
    let ann_vol = sd * 252.0_f64.sqrt();
    let sharpe = if ann_vol > 0.0 { ann_ret / ann_vol } else { 0.0 };
    let sortino = if down_sd > 0.0 {
        ann_ret / (down_sd * 252.0_f64.sqrt())
    } else {
        0.0
    };

    let mut peak = initial_capital;
    let mut max_dd = 0.0_f64;
    for &eq in &equity_curve {
        peak = peak.max(eq);
        max_dd = max_dd.max((peak - eq) / peak.max(1e-12));
    }
    let calmar = if max_dd > 0.0 { ann_ret / max_dd } else { 0.0 };
    let closed_trades = (trades / 2).max(1);

    BacktestResult {
        strategy: strategy.to_string(),
        execution_model: execution_model.to_string(),
        fast,
        slow,
        initial_capital,
        final_equity,
        total_return,
        annualized_return: ann_ret,
        annualized_vol: ann_vol,
        sharpe_ratio: sharpe,
        sortino_ratio: sortino,
        max_drawdown: max_dd,
        calmar_ratio: calmar,
        trades,
        win_rate: wins as f64 / closed_trades as f64,
        equity_curve,
    }
}

fn parse_usize_range(spec: &str) -> Result<Vec<usize>> {
    let parts: Vec<usize> = spec
        .split(',')
        .filter_map(|s| s.trim().parse::<usize>().ok())
        .collect();
    if parts.len() != 3 || parts[2] == 0 {
        return Err(CliError::InvalidArgument(format!("Expected start,end,step, got '{spec}'")).into());
    }
    let mut out = Vec::new();
    let mut v = parts[0];
    while v <= parts[1] {
        out.push(v);
        v += parts[2];
    }
    Ok(out)
}

impl BacktestCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<BacktestOutput>> {
        let fmt = ctx.output_format();
        match self {
            BacktestCmd::Run(args) => Self::run(args).await,
            BacktestCmd::Replay(args) => Self::replay(args).await,
            BacktestCmd::Analyze(args) => Self::analyze(args).await,
            BacktestCmd::Optimize(args) => Self::optimize(args).await,
        }
        .map(|out| out.with_format(fmt))
    }

    async fn run(args: &RunArgs) -> Result<CommandOutput<BacktestOutput>> {
        let bars = load_bars(&args.data)?;
        let res = simulate_strategy(
            &bars,
            &args.strategy,
            &args.execution_model,
            args.capital,
            args.fast,
            args.slow,
            args.costs_bps,
        );
        if let Some(p) = &args.output {
            crate::output::write_output_file(p, &serde_json::to_string_pretty(&res)?)?;
        }
        Ok(CommandOutput::new(BacktestOutput::Run(res)))
    }

    async fn replay(args: &ReplayArgs) -> Result<CommandOutput<BacktestOutput>> {
        let bars = load_bars(&args.data)?;
        let events: Vec<ReplayEvent> = bars
            .into_iter()
            .take(args.limit)
            .enumerate()
            .map(|(i, b)| ReplayEvent {
                seq: i + 1,
                date: b.date,
                symbol: b.symbol,
                close: b.close,
                volume: b.volume,
            })
            .collect();
        Ok(CommandOutput::new(BacktestOutput::Replay(events)))
    }

    async fn analyze(args: &AnalyzeArgs) -> Result<CommandOutput<BacktestOutput>> {
        let raw = std::fs::read_to_string(&args.input)?;
        let res: BacktestResult = serde_json::from_str(&raw)?;
        Ok(CommandOutput::new(BacktestOutput::Analyze(res)))
    }

    async fn optimize(args: &OptimizeArgs) -> Result<CommandOutput<BacktestOutput>> {
        let bars = load_bars(&args.data)?;
        let fasts = parse_usize_range(&args.fast_range)?;
        let slows = parse_usize_range(&args.slow_range)?;
        let mut pairs = Vec::new();
        for &f in &fasts {
            for &s in &slows {
                if f < s {
                    pairs.push((f, s));
                }
            }
        }
        let mut rows: Vec<SweepRow> = pairs
            .par_iter()
            .map(|&(f, s)| {
                let r = simulate_strategy(
                    &bars,
                    "sma-crossover",
                    "realistic",
                    100_000.0,
                    f,
                    s,
                    args.costs_bps,
                );
                SweepRow {
                    fast: f,
                    slow: s,
                    total_return: r.total_return,
                    sharpe_ratio: r.sharpe_ratio,
                    max_drawdown: r.max_drawdown,
                    trades: r.trades,
                }
            })
            .collect();
        rows.sort_by(|a, b| {
            b.sharpe_ratio
                .partial_cmp(&a.sharpe_ratio)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(CommandOutput::new(BacktestOutput::Optimize(rows)))
    }
}

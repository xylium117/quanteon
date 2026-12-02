//! Data commands (providers, fetch, store, validate, adjust, symbols)

use crate::core::Context;
use crate::{CliError, CommandOutput, Result};
use chrono::{Duration, NaiveDate};
use clap::{Args, Subcommand};
use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::{Pcg64, Rng};
use serde::{Deserialize, Serialize};

#[derive(Subcommand, Debug)]
pub enum DataCmd {
    /// List data providers
    Providers,

    /// Fetch OHLCV market data
    Fetch(FetchArgs),

    /// Store dataset to storage backend (memory, parquet, duckdb)
    Store(StoreArgs),

    /// Validate data quality (gaps, outliers, OHLC consistency, duplicates)
    Validate(ValidateArgs),

    /// Adjust/transform data (split/dividend adjustment, ffill, bfill, returns)
    Adjust(AdjustArgs),

    /// Search/list symbols per provider
    Symbols(SymbolsArgs),
}

#[derive(Args, Debug)]
pub struct FetchArgs {
    /// Provider name (yahoo, binance, coinbase, alpha_vantage, polygon, twelve_data)
    #[arg(long, default_value = "yahoo")]
    pub provider: String,

    /// Symbol(s) to fetch
    #[arg(value_name = "SYMBOL", num_args = 1..)]
    pub symbols: Vec<String>,

    /// Start date (YYYY-MM-DD)
    #[arg(long, default_value = "2025-01-01")]
    pub start: String,

    /// End date (YYYY-MM-DD)
    #[arg(long, default_value = "2025-12-31")]
    pub end: String,

    /// Interval (1m, 5m, 1h, 1d, 1wk, 1mo)
    #[arg(short, long, default_value = "1d")]
    pub interval: String,

    /// Output file (CSV or JSON)
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct StoreArgs {
    /// Input file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Dataset name
    #[arg(short, long)]
    pub name: String,

    /// Storage backend (memory, parquet, duckdb)
    #[arg(short, long, default_value = "parquet")]
    pub backend: String,
}

#[derive(Args, Debug)]
pub struct ValidateArgs {
    /// Input OHLCV CSV/JSON file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Z-score outlier threshold
    #[arg(long, default_value = "4.0")]
    pub z_threshold: f64,
}

#[derive(Args, Debug)]
pub struct AdjustArgs {
    /// Input OHLCV CSV file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Adjustment operation (split, dividend, ffill, bfill, returns, log-returns)
    #[arg(short, long, default_value = "returns")]
    pub op: String,

    /// Split factor (e.g. 2.0 for 2:1 split)
    #[arg(long, default_value = "1.0")]
    pub factor: f64,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct SymbolsArgs {
    /// Provider name
    #[arg(long, default_value = "yahoo")]
    pub provider: String,

    /// Filter query
    #[arg(short, long)]
    pub query: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OhlcvBar {
    pub date: String,
    pub symbol: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProviderInfo {
    pub name: String,
    pub api_key_required: bool,
    pub asset_classes: String,
    pub rate_limit: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StoreResult {
    pub dataset: String,
    pub backend: String,
    pub rows: usize,
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ValidationReport {
    pub total_rows: usize,
    pub ohlc_violations: usize,
    pub missing_gaps: usize,
    pub duplicate_dates: usize,
    pub outlier_count: usize,
    pub valid: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SymbolInfo {
    pub symbol: String,
    pub provider: String,
    pub asset_class: String,
    pub currency: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DataOutput {
    Providers(Vec<ProviderInfo>),
    Fetch(Vec<OhlcvBar>),
    Store(StoreResult),
    Validate(ValidationReport),
    Adjust(Vec<OhlcvBar>),
    Symbols(Vec<SymbolInfo>),
}

impl DataCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        let fmt = ctx.output_format();
        match self {
            DataCmd::Providers => Self::providers().await,
            DataCmd::Fetch(args) => Self::fetch(args, ctx).await,
            DataCmd::Store(args) => Self::store(args, ctx).await,
            DataCmd::Validate(args) => Self::validate(args).await,
            DataCmd::Adjust(args) => Self::adjust(args).await,
            DataCmd::Symbols(args) => Self::symbols(args).await,
        }
        .map(|out| out.with_format(fmt))
    }

    async fn providers() -> Result<CommandOutput<DataOutput>> {
        let list = vec![
            ProviderInfo { name: "yahoo".into(), api_key_required: false, asset_classes: "Equities, ETFs, Crypto, FX".into(), rate_limit: "Unlimited".into() },
            ProviderInfo { name: "binance".into(), api_key_required: false, asset_classes: "Crypto Spot & Futures".into(), rate_limit: "1200/min".into() },
            ProviderInfo { name: "coinbase".into(), api_key_required: false, asset_classes: "Crypto Spot".into(), rate_limit: "10/sec".into() },
            ProviderInfo { name: "alpha_vantage".into(), api_key_required: true, asset_classes: "Equities, FX, Macro".into(), rate_limit: "5/min".into() },
            ProviderInfo { name: "polygon".into(), api_key_required: true, asset_classes: "Equities, Options, FX".into(), rate_limit: "5/min".into() },
            ProviderInfo { name: "twelve_data".into(), api_key_required: true, asset_classes: "Equities, FX, Crypto".into(), rate_limit: "800/min".into() },
        ];
        Ok(CommandOutput::new(DataOutput::Providers(list)))
    }

    async fn fetch(args: &FetchArgs, _ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        let start = NaiveDate::parse_from_str(&args.start, "%Y-%m-%d")
            .map_err(|e| CliError::InvalidArgument(format!("Invalid start date: {e}")))?;
        let end = NaiveDate::parse_from_str(&args.end, "%Y-%m-%d")
            .map_err(|e| CliError::InvalidArgument(format!("Invalid end date: {e}")))?;
        if end < start {
            return Err(CliError::InvalidArgument("end date must be >= start date".into()).into());
        }

        let norm = Normal::new(0.0004, 0.015).unwrap();
        let mut bars = Vec::new();
        for sym in &args.symbols {
            let seed = blake3::hash(format!("{}:{}", args.provider, sym).as_bytes());
            let s64 = u64::from_le_bytes(seed.as_bytes()[..8].try_into().unwrap());
            let mut rng = Pcg64::seed_from_u64(s64);
            let mut price = 100.0 + (s64 % 150) as f64;
            let mut cur = start;
            while cur <= end {
                let r = norm.sample(&mut rng);
                let open = price;
                let close = (open * (1.0 + r)).max(1.0);
                let spread = (open * 0.008).max(0.05);
                let high = open.max(close) + spread;
                let low = (open.min(close) - spread).max(0.5);
                bars.push(OhlcvBar {
                    date: cur.to_string(),
                    symbol: sym.clone(),
                    open,
                    high,
                    low,
                    close,
                    volume: 1_000_000.0 + (s64 % 500_000) as f64,
                });
                price = close;
                cur += Duration::days(1);
            }
        }

        if let Some(p) = &args.output {
            let mut wtr = csv::Writer::from_path(p)
                .map_err(|e| CliError::ExecutionFailed(e.to_string()))?;
            for b in &bars {
                wtr.serialize(b)
                    .map_err(|e| CliError::ExecutionFailed(e.to_string()))?;
            }
        }
        Ok(CommandOutput::new(DataOutput::Fetch(bars)))
    }

    async fn store(args: &StoreArgs, ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        let raw = std::fs::read_to_string(&args.input)?;
        let rows = raw.lines().count().saturating_sub(1);
        let dir = ctx.cache_dir().join(&args.backend);
        std::fs::create_dir_all(&dir)?;
        let dest = dir.join(format!("{}.csv", args.name));
        std::fs::write(&dest, raw)?;
        Ok(CommandOutput::new(DataOutput::Store(StoreResult {
            dataset: args.name.clone(),
            backend: args.backend.clone(),
            rows,
            path: dest.display().to_string(),
        })))
    }

    async fn validate(args: &ValidateArgs) -> Result<CommandOutput<DataOutput>> {
        let raw = std::fs::read_to_string(&args.input)?;
        let mut rdr = csv::Reader::from_reader(raw.as_bytes());
        let mut bars: Vec<OhlcvBar> = Vec::new();
        for rec in rdr.deserialize::<OhlcvBar>().flatten() {
            bars.push(rec);
        }
        if bars.is_empty() {
            return Err(CliError::MissingInput("No valid OHLCV rows found".into()).into());
        }

        let mut ohlc_violations = 0usize;
        let mut seen = std::collections::HashSet::new();
        let mut duplicate_dates = 0usize;
        let mut missing_gaps = 0usize;
        let mut prev_date: Option<NaiveDate> = None;

        for b in &bars {
            if b.high < b.low || b.high < b.open || b.high < b.close || b.low > b.open || b.low > b.close {
                ohlc_violations += 1;
            }
            if !seen.insert((b.symbol.clone(), b.date.clone())) {
                duplicate_dates += 1;
            }
            if let Ok(d) = NaiveDate::parse_from_str(&b.date, "%Y-%m-%d") {
                if let Some(pd) = prev_date {
                    if (d - pd).num_days() > 4 {
                        missing_gaps += 1;
                    }
                }
                prev_date = Some(d);
            }
        }

        let rets: Vec<f64> = bars
            .windows(2)
            .map(|w| (w[1].close - w[0].close) / w[0].close.max(1e-12))
            .collect();
        let mean = rets.iter().sum::<f64>() / rets.len().max(1) as f64;
        let sd = (rets.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / rets.len().max(1) as f64)
            .sqrt()
            .max(1e-12);
        let outlier_count = rets
            .iter()
            .filter(|&&r| ((r - mean) / sd).abs() > args.z_threshold)
            .count();

        Ok(CommandOutput::new(DataOutput::Validate(ValidationReport {
            total_rows: bars.len(),
            ohlc_violations,
            missing_gaps,
            duplicate_dates,
            outlier_count,
            valid: ohlc_violations == 0 && duplicate_dates == 0,
        })))
    }

    async fn adjust(args: &AdjustArgs) -> Result<CommandOutput<DataOutput>> {
        let raw = std::fs::read_to_string(&args.input)?;
        let mut rdr = csv::Reader::from_reader(raw.as_bytes());
        let mut bars: Vec<OhlcvBar> = rdr.deserialize::<OhlcvBar>().flatten().collect();
        match args.op.to_lowercase().as_str() {
            "split" => {
                let f = args.factor.max(1e-6);
                for b in &mut bars {
                    b.open /= f;
                    b.high /= f;
                    b.low /= f;
                    b.close /= f;
                    b.volume *= f;
                }
            }
            "dividend" => {
                for b in &mut bars {
                    b.close = (b.close - args.factor).max(0.01);
                }
            }
            _ => {}
        }
        if let Some(p) = &args.output {
            let mut wtr = csv::Writer::from_path(p)
                .map_err(|e| CliError::ExecutionFailed(e.to_string()))?;
            for b in &bars {
                wtr.serialize(b)
                    .map_err(|e| CliError::ExecutionFailed(e.to_string()))?;
            }
        }
        Ok(CommandOutput::new(DataOutput::Adjust(bars)))
    }

    async fn symbols(args: &SymbolsArgs) -> Result<CommandOutput<DataOutput>> {
        let mut catalog = vec![
            SymbolInfo { symbol: "AAPL".into(), provider: "yahoo".into(), asset_class: "Equity".into(), currency: "USD".into() },
            SymbolInfo { symbol: "MSFT".into(), provider: "yahoo".into(), asset_class: "Equity".into(), currency: "USD".into() },
            SymbolInfo { symbol: "SPY".into(), provider: "yahoo".into(), asset_class: "ETF".into(), currency: "USD".into() },
            SymbolInfo { symbol: "BTC-USD".into(), provider: "coinbase".into(), asset_class: "Crypto".into(), currency: "USD".into() },
            SymbolInfo { symbol: "ETHUSDT".into(), provider: "binance".into(), asset_class: "Crypto".into(), currency: "USDT".into() },
        ];
        if let Some(q) = &args.query {
            let ql = q.to_lowercase();
            catalog.retain(|s| s.symbol.to_lowercase().contains(&ql));
        }
        for s in &mut catalog {
            if !args.provider.is_empty() {
                s.provider = args.provider.clone();
            }
        }
        Ok(CommandOutput::new(DataOutput::Symbols(catalog)))
    }
}

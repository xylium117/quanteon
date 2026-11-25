//! Data commands

use clap::{Args, Subcommand};
use crate::{Command, CommandOutput, Result};
use crate::core::Context;
use serde::{Deserialize, Serialize};
use tabled::Tabled;

#[derive(Subcommand, Debug)]
pub enum DataCmd {
    /// List data providers
    Providers,

    /// Fetch data from provider
    Fetch(FetchArgs),

    /// Store data to local cache
    Store(StoreArgs),

    /// Validate data quality
    Validate(ValidateArgs),

    /// Transform data
    Transform(TransformArgs),

    /// Merge datasets
    Merge(MergeArgs),

    /// Split dataset
    Split(SplitArgs),

    /// Data quality report
    Quality(QualityArgs),
}

#[derive(Args, Debug)]
pub struct FetchArgs {
    /// Provider name (yahoo, alphavantage, quandl, fred, polygon, bloomberg, refinitiv, custom)
    #[arg(value_name = "PROVIDER")]
    pub provider: String,

    /// Symbol(s) to fetch
    #[arg(value_name = "SYMBOL", num_args = 1..)]
    pub symbols: Vec<String>,

    /// Data type (quotes, fundamentals, options, economic, crypto, forex)
    #[arg(short, long, default_value = "quotes")]
    pub data_type: String,

    /// Start date (YYYY-MM-DD)
    #[arg(long)]
    pub start: Option<String>,

    /// End date (YYYY-MM-DD)
    #[arg(long)]
    pub end: Option<String>,

    /// Frequency (tick, minute, hour, daily, weekly, monthly)
    #[arg(short, long, default_value = "daily")]
    pub freq: String,

    /// Adjust for splits/dividends
    #[arg(long, default_value = "true")]
    pub adjusted: bool,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,

    /// Provider-specific parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, String)>,
}

#[derive(Args, Debug)]
pub struct StoreArgs {
    /// Input file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Dataset name
    #[arg(short, long)]
    pub name: String,

    /// Tags (comma-separated)
    #[arg(long, value_delimiter = ',')]
    pub tags: Vec<String>,

    /// Description
    #[arg(long)]
    pub description: Option<String>,

    /// Overwrite existing
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Debug)]
pub struct ValidateArgs {
    /// Input file or dataset name
    #[arg(value_name = "DATA")]
    pub data: String,

    /// Validation rules file
    #[arg(short, long)]
    pub rules: Option<std::path::PathBuf>,

    /// Checks to run (schema, completeness, consistency, outliers, stationarity)
    #[arg(long, value_delimiter = ',', default_value = "schema,completeness,consistency")]
    pub checks: Vec<String>,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct TransformArgs {
    /// Input file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Transformation pipeline (file or inline)
    #[arg(value_name = "TRANSFORM")]
    pub transform: String,

    /// Parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, String)>,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct MergeArgs {
    /// Left dataset
    #[arg(value_name = "LEFT")]
    pub left: String,

    /// Right dataset
    #[arg(value_name = "RIGHT")]
    pub right: String,

    /// Join keys (key=value pairs)
    #[arg(long, value_parser = parse_key_value)]
    pub on: Vec<(String, String)>,

    /// Join type (inner, left, right, outer)
    #[arg(long, default_value = "inner")]
    pub how: JoinType,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum JoinType {
    Inner,
    Left,
    Right,
    Outer,
}

#[derive(Args, Debug)]
pub struct SplitArgs {
    /// Input file
    #[arg(short, long, value_name = "FILE")]
    pub input: std::path::PathBuf,

    /// Split column
    #[arg(short, long)]
    pub by: String,

    /// Output directory
    #[arg(short, long)]
    pub output: std::path::PathBuf,

    /// File format
    #[arg(long, default_value = "csv")]
    pub format: String,
}

#[derive(Args, Debug)]
pub struct QualityArgs {
    /// Input file or dataset name
    #[arg(value_name = "DATA")]
    pub data: String,

    /// Detailed report
    #[arg(short, long)]
    pub detailed: bool,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct ProviderInfo {
    pub name: String,
    pub data_types: Vec<String>,
    pub auth_required: bool,
    pub rate_limit: String,
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct FetchResult {
    pub provider: String,
    pub symbols: Vec<String>,
    pub rows: usize,
    pub columns: Vec<String>,
    pub date_range: (String, String),
    pub file: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct StoreResult {
    pub name: String,
    pub rows: usize,
    pub size_bytes: u64,
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct ValidateResult {
    pub passed: bool,
    pub checks: Vec<CheckResult>,
    pub summary: ValidationSummary,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct CheckResult {
    pub check: String,
    pub passed: bool,
    pub message: String,
    pub details: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct ValidationSummary {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub warnings: usize,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct TransformResult {
    pub input_rows: usize,
    pub output_rows: usize,
    pub operations: Vec<String>,
    pub file: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct MergeResult {
    pub left_rows: usize,
    pub right_rows: usize,
    pub output_rows: usize,
    pub join_type: String,
    pub file: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct QualityResult {
    pub dataset: String,
    pub rows: usize,
    pub columns: usize,
    pub missing_pct: f64,
    pub duplicate_rows: usize,
    pub completeness: f64,
    pub consistency_score: f64,
    pub issues: Vec<String>,
}

impl DataCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        match self {
            DataCmd::Providers => Self::providers(ctx).await,
            DataCmd::Fetch(args) => Self::fetch(args, ctx).await,
            DataCmd::Store(args) => Self::store(args, ctx).await,
            DataCmd::Validate(args) => Self::validate(args, ctx).await,
            DataCmd::Transform(args) => Self::transform(args, ctx).await,
            DataCmd::Merge(args) => Self::merge(args, ctx).await,
            DataCmd::Split(args) => Self::split(args, ctx).await,
            DataCmd::Quality(args) => Self::quality(args, ctx).await,
        }
    }

    async fn providers(ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        let providers = vec![
            ProviderInfo { name: "yahoo".into(), data_types: vec!["quotes".into(), "fundamentals".into(), "options".into()], auth_required: false, rate_limit: "2000/hr".into(), description: "Yahoo Finance".into() },
            ProviderInfo { name: "alphavantage".into(), data_types: vec!["quotes".into(), "fundamentals".into(), "forex".into(), "crypto".into()], auth_required: true, rate_limit: "5/min (free)".into(), description: "Alpha Vantage".into() },
            ProviderInfo { name: "quandl".into(), data_types: vec!["economic".into(), "futures".into(), "equities".into()], auth_required: true, rate_limit: "50/day (free)".into(), description: "Quandl/Nasdaq Data Link".into() },
            ProviderInfo { name: "fred".into(), data_types: vec!["economic".into()], auth_required: true, rate_limit: "120/min".into(), description: "FRED Economic Data".into() },
            ProviderInfo { name: "polygon".into(), data_types: vec!["quotes".into(), "trades".into(), "crypto".into()], auth_required: true, rate_limit: "5/min (free)".into(), description: "Polygon.io".into() },
        ];
        Ok(CommandOutput::new(DataOutput::Providers(providers)))
    }

    async fn fetch(args: &FetchArgs, ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        Ok(CommandOutput::new(DataOutput::Fetch(FetchResult {
            provider: args.provider.clone(),
            symbols: args.symbols.clone(),
            rows: 0,
            columns: vec![],
            date_range: (String::new(), String::new()),
            file: args.output.as_ref().map(|p| p.to_string_lossy().to_string()),
        })))
    }

    async fn store(args: &StoreArgs, ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        Ok(CommandOutput::new(DataOutput::Store(StoreResult {
            name: args.name.clone(),
            rows: 0,
            size_bytes: 0,
            path: String::new(),
        })))
    }

    async fn validate(args: &ValidateArgs, ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        Ok(CommandOutput::new(DataOutput::Validate(ValidateResult {
            passed: true,
            checks: vec![],
            summary: ValidationSummary { total: 0, passed: 0, failed: 0, warnings: 0 },
        })))
    }

    async fn transform(args: &TransformArgs, ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        Ok(CommandOutput::new(DataOutput::Transform(TransformResult {
            input_rows: 0,
            output_rows: 0,
            operations: vec![],
            file: args.output.as_ref().map(|p| p.to_string_lossy().to_string()),
        })))
    }

    async fn merge(args: &MergeArgs, ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        Ok(CommandOutput::new(DataOutput::Merge(MergeResult {
            left_rows: 0,
            right_rows: 0,
            output_rows: 0,
            join_type: format!("{:?}", args.how),
            file: args.output.as_ref().map(|p| p.to_string_lossy().to_string()),
        })))
    }

    async fn split(args: &SplitArgs, ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        Ok(CommandOutput::new(DataOutput::Split(serde_json::json!({}))))
    }

    async fn quality(args: &QualityArgs, ctx: &Context) -> Result<CommandOutput<DataOutput>> {
        Ok(CommandOutput::new(DataOutput::Quality(QualityResult {
            dataset: args.data.clone(),
            rows: 0,
            columns: 0,
            missing_pct: 0.0,
            duplicate_rows: 0,
            completeness: 0.0,
            consistency_score: 0.0,
            issues: vec![],
        })))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DataOutput {
    Providers(Vec<ProviderInfo>),
    Fetch(FetchResult),
    Store(StoreResult),
    Validate(ValidateResult),
    Transform(TransformResult),
    Merge(MergeResult),
    Split(serde_json::Value),
    Quality(QualityResult),
}

fn parse_key_value(s: &str) -> Result<(String, String), String> {
    let pos = s.find('=').ok_or("expected KEY=VALUE format")?;
    Ok((s[..pos].to_string(), s[pos + 1..].to_string()))
}
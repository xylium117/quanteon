//! RNG commands

use clap::{Args, Subcommand};
use crate::{Command, CommandOutput, Result};
use crate::core::Context;
use serde::{Deserialize, Serialize};
use tabled::Tabled;

#[derive(Subcommand, Debug)]
pub enum RngCmd {
    /// List available RNG engines
    List,

    /// Create a new RNG stream
    Create(CreateArgs),

    /// Generate random numbers
    Generate(GenerateArgs),

    /// Generate random vectors/matrices
    Array(ArrayArgs),

    /// Set/get seed
    Seed(SeedArgs),

    /// Split a stream into independent substreams
    Split(SplitArgs),

    /// Advance stream state
    Advance(AdvanceArgs),

    /// Benchmark RNG performance
    Bench(BenchArgs),
}

#[derive(Args, Debug)]
pub struct CreateArgs {
    /// Engine type (pcg64, pcg32, chacha8, chacha12, chacha20, philox, threefry, aes, xoshiro256, xoshiro128, xoroshiro128, xoroshiro256)
    #[arg(short, long, default_value = "pcg64")]
    pub engine: String,

    /// Seed value
    #[arg(short, long)]
    pub seed: Option<u64>,

    /// Stream ID (for parallel streams)
    #[arg(long)]
    pub stream_id: Option<u64>,

    /// Save stream to file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct GenerateArgs {
    /// Engine/stream file or engine type
    #[arg(value_name = "ENGINE")]
    pub engine: String,

    /// Number of values
    #[arg(short, long, default_value = "10")]
    pub n: usize,

    /// Distribution (uniform, normal, exponential, etc.)
    #[arg(short, long, default_value = "uniform")]
    pub distribution: String,

    /// Distribution parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, f64)>,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct ArrayArgs {
    /// Engine/stream file or engine type
    #[arg(value_name = "ENGINE")]
    pub engine: String,

    /// Rows
    #[arg(long, default_value = "1")]
    pub rows: usize,

    /// Columns
    #[arg(long, default_value = "1")]
    pub cols: usize,

    /// Distribution
    #[arg(short, long, default_value = "uniform")]
    pub distribution: String,

    /// Distribution parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, f64)>,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct SeedArgs {
    /// Engine/stream file
    #[arg(value_name = "ENGINE")]
    pub engine: Option<String>,

    /// New seed value
    #[arg(value_name = "SEED")]
    pub seed: Option<u64>,
}

#[derive(Args, Debug)]
pub struct SplitArgs {
    /// Engine/stream file
    #[arg(value_name = "ENGINE")]
    pub engine: String,

    /// Number of substreams
    #[arg(short, long, default_value = "2")]
    pub n: usize,

    /// Output directory
    #[arg(short, long)]
    pub output: std::path::PathBuf,
}

#[derive(Args, Debug)]
pub struct AdvanceArgs {
    /// Engine/stream file
    #[arg(value_name = "ENGINE")]
    pub engine: String,

    /// Steps to advance
    #[arg(value_name = "STEPS")]
    pub steps: u64,
}

#[derive(Args, Debug)]
pub struct BenchArgs {
    /// Engine type
    #[arg(short, long, default_value = "pcg64")]
    pub engine: String,

    /// Number of iterations
    #[arg(short, long, default_value = "1000000")]
    pub iterations: usize,

    /// Batch size
    #[arg(long, default_value = "1000")]
    pub batch: usize,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct RngInfo {
    pub name: String,
    pub period: String,
    pub state_size: String,
    pub quality: String,
    pub speed: String,
    pub parallel_safe: bool,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct StreamInfo {
    pub engine: String,
    pub seed: u64,
    pub stream_id: Option<u64>,
    pub position: u64,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct GenerateResult {
    pub engine: String,
    pub n: usize,
    pub distribution: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct ArrayResult {
    pub engine: String,
    pub rows: usize,
    pub cols: usize,
    pub distribution: String,
    pub data: Vec<Vec<f64>>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct BenchResult {
    pub engine: String,
    pub iterations: usize,
    pub time_ms: f64,
    pub throughput_mops: f64,
}

impl RngCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<RngOutput>> {
        match self {
            RngCmd::List => Self::list(ctx).await,
            RngCmd::Create(args) => Self::create(args, ctx).await,
            RngCmd::Generate(args) => Self::generate(args, ctx).await,
            RngCmd::Array(args) => Self::array(args, ctx).await,
            RngCmd::Seed(args) => Self::seed(args, ctx).await,
            RngCmd::Split(args) => Self::split(args, ctx).await,
            RngCmd::Advance(args) => Self::advance(args, ctx).await,
            RngCmd::Bench(args) => Self::bench(args, ctx).await,
        }
    }

    async fn list(ctx: &Context) -> Result<CommandOutput<RngOutput>> {
        let engines = vec![
            RngInfo { name: "pcg64".into(), period: "2^128".into(), state_size: "128 bits".into(), quality: "Excellent".into(), speed: "Fast".into(), parallel_safe: true },
            RngInfo { name: "pcg32".into(), period: "2^64".into(), state_size: "64 bits".into(), quality: "Excellent".into(), speed: "Fast".into(), parallel_safe: true },
            RngInfo { name: "chacha8".into(), period: "2^256".into(), state_size: "256 bits".into(), quality: "Cryptographic".into(), speed: "Medium".into(), parallel_safe: true },
            RngInfo { name: "chacha12".into(), period: "2^256".into(), state_size: "256 bits".into(), quality: "Cryptographic".into(), speed: "Medium".into(), parallel_safe: true },
            RngInfo { name: "chacha20".into(), period: "2^256".into(), state_size: "256 bits".into(), quality: "Cryptographic".into(), speed: "Slow".into(), parallel_safe: true },
            RngInfo { name: "philox".into(), period: "2^256".into(), state_size: "256 bits".into(), quality: "Excellent".into(), speed: "Fast".into(), parallel_safe: true },
            RngInfo { name: "threefry".into(), period: "2^256".into(), state_size: "256 bits".into(), quality: "Excellent".into(), speed: "Fast".into(), parallel_safe: true },
            RngInfo { name: "xoshiro256".into(), period: "2^256".into(), state_size: "256 bits".into(), quality: "Excellent".into(), speed: "Very Fast".into(), parallel_safe: true },
            RngInfo { name: "xoshiro128".into(), period: "2^128".into(), state_size: "128 bits".into(), quality: "Good".into(), speed: "Very Fast".into(), parallel_safe: true },
            RngInfo { name: "xoroshiro128".into(), period: "2^128".into(), state_size: "128 bits".into(), quality: "Good".into(), speed: "Very Fast".into(), parallel_safe: false },
            RngInfo { name: "xoroshiro256".into(), period: "2^256".into(), state_size: "256 bits".into(), quality: "Excellent".into(), speed: "Very Fast".into(), parallel_safe: false },
        ];
        Ok(CommandOutput::new(RngOutput::List(engines)))
    }

    async fn create(args: &CreateArgs, ctx: &Context) -> Result<CommandOutput<RngOutput>> {
        let info = StreamInfo {
            engine: args.engine.clone(),
            seed: args.seed.unwrap_or_else(rand::random),
            stream_id: args.stream_id,
            position: 0,
        };
        Ok(CommandOutput::new(RngOutput::Create(info)))
    }

    async fn generate(args: &GenerateArgs, ctx: &Context) -> Result<CommandOutput<RngOutput>> {
        let result = GenerateResult {
            engine: args.engine.clone(),
            n: args.n,
            distribution: args.distribution.clone(),
            values: vec![0.0; args.n],
        };
        Ok(CommandOutput::new(RngOutput::Generate(result)))
    }

    async fn array(args: &ArrayArgs, ctx: &Context) -> Result<CommandOutput<RngOutput>> {
        let result = ArrayResult {
            engine: args.engine.clone(),
            rows: args.rows,
            cols: args.cols,
            distribution: args.distribution.clone(),
            data: vec![vec![0.0; args.cols]; args.rows],
        };
        Ok(CommandOutput::new(RngOutput::Array(result)))
    }

    async fn seed(args: &SeedArgs, ctx: &Context) -> Result<CommandOutput<RngOutput>> {
        let info = StreamInfo {
            engine: args.engine.clone().unwrap_or_default(),
            seed: args.seed.unwrap_or_else(rand::random),
            stream_id: None,
            position: 0,
        };
        Ok(CommandOutput::new(RngOutput::Seed(info)))
    }

    async fn split(args: &SplitArgs, ctx: &Context) -> Result<CommandOutput<RngOutput>> {
        let streams: Vec<StreamInfo> = (0..args.n).map(|i| StreamInfo {
            engine: args.engine.clone(),
            seed: rand::random(),
            stream_id: Some(i as u64),
            position: 0,
        }).collect();
        Ok(CommandOutput::new(RngOutput::Split(streams)))
    }

    async fn advance(args: &AdvanceArgs, ctx: &Context) -> Result<CommandOutput<RngOutput>> {
        let info = StreamInfo {
            engine: args.engine.clone(),
            seed: 0,
            stream_id: None,
            position: args.steps,
        };
        Ok(CommandOutput::new(RngOutput::Advance(info)))
    }

    async fn bench(args: &BenchArgs, ctx: &Context) -> Result<CommandOutput<RngOutput>> {
        let result = BenchResult {
            engine: args.engine.clone(),
            iterations: args.iterations,
            time_ms: 0.0,
            throughput_mops: 0.0,
        };
        Ok(CommandOutput::new(RngOutput::Bench(result)))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum RngOutput {
    List(Vec<RngInfo>),
    Create(StreamInfo),
    Generate(GenerateResult),
    Array(ArrayResult),
    Seed(StreamInfo),
    Split(Vec<StreamInfo>),
    Advance(StreamInfo),
    Bench(BenchResult),
}

fn parse_key_value(s: &str) -> Result<(String, f64), String> {
    let pos = s.find('=').ok_or("expected KEY=VALUE format")?;
    let key = s[..pos].to_string();
    let value = s[pos + 1..].parse().map_err(|_| "invalid float value")?;
    Ok((key, value))
}
//! RNG commands (powered by quantcore::rng)

use crate::core::Context;
use crate::{CliError, CommandOutput, Result};
use clap::{Args, Subcommand};
use quantcore::distributions::{Distribution, Exponential, Normal};
use quantcore::rng::{ChaCha12, ChaCha8, Pcg64, Philox4x32, Rng, SplitMix64, XorShift64Star};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;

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

    /// Split a stream into independent substreams
    Split(SplitArgs),

    /// Advance stream state
    Advance(AdvanceArgs),

    /// Benchmark RNG performance
    Bench(BenchArgs),
}

#[derive(Args, Debug)]
pub struct CreateArgs {
    /// Engine type (pcg64, chacha8, chacha12, philox, splitmix64, xorshift64)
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
    /// Engine type (pcg64, chacha8, chacha12, philox, splitmix64, xorshift64)
    #[arg(value_name = "ENGINE", default_value = "pcg64")]
    pub engine: String,

    /// Number of values
    #[arg(short, long, default_value = "10")]
    pub n: usize,

    /// Distribution (uniform, normal, exponential)
    #[arg(short, long, default_value = "uniform")]
    pub distribution: String,

    /// Seed
    #[arg(short, long)]
    pub seed: Option<u64>,

    /// Distribution parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, f64)>,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct ArrayArgs {
    /// Engine type
    #[arg(value_name = "ENGINE", default_value = "pcg64")]
    pub engine: String,

    /// Rows
    #[arg(long, default_value = "3")]
    pub rows: usize,

    /// Columns
    #[arg(long, default_value = "3")]
    pub cols: usize,

    /// Distribution (uniform, normal)
    #[arg(short, long, default_value = "uniform")]
    pub distribution: String,

    /// Seed
    #[arg(short, long)]
    pub seed: Option<u64>,
}

#[derive(Args, Debug)]
pub struct SplitArgs {
    /// Engine type
    #[arg(value_name = "ENGINE", default_value = "pcg64")]
    pub engine: String,

    /// Base seed
    #[arg(short, long, default_value = "42")]
    pub seed: u64,

    /// Number of independent substreams
    #[arg(short = 'k', long, default_value = "4")]
    pub count: usize,
}

#[derive(Args, Debug)]
pub struct AdvanceArgs {
    /// Engine type
    #[arg(value_name = "ENGINE", default_value = "pcg64")]
    pub engine: String,

    /// Base seed
    #[arg(short, long, default_value = "42")]
    pub seed: u64,

    /// Steps to advance
    #[arg(short = 'n', long, default_value = "1000")]
    pub steps: u64,
}

#[derive(Args, Debug)]
pub struct BenchArgs {
    /// Engine(s) to benchmark (comma-separated, or 'all')
    #[arg(value_name = "ENGINES", default_value = "all")]
    pub engines: String,

    /// Number of samples per engine
    #[arg(short, long, default_value = "1000000")]
    pub samples: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EngineInfo {
    pub name: String,
    pub period: String,
    pub speed_rating: String,
    pub quality_rating: String,
    pub use_case: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StreamState {
    pub engine: String,
    pub seed: u64,
    pub stream_id: u64,
    pub preview: Vec<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GenerateResult {
    pub engine: String,
    pub distribution: String,
    pub n: usize,
    pub seed: u64,
    pub values: Vec<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ArrayResult {
    pub engine: String,
    pub rows: usize,
    pub cols: usize,
    pub matrix: Vec<Vec<f64>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SplitResult {
    pub engine: String,
    pub base_seed: u64,
    pub substreams: Vec<StreamState>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BenchResult {
    pub engine: String,
    pub samples: usize,
    pub elapsed_ms: f64,
    pub throughput_m_per_sec: f64,
    pub checksum: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum RngOutput {
    List(Vec<EngineInfo>),
    Create(StreamState),
    Generate(GenerateResult),
    Array(ArrayResult),
    Split(SplitResult),
    Advance(StreamState),
    Bench(Vec<BenchResult>),
}

enum AnyRng {
    Pcg64(Pcg64),
    ChaCha8(ChaCha8),
    ChaCha12(ChaCha12),
    Philox(Philox4x32),
    SplitMix64(SplitMix64),
    XorShift64(XorShift64Star),
}

impl AnyRng {
    fn from_name(name: &str, seed: u64) -> Result<Self> {
        match name.to_lowercase().as_str() {
            "pcg" | "pcg64" => Ok(AnyRng::Pcg64(Pcg64::seed_from_u64(seed))),
            "chacha" | "chacha8" => Ok(AnyRng::ChaCha8(ChaCha8::seed_from_u64(seed))),
            "chacha12" => Ok(AnyRng::ChaCha12(ChaCha12::seed_from_u64(seed))),
            "philox" | "philox4x32" => Ok(AnyRng::Philox(Philox4x32::seed_from_u64(seed))),
            "splitmix" | "splitmix64" => Ok(AnyRng::SplitMix64(SplitMix64::seed_from_u64(seed))),
            "xorshift" | "xorshift64" | "xorshift64star" => {
                Ok(AnyRng::XorShift64(XorShift64Star::seed_from_u64(seed)))
            }
            other => Err(CliError::InvalidArgument(format!("Unknown RNG engine '{other}'")).into()),
        }
    }

    fn next_f64(&mut self) -> f64 {
        match self {
            AnyRng::Pcg64(r) => r.next_f64(),
            AnyRng::ChaCha8(r) => r.next_f64(),
            AnyRng::ChaCha12(r) => r.next_f64(),
            AnyRng::Philox(r) => r.next_f64(),
            AnyRng::SplitMix64(r) => r.next_f64(),
            AnyRng::XorShift64(r) => r.next_f64(),
        }
    }

    fn sample_dist(&mut self, dist: &str, n: usize, params: &[(String, f64)]) -> Result<Vec<f64>> {
        let map: BTreeMap<String, f64> = params.iter().map(|(k, v)| (k.to_lowercase(), *v)).collect();
        match dist.to_lowercase().as_str() {
            "uniform" | "unif" => {
                let lo = *map.get("min").unwrap_or(&0.0);
                let hi = *map.get("max").unwrap_or(&1.0);
                Ok((0..n).map(|_| lo + (hi - lo) * self.next_f64()).collect())
            }
            "normal" | "gaussian" => {
                let mu = *map.get("mean").or_else(|| map.get("mu")).unwrap_or(&0.0);
                let sig = *map.get("std").or_else(|| map.get("sigma")).unwrap_or(&1.0);
                let d = Normal::new(mu, sig)
                    .map_err(|e| CliError::InvalidArgument(e.to_string()))?;
                Ok((0..n)
                    .map(|_| match self {
                        AnyRng::Pcg64(r) => d.sample(r),
                        AnyRng::ChaCha8(r) => d.sample(r),
                        AnyRng::ChaCha12(r) => d.sample(r),
                        AnyRng::Philox(r) => d.sample(r),
                        AnyRng::SplitMix64(r) => d.sample(r),
                        AnyRng::XorShift64(r) => d.sample(r),
                    })
                    .collect())
            }
            "exponential" | "exp" => {
                let rate = *map.get("rate").unwrap_or(&1.0);
                let d = Exponential::new(rate)
                    .map_err(|e| CliError::InvalidArgument(e.to_string()))?;
                Ok((0..n)
                    .map(|_| match self {
                        AnyRng::Pcg64(r) => d.sample(r),
                        AnyRng::ChaCha8(r) => d.sample(r),
                        AnyRng::ChaCha12(r) => d.sample(r),
                        AnyRng::Philox(r) => d.sample(r),
                        AnyRng::SplitMix64(r) => d.sample(r),
                        AnyRng::XorShift64(r) => d.sample(r),
                    })
                    .collect())
            }
            other => Err(CliError::InvalidArgument(format!("Unsupported RNG distribution '{other}'")).into()),
        }
    }
}

impl RngCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<RngOutput>> {
        let fmt = ctx.output_format();
        match self {
            RngCmd::List => Self::list().await,
            RngCmd::Create(args) => Self::create(args).await,
            RngCmd::Generate(args) => Self::generate(args).await,
            RngCmd::Array(args) => Self::array(args).await,
            RngCmd::Split(args) => Self::split(args).await,
            RngCmd::Advance(args) => Self::advance(args).await,
            RngCmd::Bench(args) => Self::bench(args).await,
        }
        .map(|out| out.with_format(fmt))
    }

    async fn list() -> Result<CommandOutput<RngOutput>> {
        let engines = vec![
            EngineInfo { name: "pcg64".into(), period: "2^128".into(), speed_rating: "High".into(), quality_rating: "High".into(), use_case: "General purpose Monte Carlo (default)".into() },
            EngineInfo { name: "chacha8".into(), period: "2^256".into(), speed_rating: "Medium".into(), quality_rating: "Cryptographic".into(), use_case: "Parallel reproducible streams".into() },
            EngineInfo { name: "chacha12".into(), period: "2^256".into(), speed_rating: "Medium".into(), quality_rating: "Cryptographic+".into(), use_case: "High security margin".into() },
            EngineInfo { name: "philox4x32".into(), period: "2^128".into(), speed_rating: "High".into(), quality_rating: "High".into(), use_case: "Counter-based parallel / GPU-friendly".into() },
            EngineInfo { name: "splitmix64".into(), period: "2^64".into(), speed_rating: "Very High".into(), quality_rating: "High".into(), use_case: "Seed expansion and hashing".into() },
            EngineInfo { name: "xorshift64".into(), period: "2^64-1".into(), speed_rating: "Max".into(), quality_rating: "Medium".into(), use_case: "Ultra-fast non-crypto sampling".into() },
        ];
        Ok(CommandOutput::new(RngOutput::List(engines)))
    }

    async fn create(args: &CreateArgs) -> Result<CommandOutput<RngOutput>> {
        let seed = args.seed.unwrap_or(42);
        let stream_id = args.stream_id.unwrap_or(0);
        let mut rng = AnyRng::from_name(&args.engine, seed ^ stream_id.wrapping_mul(0x9E37_79B9_7F4A_7C15))?;
        let preview = (0..5).map(|_| rng.next_f64()).collect();
        let state = StreamState {
            engine: args.engine.clone(),
            seed,
            stream_id,
            preview,
        };
        if let Some(p) = &args.output {
            crate::output::write_output_file(p, &serde_json::to_string_pretty(&state)?)?;
        }
        Ok(CommandOutput::new(RngOutput::Create(state)))
    }

    async fn generate(args: &GenerateArgs) -> Result<CommandOutput<RngOutput>> {
        let seed = args.seed.unwrap_or(42);
        let mut rng = AnyRng::from_name(&args.engine, seed)?;
        let values = rng.sample_dist(&args.distribution, args.n, &args.params)?;
        let res = GenerateResult {
            engine: args.engine.clone(),
            distribution: args.distribution.clone(),
            n: args.n,
            seed,
            values,
        };
        if let Some(p) = &args.output {
            crate::output::write_output_file(p, &serde_json::to_string_pretty(&res)?)?;
        }
        Ok(CommandOutput::new(RngOutput::Generate(res)))
    }

    async fn array(args: &ArrayArgs) -> Result<CommandOutput<RngOutput>> {
        let seed = args.seed.unwrap_or(42);
        let mut rng = AnyRng::from_name(&args.engine, seed)?;
        let flat = rng.sample_dist(&args.distribution, args.rows * args.cols, &[])?;
        let matrix: Vec<Vec<f64>> = flat.chunks(args.cols).map(|c| c.to_vec()).collect();
        Ok(CommandOutput::new(RngOutput::Array(ArrayResult {
            engine: args.engine.clone(),
            rows: args.rows,
            cols: args.cols,
            matrix,
        })))
    }

    async fn split(args: &SplitArgs) -> Result<CommandOutput<RngOutput>> {
        let mut sm = SplitMix64::seed_from_u64(args.seed);
        let mut substreams = Vec::with_capacity(args.count);
        for i in 0..args.count {
            let sub_seed = sm.next_u64();
            let mut rng = AnyRng::from_name(&args.engine, sub_seed)?;
            let preview = (0..4).map(|_| rng.next_f64()).collect();
            substreams.push(StreamState {
                engine: args.engine.clone(),
                seed: sub_seed,
                stream_id: i as u64,
                preview,
            });
        }
        Ok(CommandOutput::new(RngOutput::Split(SplitResult {
            engine: args.engine.clone(),
            base_seed: args.seed,
            substreams,
        })))
    }

    async fn advance(args: &AdvanceArgs) -> Result<CommandOutput<RngOutput>> {
        let mut rng = AnyRng::from_name(&args.engine, args.seed)?;
        for _ in 0..args.steps {
            let _ = rng.next_f64();
        }
        let preview = (0..5).map(|_| rng.next_f64()).collect();
        Ok(CommandOutput::new(RngOutput::Advance(StreamState {
            engine: args.engine.clone(),
            seed: args.seed,
            stream_id: args.steps,
            preview,
        })))
    }

    async fn bench(args: &BenchArgs) -> Result<CommandOutput<RngOutput>> {
        let targets: Vec<String> = if args.engines.eq_ignore_ascii_case("all") {
            vec![
                "pcg64".into(),
                "chacha8".into(),
                "chacha12".into(),
                "philox4x32".into(),
                "splitmix64".into(),
                "xorshift64".into(),
            ]
        } else {
            args.engines
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };

        let mut results = Vec::with_capacity(targets.len());
        for eng in targets {
            let mut rng = AnyRng::from_name(&eng, 42)?;
            let start = Instant::now();
            let mut sum = 0.0_f64;
            for _ in 0..args.samples {
                sum += rng.next_f64();
            }
            let elapsed = start.elapsed().as_secs_f64().max(1e-9);
            results.push(BenchResult {
                engine: eng,
                samples: args.samples,
                elapsed_ms: elapsed * 1000.0,
                throughput_m_per_sec: (args.samples as f64 / elapsed) / 1e6,
                checksum: sum / args.samples.max(1) as f64,
            });
        }
        Ok(CommandOutput::new(RngOutput::Bench(results)))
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

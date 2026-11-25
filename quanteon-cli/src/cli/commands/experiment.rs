//! Experiment commands

use clap::{Args, Subcommand};
use crate::{Command, CommandOutput, Result};
use crate::core::Context;
use serde::{Deserialize, Serialize};
use tabled::Tabled;

#[derive(Subcommand, Debug)]
pub enum ExperimentCmd {
    /// Initialize new experiment
    Init(InitArgs),

    /// Run experiment
    Run(RunArgs),

    /// List experiments
    List(ListArgs),

    /// Show experiment details
    Show(ShowArgs),

    /// Compare experiments
    Compare(CompareArgs),

    /// Export experiment
    Export(ExportArgs),

    /// Reproduce experiment
    Reproduce(ReproduceArgs),

    /// Version control (git integration)
    Version(VersionArgs),

    /// Delete experiment
    Delete(DeleteArgs),

    /// Tag experiment
    Tag(TagArgs),
}

#[derive(Args, Debug)]
pub struct InitArgs {
    /// Experiment name
    #[arg(value_name = "NAME")]
    pub name: String,

    /// Description
    #[arg(short, long)]
    pub description: Option<String>,

    /// Template (basic, portfolio, calibration, backtest, custom)
    #[arg(short, long, default_value = "basic")]
    pub template: String,

    /// Directory
    #[arg(short, long)]
    pub dir: Option<std::path::PathBuf>,

    /// Parameters file
    #[arg(long)]
    pub params: Option<std::path::PathBuf>,

    /// Initialize git repo
    #[arg(long, default_value = "true")]
    pub git: bool,
}

#[derive(Args, Debug)]
pub struct RunArgs {
    /// Experiment name or path
    #[arg(value_name = "EXPERIMENT")]
    pub experiment: String,

    /// Parameters override (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, String)>,

    /// Run ID (auto-generated if not provided)
    #[arg(short, long)]
    pub run_id: Option<String>,

    /// Dry run
    #[arg(long)]
    pub dry_run: bool,

    /// Resume from checkpoint
    #[arg(long)]
    pub resume: Option<String>,

    /// Output directory
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,

    /// Tags
    #[arg(long, value_delimiter = ',')]
    pub tags: Vec<String>,
}

#[derive(Args, Debug)]
pub struct ListArgs {
    /// Filter by status
    #[arg(long)]
    pub status: Option<String>,

    /// Filter by tags
    #[arg(long, value_delimiter = ',')]
    pub tags: Vec<String>,

    /// Sort by (created, modified, name, status)
    #[arg(long, default_value = "modified")]
    pub sort: String,

    /// Limit
    #[arg(short, long, default_value = "20")]
    pub limit: usize,

    /// Offset
    #[arg(long, default_value = "0")]
    pub offset: usize,
}

#[derive(Args, Debug)]
pub struct ShowArgs {
    /// Experiment name or run ID
    #[arg(value_name = "EXPERIMENT")]
    pub experiment: String,

    /// Show artifacts
    #[arg(long)]
    pub artifacts: bool,

    /// Show logs
    #[arg(long)]
    pub logs: bool,

    /// Show metrics
    #[arg(long)]
    pub metrics: bool,
}

#[derive(Args, Debug)]
pub struct CompareArgs {
    /// Experiment names or run IDs (comma-separated)
    #[arg(value_name = "EXPERIMENTS", value_delimiter = ',')]
    pub experiments: Vec<String>,

    /// Metrics to compare
    #[arg(long, value_delimiter = ',')]
    pub metrics: Vec<String>,

    /// Output format
    #[arg(long, default_value = "table")]
    pub format: String,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct ExportArgs {
    /// Experiment name or run ID
    #[arg(value_name = "EXPERIMENT")]
    pub experiment: String,

    /// Export format (json, yaml, html, zip)
    #[arg(short, long, default_value = "json")]
    pub format: String,

    /// Include artifacts
    #[arg(long, default_value = "true")]
    pub artifacts: bool,

    /// Include logs
    #[arg(long, default_value = "false")]
    pub logs: bool,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct ReproduceArgs {
    /// Experiment name or run ID
    #[arg(value_name = "EXPERIMENT")]
    pub experiment: String,

    /// New parameters (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, String)>,

    /// New run ID
    #[arg(short, long)]
    pub run_id: Option<String>,

    /// Output directory
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct VersionArgs {
    /// Experiment name
    #[arg(value_name = "EXPERIMENT")]
    pub experiment: String,

    /// Version action (init, commit, log, diff, checkout, tag)
    #[arg(value_name = "ACTION", value_enum)]
    pub action: VersionAction,

    /// Commit message
    #[arg(short, long)]
    pub message: Option<String>,

    /// Tag name
    #[arg(long)]
    pub tag: Option<String>,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum VersionAction {
    Init,
    Commit,
    Log,
    Diff,
    Checkout,
    Tag,
}

#[derive(Args, Debug)]
pub struct DeleteArgs {
    /// Experiment name or run ID
    #[arg(value_name = "EXPERIMENT")]
    pub experiment: String,

    /// Force delete
    #[arg(short, long)]
    pub force: bool,

    /// Delete artifacts too
    #[arg(long)]
    pub artifacts: bool,
}

#[derive(Args, Debug)]
pub struct TagArgs {
    /// Experiment name or run ID
    #[arg(value_name = "EXPERIMENT")]
    pub experiment: String,

    /// Tags (comma-separated)
    #[arg(value_name = "TAGS", value_delimiter = ',')]
    pub tags: Vec<String>,

    /// Remove tags
    #[arg(long, value_delimiter = ',')]
    pub remove: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct ExperimentInfo {
    pub name: String,
    pub description: String,
    pub created: String,
    pub modified: String,
    pub status: String,
    pub tags: Vec<String>,
    pub runs: usize,
    pub latest_run: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct RunInfo {
    pub run_id: String,
    pub experiment: String,
    pub status: String,
    pub started: String,
    pub completed: Option<String>,
    pub duration: Option<String>,
    pub parameters: std::collections::HashMap<String, String>,
    pub metrics: std::collections::HashMap<String, f64>,
    pub tags: Vec<String>,
    pub artifacts: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct CompareResult {
    pub metric: String,
    pub runs: Vec<RunMetric>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct RunMetric {
    pub run_id: String,
    pub value: f64,
    pub rank: usize,
}

impl ExperimentCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        match self {
            ExperimentCmd::Init(args) => Self::init(args, ctx).await,
            ExperimentCmd::Run(args) => Self::run(args, ctx).await,
            ExperimentCmd::List(args) => Self::list(args, ctx).await,
            ExperimentCmd::Show(args) => Self::show(args, ctx).await,
            ExperimentCmd::Compare(args) => Self::compare(args, ctx).await,
            ExperimentCmd::Export(args) => Self::export(args, ctx).await,
            ExperimentCmd::Reproduce(args) => Self::reproduce(args, ctx).await,
            ExperimentCmd::Version(args) => Self::version(args, ctx).await,
            ExperimentCmd::Delete(args) => Self::delete(args, ctx).await,
            ExperimentCmd::Tag(args) => Self::tag(args, ctx).await,
        }
    }

    async fn init(args: &InitArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        Ok(CommandOutput::new(ExperimentOutput::Init(ExperimentInfo {
            name: args.name.clone(),
            description: args.description.clone().unwrap_or_default(),
            created: chrono::Utc::now().to_rfc3339(),
            modified: chrono::Utc::now().to_rfc3339(),
            status: "initialized".into(),
            tags: vec![],
            runs: 0,
            latest_run: None,
        })))
    }

    async fn run(args: &RunArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        Ok(CommandOutput::new(ExperimentOutput::Run(RunInfo {
            run_id: args.run_id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            experiment: args.experiment.clone(),
            status: "running".into(),
            started: chrono::Utc::now().to_rfc3339(),
            completed: None,
            duration: None,
            parameters: args.params.iter().cloned().collect(),
            metrics: std::collections::HashMap::new(),
            tags: args.tags.clone(),
            artifacts: vec![],
        })))
    }

    async fn list(args: &ListArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        Ok(CommandOutput::new(ExperimentOutput::List(vec![])))
    }

    async fn show(args: &ShowArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        Ok(CommandOutput::new(ExperimentOutput::Show(RunInfo {
            run_id: args.experiment.clone(),
            experiment: String::new(),
            status: String::new(),
            started: String::new(),
            completed: None,
            duration: None,
            parameters: std::collections::HashMap::new(),
            metrics: std::collections::HashMap::new(),
            tags: vec![],
            artifacts: vec![],
        })))
    }

    async fn compare(args: &CompareArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        Ok(CommandOutput::new(ExperimentOutput::Compare(vec![])))
    }

    async fn export(args: &ExportArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        Ok(CommandOutput::new(ExperimentOutput::Export(serde_json::json!({}))))
    }

    async fn reproduce(args: &ReproduceArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        Ok(CommandOutput::new(ExperimentOutput::Reproduce(RunInfo {
            run_id: args.run_id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            experiment: args.experiment.clone(),
            status: "reproducing".into(),
            started: chrono::Utc::now().to_rfc3339(),
            completed: None,
            duration: None,
            parameters: args.params.iter().cloned().collect(),
            metrics: std::collections::HashMap::new(),
            tags: vec![],
            artifacts: vec![],
        })))
    }

    async fn version(args: &VersionArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        Ok(CommandOutput::new(ExperimentOutput::Version(serde_json::json!({}))))
    }

    async fn delete(args: &DeleteArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        Ok(CommandOutput::new(ExperimentOutput::Delete(serde_json::json!({}))))
    }

    async fn tag(args: &TagArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        Ok(CommandOutput::new(ExperimentOutput::Tag(serde_json::json!({}))))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ExperimentOutput {
    Init(ExperimentInfo),
    Run(RunInfo),
    List(Vec<ExperimentInfo>),
    Show(RunInfo),
    Compare(Vec<CompareResult>),
    Export(serde_json::Value),
    Reproduce(RunInfo),
    Version(serde_json::Value),
    Delete(serde_json::Value),
    Tag(serde_json::Value),
}

fn parse_key_value(s: &str) -> Result<(String, String), String> {
    let pos = s.find('=').ok_or("expected KEY=VALUE format")?;
    Ok((s[..pos].to_string(), s[pos + 1..].to_string()))
}
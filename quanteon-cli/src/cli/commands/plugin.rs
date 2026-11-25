//! Plugin commands

use clap::{Args, Subcommand};
use crate::{Command, CommandOutput, Result};
use crate::core::Context;
use serde::{Deserialize, Serialize};
use tabled::Tabled;

#[derive(Subcommand, Debug)]
pub enum PluginCmd {
    /// List installed plugins
    List,

    /// Install plugin
    Install(InstallArgs),

    /// Uninstall plugin
    Uninstall(UninstallArgs),

    /// Enable plugin
    Enable(EnableArgs),

    /// Disable plugin
    Disable(DisableArgs),

    /// Update plugin
    Update(UpdateArgs),

    /// Search plugins
    Search(SearchArgs),

    /// Info about plugin
    Info(InfoArgs),

    /// Develop plugin (create scaffold)
    Develop(DevelopArgs),

    /// Build plugin
    Build(BuildArgs),

    /// Publish plugin
    Publish(PublishArgs),
}

#[derive(Args, Debug)]
pub struct InstallArgs {
    /// Plugin name or path
    #[arg(value_name = "PLUGIN")]
    pub plugin: String,

    /// Version
    #[arg(short, long)]
    pub version: Option<String>,

    /// Source (registry, git, local)
    #[arg(long, default_value = "registry")]
    pub source: String,

    /// Force reinstall
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Debug)]
pub struct UninstallArgs {
    /// Plugin name
    #[arg(value_name = "PLUGIN")]
    pub plugin: String,

    /// Remove config
    #[arg(long)]
    pub purge: bool,
}

#[derive(Args, Debug)]
pub struct EnableArgs {
    /// Plugin name
    #[arg(value_name = "PLUGIN")]
    pub plugin: String,
}

#[derive(Args, Debug)]
pub struct DisableArgs {
    /// Plugin name
    #[arg(value_name = "PLUGIN")]
    pub plugin: String,
}

#[derive(Args, Debug)]
pub struct UpdateArgs {
    /// Plugin name (or all)
    #[arg(value_name = "PLUGIN")]
    pub plugin: Option<String>,

    /// Check only
    #[arg(long)]
    pub check: bool,
}

#[derive(Args, Debug)]
pub struct SearchArgs {
    /// Search query
    #[arg(value_name = "QUERY")]
    pub query: String,

    /// Limit
    #[arg(long, default_value = "20")]
    pub limit: usize,
}

#[derive(Args, Debug)]
pub struct InfoArgs {
    /// Plugin name
    #[arg(value_name = "PLUGIN")]
    pub plugin: String,
}

#[derive(Args, Debug)]
pub struct DevelopArgs {
    /// Plugin name
    #[arg(value_name = "NAME")]
    pub name: String,

    /// Template (command, data_provider, model, visualizer)
    #[arg(short, long, default_value = "command")]
    pub template: String,

    /// Output directory
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,

    /// Author
    #[arg(long)]
    pub author: Option<String>,

    /// Description
    #[arg(long)]
    pub description: Option<String>,
}

#[derive(Args, Debug)]
pub struct BuildArgs {
    /// Plugin directory
    #[arg(value_name = "DIR", default_value = ".")]
    pub dir: std::path::PathBuf,

    /// Release build
    #[arg(long)]
    pub release: bool,

    /// Target
    #[arg(long)]
    pub target: Option<String>,
}

#[derive(Args, Debug)]
pub struct PublishArgs {
    /// Plugin directory
    #[arg(value_name = "DIR", default_value = ".")]
    pub dir: std::path::PathBuf,

    /// Registry URL
    #[arg(long)]
    pub registry: Option<String>,

    /// Dry run
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct PluginInfo {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub enabled: bool,
    pub source: String,
    pub installed: String,
    pub commands: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct SearchResult {
    pub name: String,
    pub version: String,
    pub description: String,
    pub downloads: u64,
    pub stars: u32,
}

impl PluginCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        match self {
            PluginCmd::List => Self::list(ctx).await,
            PluginCmd::Install(args) => Self::install(args, ctx).await,
            PluginCmd::Uninstall(args) => Self::uninstall(args, ctx).await,
            PluginCmd::Enable(args) => Self::enable(args, ctx).await,
            PluginCmd::Disable(args) => Self::disable(args, ctx).await,
            PluginCmd::Update(args) => Self::update(args, ctx).await,
            PluginCmd::Search(args) => Self::search(args, ctx).await,
            PluginCmd::Info(args) => Self::info(args, ctx).await,
            PluginCmd::Develop(args) => Self::develop(args, ctx).await,
            PluginCmd::Build(args) => Self::build(args, ctx).await,
            PluginCmd::Publish(args) => Self::publish(args, ctx).await,
        }
    }

    async fn list(ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        Ok(CommandOutput::new(PluginOutput::List(vec![])))
    }

    async fn install(args: &InstallArgs, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        Ok(CommandOutput::new(PluginOutput::Install(PluginInfo {
            name: args.plugin.clone(),
            version: args.version.clone().unwrap_or_default(),
            description: String::new(),
            author: String::new(),
            enabled: true,
            source: args.source.clone(),
            installed: chrono::Utc::now().to_rfc3339(),
            commands: vec![],
        })))
    }

    async fn uninstall(args: &UninstallArgs, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        Ok(CommandOutput::new(PluginOutput::Uninstall(serde_json::json!({}))))
    }

    async fn enable(args: &EnableArgs, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        Ok(CommandOutput::new(PluginOutput::Enable(serde_json::json!({}))))
    }

    async fn disable(args: &DisableArgs, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        Ok(CommandOutput::new(PluginOutput::Disable(serde_json::json!({}))))
    }

    async fn update(args: &UpdateArgs, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        Ok(CommandOutput::new(PluginOutput::Update(vec![])))
    }

    async fn search(args: &SearchArgs, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        Ok(CommandOutput::new(PluginOutput::Search(vec![])))
    }

    async fn info(args: &InfoArgs, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        Ok(CommandOutput::new(PluginOutput::Info(PluginInfo {
            name: args.plugin.clone(),
            version: String::new(),
            description: String::new(),
            author: String::new(),
            enabled: false,
            source: String::new(),
            installed: String::new(),
            commands: vec![],
        })))
    }

    async fn develop(args: &DevelopArgs, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        Ok(CommandOutput::new(PluginOutput::Develop(serde_json::json!({}))))
    }

    async fn build(args: &BuildArgs, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        Ok(CommandOutput::new(PluginOutput::Build(serde_json::json!({}))))
    }

    async fn publish(args: &PublishArgs, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        Ok(CommandOutput::new(PluginOutput::Publish(serde_json::json!({}))))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum PluginOutput {
    List(Vec<PluginInfo>),
    Install(PluginInfo),
    Uninstall(serde_json::Value),
    Enable(serde_json::Value),
    Disable(serde_json::Value),
    Update(Vec<PluginInfo>),
    Search(Vec<SearchResult>),
    Info(PluginInfo),
    Develop(serde_json::Value),
    Build(serde_json::Value),
    Publish(serde_json::Value),
}
//! Dashboard (TUI) commands

use clap::{Args, Subcommand};
use crate::{Command, CommandOutput, Result};
use crate::core::Context;
use serde::{Deserialize, Serialize};
use tabled::Tabled;

#[derive(Subcommand, Debug)]
pub enum DashboardCmd {
    /// Launch interactive dashboard
    Run(RunArgs),

    /// Show dashboard layout
    Layout,

    /// Configure dashboard
    Config(ConfigArgs),
}

#[derive(Args, Debug)]
pub struct RunArgs {
    /// Layout preset (default, portfolio, risk, calibration, experiment)
    #[arg(short, long, default_value = "default")]
    pub layout: String,

    /// Data file to load
    #[arg(short, long)]
    pub data: Option<std::path::PathBuf>,

    /// Config file
    #[arg(short, long)]
    pub config: Option<std::path::PathBuf>,

    /// No mouse support
    #[arg(long)]
    pub no_mouse: bool,

    /// No color
    #[arg(long)]
    pub no_color: bool,
}

#[derive(Args, Debug)]
pub struct ConfigArgs {
    /// Config action
    #[arg(value_name = "ACTION", value_enum)]
    pub action: ConfigAction,

    /// Layout name
    #[arg(value_name = "LAYOUT")]
    pub layout: Option<String>,

    /// Config file
    #[arg(short, long)]
    pub file: Option<std::path::PathBuf>,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum ConfigAction {
    Show,
    Save,
    Load,
    Reset,
    List,
}

impl DashboardCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<DashboardOutput>> {
        match self {
            DashboardCmd::Run(args) => Self::run(args, ctx).await,
            DashboardCmd::Layout => Self::layout(ctx).await,
            DashboardCmd::Config(args) => Self::config(args, ctx).await,
        }
    }

    async fn run(args: &RunArgs, ctx: &Context) -> Result<CommandOutput<DashboardOutput>> {
        Ok(CommandOutput::new(DashboardOutput::Run(DashboardRunResult {
            layout: args.layout.clone(),
            panels: vec![],
        })))
    }

    async fn layout(ctx: &Context) -> Result<CommandOutput<DashboardOutput>> {
        let layouts = vec![
            DashboardLayout { name: "default".into(), description: "General purpose dashboard".into(), panels: vec!["status".into(), "metrics".into(), "charts".into(), "logs".into()] },
            DashboardLayout { name: "portfolio".into(), description: "Portfolio monitoring".into(), panels: vec!["positions".into(), "pnl".into(), "risk".into(), "allocation".into()] },
            DashboardLayout { name: "risk".into(), description: "Risk analytics".into(), panels: vec!["var".into(), "stress".into(), "factor".into(), "limits".into()] },
            DashboardLayout { name: "calibration".into(), description: "Model calibration".into(), panels: vec!["parameters".into(), "fit".into(), "diagnostics".into(), "profiles".into()] },
            DashboardLayout { name: "experiment".into(), description: "Experiment tracking".into(), panels: vec!["runs".into(), "metrics".into(), "comparison".into(), "artifacts".into()] },
        ];
        Ok(CommandOutput::new(DashboardOutput::Layout(layouts)))
    }

    async fn config(args: &ConfigArgs, ctx: &Context) -> Result<CommandOutput<DashboardOutput>> {
        Ok(CommandOutput::new(DashboardOutput::Config(serde_json::json!({}))))
    }
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct DashboardLayout {
    pub name: String,
    pub description: String,
    pub panels: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct DashboardRunResult {
    pub layout: String,
    pub panels: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DashboardOutput {
    Run(DashboardRunResult),
    Layout(Vec<DashboardLayout>),
    Config(serde_json::Value),
}
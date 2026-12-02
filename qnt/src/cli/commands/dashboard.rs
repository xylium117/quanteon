//! Dashboard (TUI) commands

use crate::core::Context;
use crate::tui::Dashboard;
use crate::{CommandOutput, Result};
use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};

#[derive(Subcommand, Debug)]
pub enum DashboardCmd {
    /// Launch interactive ratatui dashboard
    Run(RunArgs),

    /// Show available dashboard layout presets
    Layout,
}

#[derive(Args, Debug)]
pub struct RunArgs {
    /// Layout preset (default, portfolio, risk, calibration, experiment)
    #[arg(short, long, default_value = "default")]
    pub layout: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DashboardLayout {
    pub name: String,
    pub description: String,
    pub panels: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DashboardOutput {
    Run { layout: String, status: String },
    Layout(Vec<DashboardLayout>),
}

impl DashboardCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<DashboardOutput>> {
        let fmt = ctx.output_format();
        match self {
            DashboardCmd::Run(args) => {
                let mut dash = Dashboard::new(&args.layout);
                dash.run(ctx)?;
                Ok(CommandOutput::silent(DashboardOutput::Run {
                    layout: args.layout.clone(),
                    status: "closed".into(),
                }))
            }
            DashboardCmd::Layout => {
                let layouts = vec![
                    DashboardLayout {
                        name: "default".into(),
                        description: "General purpose dashboard".into(),
                        panels: vec!["portfolio".into(), "positions".into(), "risk".into(), "backtest".into()],
                    },
                    DashboardLayout {
                        name: "portfolio".into(),
                        description: "Portfolio monitoring".into(),
                        panels: vec!["positions".into(), "pnl".into(), "risk".into(), "allocation".into()],
                    },
                    DashboardLayout {
                        name: "risk".into(),
                        description: "Risk analytics".into(),
                        panels: vec!["var".into(), "stress".into(), "factor".into(), "limits".into()],
                    },
                    DashboardLayout {
                        name: "calibration".into(),
                        description: "Model calibration".into(),
                        panels: vec!["parameters".into(), "fit".into(), "diagnostics".into()],
                    },
                    DashboardLayout {
                        name: "experiment".into(),
                        description: "Experiment tracking".into(),
                        panels: vec!["runs".into(), "metrics".into(), "artifacts".into()],
                    },
                ];
                Ok(CommandOutput::new(DashboardOutput::Layout(layouts)).with_format(fmt))
            }
        }
    }
}

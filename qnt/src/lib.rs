//! Quanteon CLI - Quantitative Finance Command Line Interface
//!
//! A comprehensive CLI for quantitative finance operations including:
//! - Statistical distributions and random number generation
//! - Statistical analysis and hypothesis testing
//! - Computation kernel (matrix ops, optimization, solvers)
//! - Data ingestion and validation
//! - Portfolio optimization
//! - Model calibration
//! - Experiment management
//! - Batch processing and pipelines
//! - Report generation
//! - Configuration management
//! - Plugin system
//! - TUI Dashboard

pub mod cli;
pub mod config;
pub mod core;
pub mod output;
pub mod plugin;
pub mod experiment;
pub mod batch;
pub mod report;
pub mod tui;

pub use cli::{CliError, CommandOutput};
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Configuration error: {0}")]
    Config(#[from] config::ConfigError),

    #[error("CLI error: {0}")]
    Cli(#[from] cli::CliError),

    #[error("Plugin error: {0}")]
    Plugin(#[from] plugin::PluginError),

    #[error("Experiment error: {0}")]
    Experiment(#[from] experiment::ExperimentError),

    #[error("Batch error: {0}")]
    Batch(#[from] batch::BatchError),

    #[error("Report error: {0}")]
    Report(#[from] report::ReportError),

    #[error("TUI error: {0}")]
    Tui(#[from] tui::TuiError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Internal error: {0}")]
    Internal(String),
}

impl From<anyhow::Error> for Error {
    fn from(e: anyhow::Error) -> Self {
        Error::Internal(e.to_string())
    }
}
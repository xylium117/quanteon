//! Commands module - all command implementations

pub mod distribution;
pub mod rng;
pub mod stats;
pub mod compute;
pub mod data;
pub mod portfolio;
pub mod calibration;
pub mod experiment;
pub mod batch;
pub mod report;
pub mod config;
pub mod plugin;
pub mod dashboard;

use crate::cli::args::GlobalArgs;
use crate::core::Context;
use crate::Result;

pub use distribution::DistributionCmd;
pub use rng::RngCmd;
pub use stats::StatsCmd;
pub use compute::ComputeCmd;
pub use data::DataCmd;
pub use portfolio::PortfolioCmd;
pub use calibration::CalibrationCmd;
pub use experiment::ExperimentCmd;
pub use batch::BatchCmd;
pub use report::ReportCmd;
pub use config::ConfigCmd;
pub use plugin::PluginCmd;
pub use dashboard::DashboardCmd;
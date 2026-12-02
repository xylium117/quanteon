//! Commands module - all command implementations

pub mod backtest;
pub mod batch;
pub mod calibration;
pub mod compute;
pub mod config;
pub mod dashboard;
pub mod data;
pub mod distribution;
pub mod doctor;
pub mod experiment;
pub mod plugin;
pub mod portfolio;
pub mod report;
pub mod rng;
pub mod stats;
pub mod viz;

pub use backtest::BacktestCmd;
pub use batch::BatchCmd;
pub use calibration::CalibrationCmd;
pub use compute::ComputeCmd;
pub use config::ConfigCmd;
pub use dashboard::DashboardCmd;
pub use data::DataCmd;
pub use distribution::DistributionCmd;
pub use doctor::DoctorArgs;
pub use experiment::ExperimentCmd;
pub use plugin::PluginCmd;
pub use portfolio::PortfolioCmd;
pub use report::ReportCmd;
pub use rng::RngCmd;
pub use stats::StatsCmd;
pub use viz::VizCmd;

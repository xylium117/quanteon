//! Unified command modules linking all 6 Quanteon Rust crates.

pub mod backtest;
pub mod calibrate;
pub mod core;
pub mod data;
pub mod doctor;
pub mod manage;
pub mod pipeline;
pub mod portfolio;
pub mod viz;

pub use backtest::BacktestCmd;
pub use calibrate::CalibrateCmd;
pub use core::CoreCmd;
pub use data::DataCmd;
pub use manage::{UninstallArgs, UpdateArgs};
pub use pipeline::PipelineArgs;
pub use portfolio::PortfolioCmd;
pub use viz::VizCmd;

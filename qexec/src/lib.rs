//! qsim - Quanteon Backtesting Engine
//!
//! Event-driven backtesting engine with execution models, transaction costs,
//! position sizing, risk management, and performance analytics.
//!
//! # Features
//!
//! - **Event-driven architecture**: Virtual clock, bar/tick replay, market events
//! - **Execution models**: Perfect, Next Bar, VWAP, Realistic with slippage
//! - **Portfolio management**: Positions, cash, margin, risk limits
//! - **Strategy framework**: Position sizing (Fixed Fractional, Kelly, Vol Target, Risk Parity, ATR)
//!   and risk management (Stop Loss, Take Profit, Max Position, Drawdown, Correlation, Volatility)
//! - **Parallel backtesting**: Monte Carlo paths, parameter sweeps, grid search, walk-forward
//! - **Deterministic replay**: Event sourcing, checkpointing, leakage detection
//! - **Performance analytics**: Returns, risk metrics, drawdown, trades, rolling, attribution, reporting

pub mod analytics;
pub mod engine;
pub mod execution;
pub mod strategy;
pub mod types;

pub use analytics::*;
pub use engine::*;
pub use execution::*;
pub use strategy::*;
pub use types::*;

// Suppress unused crate dependencies
use ::metrics as _;
use ::metrics_exporter_prometheus as _;
use ::nalgebra as _;
use ::ndarray as _;
use arc_swap as _;
use config as _;
use figment as _;
use indexmap as _;
use once_cell as _;
use parking_lot as _;
use qallocation as _;
use qdata as _;
use quantcore as _;
use serde_with as _;
use statrs as _;
use thiserror as _;
use tokio as _;
use tracing_subscriber as _;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crate_compiles() {
        // Just verify the crate compiles and exports work
        let _config = BacktestConfig::default();
        let _engine = AnalyticsEngine::default();
    }
}

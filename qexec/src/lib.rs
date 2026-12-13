//! # QExec (`qexec`) — Event-Driven Backtesting & Execution Engine
//!
//! `qexec` is Quanteon's deterministic, event-driven backtesting and execution simulation
//! engine. It models realistic market microstructure, order routing, transaction costs,
//! position sizing, and portfolio-level risk controls.
//!
//! ## Architecture & Modules
//!
//! - [`engine`]: Virtual clock, deterministic event loop, bar/tick replay, event
//!   sourcing, checkpointing, and parallel parameter sweeps / walk-forward analysis.
//! - [`execution`]: Execution and fill models (Perfect, Next-Bar, VWAP, and realistic
//!   slippage / market-impact models) with commission and borrow-cost accounting.
//! - [`strategy`]: Strategy traits, position-sizing algorithms (Fixed Fractional, Kelly,
//!   Volatility Target, Risk Parity, ATR), and risk-management rules (Stop Loss, Take
//!   Profit, Max Position, Drawdown, Correlation, and Volatility limits).
//! - [`analytics`]: Performance and risk attribution ([`AnalyticsEngine`]), drawdown
//!   analysis, trade-level statistics, rolling metrics, and tear-sheet reporting.
//! - [`types`]: Core order, fill, position, portfolio, and [`BacktestConfig`] types.
//!
//! ## Quick Start
//!
//! ```rust
//! use qexec::{AnalyticsEngine, BacktestConfig};
//!
//! let config = BacktestConfig::default();
//! let _analytics = AnalyticsEngine::default();
//! ```

pub mod analytics;
pub mod engine;
pub mod execution;
pub mod microstructure;
pub mod strategy;
pub mod types;

pub use analytics::*;
pub use engine::*;
pub use execution::*;
pub use microstructure::*;
pub use strategy::*;
pub use types::*;

// Suppress unused crate dependencies
use ::metrics as _;
use arc_swap as _;
use config as _;
use figment as _;
use indexmap as _;
use metrics_exporter_prometheus as _;
use nalgebra as _;
use ndarray as _;
use once_cell as _;
use parking_lot as _;
use qallocation as _;
use qdata as _;
use quantcore as _;
use serde_with as _;
use thiserror as _;
use tokio as _;
use tracing_subscriber as _;

#[cfg(test)]
use criterion as _;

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

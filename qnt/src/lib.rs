//! # Qnt — Unified Quanteon Command-Line Interface
//!
//! Single modern CLI linking all 6 Quanteon Rust crates:
//! - `quantcore` (AAD, GPU/CPU Monte Carlo, Exact SDEs, Tail Risk, Sensitivity, Frontier Research)
//! - `qdata` (Synthetic generators, Microstructure cleaning, Bitemporal Alt-Data, PIT Feature Store)
//! - `qallocation` (HRP, Robust Mean-Variance DRO, Options Greeks)
//! - `qexec` (L2 FIFO OrderBook, Almgren–Chriss, Multi-Venue Router, Purged K-Fold CV)
//! - `qalibrate` (Statistical & stochastic model calibration)
//! - `qvizz` (Publication-grade SVG & interactive Plotly HTML charts)

pub mod commands;
pub mod ui;

/// Canonical result type for `qnt`.
pub type Result<T> = std::result::Result<T, Error>;

/// Unified error type for `qnt`.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization error.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// General CLI / domain error.
    #[error("{0}")]
    Message(String),
}

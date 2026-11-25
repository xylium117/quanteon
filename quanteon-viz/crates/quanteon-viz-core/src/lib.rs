//! Quanteon Visualization Core
//!
//! Core types for the Quanteon Visualization Library:
//! - Chart trait (backend-agnostic)
//! - Config (declarative, serializable)
//! - Theme system (light/dark, colorblind-safe palettes)
//! - ChartData (unified intermediate representation)
//! - AdapterRegistry (data adapter pattern)
//! - Backend trait (multi-backend rendering)

pub mod chart;
pub mod config;
pub mod theme;
pub mod data;
pub mod adapter;
pub mod backend;
pub mod error;
pub mod output;

pub use chart::*;
pub use config::*;
pub use theme::*;
pub use data::*;
pub use adapter::*;
pub use backend::*;
pub use error::*;
pub use output::*;
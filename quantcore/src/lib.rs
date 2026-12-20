//! # Quantcore — Quanteon Core Quantitative Engine
//!
//! `quantcore` is the foundational numerical and statistical computation library for the
//! Quanteon quantitative finance ecosystem. It provides deterministic, high-performance
//! building blocks with zero-allocation hot paths and optional SIMD / multi-threaded
//! acceleration.
//!
//! ## Architecture & Modules
//!
//! - [`compute`]: Vectorized numerical kernels, rolling/expanding window reductions,
//!   linear algebra helpers, and Monte Carlo simulation primitives.
//! - [`distributions`]: Continuous and discrete probability distributions (PDF, CDF,
//!   quantile/inverse-CDF, moment calculations, and parameter estimation).
//! - [`rng`]: Deterministic, seedable pseudo-random and quasi-random (low-discrepancy)
//!   number generators suitable for reproducible financial simulations.
//! - [`stats`] *(feature = `"stats"`)*: Descriptive statistics, hypothesis tests,
//!   correlation/covariance estimators, and tail-risk metrics.
//!
//! ## Feature Flags
//!
//! - `stats` — Enables the [`stats`] module for statistical estimators and tests.
//! - `rayon` — Enables data-parallel execution across multi-core CPUs for batch
//!   simulations and matrix operations.
//!
//! ## Ecosystem
//!
//! `quantcore` sits at the base of the Quanteon stack, powering:
//! - `qdata` (market data ingestion & validation)
//! - `qallocation` (portfolio optimization & risk models)
//! - `qalibrate` (model calibration, MLE & Bayesian inference)
//! - `qexec` (event-driven backtesting & execution simulation)
//! - `qvizz` (backend-agnostic quantitative visualization)

#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
#![warn(rustdoc::missing_crate_level_docs)]

// Suppress unused crate dependencies (used via transitive deps)
use libm as _;
use num_traits as _;
#[cfg(feature = "serde")]
use serde as _;

// Dev-dependencies used in tests - only available when building tests
#[cfg(test)]
use approx as _;
#[cfg(test)]
use criterion as _;
#[cfg(test)]
use proptest as _;
#[cfg(test)]
use rand_distr as _;
#[cfg(test)]
use serde_json as _;
#[cfg(test)]
use statrs as _;
#[cfg(test)]
use thiserror as _;

#[cfg(feature = "rayon")]
use rayon as _;

pub mod advanced;
pub mod baselines;
pub mod compute;
pub mod distributions;
pub mod experimental;
pub mod risk;
pub mod rng;
pub mod sensitivity;

#[cfg(feature = "stats")]
pub mod stats;

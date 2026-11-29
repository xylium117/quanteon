//! Integration tests for quanteon-core
//!
//! This module provides comprehensive integration tests for the core crate,
//! covering distributions, RNG, compute, and stats modules.

#[path = "core_tests/distributions_tests.rs"]
mod distributions_tests;

#[path = "core_tests/rng_tests.rs"]
mod rng_tests;

#[path = "core_tests/compute_tests.rs"]
mod compute_tests;

#[cfg(feature = "stats")]
#[path = "core_tests/stats_tests.rs"]
mod stats_tests;

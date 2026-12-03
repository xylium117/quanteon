//! Calibration estimators (MLE & Bayesian).

#[cfg(feature = "bayesian")]
pub mod bayesian;
#[cfg(feature = "mle")]
pub mod mle;

#[cfg(feature = "bayesian")]
pub use bayesian::{BayesianEstimator, BayesianSampler};
#[cfg(feature = "mle")]
pub use mle::MLEEstimator;

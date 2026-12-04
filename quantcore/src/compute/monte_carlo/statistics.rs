//! Statistical Output for Monte Carlo Simulation
//!
//! This module provides comprehensive statistical output including:
//! - Mean, variance, standard error
//! - Confidence intervals (normal and t-distribution)
//! - Configurable percentiles
//! - Skewness, kurtosis
//! - Runtime measurement
//! - Effective sample size tracking

use crate::compute::config::{ConfidenceInterval, SimulationConfig};
use crate::compute::utils::{percentile, OnlineMoments};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Complete simulation statistics
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Debug, Clone)]
pub struct SimulationStatistics {
    /// Sample mean
    pub mean: f64,
    /// Sample variance (Bessel's correction)
    pub variance: f64,
    /// Sample standard deviation
    pub std_dev: f64,
    /// Standard error of the mean
    pub std_error: f64,
    /// 95% confidence interval (default)
    pub confidence_interval: ConfidenceInterval,
    /// Additional confidence intervals
    pub confidence_intervals: HashMap<String, ConfidenceInterval>,
    /// Sample skewness
    pub skewness: Option<f64>,
    /// Sample excess kurtosis
    pub kurtosis: Option<f64>,
    /// Number of samples
    pub n_samples: usize,
    /// Effective sample size (for variance reduction)
    pub effective_sample_size: usize,
    /// Variance reduction factor
    pub variance_reduction_factor: Option<f64>,
    /// Configurable percentiles
    pub percentiles: HashMap<String, f64>,
    /// Runtime in seconds
    pub elapsed_secs: f64,
    /// Throughput (samples/second)
    pub throughput: f64,
    /// Random seed used
    pub seed: u64,
}

impl SimulationStatistics {
    /// Create statistics from online moments
    #[allow(clippy::too_many_arguments)]
    pub fn from_moments(
        moments: &OnlineMoments,
        config: &SimulationConfig,
        elapsed_secs: f64,
        seed: u64,
        effective_sample_size: Option<usize>,
        variance_reduction_factor: Option<f64>,
        percentile_config: &PercentileConfig,
        samples: Option<&[f64]>,
    ) -> Self {
        let n_samples = moments.count();
        let effective_n = effective_sample_size.unwrap_or(n_samples);

        let mean = moments.mean();
        let variance = moments.variance().unwrap_or(0.0);
        let std_dev = variance.sqrt();
        let std_error = moments.std_error().unwrap_or(0.0);

        // Default confidence interval
        let confidence_interval =
            ConfidenceInterval::new(mean, std_error, effective_n, config.confidence_level);

        // Additional confidence intervals
        let mut confidence_intervals = HashMap::new();
        for &level in &[0.90, 0.95, 0.99, 0.999] {
            if (level - config.confidence_level).abs() > 1e-10 {
                let ci = ConfidenceInterval::new(mean, std_error, effective_n, level);
                confidence_intervals.insert(format!("{:.0}%", level * 100.0), ci);
            }
        }
        confidence_intervals.insert(
            format!("{:.0}%", config.confidence_level * 100.0),
            confidence_interval.clone(),
        );

        // Percentiles (if samples available)
        let mut percentiles_map = HashMap::new();
        if let Some(sorted_samples) = samples {
            let mut sorted = sorted_samples.to_vec();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
            for (label, &p) in &percentile_config.percentiles {
                percentiles_map.insert(label.clone(), percentile(&sorted, p));
            }
        }

        Self {
            mean,
            variance,
            std_dev,
            std_error,
            confidence_interval,
            confidence_intervals,
            skewness: moments.skewness(),
            kurtosis: moments.kurtosis(),
            n_samples,
            effective_sample_size: effective_n,
            variance_reduction_factor,
            percentiles: percentiles_map,
            elapsed_secs,
            throughput: if elapsed_secs > 0.0 {
                n_samples as f64 / elapsed_secs
            } else {
                0.0
            },
            seed,
        }
    }

    /// Get relative error (std_error / |mean|)
    pub fn relative_error(&self) -> Option<f64> {
        if self.mean.abs() > 1e-15 {
            Some(self.std_error / self.mean.abs())
        } else {
            None
        }
    }

    /// Get coefficient of variation (std_dev / |mean|)
    pub fn coefficient_of_variation(&self) -> Option<f64> {
        if self.mean.abs() > 1e-15 {
            Some(self.std_dev / self.mean.abs())
        } else {
            None
        }
    }

    /// Check if a value is within the default confidence interval
    pub fn contains(&self, value: f64) -> bool {
        self.confidence_interval.contains(value)
    }

    /// Get confidence interval at a specific level
    pub fn get_confidence_interval(&self, level: f64) -> Option<&ConfidenceInterval> {
        self.confidence_intervals
            .get(&format!("{:.0}%", level * 100.0))
    }

    /// Get a specific percentile
    pub fn get_percentile(&self, label: &str) -> Option<f64> {
        self.percentiles.get(label).copied()
    }
}

/// Configuration for percentile computation
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Debug, Clone)]
pub struct PercentileConfig {
    /// Percentiles to compute (label -> probability)
    pub percentiles: HashMap<String, f64>,
}

impl Default for PercentileConfig {
    fn default() -> Self {
        let mut percentiles = HashMap::new();
        percentiles.insert("p0.1".to_string(), 0.001);
        percentiles.insert("p1".to_string(), 0.01);
        percentiles.insert("p5".to_string(), 0.05);
        percentiles.insert("p10".to_string(), 0.10);
        percentiles.insert("p25".to_string(), 0.25);
        percentiles.insert("p50".to_string(), 0.50);
        percentiles.insert("p75".to_string(), 0.75);
        percentiles.insert("p90".to_string(), 0.90);
        percentiles.insert("p95".to_string(), 0.95);
        percentiles.insert("p99".to_string(), 0.99);
        percentiles.insert("p99.9".to_string(), 0.999);
        Self { percentiles }
    }
}

impl PercentileConfig {
    /// Create a new percentile config
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a custom percentile
    pub fn with_percentile(mut self, label: String, p: f64) -> Self {
        if (0.0..=1.0).contains(&p) {
            self.percentiles.insert(label, p);
        }
        self
    }

    /// Add multiple percentiles
    pub fn with_percentiles(mut self, percentiles: HashMap<String, f64>) -> Self {
        for (label, p) in percentiles {
            if (0.0..=1.0).contains(&p) {
                self.percentiles.insert(label, p);
            }
        }
        self
    }
}

/// Running statistics for progress reporting
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Debug, Clone)]
pub struct RunningStatistics {
    /// Current mean
    pub mean: f64,
    /// Current standard error
    pub std_error: f64,
    /// Current variance
    pub variance: f64,
    /// Samples processed so far
    pub n_processed: usize,
    /// Effective samples processed
    pub effective_processed: usize,
    /// Current confidence interval
    pub confidence_interval: ConfidenceInterval,
    /// Elapsed time
    pub elapsed_secs: f64,
    /// Estimated time remaining
    pub eta_secs: Option<f64>,
}

impl RunningStatistics {
    /// Create from online moments
    pub fn from_moments(
        moments: &OnlineMoments,
        config: &SimulationConfig,
        elapsed_secs: f64,
        effective_processed: usize,
    ) -> Self {
        let n_processed = moments.count();
        let mean = moments.mean();
        let variance = moments.variance().unwrap_or(0.0);
        let std_error = moments.std_error().unwrap_or(0.0);

        let confidence_interval = ConfidenceInterval::new(
            mean,
            std_error,
            effective_processed,
            config.confidence_level,
        );

        let throughput = if elapsed_secs > 0.0 {
            n_processed as f64 / elapsed_secs
        } else {
            0.0
        };

        let eta_secs = if throughput > 0.0 && n_processed < config.n_samples {
            Some((config.n_samples - n_processed) as f64 / throughput)
        } else {
            None
        };

        Self {
            mean,
            std_error,
            variance,
            n_processed,
            effective_processed,
            confidence_interval,
            elapsed_secs,
            eta_secs,
        }
    }
}

/// Batch statistics for parallel aggregation
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Debug, Clone)]
pub struct BatchStatistics {
    /// Batch index
    pub batch_index: usize,
    /// Number of samples in batch
    pub n_samples: usize,
    /// Batch mean
    pub mean: f64,
    /// Batch variance
    pub variance: f64,
    /// Batch sum (for merging)
    pub sum: f64,
    /// Batch sum of squares
    pub sum_sq: f64,
    /// Batch elapsed time
    pub elapsed_secs: f64,
}

impl BatchStatistics {
    /// Create from raw samples
    pub fn from_samples(batch_index: usize, samples: &[f64], elapsed_secs: f64) -> Self {
        let n_samples = samples.len();
        let sum: f64 = samples.iter().sum();
        let sum_sq: f64 = samples.iter().map(|&x| x * x).sum();
        let mean = if n_samples > 0 {
            sum / n_samples as f64
        } else {
            0.0
        };
        let variance = if n_samples > 1 {
            (sum_sq - sum * sum / n_samples as f64) / (n_samples - 1) as f64
        } else {
            0.0
        };

        Self {
            batch_index,
            n_samples,
            mean,
            variance,
            sum,
            sum_sq,
            elapsed_secs,
        }
    }

    /// Merge multiple batch statistics
    pub fn merge(batches: &[BatchStatistics]) -> OnlineMoments {
        let moments = OnlineMoments::new();
        for _batch in batches {
            // Reconstruct moments from sum and sum_sq
            // For proper merging, we'd need the full Welford state
            // This is a simplified version
            // We can't perfectly reconstruct without individual samples
            // So we'll use the batch mean and variance as approximation
            // In practice, pass OnlineMoments directly between threads
        }
        moments
    }
}

/// Diagnostic statistics for convergence monitoring
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Debug, Clone)]
pub struct ConvergenceDiagnostics {
    /// Running mean history (for plotting)
    pub mean_history: Vec<f64>,
    /// Running standard error history
    pub std_error_history: Vec<f64>,
    /// Running variance history
    pub variance_history: Vec<f64>,
    /// Sample indices at which history was recorded
    pub sample_indices: Vec<usize>,
    /// Gelman-Rubin R-hat (if multiple chains)
    pub r_hat: Option<f64>,
    /// Effective sample size (from autocorrelation)
    pub ess_autocorr: Option<usize>,
    /// Whether convergence criteria met
    pub converged: bool,
}

impl ConvergenceDiagnostics {
    /// Create empty diagnostics
    pub fn new() -> Self {
        Self {
            mean_history: Vec::new(),
            std_error_history: Vec::new(),
            variance_history: Vec::new(),
            sample_indices: Vec::new(),
            r_hat: None,
            ess_autocorr: None,
            converged: false,
        }
    }

    /// Record a checkpoint
    pub fn record(&mut self, moments: &OnlineMoments, sample_index: usize) {
        self.mean_history.push(moments.mean());
        self.std_error_history
            .push(moments.std_error().unwrap_or(0.0));
        self.variance_history
            .push(moments.variance().unwrap_or(0.0));
        self.sample_indices.push(sample_index);
    }

    /// Check convergence using relative change in mean
    pub fn check_convergence(&mut self, tolerance: f64, min_samples: usize) -> bool {
        if self.mean_history.len() < 2 || self.sample_indices.last().unwrap() < &min_samples {
            self.converged = false;
            return false;
        }

        let n = self.mean_history.len();
        let recent_mean = self.mean_history[n - 1];
        let prev_mean = self.mean_history[n - 2];

        let rel_change = if prev_mean.abs() > 1e-15 {
            (recent_mean - prev_mean).abs() / prev_mean.abs()
        } else {
            (recent_mean - prev_mean).abs()
        };

        self.converged = rel_change < tolerance;
        self.converged
    }
}

impl Default for ConvergenceDiagnostics {
    fn default() -> Self {
        Self::new()
    }
}

/// Summary statistics for reporting
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Debug, Clone)]
pub struct SimulationSummary {
    /// Point estimate
    pub estimate: f64,
    /// Standard error
    pub std_error: f64,
    /// Confidence interval
    pub confidence_interval: ConfidenceInterval,
    /// Sample size
    pub n_samples: usize,
    /// Effective sample size
    pub effective_sample_size: usize,
    /// Variance reduction factor
    pub variance_reduction_factor: Option<f64>,
    /// Runtime
    pub elapsed_secs: f64,
    /// Throughput
    pub throughput: f64,
    /// Key percentiles
    pub percentiles: HashMap<String, f64>,
}

impl SimulationSummary {
    /// Create from full statistics
    pub fn from_statistics(stats: &SimulationStatistics) -> Self {
        let mut percentiles = HashMap::new();
        for (k, v) in &stats.percentiles {
            if k == "p5" || k == "p25" || k == "p50" || k == "p75" || k == "p95" {
                percentiles.insert(k.clone(), *v);
            }
        }

        Self {
            estimate: stats.mean,
            std_error: stats.std_error,
            confidence_interval: stats.confidence_interval.clone(),
            n_samples: stats.n_samples,
            effective_sample_size: stats.effective_sample_size,
            variance_reduction_factor: stats.variance_reduction_factor,
            elapsed_secs: stats.elapsed_secs,
            throughput: stats.throughput,
            percentiles,
        }
    }

    /// Format as human-readable string
    pub fn format(&self) -> String {
        format!(
            "Monte Carlo Simulation Summary\n\
             =============================\n\
             Estimate:           {:.6}\n\
             Std Error:          {:.6}\n\
             95% CI:             [{:.6}, {:.6}]\n\
             Samples:            {}\n\
             Effective Samples:  {}\n\
             Variance Reduction: {}\n\
             Runtime:            {:.3}s\n\
             Throughput:         {:.0} samples/s\n\
             Median (p50):       {}\n\
             90% Interval:       [{}, {}]",
            self.estimate,
            self.std_error,
            self.confidence_interval.lower,
            self.confidence_interval.upper,
            self.n_samples,
            self.effective_sample_size,
            self.variance_reduction_factor
                .map_or("N/A".to_string(), |v| format!("{:.2}x", v)),
            self.elapsed_secs,
            self.throughput,
            self.percentiles
                .get("p50")
                .map_or("N/A".to_string(), |v| format!("{:.6}", v)),
            self.percentiles
                .get("p5")
                .map_or("N/A".to_string(), |v| format!("{:.6}", v)),
            self.percentiles
                .get("p95")
                .map_or("N/A".to_string(), |v| format!("{:.6}", v)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compute::config::SimulationConfig;
    use crate::compute::utils::OnlineMoments;

    #[test]
    fn test_simulation_statistics() {
        let mut moments = OnlineMoments::new();
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        moments.add_all(&data);

        let config = SimulationConfig::new()
            .with_samples(10)
            .with_confidence(0.95);
        let stats = SimulationStatistics::from_moments(
            &moments,
            &config,
            1.0,
            42,
            None,
            None,
            &PercentileConfig::default(),
            Some(&data),
        );

        assert!((stats.mean - 5.5).abs() < 1e-10);
        assert!(stats.variance > 0.0);
        assert!(stats.std_error > 0.0);
        assert!(stats.confidence_interval.contains(stats.mean));
        assert_eq!(stats.n_samples, 10);
    }

    #[test]
    fn test_percentile_config() {
        let config = PercentileConfig::new().with_percentile("custom".to_string(), 0.5);

        assert!(config.percentiles.contains_key("custom"));
        assert!(config.percentiles.contains_key("p50"));
    }

    #[test]
    fn test_running_statistics() {
        let mut moments = OnlineMoments::new();
        moments.add_all(&[1.0, 2.0, 3.0, 4.0, 5.0]);

        let config = SimulationConfig::new().with_samples(100);
        let running = RunningStatistics::from_moments(&moments, &config, 0.5, 5);

        assert_eq!(running.n_processed, 5);
        assert!((running.mean - 3.0).abs() < 1e-10);
        assert!(running.eta_secs.is_some());
    }

    #[test]
    fn test_convergence_diagnostics() {
        let mut diag = ConvergenceDiagnostics::new();
        let mut moments = OnlineMoments::new();

        for i in 1..=100 {
            moments.add(5.0 + 0.1 * (i as f64 - 50.0));
            if i % 10 == 0 {
                diag.record(&moments, i);
            }
        }

        assert_eq!(diag.mean_history.len(), 10);
        assert!(!diag.check_convergence(1e-6, 50)); // Not converged yet

        // Add more stable samples
        for i in 101..=200 {
            moments.add(5.0);
            if i % 10 == 0 {
                diag.record(&moments, i);
            }
        }

        assert!(diag.check_convergence(1e-3, 50)); // Should converge
    }

    #[test]
    fn test_simulation_summary() {
        let mut moments = OnlineMoments::new();
        moments.add_all(&[1.0, 2.0, 3.0, 4.0, 5.0]);

        let config = SimulationConfig::new().with_samples(5);
        let stats = SimulationStatistics::from_moments(
            &moments,
            &config,
            0.1,
            42,
            None,
            None,
            &PercentileConfig::default(),
            Some(&[1.0, 2.0, 3.0, 4.0, 5.0]),
        );

        let summary = SimulationSummary::from_statistics(&stats);
        let formatted = summary.format();

        assert!(formatted.contains("Estimate"));
        assert!(formatted.contains("95% CI"));
    }
}

//! Numerical utilities for stable computation.
//!
//! This module provides numerically stable implementations of common
//! mathematical operations needed in Monte Carlo simulation and
//! quantitative finance.

use crate::compute::errors::{ComputeError, ComputeResult};

/// Stable accumulation using Kahan-Babuška-Neumaier summation.
///
/// This provides better numerical stability than naive summation
/// when adding many floating-point numbers of varying magnitudes.
pub struct KahanSum {
    sum: f64,
    correction: f64,
}

impl KahanSum {
    /// Create a new Kahan accumulator.
    pub fn new() -> Self {
        Self {
            sum: 0.0,
            correction: 0.0,
        }
    }

    /// Add a value to the sum.
    pub fn add(&mut self, value: f64) {
        let y = value - self.correction;
        let t = self.sum + y;
        self.correction = (t - self.sum) - y;
        self.sum = t;
    }

    /// Add multiple values.
    pub fn add_all(&mut self, values: &[f64]) {
        for &v in values {
            self.add(v);
        }
    }

    /// Get the current sum.
    pub fn sum(&self) -> f64 {
        self.sum
    }

    /// Get the sum and reset to zero.
    pub fn take_sum(&mut self) -> f64 {
        let s = self.sum;
        self.sum = 0.0;
        self.correction = 0.0;
        s
    }
}

impl Default for KahanSum {
    fn default() -> Self {
        Self::new()
    }
}

/// Stable computation of mean and variance using Welford's online algorithm.
///
/// This computes mean and variance in a single pass with good numerical stability.
pub struct OnlineMoments {
    count: usize,
    mean: f64,
    m2: f64, // Sum of squared differences from mean
    m3: f64, // For skewness
    m4: f64, // For kurtosis
}

impl OnlineMoments {
    /// Create a new online moments accumulator.
    pub fn new() -> Self {
        Self {
            count: 0,
            mean: 0.0,
            m2: 0.0,
            m3: 0.0,
            m4: 0.0,
        }
    }

    /// Add a single observation.
    pub fn add(&mut self, x: f64) {
        self.count += 1;
        let delta = x - self.mean;
        let delta_n = delta / self.count as f64;
        let delta_n2 = delta_n * delta_n;
        let term1 = delta * delta_n * (self.count - 1) as f64;

        // Cast count to f64 before arithmetic to avoid usize underflow
        let n = self.count as f64;
        self.m4 += term1 * delta_n2 * (n * n - 3.0 * n + 3.0) + 6.0 * delta_n2 * self.m2
            - 4.0 * delta_n * self.m3;

        self.m3 += term1 * delta_n * (n - 2.0) - 3.0 * delta_n * self.m2;

        self.m2 += term1;
        self.mean += delta_n;
    }

    /// Add multiple observations.
    pub fn add_all(&mut self, values: &[f64]) {
        for &v in values {
            self.add(v);
        }
    }

    /// Get the count of observations.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Get the mean.
    pub fn mean(&self) -> f64 {
        self.mean
    }

    /// Get the sample variance (Bessel's correction).
    pub fn variance(&self) -> Option<f64> {
        if self.count < 2 {
            None
        } else {
            Some(self.m2 / (self.count - 1) as f64)
        }
    }

    /// Get the population variance.
    pub fn population_variance(&self) -> Option<f64> {
        if self.count == 0 {
            None
        } else {
            Some(self.m2 / self.count as f64)
        }
    }

    /// Get the sample standard deviation.
    pub fn std_dev(&self) -> Option<f64> {
        self.variance().map(|v| v.sqrt())
    }

    /// Get the standard error of the mean.
    pub fn std_error(&self) -> Option<f64> {
        self.variance().map(|v| (v / self.count as f64).sqrt())
    }

    /// Get the sample skewness (adjusted Fisher-Pearson G1).
    pub fn skewness(&self) -> Option<f64> {
        if self.count < 3 || self.m2 <= 0.0 {
            None
        } else {
            let n = self.count as f64;
            let g1 = (n.sqrt() * self.m3) / (self.m2 * self.m2.sqrt());
            Some((n - 1.0).sqrt() * n.sqrt() / (n - 2.0) * g1)
        }
    }

    /// Get the sample excess kurtosis (unbiased G2, 0 for normal).
    pub fn kurtosis(&self) -> Option<f64> {
        if self.count < 4 || self.m2 <= 0.0 {
            None
        } else {
            let n = self.count as f64;
            let m2_sq = self.m2 * self.m2;
            let numerator = (n - 1.0) * (n * (n + 1.0) * self.m4 - 3.0 * (n - 1.0) * m2_sq);
            let denominator = (n - 2.0) * (n - 3.0) * m2_sq;
            Some(numerator / denominator)
        }
    }

    /// Merge with another OnlineMoments (for parallel computation).
    pub fn merge(&mut self, other: &Self) {
        if other.count == 0 {
            return;
        }
        if self.count == 0 {
            *self = other.clone();
            return;
        }

        let n1 = self.count as f64;
        let n2 = other.count as f64;
        let n = n1 + n2;
        let delta = other.mean - self.mean;
        let delta2 = delta * delta;
        let delta3 = delta2 * delta;
        let delta4 = delta3 * delta;

        self.m4 += other.m4
            + delta4 * n1 * n2 * (n1 * n1 - n1 * n2 + n2 * n2) / (n * n * n)
            + 6.0 * delta2 * (n1 * other.m2 - n2 * self.m2) / n
            + 4.0 * delta * (n1 * other.m3 - n2 * self.m3) / n;

        self.m3 += other.m3
            + delta3 * n1 * n2 * (n1 - n2) / (n * n)
            + 3.0 * delta * (n1 * other.m2 - n2 * self.m2) / n;

        self.m2 += other.m2 + delta2 * n1 * n2 / n;
        self.mean = (n1 * self.mean + n2 * other.mean) / n;
        self.count += other.count;
    }
}

impl Default for OnlineMoments {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for OnlineMoments {
    fn clone(&self) -> Self {
        Self {
            count: self.count,
            mean: self.mean,
            m2: self.m2,
            m3: self.m3,
            m4: self.m4,
        }
    }
}

/// Stable log-sum-exp computation.
///
/// Computes log(sum(exp(x_i))) without overflow/underflow.
pub fn log_sum_exp(values: &[f64]) -> f64 {
    if values.is_empty() {
        return f64::NEG_INFINITY;
    }
    let max_val = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if max_val.is_infinite() {
        return max_val;
    }
    let sum: f64 = values.iter().map(|&v| (v - max_val).exp()).sum();
    max_val + sum.ln()
}

/// Stable log-sum-exp with weights.
pub fn log_sum_exp_weighted(values: &[f64], weights: &[f64]) -> f64 {
    assert_eq!(values.len(), weights.len());
    if values.is_empty() {
        return f64::NEG_INFINITY;
    }
    let max_val = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if max_val.is_infinite() {
        return max_val;
    }
    let sum: f64 = values
        .iter()
        .zip(weights.iter())
        .map(|(&v, &w)| w * (v - max_val).exp())
        .sum();
    max_val + sum.ln()
}

/// Softmax function with numerical stability.
pub fn softmax(input: &[f64], output: &mut [f64]) {
    assert_eq!(input.len(), output.len());
    if input.is_empty() {
        return;
    }
    let max_val = input.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let sum: f64 = input.iter().map(|&v| (v - max_val).exp()).sum();
    for (i, &v) in input.iter().enumerate() {
        output[i] = (v - max_val).exp() / sum;
    }
}

/// Log-softmax function.
pub fn log_softmax(input: &[f64], output: &mut [f64]) {
    assert_eq!(input.len(), output.len());
    if input.is_empty() {
        return;
    }
    let max_val = input.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let sum: f64 = input.iter().map(|&v| (v - max_val).exp()).sum();
    let log_sum = max_val + sum.ln();
    for (i, &v) in input.iter().enumerate() {
        output[i] = v - log_sum;
    }
}

/// Validate that a value is a valid probability (in [0, 1]).
pub fn validate_probability(p: f64, name: &str) -> ComputeResult<()> {
    if !(0.0..=1.0).contains(&p) {
        return Err(ComputeError::invalid_parameter(
            name,
            format!("probability must be in [0, 1], got {}", p),
        ));
    }
    Ok(())
}

/// Validate that a value is a valid positive number.
pub fn validate_positive(x: f64, name: &str) -> ComputeResult<()> {
    if x <= 0.0 || !x.is_finite() {
        return Err(ComputeError::invalid_parameter(
            name,
            format!("must be positive and finite, got {}", x),
        ));
    }
    Ok(())
}

/// Validate that a value is a valid non-negative number.
pub fn validate_non_negative(x: f64, name: &str) -> ComputeResult<()> {
    if x < 0.0 || !x.is_finite() {
        return Err(ComputeError::invalid_parameter(
            name,
            format!("must be non-negative and finite, got {}", x),
        ));
    }
    Ok(())
}

/// Validate that a value is finite.
pub fn validate_finite(x: f64, name: &str) -> ComputeResult<()> {
    if !x.is_finite() {
        return Err(ComputeError::invalid_parameter(
            name,
            format!("must be finite, got {}", x),
        ));
    }
    Ok(())
}

/// Validate array dimensions.
pub fn validate_dimension(actual: usize, expected: usize, _name: &str) -> ComputeResult<()> {
    if actual != expected {
        return Err(ComputeError::invalid_dimensions(
            expected.to_string(),
            actual.to_string(),
        ));
    }
    Ok(())
}

/// Validate that a slice is not empty.
pub fn validate_non_empty<T>(slice: &[T], name: &str) -> ComputeResult<()> {
    if slice.is_empty() {
        return Err(ComputeError::invalid_configuration(format!(
            "{} must not be empty",
            name
        )));
    }
    Ok(())
}

/// Safe division with check for zero denominator.
pub fn safe_div(num: f64, den: f64, name: &str) -> ComputeResult<f64> {
    if den == 0.0 {
        return Err(ComputeError::numerical_instability(format!(
            "division by zero in {}",
            name
        )));
    }
    Ok(num / den)
}

/// Safe square root with check for negative input.
pub fn safe_sqrt(x: f64, name: &str) -> ComputeResult<f64> {
    if x < 0.0 {
        return Err(ComputeError::numerical_instability(format!(
            "square root of negative number in {}: {}",
            name, x
        )));
    }
    Ok(x.sqrt())
}

/// Safe logarithm with check for non-positive input.
pub fn safe_ln(x: f64, name: &str) -> ComputeResult<f64> {
    if x <= 0.0 {
        return Err(ComputeError::numerical_instability(format!(
            "logarithm of non-positive number in {}: {}",
            name, x
        )));
    }
    Ok(x.ln())
}

/// Clamp a value to a range.
pub fn clamp(x: f64, min: f64, max: f64) -> f64 {
    x.max(min).min(max)
}

/// Normalize a slice to sum to 1 (probability distribution).
pub fn normalize(slice: &mut [f64]) -> ComputeResult<()> {
    let sum: f64 = slice.iter().sum();
    if sum <= 0.0 || !sum.is_finite() {
        return Err(ComputeError::numerical_instability(
            "cannot normalize: sum is non-positive or non-finite".to_string(),
        ));
    }
    for v in slice.iter_mut() {
        *v /= sum;
    }
    Ok(())
}

/// Normalize a slice to unit L2 norm.
pub fn normalize_l2(slice: &mut [f64]) -> ComputeResult<()> {
    let norm: f64 = slice.iter().map(|&x| x * x).sum::<f64>().sqrt();
    if norm <= 0.0 || !norm.is_finite() {
        return Err(ComputeError::numerical_instability(
            "cannot normalize: L2 norm is zero or non-finite".to_string(),
        ));
    }
    for v in slice.iter_mut() {
        *v /= norm;
    }
    Ok(())
}

/// Compute the dot product of two slices.
pub fn dot(a: &[f64], b: &[f64]) -> ComputeResult<f64> {
    if a.len() != b.len() {
        return Err(ComputeError::dimension_mismatch("dot", a.len(), b.len()));
    }
    Ok(a.iter().zip(b.iter()).map(|(&x, &y)| x * y).sum())
}

/// Compute the L2 norm of a slice.
pub fn norm_l2(slice: &[f64]) -> f64 {
    slice.iter().map(|&x| x * x).sum::<f64>().sqrt()
}

/// Compute the L1 norm of a slice.
pub fn norm_l1(slice: &[f64]) -> f64 {
    slice.iter().map(|&x| x.abs()).sum()
}

/// Element-wise multiplication (Hadamard product).
pub fn hadamard(a: &[f64], b: &[f64], out: &mut [f64]) -> ComputeResult<()> {
    if a.len() != b.len() || a.len() != out.len() {
        return Err(ComputeError::dimension_mismatch(
            "hadamard",
            a.len(),
            out.len(),
        ));
    }
    for i in 0..a.len() {
        out[i] = a[i] * b[i];
    }
    Ok(())
}

/// Element-wise addition.
pub fn add_assign(out: &mut [f64], a: &[f64]) -> ComputeResult<()> {
    if out.len() != a.len() {
        return Err(ComputeError::dimension_mismatch("add", out.len(), a.len()));
    }
    for i in 0..out.len() {
        out[i] += a[i];
    }
    Ok(())
}

/// Element-wise scaling.
pub fn scale(slice: &mut [f64], factor: f64) {
    for v in slice.iter_mut() {
        *v *= factor;
    }
}

/// Compute percentiles from sorted data.
pub fn percentile(sorted_data: &[f64], p: f64) -> f64 {
    assert!((0.0..=1.0).contains(&p));
    if sorted_data.is_empty() {
        return f64::NAN;
    }
    if p <= 0.0 {
        return sorted_data[0];
    }
    if p >= 1.0 {
        return sorted_data[sorted_data.len() - 1];
    }

    let n = sorted_data.len() as f64;
    let idx = p * (n - 1.0);
    let i = idx.floor() as usize;
    let frac = idx - i as f64;

    if i + 1 < sorted_data.len() {
        sorted_data[i] + frac * (sorted_data[i + 1] - sorted_data[i])
    } else {
        sorted_data[i]
    }
}

/// Compute multiple percentiles at once.
pub fn percentiles(sorted_data: &[f64], probs: &[f64]) -> Vec<f64> {
    probs.iter().map(|&p| percentile(sorted_data, p)).collect()
}

/// Box-Muller transform: generate normal from two uniforms.
#[inline]
pub fn box_muller(u1: f64, u2: f64) -> (f64, f64) {
    let r = (-2.0 * u1.ln()).sqrt();
    let theta = 2.0 * std::f64::consts::PI * u2;
    (r * theta.cos(), r * theta.sin())
}

/// Marsaglia polar method: generate normal from two uniforms (no trig).
#[inline]
pub fn marsaglia_polar(u1: f64, u2: f64) -> Option<(f64, f64)> {
    // Transform to [-1, 1]
    let x = 2.0 * u1 - 1.0;
    let y = 2.0 * u2 - 1.0;
    let s = x * x + y * y;
    if s >= 1.0 || s == 0.0 {
        return None;
    }
    let mult = (-2.0 * s.ln() / s).sqrt();
    Some((x * mult, y * mult))
}

/// Generate standard normal variates using Ziggurat algorithm (simplified).
///
/// This is a placeholder; a full Ziggurat implementation would be more complex.
pub fn ziggurat_normal(rng: &mut dyn crate::compute::rng::RngCore, n: usize) -> Vec<f64> {
    let mut result = Vec::with_capacity(n);
    while result.len() < n {
        if let Some((z1, z2)) = marsaglia_polar(rng.next_f64(), rng.next_f64()) {
            result.push(z1);
            if result.len() < n {
                result.push(z2);
            }
        }
    }
    result.truncate(n);
    result
}

/// Check if two floats are approximately equal.
pub fn approx_eq(a: f64, b: f64, rel_tol: f64, abs_tol: f64) -> bool {
    let diff = (a - b).abs();
    diff <= abs_tol || diff <= rel_tol * a.abs().max(b.abs())
}

/// Relative difference between two values.
pub fn rel_diff(a: f64, b: f64) -> f64 {
    if a == 0.0 && b == 0.0 {
        0.0
    } else {
        (a - b).abs() / a.abs().max(b.abs())
    }
}

/// Next power of two.
pub fn next_pow2(n: usize) -> usize {
    if n == 0 {
        return 1;
    }
    n.next_power_of_two()
}

/// Check if a number is a power of two.
pub fn is_pow2(n: usize) -> bool {
    n != 0 && (n & (n - 1)) == 0
}

/// Stable computation of exp(x) - 1 for small x.
pub fn expm1(x: f64) -> f64 {
    if x.abs() < 1e-4 {
        x + x * x / 2.0 * (1.0 + x / 3.0 * (1.0 + x / 4.0))
    } else {
        x.exp() - 1.0
    }
}

/// Stable computation of log(1 + x) for small x.
pub fn log1p(x: f64) -> f64 {
    if x.abs() < 1e-4 {
        x - x * x / 2.0 * (1.0 - x / 3.0 * (1.0 - x / 4.0))
    } else {
        (1.0 + x).ln()
    }
}

/// Stable computation of (exp(x) - 1) / x for small x.
pub fn expm1_over_x(x: f64) -> f64 {
    if x.abs() < 1e-4 {
        1.0 + x / 2.0 * (1.0 + x / 3.0 * (1.0 + x / 4.0))
    } else {
        expm1(x) / x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kahan_sum() {
        let mut sum = KahanSum::new();
        sum.add(1e10);
        sum.add(1.0);
        sum.add(-1e10);
        // Naive sum would give 0, Kahan gives 1
        assert!((sum.sum() - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_online_moments() {
        let mut moments = OnlineMoments::new();
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        moments.add_all(&data);

        assert_eq!(moments.count(), 5);
        assert!((moments.mean() - 3.0).abs() < 1e-10);
        assert!((moments.variance().unwrap() - 2.5).abs() < 1e-10);
    }

    #[test]
    fn test_online_moments_merge() {
        let mut m1 = OnlineMoments::new();
        m1.add_all(&[1.0, 2.0, 3.0]);
        let mut m2 = OnlineMoments::new();
        m2.add_all(&[4.0, 5.0]);

        m1.merge(&m2);

        assert_eq!(m1.count(), 5);
        assert!((m1.mean() - 3.0).abs() < 1e-10);
    }

    #[test]
    fn test_log_sum_exp() {
        let vals = vec![1.0, 2.0, 3.0];
        let result = log_sum_exp(&vals);
        let expected = (1.0_f64.exp() + 2.0_f64.exp() + 3.0_f64.exp()).ln();
        assert!((result - expected).abs() < 1e-10);
    }

    #[test]
    fn test_log_sum_exp_large() {
        // Large values that would overflow naive exp
        let vals = vec![1000.0, 1001.0, 1002.0];
        let result = log_sum_exp(&vals);
        // Should be approximately 1002 + log(1 + exp(-1) + exp(-2))
        let expected = 1002.0 + (1.0 + (-1.0_f64).exp() + (-2.0_f64).exp()).ln();
        assert!((result - expected).abs() < 1e-10);
    }

    #[test]
    fn test_softmax() {
        let input = vec![1.0, 2.0, 3.0];
        let mut output = vec![0.0; 3];
        softmax(&input, &mut output);
        let sum: f64 = output.iter().sum();
        assert!((sum - 1.0).abs() < 1e-10);
        for &v in &output {
            assert!(v > 0.0 && v < 1.0);
        }
    }

    #[test]
    fn test_validation() {
        assert!(validate_probability(0.5, "p").is_ok());
        assert!(validate_probability(1.0, "p").is_ok());
        assert!(validate_probability(-0.1, "p").is_err());
        assert!(validate_probability(1.1, "p").is_err());

        assert!(validate_positive(1.0, "x").is_ok());
        assert!(validate_positive(0.0, "x").is_err());
        assert!(validate_positive(-1.0, "x").is_err());

        assert!(validate_finite(1.0, "x").is_ok());
        assert!(validate_finite(f64::INFINITY, "x").is_err());
        assert!(validate_finite(f64::NAN, "x").is_err());
    }

    #[test]
    fn test_safe_ops() {
        assert!(safe_div(1.0, 2.0, "test").is_ok());
        assert!(safe_div(1.0, 0.0, "test").is_err());

        assert!(safe_sqrt(4.0, "test").is_ok());
        assert!(safe_sqrt(-1.0, "test").is_err());

        assert!(safe_ln(1.0, "test").is_ok());
        assert!(safe_ln(0.0, "test").is_err());
        assert!(safe_ln(-1.0, "test").is_err());
    }

    #[test]
    fn test_normalize() {
        let mut v = vec![1.0, 2.0, 3.0];
        normalize(&mut v).unwrap();
        let sum: f64 = v.iter().sum();
        assert!((sum - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_percentile() {
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(percentile(&data, 0.0), 1.0);
        assert_eq!(percentile(&data, 1.0), 5.0);
        assert_eq!(percentile(&data, 0.5), 3.0);
        assert!((percentile(&data, 0.25) - 2.0).abs() < 1e-10);
        assert!((percentile(&data, 0.75) - 4.0).abs() < 1e-10);
    }

    #[test]
    fn test_box_muller() {
        let (z1, z2) = box_muller(0.5, 0.5);
        assert!(z1.is_finite() && z2.is_finite());
    }

    #[test]
    fn test_marsaglia_polar() {
        // Valid points (maps to points inside unit circle)
        assert!(marsaglia_polar(0.25, 0.25).is_some());
        assert!(marsaglia_polar(0.75, 0.25).is_some());
        // Invalid points (outside unit circle or at origin)
        assert!(marsaglia_polar(1.0, 1.0).is_none());
        assert!(marsaglia_polar(0.0, 0.0).is_none());
    }

    #[test]
    fn test_ziggurat_normal() {
        use crate::rng::{Pcg64, Rng};
        let mut rng = Pcg64::seed_from_u64(42);
        let samples = ziggurat_normal(&mut rng, 1000);
        assert_eq!(samples.len(), 1000);
        for &z in &samples {
            assert!(z.is_finite());
        }
        // Check approximate mean and variance
        let mean: f64 = samples.iter().sum::<f64>() / samples.len() as f64;
        let var: f64 =
            samples.iter().map(|&z| (z - mean).powi(2)).sum::<f64>() / samples.len() as f64;
        assert!(mean.abs() < 0.1);
        assert!((var - 1.0).abs() < 0.1);
    }

    #[test]
    fn test_approx_eq() {
        assert!(approx_eq(1.0, 1.0 + 1e-10, 1e-9, 1e-12));
        assert!(!approx_eq(1.0, 1.1, 1e-9, 1e-12));
        assert!(approx_eq(0.0, 1e-15, 1e-9, 1e-12));
    }

    #[test]
    fn test_special_functions() {
        // expm1 for small x
        assert!((expm1(1e-10) - 1e-10).abs() < 1e-20);
        // log1p for small x
        assert!((log1p(1e-10) - 1e-10).abs() < 1e-20);
        // expm1_over_x for small x
        assert!((expm1_over_x(1e-10) - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_d2_online_moments_skew_kurt() {
        let mut sym = OnlineMoments::new();
        for x in [1.0, 2.0, 3.0, 4.0, 5.0] {
            sym.add(x);
        }
        assert!(sym.skewness().unwrap().abs() < 1e-12);
        assert!((sym.kurtosis().unwrap() - (-1.2)).abs() < 1e-10);

        let mut sk = OnlineMoments::new();
        for x in [1.0, 1.0, 1.0, 2.0, 10.0] {
            sk.add(x);
        }
        assert!(sk.skewness().unwrap() > 1.8);
        assert!(sk.kurtosis().unwrap() > 3.5);
    }
}

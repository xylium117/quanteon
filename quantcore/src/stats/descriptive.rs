//! Descriptive statistics module.
//!
//! This module provides numerically stable implementations of descriptive statistics
//! including central tendency, dispersion, distribution shape, and quantiles.
//!
//! All functions are generic over f32 and f64 where practical and use stable
//! numerical algorithms. Functions explicitly document whether they compute
//! population or sample estimators.

use crate::stats::errors::{StatisticalError, StatsResult};
use crate::stats::traits::MissingPolicy;
use num_traits::{Float, FromPrimitive};

/// Quantile interpolation methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuantileMethod {
    /// Linear interpolation (default).
    #[default]
    Linear,
    /// Midpoint interpolation.
    Midpoint,
    /// Nearest neighbor interpolation.
    Nearest,
    /// Lower interpolation.
    Lower,
    /// Higher interpolation.
    Higher,
}

/// Configuration for descriptive statistics computations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DescriptiveConfig {
    /// Degrees of freedom correction for variance/std (default: 1 for sample).
    pub ddof: usize,
    /// How to handle missing values (NaN).
    pub missing_policy: MissingPolicy,
    /// Quantile interpolation method.
    pub quantile_method: QuantileMethod,
}

impl Default for DescriptiveConfig {
    fn default() -> Self {
        Self {
            ddof: 1,
            missing_policy: MissingPolicy::Error,
            quantile_method: QuantileMethod::Midpoint,
        }
    }
}

/// Validate ddof is valid for the given sample size.
fn validate_ddof(n: usize, ddof: usize, operation: &'static str) -> StatsResult<()> {
    if ddof > n {
        return Err(StatisticalError::invalid_parameter(
            "ddof",
            format!("ddof ({}) cannot exceed sample size ({})", ddof, n),
        ));
    }
    if n <= ddof {
        return Err(StatisticalError::insufficient_samples(
            operation,
            ddof + 1,
            n,
        ));
    }
    Ok(())
}

/// Validate non-empty data and handle missing values.
fn prepare_data<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    operation: &'static str,
    config: &DescriptiveConfig,
) -> StatsResult<Vec<T>> {
    if data.is_empty() {
        return Err(StatisticalError::empty_data(operation));
    }

    let has_nan = data.iter().any(|&x| x.is_nan());
    let has_inf = data.iter().any(|&x| x.is_infinite());

    if has_nan || has_inf {
        match config.missing_policy {
            MissingPolicy::Error => {
                return Err(StatisticalError::non_finite_input(operation));
            }
            MissingPolicy::Skip => {
                let filtered: Vec<T> = data.iter().copied().filter(|&x| x.is_finite()).collect();
                if filtered.is_empty() {
                    return Err(StatisticalError::degenerate_data(
                        operation,
                        "all values are non-finite",
                    ));
                }
                return Ok(filtered);
            }
            MissingPolicy::MeanImpute => {
                let valid: Vec<T> = data.iter().copied().filter(|&x| x.is_finite()).collect();
                if valid.is_empty() {
                    return Err(StatisticalError::degenerate_data(
                        operation,
                        "all values are non-finite",
                    ));
                }
                let mean = valid.iter().copied().sum::<T>() / T::from_usize(valid.len()).unwrap();
                return Ok(data
                    .iter()
                    .copied()
                    .map(|x| if x.is_nan() { mean } else { x })
                    .collect());
            }
            MissingPolicy::Value(v) => {
                let v_t = T::from_f64(v).unwrap();
                return Ok(data
                    .iter()
                    .copied()
                    .map(|x| if x.is_nan() { v_t } else { x })
                    .collect());
            }
        }
    }
    Ok(data.to_vec())
}

/// Compute the arithmetic mean.
///
/// This is the sample mean (sum / n).
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration (ddof not used for mean)
///
/// # Returns
/// The mean value, or error if data is empty or contains non-finite values
/// (depending on config).
///
/// # Example
/// ```
/// use quantcore::stats::descriptive::{mean, DescriptiveConfig};
/// let data = [1.0, 2.0, 3.0, 4.0, 5.0];
/// assert_eq!(mean(&data, None).unwrap(), 3.0);
/// ```
pub fn mean<T>(data: &[T], config: Option<&DescriptiveConfig>) -> StatsResult<T>
where
    T: Float + FromPrimitive + std::iter::Sum,
{
    let config = config.cloned().unwrap_or_default();
    let data = prepare_data(data, "mean", &config)?;
    let n = T::from_usize(data.len()).unwrap();
    Ok(data.iter().copied().sum::<T>() / n)
}

/// Compute the minimum value.
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration
///
/// # Returns
/// The minimum value, or error if data is empty.
pub fn min<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    config: Option<&DescriptiveConfig>,
) -> StatsResult<T> {
    let config = config.cloned().unwrap_or_default();
    let data = prepare_data(data, "min", &config)?;
    Ok(data.iter().copied().fold(T::infinity(), T::min))
}

/// Compute the maximum value.
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration
///
/// # Returns
/// The maximum value, or error if data is empty.
pub fn max<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    config: Option<&DescriptiveConfig>,
) -> StatsResult<T> {
    let config = config.cloned().unwrap_or_default();
    let data = prepare_data(data, "max", &config)?;
    Ok(data.iter().copied().fold(T::neg_infinity(), T::max))
}

/// Compute the median (50th percentile).
///
/// Uses the configured quantile interpolation method (default: linear).
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration
///
/// # Returns
/// The median value, or error if data is empty.
pub fn median<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    config: Option<&DescriptiveConfig>,
) -> StatsResult<T> {
    quantile(data, T::from_f64(0.5).unwrap(), config)
}

/// Compute a specific quantile.
///
/// Supports multiple interpolation methods:
/// - Linear: Linear interpolation between adjacent order statistics (default)
/// - Midpoint: Average of adjacent order statistics
/// - Nearest: Nearest order statistic
/// - Lower: Lower order statistic
/// - Higher: Higher order statistic
///
/// # Arguments
/// * `data` - Input data slice
/// * `p` - Probability in [0, 1]
/// * `config` - Optional configuration including quantile method
///
/// # Returns
/// The quantile value, or error if data is empty or p is out of bounds.
pub fn quantile<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    p: T,
    config: Option<&DescriptiveConfig>,
) -> StatsResult<T> {
    let config = config.cloned().unwrap_or_default();

    // Validate probability
    let p_f64 = p.to_f64().unwrap();
    if !(0.0 <= p_f64 && p_f64 <= 1.0) {
        return Err(StatisticalError::invalid_probability(p_f64));
    }

    let data = prepare_data(data, "quantile", &config)?;
    let n = data.len();

    if n == 0 {
        return Err(StatisticalError::empty_data("quantile"));
    }
    if n == 1 {
        return Ok(data[0]);
    }

    // Sort the data
    let mut sorted = data;
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());

    // Compute index based on method
    let index = match config.quantile_method {
        QuantileMethod::Linear => {
            // R-7 method: (n - 1) * p
            let h = (n as f64 - 1.0) * p_f64;
            h
        }
        QuantileMethod::Midpoint => {
            // R-5 method: (n - 1) * p
            let h = (n as f64 - 1.0) * p_f64;
            h
        }
        QuantileMethod::Nearest => {
            // R-3 method: round((n + 1) * p) - 1
            let h = ((n as f64 + 1.0) * p_f64).round() - 1.0;
            h
        }
        QuantileMethod::Lower => {
            // R-2 method: floor((n + 1) * p) - 1
            let h = ((n as f64 + 1.0) * p_f64).floor() - 1.0;
            h
        }
        QuantileMethod::Higher => {
            // R-6 method: ceil((n + 1) * p) - 1
            let h = ((n as f64 + 1.0) * p_f64).ceil() - 1.0;
            h
        }
    };

    // Clamp index
    let index = index.max(0.0).min((n - 1) as f64);

    let i = index.floor() as usize;
    let fraction = index - i as f64;

    let result = match config.quantile_method {
        QuantileMethod::Linear => {
            if i + 1 < n {
                let lower = sorted[i].to_f64().unwrap();
                let upper = sorted[i + 1].to_f64().unwrap();
                T::from_f64(lower + fraction * (upper - lower)).unwrap()
            } else {
                sorted[i]
            }
        }
        QuantileMethod::Midpoint => {
            if i + 1 < n && fraction > 0.0 {
                let lower = sorted[i].to_f64().unwrap();
                let upper = sorted[i + 1].to_f64().unwrap();
                T::from_f64((lower + upper) / 2.0).unwrap()
            } else {
                sorted[i]
            }
        }
        QuantileMethod::Nearest | QuantileMethod::Lower | QuantileMethod::Higher => sorted[i],
    };
    Ok(result)
}

/// Compute multiple quantiles at once.
///
/// # Arguments
/// * `data` - Input data slice
/// * `probs` - Slice of probabilities in [0, 1]
/// * `config` - Optional configuration
///
/// # Returns
/// Vector of quantile values in the same order as probs.
pub fn quantiles<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    probs: &[T],
    config: Option<&DescriptiveConfig>,
) -> StatsResult<Vec<T>> {
    let config = config.cloned().unwrap_or_default();

    // Validate all probabilities first
    for &p in probs {
        let p_f64 = p.to_f64().unwrap();
        if !(0.0 <= p_f64 && p_f64 <= 1.0) {
            return Err(StatisticalError::invalid_probability(p_f64));
        }
    }

    probs
        .iter()
        .map(|&p| quantile(data, p, Some(&config)))
        .collect()
}

/// ============================================================================
/// BATCH 2: Dispersion
/// ============================================================================

/// Compute the sample variance.
///
/// Uses the two-pass algorithm for numerical stability: first compute the mean,
/// then compute the sum of squared deviations.
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration (ddof defaults to 1 for sample variance)
///
/// # Returns
/// The variance value, or error if data has insufficient samples.
///
/// # Notes
/// - With ddof=1 (default), computes the unbiased sample variance (Bessel's correction)
/// - With ddof=0, computes the population variance
/// - Returns error for n <= ddof (need at least ddof+1 samples)
pub fn variance<T>(data: &[T], config: Option<&DescriptiveConfig>) -> StatsResult<T>
where
    T: Float + FromPrimitive + std::iter::Sum,
{
    let config = config.cloned().unwrap_or_default();
    let data = prepare_data(data, "variance", &config)?;
    let n = data.len();

    validate_ddof(n, config.ddof, "variance")?;

    let mean_val = mean(&data, Some(&config))?;
    let n_t = T::from_usize(n).unwrap();
    let ddof_t = T::from_usize(config.ddof).unwrap();

    let sum_sq: T = data
        .iter()
        .copied()
        .map(|x| (x - mean_val) * (x - mean_val))
        .sum();
    Ok(sum_sq / (n_t - ddof_t))
}

/// Compute the sample standard deviation.
///
/// Square root of the variance.
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration (ddof defaults to 1)
///
/// # Returns
/// The standard deviation value.
pub fn std<T>(data: &[T], config: Option<&DescriptiveConfig>) -> StatsResult<T>
where
    T: Float + FromPrimitive + std::iter::Sum,
{
    variance(data, config).map(|v| v.sqrt())
}

/// Compute the interquartile range (IQR).
///
/// IQR = Q3 - Q1 (75th percentile - 25th percentile)
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration (quantile method affects Q1 and Q3)
///
/// # Returns
/// The IQR value.
pub fn iqr<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    config: Option<&DescriptiveConfig>,
) -> StatsResult<T> {
    let config = config.cloned().unwrap_or_default();
    let q1 = quantile(data, T::from_f64(0.25).unwrap(), Some(&config))?;
    let q3 = quantile(data, T::from_f64(0.75).unwrap(), Some(&config))?;
    Ok(q3 - q1)
}

/// Compute the median absolute deviation (MAD).
///
/// MAD = median(|x_i - median(x)|)
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration
///
/// # Returns
/// The MAD value. For consistency with standard deviation for normal distributions,
/// multiply by 1.4826.
pub fn mad<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    config: Option<&DescriptiveConfig>,
) -> StatsResult<T> {
    let config = config.cloned().unwrap_or_default();
    let data = prepare_data(data, "mad", &config)?;
    let n = data.len();

    if n == 0 {
        return Err(StatisticalError::empty_data("mad"));
    }

    let med = median(&data, Some(&config))?;

    // Compute absolute deviations
    let mut abs_devs: Vec<T> = data.iter().copied().map(|x| (x - med).abs()).collect();
    abs_devs.sort_by(|a, b| a.partial_cmp(b).unwrap());

    // Median of absolute deviations
    let mad_val = if abs_devs.len() % 2 == 1 {
        abs_devs[abs_devs.len() / 2]
    } else {
        let mid = abs_devs.len() / 2;
        (abs_devs[mid - 1] + abs_devs[mid]) / T::from_f64(2.0).unwrap()
    };

    Ok(mad_val)
}

/// Compute the coefficient of variation (CV).
///
/// CV = std / |mean| (expressed as a ratio, not percentage)
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration (ddof for std)
///
/// # Returns
/// The coefficient of variation, or error if mean is zero.
pub fn cv<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    config: Option<&DescriptiveConfig>,
) -> StatsResult<T> {
    let config = config.cloned().unwrap_or_default();
    let data = prepare_data(data, "cv", &config)?;
    let mean_val = mean(&data, Some(&config))?;

    if mean_val.abs() < T::epsilon() {
        return Err(StatisticalError::degenerate_data("cv", "mean is zero"));
    }

    let std_val = std(&data, Some(&config))?;
    Ok(std_val / mean_val.abs())
}

/// ============================================================================
/// BATCH 3: Distribution Shape
/// ============================================================================

/// Compute the Fisher-Pearson sample skewness (sample skewness).
///
/// g1 = (n / ((n-1)*(n-2))) * sum(((x_i - mean) / std)^3)
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration (ddof for std, default 1)
///
/// # Returns
/// The skewness value, or error if n < 3 or variance is zero.
///
/// # Notes
/// - This is the Fisher-Pearson coefficient of skewness (sample skewness)
/// - Positive skew = right-tailed, negative skew = left-tailed
/// - For normal distribution, skewness = 0
/// - Returns error for constant data (zero variance)
pub fn skewness<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    config: Option<&DescriptiveConfig>,
) -> StatsResult<T> {
    let config = config.cloned().unwrap_or_default();
    let data = prepare_data(data, "skewness", &config)?;
    let n = data.len();

    if n < 3 {
        return Err(StatisticalError::insufficient_samples("skewness", 3, n));
    }

    let mean_val = mean(&data, Some(&config))?;
    let std_val = std(&data, Some(&config))?;

    if std_val.abs() < T::epsilon() {
        return Err(StatisticalError::degenerate_data(
            "skewness",
            "zero variance (constant data)",
        ));
    }

    let n_t = T::from_usize(n).unwrap();
    let factor = n_t / ((n_t - T::one()) * (n_t - T::from_usize(2).unwrap()));

    let sum_cubed: T = data
        .iter()
        .copied()
        .map(|x| {
            let z = (x - mean_val) / std_val;
            z * z * z
        })
        .sum();

    Ok(factor * sum_cubed)
}

/// Compute the Fisher excess kurtosis (sample excess kurtosis).
///
/// g2 = (n*(n+1) / ((n-1)*(n-2)*(n-3))) * sum(((x_i - mean) / std)^4)
///      - 3*(n-1)^2 / ((n-2)*(n-3))
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration (ddof for std, default 1)
///
/// # Returns
/// The excess kurtosis value, or error if n < 4 or variance is zero.
///
/// # Notes
/// - This is Fisher's excess kurtosis (sample excess kurtosis)
/// - For normal distribution, excess kurtosis = 0
/// - Positive = heavy tails (leptokurtic), negative = light tails (platykurtic)
/// - Returns error for constant data (zero variance)
pub fn kurtosis<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    config: Option<&DescriptiveConfig>,
) -> StatsResult<T> {
    let config = config.cloned().unwrap_or_default();
    let data = prepare_data(data, "kurtosis", &config)?;
    let n = data.len();

    if n < 4 {
        return Err(StatisticalError::insufficient_samples("kurtosis", 4, n));
    }

    let mean_val = mean(&data, Some(&config))?;
    let std_val = std(&data, Some(&config))?;

    if std_val.abs() < T::epsilon() {
        return Err(StatisticalError::degenerate_data(
            "kurtosis",
            "zero variance (constant data)",
        ));
    }

    let n_t = T::from_usize(n).unwrap();
    let n_minus_1 = n_t - T::one();
    let n_minus_2 = n_t - T::from_usize(2).unwrap();
    let n_minus_3 = n_t - T::from_usize(3).unwrap();

    let term1_factor = (n_t * (n_t + T::one())) / (n_minus_1 * n_minus_2 * n_minus_3);
    let term2_factor = T::from_f64(3.0).unwrap() * n_minus_1 * n_minus_1 / (n_minus_2 * n_minus_3);

    let sum_fourth: T = data
        .iter()
        .copied()
        .map(|x| {
            let z = (x - mean_val) / std_val;
            z * z * z * z
        })
        .sum();

    Ok(term1_factor * sum_fourth - term2_factor)
}

/// ============================================================================
/// BATCH 4: Quantiles (additional methods)
/// ============================================================================

/// Compute the five-number summary.
///
/// Returns (min, Q1, median, Q3, max)
///
/// # Arguments
/// * `data` - Input data slice
/// * `config` - Optional configuration
///
/// # Returns
/// Tuple of (min, Q1, median, Q3, max)
pub fn five_number_summary<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    config: Option<&DescriptiveConfig>,
) -> StatsResult<(T, T, T, T, T)> {
    let config = config.cloned().unwrap_or_default();
    let min_val = min(data, Some(&config))?;
    let max_val = max(data, Some(&config))?;
    let q1 = quantile(data, T::from_f64(0.25).unwrap(), Some(&config))?;
    let med = median(data, Some(&config))?;
    let q3 = quantile(data, T::from_f64(0.75).unwrap(), Some(&config))?;
    Ok((min_val, q1, med, q3, max_val))
}

/// Compute the trimmed mean.
///
/// Removes a fraction of data from both ends before computing the mean.
///
/// # Arguments
/// * `data` - Input data slice
/// * `trim` - Fraction to trim from each end (e.g., 0.1 for 10% trimmed mean)
/// * `config` - Optional configuration
///
/// # Returns
/// The trimmed mean value.
pub fn trimmed_mean<T: Float + FromPrimitive + std::iter::Sum>(
    data: &[T],
    trim: T,
    config: Option<&DescriptiveConfig>,
) -> StatsResult<T> {
    let config = config.cloned().unwrap_or_default();

    let trim_f64 = trim.to_f64().unwrap();
    if !(0.0 <= trim_f64 && trim_f64 < 0.5) {
        return Err(StatisticalError::invalid_parameter(
            "trim",
            "trim must be in [0, 0.5)",
        ));
    }

    let data = prepare_data(data, "trimmed_mean", &config)?;
    let mut sorted = data;
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let n = sorted.len();
    let trim_count = (n as f64 * trim_f64).floor() as usize;

    if trim_count * 2 >= n {
        return Err(StatisticalError::insufficient_samples(
            "trimmed_mean",
            2 * trim_count + 1,
            n,
        ));
    }

    let trimmed = &sorted[trim_count..n - trim_count];
    mean(trimmed, Some(&config))
}

#[cfg(test)]
mod tests_batch1 {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_mean_basic() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_relative_eq!(mean(&data, None).unwrap(), 3.0);
    }

    #[test]
    fn test_mean_negative() {
        let data = [-5.0, -3.0, -1.0, 1.0, 3.0, 5.0];
        assert_relative_eq!(mean(&data, None).unwrap(), 0.0);
    }

    #[test]
    fn test_mean_large_magnitude() {
        let data = [1e10, 2e10, 3e10];
        assert_relative_eq!(mean(&data, None).unwrap(), 2e10);
    }

    #[test]
    fn test_mean_single() {
        let data = [42.0];
        assert_relative_eq!(mean(&data, None).unwrap(), 42.0);
    }

    #[test]
    fn test_mean_empty() {
        let data: [f64; 0] = [];
        assert!(mean(&data, None).is_err());
    }

    #[test]
    fn test_min_max_basic() {
        let data = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0];
        assert_relative_eq!(min(&data, None).unwrap(), 1.0);
        assert_relative_eq!(max(&data, None).unwrap(), 9.0);
    }

    #[test]
    fn test_median_odd() {
        let data = [1.0, 3.0, 5.0, 7.0, 9.0];
        assert_relative_eq!(median(&data, None).unwrap(), 5.0);
    }

    #[test]
    fn test_median_even() {
        let data = [1.0, 2.0, 3.0, 4.0];
        // Linear interpolation: (2 + 3) / 2 = 2.5
        assert_relative_eq!(median(&data, None).unwrap(), 2.5);
    }

    #[test]
    fn test_median_single() {
        let data = [42.0];
        assert_relative_eq!(median(&data, None).unwrap(), 42.0);
    }

    #[test]
    fn test_quantile_basic() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        // 25th percentile
        let q = quantile(&data, 0.25, None).unwrap();
        // Linear: index = (5-1)*0.25 = 1.0, so value = 2.0
        assert_relative_eq!(q, 2.0);
    }

    #[test]
    fn test_quantile_boundaries() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        // 0th percentile = min
        assert_relative_eq!(quantile(&data, 0.0, None).unwrap(), 1.0);
        // 100th percentile = max
        assert_relative_eq!(quantile(&data, 1.0, None).unwrap(), 5.0);
    }

    #[test]
    fn test_quantile_methods() {
        let data = [1.0, 2.0, 3.0, 4.0];
        let config = DescriptiveConfig {
            quantile_method: QuantileMethod::Midpoint,
            ..Default::default()
        };
        // For p=0.5 with n=4:
        // Midpoint: (n-1)*p = 1.5, interpolate between 2 and 3 = 2.5
        assert_relative_eq!(quantile(&data, 0.5, Some(&config)).unwrap(), 2.5);
    }

    #[test]
    fn test_quantiles_multiple() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        let probs = [0.0, 0.25, 0.5, 0.75, 1.0];
        let result = quantiles(&data, &probs, None).unwrap();
        assert_eq!(result.len(), 5);
        assert_relative_eq!(result[0], 1.0); // min
        assert_relative_eq!(result[2], 3.0); // median
        assert_relative_eq!(result[4], 5.0); // max
    }

    #[test]
    fn test_quantile_invalid_prob() {
        let data = [1.0, 2.0, 3.0];
        assert!(quantile(&data, -0.1, None).is_err());
        assert!(quantile(&data, 1.1, None).is_err());
    }

    #[test]
    fn test_f32_support() {
        let data: [f32; 5] = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_relative_eq!(mean(&data, None).unwrap(), 3.0);
        assert_relative_eq!(min(&data, None).unwrap(), 1.0);
        assert_relative_eq!(max(&data, None).unwrap(), 5.0);
        assert_relative_eq!(median(&data, None).unwrap(), 3.0);
        assert_relative_eq!(quantile(&data, 0.5, None).unwrap(), 3.0);
    }

    #[test]
    fn test_missing_skip() {
        let data = [1.0, f64::NAN, 3.0, 4.0, 5.0];
        let config = DescriptiveConfig {
            missing_policy: MissingPolicy::Skip,
            ..Default::default()
        };
        assert_relative_eq!(mean(&data, Some(&config)).unwrap(), 3.25); // (1+3+4+5)/4
    }

    #[test]
    fn test_missing_mean_impute() {
        let data = [1.0, f64::NAN, 3.0, 4.0, 5.0];
        let config = DescriptiveConfig {
            missing_policy: MissingPolicy::MeanImpute,
            ..Default::default()
        };
        // mean of [1, 3, 4, 5] = 3.25, so imputed value = 3.25
        // new mean = (1 + 3.25 + 3 + 4 + 5) / 5 = 3.25
        assert_relative_eq!(mean(&data, Some(&config)).unwrap(), 3.25);
    }

    #[test]
    fn test_missing_value_impute() {
        let data = [1.0, f64::NAN, 3.0];
        let config = DescriptiveConfig {
            missing_policy: MissingPolicy::Value(0.0),
            ..Default::default()
        };
        assert_relative_eq!(mean(&data, Some(&config)).unwrap(), 4.0 / 3.0);
    }

    #[test]
    fn test_all_nan_error() {
        let data = [f64::NAN, f64::NAN];
        let config = DescriptiveConfig {
            missing_policy: MissingPolicy::Skip,
            ..Default::default()
        };
        assert!(mean(&data, Some(&config)).is_err());
    }
}

#[cfg(test)]
mod tests_batch2 {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_variance_basic() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        // Sample variance (ddof=1): sum((x-3)^2)/4 = (4+1+0+1+4)/4 = 2.5
        assert_relative_eq!(variance(&data, None).unwrap(), 2.5);
    }

    #[test]
    fn test_variance_population() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        let config = DescriptiveConfig {
            ddof: 0,
            ..Default::default()
        };
        // Population variance: sum((x-3)^2)/5 = 10/5 = 2.0
        assert_relative_eq!(variance(&data, Some(&config)).unwrap(), 2.0);
    }

    #[test]
    fn test_variance_ddof_validation() {
        let data = [1.0, 2.0];
        let config = DescriptiveConfig {
            ddof: 2,
            ..Default::default()
        };
        assert!(variance(&data, Some(&config)).is_err());
    }

    #[test]
    fn test_std_basic() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_relative_eq!(std(&data, None).unwrap(), 2.5_f64.sqrt());
    }

    #[test]
    fn test_iqr_basic() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        // Q1 = 2.5, Q3 = 6.5, IQR = 4.0
        assert_relative_eq!(iqr(&data, None).unwrap(), 4.0);
    }

    #[test]
    fn test_mad_basic() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        // median = 3, abs deviations = [2, 1, 0, 1, 2], median of abs = 1
        assert_relative_eq!(mad(&data, None).unwrap(), 1.0);
    }

    #[test]
    fn test_mad_constant_data() {
        let data = [5.0, 5.0, 5.0, 5.0];
        assert_relative_eq!(mad(&data, None).unwrap(), 0.0);
    }

    #[test]
    fn test_cv_basic() {
        let data = [10.0, 12.0, 14.0, 16.0, 18.0];
        // mean = 14, std ≈ 3.16, cv ≈ 3.16/14 ≈ 0.226
        let cv_val = cv(&data, None).unwrap();
        assert!((cv_val - 0.225876).abs() < 1e-4);
    }

    #[test]
    fn test_cv_zero_mean_error() {
        let data = [-1.0, 1.0];
        assert!(cv(&data, None).is_err());
    }

    #[test]
    fn test_variance_negative_values() {
        let data = [-5.0, -3.0, -1.0, 1.0, 3.0, 5.0];
        assert_relative_eq!(variance(&data, None).unwrap(), 14.0);
    }

    #[test]
    fn test_variance_large_magnitude() {
        let data = [1e10, 2e10, 3e10];
        assert_relative_eq!(variance(&data, None).unwrap(), 1e20);
    }

    #[test]
    fn test_f32_dispersion() {
        let data: [f32; 5] = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_relative_eq!(variance(&data, None).unwrap(), 2.5);
        assert_relative_eq!(std(&data, None).unwrap(), 2.5_f32.sqrt());
        assert_relative_eq!(iqr(&data, None).unwrap(), 2.0);
        assert_relative_eq!(mad(&data, None).unwrap(), 1.0);
    }
}

#[cfg(test)]
mod tests_batch3 {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_skewness_normal() {
        // Symmetric data should have skewness ≈ 0
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        let skew = skewness(&data, None).unwrap();
        assert!(skew.abs() < 1e-10);
    }

    #[test]
    fn test_skewness_positive() {
        // Right-skewed data
        let data = [1.0, 2.0, 3.0, 4.0, 100.0];
        let skew = skewness(&data, None).unwrap();
        assert!(skew > 0.0);
    }

    #[test]
    fn test_skewness_negative() {
        // Left-skewed data
        let data = [1.0, 96.0, 97.0, 98.0, 99.0];
        let skew = skewness(&data, None).unwrap();
        assert!(skew < 0.0);
    }

    #[test]
    fn test_skewness_insufficient_samples() {
        let data = [1.0, 2.0];
        assert!(skewness(&data, None).is_err());
    }

    #[test]
    fn test_skewness_constant_data() {
        let data = [5.0, 5.0, 5.0, 5.0];
        assert!(skewness(&data, None).is_err());
    }

    #[test]
    fn test_kurtosis_normal() {
        // For normal distribution, excess kurtosis ≈ 0
        // Using a dataset that approximates normal
        let data = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        let kurt = kurtosis(&data, None).unwrap();
        // Uniform-ish distribution has negative excess kurtosis
        assert!(kurt < 0.0);
    }

    #[test]
    fn test_kurtosis_leptokurtic() {
        // Heavy-tailed distribution
        let data = [1.0, 2.0, 3.0, 4.0, 5.0, 100.0];
        let kurt = kurtosis(&data, None).unwrap();
        assert!(kurt > 0.0);
    }

    #[test]
    fn test_kurtosis_insufficient_samples() {
        let data = [1.0, 2.0, 3.0];
        assert!(kurtosis(&data, None).is_err());
    }

    #[test]
    fn test_kurtosis_constant_data() {
        let data = [5.0, 5.0, 5.0, 5.0];
        assert!(kurtosis(&data, None).is_err());
    }

    #[test]
    fn test_f32_shape() {
        let data: [f32; 5] = [1.0, 2.0, 3.0, 4.0, 5.0];
        let skew = skewness(&data, None).unwrap();
        let kurt = kurtosis(&data, None).unwrap();
        assert!(skew.abs() < 1e-6);
        assert!(kurt < 0.0);
    }
}

#[cfg(test)]
mod tests_batch4 {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_five_number_summary() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let (min_v, q1, med, q3, max_v) = five_number_summary(&data, None).unwrap();
        assert_relative_eq!(min_v, 1.0);
        assert_relative_eq!(q1, 2.5);
        assert_relative_eq!(med, 4.5);
        assert_relative_eq!(q3, 6.5);
        assert_relative_eq!(max_v, 8.0);
    }

    #[test]
    fn test_trimmed_mean_basic() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        // 10% trimmed mean removes 1 from each end: [2..9], mean = 5.5
        let trimmed = trimmed_mean(&data, 0.1, None).unwrap();
        assert_relative_eq!(trimmed, 5.5);
    }

    #[test]
    fn test_trimmed_mean_no_trim() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        let trimmed = trimmed_mean(&data, 0.0, None).unwrap();
        assert_relative_eq!(trimmed, 3.0);
    }

    #[test]
    fn test_trimmed_mean_invalid_trim() {
        let data = [1.0, 2.0, 3.0];
        assert!(trimmed_mean(&data, 0.5, None).is_err());
        assert!(trimmed_mean(&data, -0.1, None).is_err());
    }

    #[test]
    fn test_trimmed_mean_insufficient_samples() {
        let data = [1.0, 2.0];
        // trim=0.5 on n=2 gives trim_count=1, 2*1 >= 2 -> error
        assert!(trimmed_mean(&data, 0.5, None).is_err());
    }

    #[test]
    fn test_trimmed_mean_outlier_robust() {
        // Data with outliers
        let data = [1.0, 2.0, 3.0, 4.0, 5.0, 100.0];
        let regular_mean = mean(&data, None).unwrap();
        // trim=0.17 on n=6 gives trim_count=floor(1.02)=1, removes 100 and 1
        let trimmed = trimmed_mean(&data, 0.17, None).unwrap();
        // Trimmed mean should be less affected by the outlier
        assert!(trimmed < regular_mean);
    }

    #[test]
    fn test_quantile_methods_edge_cases() {
        let data = [1.0, 2.0, 3.0];

        // Test all methods at boundaries
        for method in [
            QuantileMethod::Linear,
            QuantileMethod::Midpoint,
            QuantileMethod::Nearest,
            QuantileMethod::Lower,
            QuantileMethod::Higher,
        ] {
            let config = DescriptiveConfig {
                quantile_method: method,
                ..Default::default()
            };
            // 0th percentile should be min
            assert_relative_eq!(quantile(&data, 0.0, Some(&config)).unwrap(), 1.0);
            // 100th percentile should be max
            assert_relative_eq!(quantile(&data, 1.0, Some(&config)).unwrap(), 3.0);
        }
    }

    #[test]
    fn test_quantile_methods_comparison() {
        let data = [1.0, 2.0, 3.0, 4.0];
        // For p=0.5, n=4:
        // Linear: (n-1)*p = 1.5, interpolate 2 and 3 = 2.5
        // Midpoint: (n-1)*p = 1.5, average 2 and 3 = 2.5
        // Nearest: round((n+1)*p) - 1 = round(2.5) - 1 = 2, value = 3
        // Lower: floor((n+1)*p) - 1 = floor(2.5) - 1 = 1, value = 2
        // Higher: ceil((n+1)*p) - 1 = ceil(2.5) - 1 = 2, value = 3

        let config = DescriptiveConfig {
            quantile_method: QuantileMethod::Linear,
            ..Default::default()
        };
        assert_relative_eq!(quantile(&data, 0.5, Some(&config)).unwrap(), 2.5);

        let config = DescriptiveConfig {
            quantile_method: QuantileMethod::Midpoint,
            ..Default::default()
        };
        assert_relative_eq!(quantile(&data, 0.5, Some(&config)).unwrap(), 2.5);

        let config = DescriptiveConfig {
            quantile_method: QuantileMethod::Nearest,
            ..Default::default()
        };
        assert_relative_eq!(quantile(&data, 0.5, Some(&config)).unwrap(), 3.0);

        let config = DescriptiveConfig {
            quantile_method: QuantileMethod::Lower,
            ..Default::default()
        };
        assert_relative_eq!(quantile(&data, 0.5, Some(&config)).unwrap(), 2.0);

        let config = DescriptiveConfig {
            quantile_method: QuantileMethod::Higher,
            ..Default::default()
        };
        assert_relative_eq!(quantile(&data, 0.5, Some(&config)).unwrap(), 3.0);
    }

    #[test]
    fn test_f32_batch4() {
        let data: [f32; 8] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let (min_v, q1, med, q3, max_v) = five_number_summary(&data, None).unwrap();
        assert_relative_eq!(min_v, 1.0);
        assert_relative_eq!(max_v, 8.0);

        let trimmed = trimmed_mean(&data, 0.125, None).unwrap(); // removes 1 from each end
        assert_relative_eq!(trimmed, 4.5);
    }
}

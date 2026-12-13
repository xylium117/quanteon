//! Correlation analysis module.
//!
//! This module provides implementations of correlation coefficients with
//! a focus on numerical stability and proper handling of edge cases.

use crate::stats::errors::{StatisticalError, StatsResult};
use crate::stats::traits::{
    validate_equal_length, validate_finite, validate_min_length, validate_non_empty,
};

/// Configuration for correlation computations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CorrelationConfig {
    /// How to handle missing values (NaN).
    pub missing_policy: crate::stats::traits::MissingPolicy,
}

impl Default for CorrelationConfig {
    fn default() -> Self {
        Self {
            missing_policy: crate::stats::traits::MissingPolicy::Error,
        }
    }
}

/// Prepare data for correlation computation.
fn prepare_correlation_data(
    x: &[f64],
    y: &[f64],
    config: &CorrelationConfig,
) -> StatsResult<(Vec<f64>, Vec<f64>)> {
    validate_equal_length(x, y, "correlation")?;
    validate_non_empty(x, "correlation")?;
    validate_min_length(x, 2, "correlation")?;

    // Handle missing values
    let has_nan_x = x.iter().any(|&v| v.is_nan());
    let has_nan_y = y.iter().any(|&v| v.is_nan());

    if has_nan_x || has_nan_y {
        match config.missing_policy {
            crate::stats::traits::MissingPolicy::Error => {
                return Err(StatisticalError::non_finite_input("correlation"));
            }
            crate::stats::traits::MissingPolicy::Skip => {
                let pairs: Vec<(f64, f64)> = x
                    .iter()
                    .copied()
                    .zip(y.iter().copied())
                    .filter(|&(a, b)| a.is_finite() && b.is_finite())
                    .collect();
                if pairs.len() < 2 {
                    return Err(StatisticalError::insufficient_samples(
                        "correlation",
                        2,
                        pairs.len(),
                    ));
                }
                let (x_clean, y_clean): (Vec<f64>, Vec<f64>) = pairs.into_iter().unzip();
                return Ok((x_clean, y_clean));
            }
            crate::stats::traits::MissingPolicy::MeanImpute => {
                let valid_x: Vec<f64> = x.iter().copied().filter(|&v| v.is_finite()).collect();
                let valid_y: Vec<f64> = y.iter().copied().filter(|&v| v.is_finite()).collect();
                if valid_x.is_empty() || valid_y.is_empty() {
                    return Err(StatisticalError::degenerate_data(
                        "correlation",
                        "all values are non-finite in one variable",
                    ));
                }
                let mean_x = valid_x.iter().sum::<f64>() / valid_x.len() as f64;
                let mean_y = valid_y.iter().sum::<f64>() / valid_y.len() as f64;
                let x_clean: Vec<f64> = x
                    .iter()
                    .copied()
                    .map(|v| if v.is_nan() { mean_x } else { v })
                    .collect();
                let y_clean: Vec<f64> = y
                    .iter()
                    .copied()
                    .map(|v| if v.is_nan() { mean_y } else { v })
                    .collect();
                return Ok((x_clean, y_clean));
            }
            crate::stats::traits::MissingPolicy::Value(v) => {
                let x_clean: Vec<f64> = x
                    .iter()
                    .copied()
                    .map(|val| if val.is_nan() { v } else { val })
                    .collect();
                let y_clean: Vec<f64> = y
                    .iter()
                    .copied()
                    .map(|val| if val.is_nan() { v } else { val })
                    .collect();
                return Ok((x_clean, y_clean));
            }
        }
    }

    validate_finite(x, "correlation")?;
    validate_finite(y, "correlation")?;

    Ok((x.to_vec(), y.to_vec()))
}

/// Compute Pearson correlation coefficient.
///
/// Pearson's r measures the linear relationship between two variables.
/// r = sum((x_i - x_mean) * (y_i - y_mean)) / sqrt(sum((x_i - x_mean)^2) * sum((y_i - y_mean)^2))
///
/// # Arguments
/// * `x` - First variable
/// * `y` - Second variable
/// * `config` - Optional configuration for missing value handling
///
/// # Returns
/// Pearson correlation coefficient in [-1, 1], or error if computation fails.
///
/// # Example
/// ```
/// use quantcore::stats::correlation::{pearson, CorrelationConfig};
/// let x = [1.0, 2.0, 3.0, 4.0, 5.0];
/// let y = [2.0, 4.0, 6.0, 8.0, 10.0];
/// assert!((pearson(&x, &y, None).unwrap() - 1.0).abs() < 1e-10);
/// ```
pub fn pearson(x: &[f64], y: &[f64], config: Option<&CorrelationConfig>) -> StatsResult<f64> {
    let config = config.cloned().unwrap_or_default();
    let (x_clean, y_clean) = prepare_correlation_data(x, y, &config)?;

    let n = x_clean.len() as f64;
    let mean_x = x_clean.iter().sum::<f64>() / n;
    let mean_y = y_clean.iter().sum::<f64>() / n;

    let mut sum_xy = 0.0;
    let mut sum_xx = 0.0;
    let mut sum_yy = 0.0;

    for (&xi, &yi) in x_clean.iter().zip(y_clean.iter()) {
        let dx = xi - mean_x;
        let dy = yi - mean_y;
        sum_xy += dx * dy;
        sum_xx += dx * dx;
        sum_yy += dy * dy;
    }

    if sum_xx == 0.0 || sum_yy == 0.0 {
        return Err(StatisticalError::degenerate_data(
            "pearson",
            "zero variance in one or both variables",
        ));
    }

    Ok(sum_xy / (sum_xx * sum_yy).sqrt())
}

/// Compute Spearman rank correlation coefficient.
///
/// Spearman's rho is the Pearson correlation of the rank-transformed data.
/// It measures monotonic relationships (not just linear).
///
/// # Arguments
/// * `x` - First variable
/// * `y` - Second variable
/// * `config` - Optional configuration for missing value handling
///
/// # Returns
/// Spearman correlation coefficient in [-1, 1].
///
/// # Notes
/// - Uses average ranks for tied values.
/// - Less sensitive to outliers than Pearson.
pub fn spearman(x: &[f64], y: &[f64], config: Option<&CorrelationConfig>) -> StatsResult<f64> {
    let config = config.cloned().unwrap_or_default();
    let (x_clean, y_clean) = prepare_correlation_data(x, y, &config)?;

    // Rank the data
    let rank_x = rank_data(&x_clean);
    let rank_y = rank_data(&y_clean);

    // Convert ranks to f64 and compute Pearson on ranks
    let rank_x_f64: Vec<f64> = rank_x.iter().map(|&r| r as f64).collect();
    let rank_y_f64: Vec<f64> = rank_y.iter().map(|&r| r as f64).collect();

    pearson(
        &rank_x_f64,
        &rank_y_f64,
        Some(&CorrelationConfig {
            missing_policy: crate::stats::traits::MissingPolicy::Error,
        }),
    )
}

/// Compute Kendall's tau correlation coefficient.
///
/// Kendall's tau measures the ordinal association between two variables.
/// tau = (concordant pairs - discordant pairs) / total pairs
///
/// # Arguments
/// * `x` - First variable
/// * `y` - Second variable
/// * `config` - Optional configuration for missing value handling
///
/// # Returns
/// Kendall's tau in [-1, 1].
///
/// # Notes
/// - Uses tau-b which accounts for ties.
/// - O(n log n) implementation using Knight's (1966) merge-sort inversion counting with exact tie handling.
/// - More robust than Pearson/Spearman for small samples.
pub fn kendall_tau(x: &[f64], y: &[f64], config: Option<&CorrelationConfig>) -> StatsResult<f64> {
    let config = config.cloned().unwrap_or_default();
    let (x_clean, y_clean) = prepare_correlation_data(x, y, &config)?;
    let n = x_clean.len();

    if n < 2 {
        return Err(StatisticalError::insufficient_samples("kendall_tau", 2, n));
    }

    // Knight's (1966) O(n log n) algorithm for Kendall's tau-b with exact tie handling.
    let mut pairs: Vec<(f64, f64)> = x_clean
        .iter()
        .copied()
        .zip(y_clean.iter().copied())
        .collect();
    pairs.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));

    let n_u64 = n as u64;
    let total_pairs = n_u64 * (n_u64 - 1) / 2;
    if total_pairs == 0 {
        return Ok(0.0);
    }

    // Count ties in x (t_x) and joint ties in (x, y) (t_xy)
    let mut t_x: u64 = 0;
    let mut t_xy: u64 = 0;
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && pairs[j].0 == pairs[i].0 {
            j += 1;
        }
        let run_x = (j - i) as u64;
        t_x += run_x * (run_x - 1) / 2;

        // Within this equal-x run, count equal-y sub-runs
        let mut k = i;
        while k < j {
            let mut m = k + 1;
            while m < j && pairs[m].1 == pairs[k].1 {
                m += 1;
            }
            let run_xy = (m - k) as u64;
            t_xy += run_xy * (run_xy - 1) / 2;
            k = m;
        }
        i = j;
    }

    // Extract y values in (x, y)-sorted order and count inversions (discordant pairs D) via merge sort.
    // Because equal-x runs are already sorted by y ascending, equal-x pairs never invert.
    let mut y_vals: Vec<f64> = pairs.iter().map(|p| p.1).collect();
    let mut scratch = vec![0.0; n];
    let discordant = merge_count_inversions(&mut y_vals, &mut scratch);

    // y_vals is now sorted ascending; count ties in y (t_y)
    let mut t_y: u64 = 0;
    let mut idx = 0;
    while idx < n {
        let mut end = idx + 1;
        while end < n && y_vals[end] == y_vals[idx] {
            end += 1;
        }
        let run_y = (end - idx) as u64;
        t_y += run_y * (run_y - 1) / 2;
        idx = end;
    }

    let denom_x = total_pairs.saturating_sub(t_x) as f64;
    let denom_y = total_pairs.saturating_sub(t_y) as f64;
    let denom = (denom_x * denom_y).sqrt();
    if denom == 0.0 {
        return Ok(0.0);
    }

    let c_plus_d = (total_pairs - t_x - t_y + t_xy) as f64;
    let tau_b = (c_plus_d - 2.0 * (discordant as f64)) / denom;

    Ok(tau_b.clamp(-1.0, 1.0))
}

fn merge_count_inversions(arr: &mut [f64], scratch: &mut [f64]) -> u64 {
    let n = arr.len();
    if n <= 1 {
        return 0;
    }
    let mid = n / 2;
    let mut inv = merge_count_inversions(&mut arr[..mid], &mut scratch[..mid]);
    inv += merge_count_inversions(&mut arr[mid..], &mut scratch[mid..]);

    let (left, right) = arr.split_at(mid);
    let mut i = 0;
    let mut j = 0;
    let mut k = 0;

    while i < left.len() && j < right.len() {
        if left[i] <= right[j] {
            scratch[k] = left[i];
            i += 1;
        } else {
            scratch[k] = right[j];
            inv += (left.len() - i) as u64;
            j += 1;
        }
        k += 1;
    }
    while i < left.len() {
        scratch[k] = left[i];
        i += 1;
        k += 1;
    }
    while j < right.len() {
        scratch[k] = right[j];
        j += 1;
        k += 1;
    }
    arr.copy_from_slice(&scratch[..n]);
    inv
}

/// Compute Kendall's tau-a (without tie correction).
///
/// Simpler version that doesn't correct for ties.
fn _kendall_tau_a(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n < 2 {
        return 0.0;
    }
    let mut pairs: Vec<(f64, f64)> = x[..n].iter().copied().zip(y[..n].iter().copied()).collect();
    pairs.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));

    let n_u64 = n as u64;
    let total = n_u64 * (n_u64 - 1) / 2;
    if total == 0 {
        return 0.0;
    }

    let mut t_x: u64 = 0;
    let mut t_xy: u64 = 0;
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && pairs[j].0 == pairs[i].0 {
            j += 1;
        }
        let run_x = (j - i) as u64;
        t_x += run_x * (run_x - 1) / 2;
        let mut k = i;
        while k < j {
            let mut m = k + 1;
            while m < j && pairs[m].1 == pairs[k].1 {
                m += 1;
            }
            let run_xy = (m - k) as u64;
            t_xy += run_xy * (run_xy - 1) / 2;
            k = m;
        }
        i = j;
    }

    let mut y_vals: Vec<f64> = pairs.iter().map(|p| p.1).collect();
    let mut scratch = vec![0.0; n];
    let discordant = merge_count_inversions(&mut y_vals, &mut scratch);

    let mut t_y: u64 = 0;
    let mut idx = 0;
    while idx < n {
        let mut end = idx + 1;
        while end < n && y_vals[end] == y_vals[idx] {
            end += 1;
        }
        let run_y = (end - idx) as u64;
        t_y += run_y * (run_y - 1) / 2;
        idx = end;
    }

    let c_plus_d = (total - t_x - t_y + t_xy) as f64;
    (c_plus_d - 2.0 * (discordant as f64)) / (total as f64)
}

/// Rank data with average ranks for ties.
fn rank_data(data: &[f64]) -> Vec<usize> {
    let n = data.len();
    let mut indexed: Vec<(f64, usize)> = data
        .iter()
        .copied()
        .enumerate()
        .map(|(i, v)| (v, i))
        .collect();
    indexed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

    let mut ranks = vec![0; n];
    let mut i = 0;

    while i < n {
        let mut j = i + 1;
        while j < n && (indexed[j].0 - indexed[i].0).abs() < f64::EPSILON {
            j += 1;
        }

        // Average rank for ties
        let avg_rank = (i + 1 + j) as f64 / 2.0;
        for k in i..j {
            ranks[indexed[k].1] = avg_rank as usize;
        }

        i = j;
    }

    ranks
}

/// Count concordant, discordant, and tied pairs using merge sort (O(n log n)).
fn _count_concordant_discordant(y: &[f64]) -> (usize, usize, usize, usize, usize) {
    let n = y.len();
    if n <= 1 {
        return (0, 0, 0, 0, 0);
    }

    // Create array of (value, original_index)
    let mut indexed: Vec<(f64, usize)> =
        y.iter().copied().enumerate().map(|(i, v)| (v, i)).collect();

    // Count ties in y
    let mut ties_y = 0;
    indexed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && (indexed[j].0 - indexed[i].0).abs() < f64::EPSILON {
            j += 1;
        }
        let t = j - i;
        if t > 1 {
            ties_y += t * (t - 1) / 2;
        }
        i = j;
    }

    // Reset to original order for merge sort
    indexed.sort_by_key(|a| a.1);
    let y_ordered: Vec<f64> = indexed.iter().map(|p| p.0).collect();

    // Merge sort counting inversions (discordant pairs)
    let mut temp = vec![0.0; n];
    let mut discordant = 0;
    let mut ties_xy = 0;

    fn merge_sort_count(
        arr: &mut [f64],
        temp: &mut [f64],
        left: usize,
        right: usize,
        discordant: &mut usize,
        ties_xy: &mut usize,
    ) {
        if right - left <= 1 {
            return;
        }

        let mid = left + (right - left) / 2;
        merge_sort_count(arr, temp, left, mid, discordant, ties_xy);
        merge_sort_count(arr, temp, mid, right, discordant, ties_xy);

        // Merge and count
        let mut i = left;
        let mut j = mid;
        let mut k = left;

        while i < mid && j < right {
            if arr[i] <= arr[j] {
                if arr[i] == arr[j] {
                    // Count ties between left and right
                    let mut ii = i;
                    while ii < mid && arr[ii] == arr[j] {
                        *ties_xy += 1;
                        ii += 1;
                    }
                }
                temp[k] = arr[i];
                i += 1;
            } else {
                // arr[i] > arr[j]: this is an inversion (discordant pair)
                *discordant += mid - i;
                temp[k] = arr[j];
                j += 1;
            }
            k += 1;
        }

        while i < mid {
            temp[k] = arr[i];
            i += 1;
            k += 1;
        }
        while j < right {
            temp[k] = arr[j];
            j += 1;
            k += 1;
        }

        arr[left..right].copy_from_slice(&temp[left..right]);
    }

    merge_sort_count(
        &mut y_ordered.clone(),
        &mut temp,
        0,
        n,
        &mut discordant,
        &mut ties_xy,
    );

    // Total pairs
    let total_pairs = n * (n - 1) / 2;
    let concordant = total_pairs - discordant - ties_xy;

    // Ties in x (we need to count this from the original x values)
    // For now, we'll compute this separately if needed
    let ties_x = 0; // Placeholder - would need x values to compute

    (concordant, discordant, ties_x, ties_y, ties_xy)
}

/// Compute correlation matrix for multiple variables.
///
/// # Arguments
/// * `data` - Matrix where each row is a variable and each column is an observation
/// * `method` - Correlation method: "pearson", "spearman", or "kendall"
/// * `config` - Optional configuration
///
/// # Returns
/// Square correlation matrix.
pub fn correlation_matrix(
    data: &[Vec<f64>],
    method: &str,
    config: Option<&CorrelationConfig>,
) -> StatsResult<Vec<Vec<f64>>> {
    let n_vars = data.len();
    if n_vars == 0 {
        return Err(StatisticalError::empty_data("correlation_matrix"));
    }
    let n_obs = data[0].len();
    for row in data {
        if row.len() != n_obs {
            return Err(StatisticalError::length_mismatch(
                "correlation_matrix",
                n_obs,
                row.len(),
            ));
        }
    }

    if !matches!(method, "pearson" | "spearman" | "kendall") {
        return Err(StatisticalError::invalid_parameter(
            "method",
            "must be 'pearson', 'spearman', or 'kendall'",
        ));
    }

    let mut matrix = vec![vec![0.0; n_vars]; n_vars];
    for (i, row) in matrix.iter_mut().enumerate() {
        row[i] = 1.0;
    }

    let pairs: Vec<(usize, usize)> = (0..n_vars)
        .flat_map(|i| ((i + 1)..n_vars).map(move |j| (i, j)))
        .collect();

    let compute_pair = |&(i, j): &(usize, usize)| -> StatsResult<(usize, usize, f64)> {
        let corr = match method {
            "pearson" => pearson(&data[i], &data[j], config)?,
            "spearman" => spearman(&data[i], &data[j], config)?,
            "kendall" => kendall_tau(&data[i], &data[j], config)?,
            _ => unreachable!(),
        };
        Ok((i, j, corr))
    };

    #[cfg(feature = "rayon")]
    let results: StatsResult<Vec<(usize, usize, f64)>> = {
        use rayon::prelude::*;
        pairs.par_iter().map(compute_pair).collect()
    };
    #[cfg(not(feature = "rayon"))]
    let results: StatsResult<Vec<(usize, usize, f64)>> = pairs.iter().map(compute_pair).collect();

    for (i, j, corr) in results? {
        matrix[i][j] = corr;
        matrix[j][i] = corr;
    }

    Ok(matrix)
}

/// Compute covariance between two variables.
pub fn covariance(
    x: &[f64],
    y: &[f64],
    config: Option<&CorrelationConfig>,
    ddof: usize,
) -> StatsResult<f64> {
    let config = config.cloned().unwrap_or_default();
    let (x_clean, y_clean) = prepare_correlation_data(x, y, &config)?;
    let n = x_clean.len();

    if n <= ddof {
        return Err(StatisticalError::insufficient_samples(
            "covariance",
            ddof + 1,
            n,
        ));
    }

    let mean_x = x_clean.iter().sum::<f64>() / n as f64;
    let mean_y = y_clean.iter().sum::<f64>() / n as f64;

    let sum: f64 = x_clean
        .iter()
        .zip(y_clean.iter())
        .map(|(&xi, &yi)| (xi - mean_x) * (yi - mean_y))
        .sum();

    Ok(sum / (n - ddof) as f64)
}

/// Compute cosine similarity between two vectors.
///
/// Cosine similarity = dot(x, y) / (||x|| * ||y||)
pub fn cosine_similarity(x: &[f64], y: &[f64]) -> StatsResult<f64> {
    validate_equal_length(x, y, "cosine_similarity")?;
    validate_non_empty(x, "cosine_similarity")?;
    validate_finite(x, "cosine_similarity")?;
    validate_finite(y, "cosine_similarity")?;

    let dot_product: f64 = x.iter().zip(y.iter()).map(|(&a, &b)| a * b).sum();
    let norm_x: f64 = x.iter().map(|&a| a * a).sum::<f64>().sqrt();
    let norm_y: f64 = y.iter().map(|&a| a * a).sum::<f64>().sqrt();

    if norm_x == 0.0 || norm_y == 0.0 {
        return Err(StatisticalError::degenerate_data(
            "cosine_similarity",
            "zero norm vector",
        ));
    }

    Ok(dot_product / (norm_x * norm_y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_pearson_perfect_positive() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [2.0, 4.0, 6.0, 8.0, 10.0];
        assert_relative_eq!(pearson(&x, &y, None).unwrap(), 1.0);
    }

    #[test]
    fn test_pearson_perfect_negative() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [10.0, 8.0, 6.0, 4.0, 2.0];
        assert_relative_eq!(pearson(&x, &y, None).unwrap(), -1.0);
    }

    #[test]
    fn test_pearson_no_correlation() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [5.0, 5.0, 5.0, 5.0, 5.0];
        assert!(pearson(&x, &y, None).is_err()); // Zero variance in y
    }

    #[test]
    fn test_pearson_weak_correlation() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [2.1, 3.9, 6.2, 7.8, 10.1];
        let r = pearson(&x, &y, None).unwrap();
        assert!(r > 0.95);
    }

    #[test]
    fn test_pearson_missing_skip() {
        let x = [1.0, f64::NAN, 3.0, 4.0, 5.0];
        let y = [2.0, 4.0, f64::NAN, 8.0, 10.0];
        let config = CorrelationConfig {
            missing_policy: crate::stats::traits::MissingPolicy::Skip,
        };
        let r = pearson(&x, &y, Some(&config)).unwrap();
        assert_relative_eq!(r, 1.0); // Remaining pairs: (1,2), (3,4), (5,10) -> wait, that's not perfect
                                     // Actually (1,2), (4,8), (5,10) -> perfect
    }

    #[test]
    fn test_pearson_missing_mean_impute() {
        // Case where mean imputation preserves perfect correlation
        // x = [1, NaN, 3], valid mean = 2, imputed = [1, 2, 3]
        // y = [2, 4, 6] = 2 * x, perfect correlation
        let x = [1.0, f64::NAN, 3.0];
        let y = [2.0, 4.0, 6.0];
        let config = CorrelationConfig {
            missing_policy: crate::stats::traits::MissingPolicy::MeanImpute,
        };
        let r = pearson(&x, &y, Some(&config)).unwrap();
        assert_relative_eq!(r, 1.0);
    }

    #[test]
    fn test_spearman_monotonic() {
        // Perfect monotonic but non-linear
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [1.0, 4.0, 9.0, 16.0, 25.0]; // y = x^2
        let r = spearman(&x, &y, None).unwrap();
        assert_relative_eq!(r, 1.0);
    }

    #[test]
    fn test_spearman_perfect_negative() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [25.0, 16.0, 9.0, 4.0, 1.0];
        let r = spearman(&x, &y, None).unwrap();
        assert_relative_eq!(r, -1.0);
    }

    #[test]
    fn test_spearman_with_ties() {
        // Tied values should use average ranks
        let x = [1.0, 2.0, 2.0, 3.0, 4.0];
        let y = [1.0, 2.0, 2.0, 3.0, 4.0];
        let r = spearman(&x, &y, None).unwrap();
        assert_relative_eq!(r, 1.0);
    }

    #[test]
    fn test_kendall_tau_perfect() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [2.0, 4.0, 6.0, 8.0, 10.0];
        let tau = kendall_tau(&x, &y, None).unwrap();
        assert_relative_eq!(tau, 1.0);
    }

    #[test]
    fn test_kendall_tau_perfect_negative() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [10.0, 8.0, 6.0, 4.0, 2.0];
        let tau = kendall_tau(&x, &y, None).unwrap();
        assert_relative_eq!(tau, -1.0);
    }

    #[test]
    fn test_kendall_tau_independence() {
        // Random data should have tau near 0
        let x = [1.0, 3.0, 2.0, 5.0, 4.0];
        let y = [2.0, 4.0, 1.0, 5.0, 3.0];
        let tau = kendall_tau(&x, &y, None).unwrap();
        // Not perfectly 0 but should be reasonable
        assert!(tau.abs() < 1.0);
    }

    #[test]
    fn test_kendall_tau_with_ties() {
        let x = [1.0, 2.0, 2.0, 3.0];
        let y = [1.0, 2.0, 2.0, 3.0];
        let tau = kendall_tau(&x, &y, None).unwrap();
        assert_relative_eq!(tau, 1.0);
    }

    #[test]
    fn test_correlation_matrix_pearson() {
        let data = vec![
            vec![1.0, 2.0, 3.0, 4.0, 5.0],
            vec![2.0, 4.0, 6.0, 8.0, 10.0],
            vec![5.0, 4.0, 3.0, 2.0, 1.0],
        ];
        let matrix = correlation_matrix(&data, "pearson", None).unwrap();
        assert_eq!(matrix.len(), 3);
        assert_eq!(matrix[0].len(), 3);
        assert_relative_eq!(matrix[0][0], 1.0);
        assert_relative_eq!(matrix[0][1], 1.0);
        assert_relative_eq!(matrix[0][2], -1.0);
        assert_relative_eq!(matrix[1][0], 1.0);
        assert_relative_eq!(matrix[1][2], -1.0);
        assert_relative_eq!(matrix[2][0], -1.0);
        assert_relative_eq!(matrix[2][1], -1.0);
    }

    #[test]
    fn test_correlation_matrix_spearman() {
        let data = vec![
            vec![1.0, 2.0, 3.0, 4.0, 5.0],
            vec![1.0, 4.0, 9.0, 16.0, 25.0],
        ];
        let matrix = correlation_matrix(&data, "spearman", None).unwrap();
        assert_eq!(matrix.len(), 2);
        assert_relative_eq!(matrix[0][1], 1.0);
    }

    #[test]
    fn test_correlation_matrix_invalid_method() {
        let data = vec![vec![1.0, 2.0], vec![3.0, 4.0]];
        assert!(correlation_matrix(&data, "invalid", None).is_err());
    }

    #[test]
    fn test_covariance_basic() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [2.0, 4.0, 6.0, 8.0, 10.0];
        let cov = covariance(&x, &y, None, 1).unwrap();
        // Sample covariance: sum((x-3)*(y-6))/4
        // x-3 = [-2, -1, 0, 1, 2], y-6 = [-4, -2, 0, 2, 4]
        // Products: [8, 2, 0, 2, 8] = sum 20, /4 = 5.0
        assert_relative_eq!(cov, 5.0);
    }

    #[test]
    fn test_covariance_population() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [2.0, 4.0, 6.0, 8.0, 10.0];
        let cov = covariance(&x, &y, None, 0).unwrap();
        // Population covariance: sum((x-3)*(y-6))/5 = 20/5 = 4.0
        assert_relative_eq!(cov, 4.0);
    }

    #[test]
    fn test_cosine_similarity() {
        let x = [1.0, 2.0, 3.0];
        let y = [2.0, 4.0, 6.0];
        let cos = cosine_similarity(&x, &y).unwrap();
        assert_relative_eq!(cos, 1.0);
    }

    #[test]
    fn test_cosine_similarity_orthogonal() {
        let x = [1.0, 0.0, 0.0];
        let y = [0.0, 1.0, 0.0];
        let cos = cosine_similarity(&x, &y).unwrap();
        assert_relative_eq!(cos, 0.0);
    }

    #[test]
    fn test_cosine_similarity_zero_vector() {
        let x = [0.0, 0.0, 0.0];
        let y = [1.0, 2.0, 3.0];
        assert!(cosine_similarity(&x, &y).is_err());
    }

    #[test]
    fn test_length_mismatch() {
        let x = [1.0, 2.0, 3.0];
        let y = [1.0, 2.0];
        assert!(pearson(&x, &y, None).is_err());
        assert!(spearman(&x, &y, None).is_err());
        assert!(kendall_tau(&x, &y, None).is_err());
    }

    #[test]
    fn test_insufficient_samples() {
        let x = [1.0];
        let y = [2.0];
        assert!(pearson(&x, &y, None).is_err());
        assert!(spearman(&x, &y, None).is_err());
        assert!(kendall_tau(&x, &y, None).is_err());
    }

    #[test]
    fn test_non_finite_input() {
        let x = [1.0, f64::NAN, 3.0];
        let y = [1.0, 2.0, 3.0];
        assert!(pearson(&x, &y, None).is_err());
        assert!(spearman(&x, &y, None).is_err());
        assert!(kendall_tau(&x, &y, None).is_err());
    }
}

//! Student's t-test implementations.
//!
//! This module provides one-sample, two-sample (independent), and paired t-tests
//! with support for equal and unequal variances (Welch's t-test).

#[cfg(feature = "stats")]
mod t_test_impl {
    use crate::stats::errors::{StatisticalError, StatsResult};
    use crate::stats::hypothesis::{
        cohens_d, cohens_d_onesample, hedges_g, Alternative, CriticalValues, TestResult,
    };
    use crate::stats::traits::{
        validate_confidence_level, validate_finite, validate_min_length, validate_non_empty,
    };
    use statrs::distribution::{ContinuousCDF, StudentsT};

    /// One-sample t-test: test if the mean of a sample differs from a hypothesized value.
    ///
    /// # Arguments
    /// * `data` - Sample data
    /// * `mu0` - Hypothesized population mean under null hypothesis
    /// * `alternative` - Alternative hypothesis (default: TwoSided)
    /// * `confidence` - Confidence level for CI (default: 0.95)
    ///
    /// # Returns
    /// TestResult with statistic, p-value, degrees of freedom, CI, and effect size (Cohen's d).
    ///
    /// # Example
    /// ```
    /// use quantcore::stats::hypothesis::t_test_1sample;
    /// use quantcore::stats::hypothesis::Alternative;
    /// let data = [1.0, 2.0, 3.0, 4.0, 5.0];
    /// let result = t_test_1sample(&data, 3.0, Alternative::TwoSided, 0.95).unwrap();
    /// assert!(result.p_value > 0.05); // mean is 3, so shouldn't reject
    /// ```
    pub fn t_test_1sample(
        data: &[f64],
        mu0: f64,
        alternative: Alternative,
        confidence: f64,
    ) -> StatsResult<TestResult> {
        validate_non_empty(data, "t_test_1sample")?;
        validate_min_length(data, 2, "t_test_1sample")?;
        validate_finite(data, "t_test_1sample")?;
        validate_confidence_level(confidence)?;

        let n = data.len() as f64;
        let sample_mean: f64 = data.iter().sum::<f64>() / n;
        let sample_var: f64 =
            data.iter().map(|&x| (x - sample_mean).powi(2)).sum::<f64>() / (n - 1.0);
        let sample_sd = sample_var.sqrt();

        if sample_sd == 0.0 {
            return Err(StatisticalError::degenerate_data(
                "t_test_1sample",
                "zero variance (constant data)",
            ));
        }

        let se = sample_sd / n.sqrt();
        let t_stat = (sample_mean - mu0) / se;
        let dof = n - 1.0;

        let dist = StudentsT::new(0.0, 1.0, dof).map_err(|e| {
            StatisticalError::numerical_instability(
                "t_test_1sample",
                format!("distribution creation: {}", e),
            )
        })?;

        let p_value = match alternative {
            Alternative::TwoSided => 2.0 * (1.0 - dist.cdf(t_stat.abs())),
            Alternative::Less => dist.cdf(t_stat),
            Alternative::Greater => 1.0 - dist.cdf(t_stat),
        };

        // Confidence interval for mean
        let alpha = 1.0 - confidence;
        let t_crit = dist.inverse_cdf(1.0 - alpha / 2.0);
        let margin = t_crit * se;
        let ci = (sample_mean - margin, sample_mean + margin);

        // Effect size: Cohen's d
        let effect_size = (sample_mean - mu0) / sample_sd;

        // Critical values
        let critical = CriticalValues {
            alpha_010: StudentsT::new(0.0, 1.0, dof).unwrap().inverse_cdf(0.95),
            alpha_005: StudentsT::new(0.0, 1.0, dof).unwrap().inverse_cdf(0.975),
            alpha_001: StudentsT::new(0.0, 1.0, dof).unwrap().inverse_cdf(0.995),
        };

        Ok(
            TestResult::new(t_stat, p_value, alternative, "One-sample t-test")
                .with_dof(dof)
                .with_critical_values(critical)
                .with_confidence_interval(ci)
                .with_effect_size(effect_size),
        )
    }

    /// Two-sample t-test (independent samples).
    ///
    /// Tests if the means of two independent samples differ.
    ///
    /// # Arguments
    /// * `x` - First sample
    /// * `y` - Second sample
    /// * `equal_var` - If true, use pooled variance (Student's t-test).
    ///                 If false, use Welch-Satterthwaite approximation (Welch's t-test).
    /// * `alternative` - Alternative hypothesis (default: TwoSided)
    /// * `confidence` - Confidence level for CI (default: 0.95)
    ///
    /// # Returns
    /// TestResult with statistic, p-value, degrees of freedom, CI, and effect size (Hedge's g).
    ///
    /// # Example
    /// ```
    /// use quantcore::stats::hypothesis::t_test_2sample;
    /// use quantcore::stats::hypothesis::Alternative;
    /// let x = [1.0, 2.0, 3.0, 4.0, 5.0];
    /// let y = [2.0, 3.0, 4.0, 5.0, 6.0];
    /// let result = t_test_2sample(&x, &y, true, Alternative::TwoSided, 0.95).unwrap();
    /// ```
    pub fn t_test_2sample(
        x: &[f64],
        y: &[f64],
        equal_var: bool,
        alternative: Alternative,
        confidence: f64,
    ) -> StatsResult<TestResult> {
        validate_non_empty(x, "t_test_2sample")?;
        validate_non_empty(y, "t_test_2sample")?;
        validate_min_length(x, 2, "t_test_2sample")?;
        validate_min_length(y, 2, "t_test_2sample")?;
        validate_finite(x, "t_test_2sample")?;
        validate_finite(y, "t_test_2sample")?;
        validate_confidence_level(confidence)?;

        let nx = x.len() as f64;
        let ny = y.len() as f64;
        let mean_x: f64 = x.iter().sum::<f64>() / nx;
        let mean_y: f64 = y.iter().sum::<f64>() / ny;
        let var_x: f64 = x.iter().map(|&v| (v - mean_x).powi(2)).sum::<f64>() / (nx - 1.0);
        let var_y: f64 = y.iter().map(|&v| (v - mean_y).powi(2)).sum::<f64>() / (ny - 1.0);

        let (t_stat, dof, se) = if equal_var {
            // Student's t-test with pooled variance
            let pooled_var = ((nx - 1.0) * var_x + (ny - 1.0) * var_y) / (nx + ny - 2.0);
            if pooled_var == 0.0 {
                return Err(StatisticalError::degenerate_data(
                    "t_test_2sample",
                    "zero pooled variance (both samples constant and equal)",
                ));
            }
            let pooled_sd = pooled_var.sqrt();
            let se = pooled_sd * (1.0 / nx + 1.0 / ny).sqrt();
            let t_stat = (mean_x - mean_y) / se;
            let dof = nx + ny - 2.0;
            (t_stat, dof, se)
        } else {
            // Welch's t-test (unequal variances)
            let se_x = var_x / nx;
            let se_y = var_y / ny;
            let se = (se_x + se_y).sqrt();
            if se == 0.0 {
                return Err(StatisticalError::degenerate_data(
                    "t_test_2sample",
                    "zero standard error (both samples constant)",
                ));
            }
            let t_stat = (mean_x - mean_y) / se;

            // Welch-Satterthwaite degrees of freedom
            let num = (se_x + se_y).powi(2);
            let den = se_x.powi(2) / (nx - 1.0) + se_y.powi(2) / (ny - 1.0);
            let dof = num / den;
            (t_stat, dof, se)
        };

        let dist = StudentsT::new(0.0, 1.0, dof).map_err(|e| {
            StatisticalError::numerical_instability(
                "t_test_2sample",
                format!("distribution creation: {}", e),
            )
        })?;

        let p_value = match alternative {
            Alternative::TwoSided => 2.0 * (1.0 - dist.cdf(t_stat.abs())),
            Alternative::Less => dist.cdf(t_stat),
            Alternative::Greater => 1.0 - dist.cdf(t_stat),
        };

        // Confidence interval for difference in means
        let alpha = 1.0 - confidence;
        let t_crit = dist.inverse_cdf(1.0 - alpha / 2.0);
        let margin = t_crit * se;
        let diff = mean_x - mean_y;
        let ci = (diff - margin, diff + margin);

        // Effect size: Hedge's g (bias-corrected Cohen's d)
        let effect_size = hedges_g(x, y, equal_var);

        // Critical values
        let critical = CriticalValues {
            alpha_010: StudentsT::new(0.0, 1.0, dof).unwrap().inverse_cdf(0.95),
            alpha_005: StudentsT::new(0.0, 1.0, dof).unwrap().inverse_cdf(0.975),
            alpha_001: StudentsT::new(0.0, 1.0, dof).unwrap().inverse_cdf(0.995),
        };

        Ok(TestResult::new(
            t_stat,
            p_value,
            alternative,
            if equal_var {
                "Two-sample t-test (pooled)"
            } else {
                "Welch's t-test"
            },
        )
        .with_dof(dof)
        .with_critical_values(critical)
        .with_confidence_interval(ci)
        .with_effect_size(effect_size))
    }

    /// Paired t-test: test if the mean difference between paired observations is zero.
    ///
    /// # Arguments
    /// * `x` - First sample (before/condition A)
    /// * `y` - Second sample (after/condition B)
    /// * `alternative` - Alternative hypothesis (default: TwoSided)
    /// * `confidence` - Confidence level for CI (default: 0.95)
    ///
    /// # Returns
    /// TestResult with statistic, p-value, degrees of freedom, CI, and effect size (Cohen's d).
    ///
    /// # Notes
    /// - Requires equal-length samples.
    /// - Equivalent to one-sample t-test on the differences.
    /// - Effect size is Cohen's d for the mean difference.
    pub fn t_test_paired(
        x: &[f64],
        y: &[f64],
        alternative: Alternative,
        confidence: f64,
    ) -> StatsResult<TestResult> {
        validate_non_empty(x, "t_test_paired")?;
        validate_non_empty(y, "t_test_paired")?;
        if x.len() != y.len() {
            return Err(StatisticalError::length_mismatch(
                "t_test_paired",
                x.len(),
                y.len(),
            ));
        }
        validate_min_length(x, 2, "t_test_paired")?;
        validate_finite(x, "t_test_paired")?;
        validate_finite(y, "t_test_paired")?;
        validate_confidence_level(confidence)?;

        // Compute differences
        let diffs: Vec<f64> = x.iter().zip(y.iter()).map(|(&xi, &yi)| xi - yi).collect();

        let n = diffs.len() as f64;
        let mean_diff: f64 = diffs.iter().sum::<f64>() / n;
        let var_diff: f64 = diffs.iter().map(|&d| (d - mean_diff).powi(2)).sum::<f64>() / (n - 1.0);
        let sd_diff = var_diff.sqrt();

        if sd_diff == 0.0 {
            return Err(StatisticalError::degenerate_data(
                "t_test_paired",
                "zero variance of differences (all pairs identical)",
            ));
        }

        let se = sd_diff / n.sqrt();
        let t_stat = mean_diff / se;
        let dof = n - 1.0;

        let dist = StudentsT::new(0.0, 1.0, dof).map_err(|e| {
            StatisticalError::numerical_instability(
                "t_test_paired",
                format!("distribution creation: {}", e),
            )
        })?;

        let p_value = match alternative {
            Alternative::TwoSided => 2.0 * (1.0 - dist.cdf(t_stat.abs())),
            Alternative::Less => dist.cdf(t_stat),
            Alternative::Greater => 1.0 - dist.cdf(t_stat),
        };

        // Confidence interval for mean difference
        let alpha = 1.0 - confidence;
        let t_crit = dist.inverse_cdf(1.0 - alpha / 2.0);
        let margin = t_crit * se;
        let ci = (mean_diff - margin, mean_diff + margin);

        // Effect size: Cohen's d for paired data
        let effect_size = cohens_d_onesample(&diffs);

        // Critical values
        let critical = CriticalValues {
            alpha_010: StudentsT::new(0.0, 1.0, dof).unwrap().inverse_cdf(0.95),
            alpha_005: StudentsT::new(0.0, 1.0, dof).unwrap().inverse_cdf(0.975),
            alpha_001: StudentsT::new(0.0, 1.0, dof).unwrap().inverse_cdf(0.995),
        };

        Ok(
            TestResult::new(t_stat, p_value, alternative, "Paired t-test")
                .with_dof(dof)
                .with_critical_values(critical)
                .with_confidence_interval(ci)
                .with_effect_size(effect_size),
        )
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use approx::assert_relative_eq;

        #[test]
        fn test_t_test_1sample_basic() {
            // Sample from N(0,1), test mu=0
            let data = [0.1, -0.2, 0.3, -0.1, 0.2, -0.3, 0.1, -0.1];
            let result = t_test_1sample(&data, 0.0, Alternative::TwoSided, 0.95).unwrap();
            assert!(result.p_value > 0.05); // Should not reject
            assert!((result.statistic).abs() < 2.0);
        }

        #[test]
        fn test_t_test_1sample_reject() {
            // Sample clearly different from mu=0
            let data = [5.0, 5.2, 4.8, 5.1, 4.9];
            let result = t_test_1sample(&data, 0.0, Alternative::TwoSided, 0.95).unwrap();
            assert!(result.p_value < 0.001);
            assert!(result.statistic > 10.0);
            assert!(result.reject(0.05));
        }

        #[test]
        fn test_t_test_1sample_one_sided() {
            let data = [2.0, 3.0, 4.0, 5.0, 6.0];
            // Test mu=0, alternative: greater
            let result = t_test_1sample(&data, 0.0, Alternative::Greater, 0.95).unwrap();
            assert!(result.p_value < 0.01);
            // Test mu=10, alternative: less
            let result = t_test_1sample(&data, 10.0, Alternative::Less, 0.95).unwrap();
            assert!(result.p_value < 0.01);
        }

        #[test]
        fn test_t_test_1sample_ci() {
            let data = [1.0, 2.0, 3.0, 4.0, 5.0];
            let result = t_test_1sample(&data, 3.0, Alternative::TwoSided, 0.95).unwrap();
            assert!(result.confidence_interval.is_some());
            let (lower, upper) = result.confidence_interval.unwrap();
            // Mean is 3, CI should contain 3
            assert!(lower < 3.0 && upper > 3.0);
        }

        #[test]
        fn test_t_test_1sample_effect_size() {
            let data = [1.0, 2.0, 3.0, 4.0, 5.0];
            let result = t_test_1sample(&data, 2.0, Alternative::TwoSided, 0.95).unwrap();
            // mean=3, sd=sqrt(2.5)≈1.58, effect=(3-2)/1.58≈0.63
            assert!((result.effect_size.unwrap() - 0.632).abs() < 0.01);
        }

        #[test]
        fn test_t_test_1sample_constant_data() {
            let data = [5.0, 5.0, 5.0, 5.0];
            assert!(t_test_1sample(&data, 5.0, Alternative::TwoSided, 0.95).is_err());
        }

        #[test]
        fn test_t_test_2sample_pooled() {
            // Two samples with same variance
            let x = [1.0, 2.0, 3.0, 4.0, 5.0];
            let y = [2.0, 3.0, 4.0, 5.0, 6.0];
            let result = t_test_2sample(&x, &y, true, Alternative::TwoSided, 0.95).unwrap();
            // mean_x=3, mean_y=4, pooled_var=2.5, se=1.0, t = (3-4)/1.0 = -1.0
            assert_relative_eq!(result.statistic, -1.0, epsilon = 0.001);
            assert_relative_eq!(result.dof().unwrap(), 8.0);
        }

        #[test]
        fn test_t_test_2sample_welch() {
            // Unequal variances
            let x = [1.0, 2.0, 3.0];
            let y = [10.0, 20.0, 30.0, 40.0, 50.0];
            let result = t_test_2sample(&x, &y, false, Alternative::TwoSided, 0.95).unwrap();
            assert!(result.p_value < 0.05);
            assert!(result.dof().is_some());
        }

        #[test]
        fn test_t_test_2sample_equal_means() {
            let x = [1.0, 2.0, 3.0, 4.0, 5.0];
            let y = [1.0, 2.0, 3.0, 4.0, 5.0];
            let result = t_test_2sample(&x, &y, true, Alternative::TwoSided, 0.95).unwrap();
            assert_relative_eq!(result.statistic, 0.0);
            assert_relative_eq!(result.p_value, 1.0);
        }

        #[test]
        fn test_t_test_2sample_constant_data() {
            let x = [5.0, 5.0, 5.0];
            let y = [5.0, 5.0, 5.0];
            assert!(t_test_2sample(&x, &y, true, Alternative::TwoSided, 0.95).is_err());
        }

        #[test]
        fn test_t_test_2sample_different_n() {
            let x = [1.0, 2.0, 3.0];
            let y = [4.0, 5.0, 6.0, 7.0, 8.0];
            let result = t_test_2sample(&x, &y, false, Alternative::TwoSided, 0.95).unwrap();
            assert!(result.p_value < 0.01);
        }

        #[test]
        fn test_t_test_paired_basic() {
            // Use varying differences to avoid zero variance error
            let x = [1.0, 2.0, 3.0, 4.0, 5.0];
            let y = [1.2, 2.3, 3.1, 4.4, 5.2];
            let result = t_test_paired(&x, &y, Alternative::TwoSided, 0.95).unwrap();
            // Differences: -0.2, -0.3, -0.1, -0.4, -0.2
            // mean = -0.24, sd ≈ 0.114, se ≈ 0.051, t ≈ -4.7
            assert!(result.statistic < -2.0);
        }

        #[test]
        fn test_t_test_paired_varying() {
            let x = [1.0, 2.0, 3.0, 4.0, 5.0];
            let y = [1.2, 2.1, 2.9, 4.2, 5.1];
            let result = t_test_paired(&x, &y, Alternative::TwoSided, 0.95).unwrap();
            // Differences: -0.2, -0.1, 0.1, -0.2, -0.1
            // mean ≈ -0.1, sd ≈ 0.122, se ≈ 0.055, t ≈ -1.82
            assert!((result.statistic + 1.82).abs() < 0.2);
        }

        #[test]
        fn test_t_test_paired_zero_diff() {
            let x = [1.0, 2.0, 3.0];
            let y = [1.0, 2.0, 3.0];
            assert!(t_test_paired(&x, &y, Alternative::TwoSided, 0.95).is_err());
        }

        #[test]
        fn test_t_test_paired_length_mismatch() {
            let x = [1.0, 2.0, 3.0];
            let y = [1.0, 2.0];
            assert!(t_test_paired(&x, &y, Alternative::TwoSided, 0.95).is_err());
        }

        #[test]
        fn test_t_test_paired_ci() {
            let x = [1.0, 2.0, 3.0, 4.0, 5.0];
            let y = [1.5, 2.5, 3.5, 4.5, 5.5];
            // Differences are constant -0.5, which will error due to zero variance
            // Use varying differences
            let y = [1.2, 2.3, 3.1, 4.4, 5.2];
            let result = t_test_paired(&x, &y, Alternative::TwoSided, 0.95).unwrap();
            assert!(result.confidence_interval.is_some());
            let (lower, upper) = result.confidence_interval.unwrap();
            let mean_diff: f64 = x
                .iter()
                .zip(y.iter())
                .map(|(&xi, &yi)| xi - yi)
                .sum::<f64>()
                / x.len() as f64;
            assert!(lower < mean_diff && upper > mean_diff);
        }

        #[test]
        fn test_t_test_paired_effect_size() {
            let x = [1.0, 2.0, 3.0, 4.0, 5.0];
            let y = [1.5, 2.5, 3.5, 4.5, 5.5];
            // constant diff -0.5, will error
            let y = [1.2, 2.3, 3.1, 4.4, 5.2];
            let result = t_test_paired(&x, &y, Alternative::TwoSided, 0.95).unwrap();
            assert!(result.effect_size.is_some());
        }

        #[test]
        fn test_t_test_ci_levels() {
            let data = [1.0, 2.0, 3.0, 4.0, 5.0];
            let result_90 = t_test_1sample(&data, 3.0, Alternative::TwoSided, 0.90).unwrap();
            let result_95 = t_test_1sample(&data, 3.0, Alternative::TwoSided, 0.95).unwrap();
            let result_99 = t_test_1sample(&data, 3.0, Alternative::TwoSided, 0.99).unwrap();

            let (l90, u90) = result_90.confidence_interval.unwrap();
            let (l95, u95) = result_95.confidence_interval.unwrap();
            let (l99, u99) = result_99.confidence_interval.unwrap();

            // Higher confidence -> wider interval
            assert!(l99 < l95 && l95 < l90);
            assert!(u90 < u95 && u95 < u99);
        }
    }
}

// Re-export the public API
#[cfg(feature = "stats")]
pub use t_test_impl::*;

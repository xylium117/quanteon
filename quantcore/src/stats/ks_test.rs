//! Kolmogorov-Smirnov test implementations.
//!
//! This module provides one-sample and two-sample KS tests for comparing
//! a sample with a reference distribution or two samples with each other.

#[cfg(feature = "stats")]
mod ks_test_impl {
    use crate::stats::errors::{StatisticalError, StatsResult};
    use crate::stats::hypothesis::{Alternative, CriticalValues, TestResult};
    use crate::stats::traits::{validate_finite, validate_min_length, validate_non_empty};

    /// One-sample Kolmogorov-Smirnov test.
    ///
    /// Tests if a sample comes from a specified continuous distribution.
    ///
    /// # Arguments
    /// * `data` - Sample data
    /// * `cdf` - Reference cumulative distribution function (must be continuous)
    /// * `alternative` - Alternative hypothesis (default: TwoSided)
    ///
    /// # Returns
    /// TestResult with D statistic and p-value.
    ///
    /// # Notes
    /// - The KS test assumes the reference distribution is fully specified
    ///   (parameters NOT estimated from the data).
    /// - If parameters are estimated from the data, the test is conservative
    ///   (p-values are too large) and critical values should be adjusted
    ///   (e.g., using Lilliefors correction for normality tests).
    /// - For discrete distributions, the test is conservative.
    /// - Sample size n >= 4 recommended for asymptotic approximation.
    ///
    /// # Example
    /// ```
    /// use quantcore::stats::hypothesis::ks_test_1sample;
    /// use quantcore::stats::hypothesis::Alternative;
    /// use statrs::distribution::{ContinuousCDF, Normal};
    /// let data = [0.1, -0.2, 0.3, -0.1, 0.2, -0.3, 0.1, -0.1];
    /// let normal = Normal::new(0.0, 1.0).unwrap();
    /// let result = ks_test_1sample(&data, |x| normal.cdf(x), Alternative::TwoSided).unwrap();
    /// ```
    pub fn ks_test_1sample<F>(
        data: &[f64],
        cdf: F,
        alternative: Alternative,
    ) -> StatsResult<TestResult>
    where
        F: Fn(f64) -> f64,
    {
        validate_non_empty(data, "ks_test_1sample")?;
        validate_min_length(data, 4, "ks_test_1sample")?;
        validate_finite(data, "ks_test_1sample")?;

        let mut sorted = data.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n = sorted.len() as f64;

        // Compute D+ and D- statistics
        let mut d_plus: f64 = 0.0;
        let mut d_minus: f64 = 0.0;

        for (i, &x) in sorted.iter().enumerate() {
            let i_float = (i + 1) as f64;
            let cdf_val = cdf(x);
            // D+ = max(i/n - F(x_i))
            d_plus = d_plus.max(i_float / n - cdf_val);
            // D- = max(F(x_i) - (i-1)/n)
            d_minus = d_minus.max(cdf_val - i_float / n + 1.0 / n);
        }

        let d_stat = d_plus.max(d_minus);

        // Compute p-value using asymptotic approximation (Kolmogorov distribution)
        // For large n: P(D_n > d) ≈ 2 * sum_{k=1}^∞ (-1)^{k-1} exp(-2 k^2 d^2 n)
        // Using the Smirnov approximation for two-sided test
        let p_value = match alternative {
            Alternative::TwoSided => {
                if d_stat == 0.0 {
                    1.0
                } else {
                    ks_asymptotic_p_value(n, d_stat)
                }
            }
            Alternative::Less => {
                // One-sided: P(D+ > d) or P(D- > d) depending on direction
                // For "less" alternative: P(D+ > d)
                ks_one_sided_p_value(n, d_plus)
            }
            Alternative::Greater => {
                // For "greater" alternative: P(D- > d)
                ks_one_sided_p_value(n, d_minus)
            }
        };

        // Critical values (approximate)
        let critical = CriticalValues {
            alpha_010: 1.22 / n.sqrt(), // Approximate 10% critical value
            alpha_005: 1.36 / n.sqrt(), // Approximate 5% critical value
            alpha_001: 1.63 / n.sqrt(), // Approximate 1% critical value
        };

        Ok(TestResult::new(
            d_stat,
            p_value,
            alternative,
            "One-sample Kolmogorov-Smirnov test",
        )
        .with_critical_values(critical))
    }

    /// Two-sample Kolmogorov-Smirnov test.
    ///
    /// Tests if two samples come from the same distribution.
    ///
    /// # Arguments
    /// * `x` - First sample
    /// * `y` - Second sample
    /// * `alternative` - Alternative hypothesis (default: TwoSided)
    ///
    /// # Returns
    /// TestResult with D statistic and p-value.
    ///
    /// # Notes
    /// - Assumes continuous distributions.
    /// - For discrete distributions, the test is conservative.
    /// - The asymptotic approximation requires n1, n2 >= 4.
    /// - Effective sample size: n = n1 * n2 / (n1 + n2)
    ///
    /// # Example
    /// ```
    /// use quantcore::stats::hypothesis::ks_test_2sample;
    /// use quantcore::stats::hypothesis::Alternative;
    /// let x = [0.1, -0.2, 0.3, -0.1];
    /// let y = [0.2, -0.1, 0.4, -0.2, 0.1];
    /// let result = ks_test_2sample(&x, &y, Alternative::TwoSided).unwrap();
    /// ```
    pub fn ks_test_2sample(
        x: &[f64],
        y: &[f64],
        alternative: Alternative,
    ) -> StatsResult<TestResult> {
        validate_non_empty(x, "ks_test_2sample")?;
        validate_non_empty(y, "ks_test_2sample")?;
        validate_min_length(x, 4, "ks_test_2sample")?;
        validate_min_length(y, 4, "ks_test_2sample")?;
        validate_finite(x, "ks_test_2sample")?;
        validate_finite(y, "ks_test_2sample")?;

        let mut x_sorted = x.to_vec();
        let mut y_sorted = y.to_vec();
        x_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        y_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let nx = x_sorted.len() as f64;
        let ny = y_sorted.len() as f64;

        // Compute empirical CDFs and D statistic
        let mut i = 0;
        let mut j = 0;
        let mut d_plus: f64 = 0.0;
        let mut d_minus: f64 = 0.0;

        while i < x_sorted.len() && j < y_sorted.len() {
            let xi = x_sorted[i];
            let yj = y_sorted[j];

            if xi < yj {
                i += 1;
            } else if xi > yj {
                j += 1;
            } else {
                // Equal values - advance both
                let mut i_end = i;
                while i_end < x_sorted.len() && x_sorted[i_end] == xi {
                    i_end += 1;
                }
                let mut j_end = j;
                while j_end < y_sorted.len() && y_sorted[j_end] == yj {
                    j_end += 1;
                }
                i = i_end;
                j = j_end;
            }

            let fx = i as f64 / nx;
            let fy = j as f64 / ny;
            d_plus = d_plus.max(fx - fy);
            d_minus = d_minus.max(fy - fx);
        }

        // Handle remaining elements
        while i < x_sorted.len() {
            i += 1;
            let fx = i as f64 / nx;
            let fy = j as f64 / ny;
            d_plus = d_plus.max(fx - fy);
            d_minus = d_minus.max(fy - fx);
        }
        while j < y_sorted.len() {
            j += 1;
            let fx = i as f64 / nx;
            let fy = j as f64 / ny;
            d_plus = d_plus.max(fx - fy);
            d_minus = d_minus.max(fy - fx);
        }

        let d_stat = d_plus.max(d_minus);

        // Effective sample size
        let n_eff = (nx * ny) / (nx + ny);

        // Compute p-value
        let p_value = match alternative {
            Alternative::TwoSided => {
                if d_stat == 0.0 {
                    1.0
                } else {
                    ks_asymptotic_p_value(n_eff, d_stat)
                }
            }
            Alternative::Less => ks_one_sided_p_value(n_eff, d_plus),
            Alternative::Greater => ks_one_sided_p_value(n_eff, d_minus),
        };

        // Critical values
        let critical = CriticalValues {
            alpha_010: 1.22 / n_eff.sqrt(),
            alpha_005: 1.36 / n_eff.sqrt(),
            alpha_001: 1.63 / n_eff.sqrt(),
        };

        Ok(TestResult::new(
            d_stat,
            p_value,
            alternative,
            "Two-sample Kolmogorov-Smirnov test",
        )
        .with_critical_values(critical))
    }

    /// Asymptotic p-value for two-sided KS test (Kolmogorov distribution).
    ///
    /// Uses the series: P(D_n > d) = 2 * sum_{k=1}^∞ (-1)^{k-1} exp(-2 k^2 d^2 n)
    /// This is the Kolmogorov-Smirnov limiting distribution.
    fn ks_asymptotic_p_value(n: f64, d: f64) -> f64 {
        if d <= 0.0 {
            return 1.0;
        }

        let lambda = d * n.sqrt();
        if lambda < 0.27 {
            // Small lambda: use series expansion
            let mut sum = 0.0;
            for k in 1..100 {
                let term = 2.0
                    * ((-1.0_f64).powi(k - 1))
                    * (-2.0 * (k as f64).powi(2) * lambda.powi(2)).exp();
                sum += term;
                if term.abs() < 1e-15 {
                    break;
                }
            }
            sum.max(0.0).min(1.0)
        } else {
            // Large lambda: use first term approximation
            let p = 2.0 * (-2.0 * lambda.powi(2)).exp();
            p.min(1.0)
        }
    }

    /// One-sided asymptotic p-value for KS test.
    ///
    /// For D+ or D-: P(D_n^+ > d) ≈ exp(-2 n d^2) for large n
    fn ks_one_sided_p_value(n: f64, d: f64) -> f64 {
        if d <= 0.0 {
            return 1.0;
        }
        let p = (-2.0 * n * d.powi(2)).exp();
        p.min(1.0)
    }

    /// Exact p-value for small samples (n <= 30) using Smirnov's table-based approach.
    /// This is a placeholder - exact computation is complex and typically requires
    /// precomputed tables or recursive algorithms.
    fn _ks_exact_p_value(_n: usize, _d: f64) -> f64 {
        // For exact small-sample p-values, one would typically use:
        // - The Smirnov (1948) recursive formula
        // - Precomputed tables (e.g., from Stephens 1974)
        // - The `kolmogorov` or `smirnov` functions from statistical libraries
        //
        // Since implementing exact computation is complex and the asymptotic
        // approximation is reasonable for n >= 30, we use the asymptotic
        // approximation for all sample sizes with a note in documentation.
        //
        // For production use with small samples, consider using statrs's
        // Kolmogorov distribution or precomputed critical values.
        0.0
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use approx::assert_relative_eq;
        use rand::Rng;
        use rand_distr::Distribution;
        use statrs::distribution::{ContinuousCDF, Normal, Uniform};

        #[test]
        fn test_ks_1sample_normal() {
            // Generate sample from N(0,1)
            let normal = Normal::new(0.0, 1.0).unwrap();
            let mut rng = rand::thread_rng();
            let data: Vec<f64> = (0..100).map(|_| rng.sample(&normal)).collect();
            let result = ks_test_1sample(&data, |x| normal.cdf(x), Alternative::TwoSided).unwrap();
            // Should not reject for data from the same distribution
            assert!(result.p_value > 0.01);
        }

        #[test]
        fn test_ks_1sample_uniform() {
            let uniform = Uniform::new(0.0, 1.0).unwrap();
            let mut rng = rand::thread_rng();
            let data: Vec<f64> = (0..100).map(|_| rng.sample(&uniform)).collect();
            let result = ks_test_1sample(&data, |x| uniform.cdf(x), Alternative::TwoSided).unwrap();
            assert!(result.p_value > 0.01);
        }

        #[test]
        fn test_ks_1sample_reject() {
            // Sample from N(0,1), test against N(2,1) - should reject
            let normal = Normal::new(0.0, 1.0).unwrap();
            let mut rng = rand::thread_rng();
            let data: Vec<f64> = (0..50).map(|_| rng.sample(&normal)).collect();
            let shifted_normal = Normal::new(2.0, 1.0).unwrap();
            let result =
                ks_test_1sample(&data, |x| shifted_normal.cdf(x), Alternative::TwoSided).unwrap();
            assert!(result.p_value < 0.001);
            assert!(result.statistic > 0.5);
        }

        #[test]
        fn test_ks_1sample_one_sided() {
            let normal = Normal::new(0.0, 1.0).unwrap();
            let mut rng = rand::thread_rng();
            let data: Vec<f64> = (0..50).map(|_| rng.sample(&normal)).collect();

            // Test if data is stochastically less than N(0,1)
            let result = ks_test_1sample(&data, |x| normal.cdf(x), Alternative::Less).unwrap();
            // For data from the same distribution, D+ should be small
            assert!(result.p_value > 0.01);

            // Test if data is stochastically greater
            let result = ks_test_1sample(&data, |x| normal.cdf(x), Alternative::Greater).unwrap();
            assert!(result.p_value > 0.01);
        }

        #[test]
        fn test_ks_1sample_constant_data() {
            // Constant data vs uniform - should have large D
            let data = [0.5, 0.5, 0.5, 0.5, 0.5];
            let uniform = Uniform::new(0.0, 1.0).unwrap();
            let result = ks_test_1sample(&data, |x| uniform.cdf(x), Alternative::TwoSided).unwrap();
            assert!(result.statistic > 0.4);
        }

        #[test]
        fn test_ks_2sample_same_distribution() {
            let normal = Normal::new(0.0, 1.0).unwrap();
            let mut rng = rand::thread_rng();
            let x: Vec<f64> = (0..50).map(|_| rng.sample(&normal)).collect();
            let y: Vec<f64> = (0..50).map(|_| rng.sample(&normal)).collect();
            let result = ks_test_2sample(&x, &y, Alternative::TwoSided).unwrap();
            assert!(result.p_value > 0.01);
        }

        #[test]
        fn test_ks_2sample_different_distribution() {
            let normal1 = Normal::new(0.0, 1.0).unwrap();
            let normal2 = Normal::new(2.0, 1.0).unwrap();
            let mut rng = rand::thread_rng();
            let x: Vec<f64> = (0..50).map(|_| rng.sample(&normal1)).collect();
            let y: Vec<f64> = (0..50).map(|_| rng.sample(&normal2)).collect();
            let result = ks_test_2sample(&x, &y, Alternative::TwoSided).unwrap();
            assert!(result.p_value < 0.001);
            assert!(result.statistic > 0.4);
        }

        #[test]
        fn test_ks_2sample_different_variance() {
            // Use larger sample size for more reliable variance difference detection
            let normal1 = Normal::new(0.0, 1.0).unwrap();
            let normal2 = Normal::new(0.0, 2.0).unwrap();
            let mut rng = rand::thread_rng();
            let x: Vec<f64> = (0..200).map(|_| rng.sample(&normal1)).collect();
            let y: Vec<f64> = (0..200).map(|_| rng.sample(&normal2)).collect();
            let result = ks_test_2sample(&x, &y, Alternative::TwoSided).unwrap();
            assert!(result.p_value < 0.05);
        }

        #[test]
        fn test_ks_2sample_one_sided() {
            let normal1 = Normal::new(0.0, 1.0).unwrap();
            let normal2 = Normal::new(1.0, 1.0).unwrap();
            let mut rng = rand::thread_rng();
            let x: Vec<f64> = (0..50).map(|_| rng.sample(&normal1)).collect();
            let y: Vec<f64> = (0..50).map(|_| rng.sample(&normal2)).collect();

            // Test if x is stochastically less than y
            let result = ks_test_2sample(&x, &y, Alternative::Less).unwrap();
            assert!(result.p_value < 0.05);

            // Test if x is stochastically greater than y (should not reject)
            let result = ks_test_2sample(&x, &y, Alternative::Greater).unwrap();
            assert!(result.p_value > 0.05);
        }

        #[test]
        fn test_ks_asymptotic_p_value() {
            // Test known values
            // For lambda = 1.0, p ≈ 2*exp(-2) ≈ 0.27
            let p = ks_asymptotic_p_value(100.0, 0.1);
            assert!((p - 0.27).abs() < 0.05);

            // For lambda = 2.0, p ≈ 2*exp(-8) ≈ 0.00067
            let p = ks_asymptotic_p_value(100.0, 0.2);
            assert!(p < 0.001);

            // Very small d -> p ≈ 1
            let p = ks_asymptotic_p_value(100.0, 0.001);
            assert!((p - 1.0).abs() < 0.01);
        }

        #[test]
        fn test_ks_one_sided_p_value() {
            let p = ks_one_sided_p_value(100.0, 0.1);
            assert!((p - (-2.0_f64).exp()).abs() < 0.01); // exp(-2) ≈ 0.135
        }

        #[test]
        fn test_ks_insufficient_samples() {
            let data = [1.0, 2.0];
            let uniform = Uniform::new(0.0, 1.0).unwrap();
            assert!(ks_test_1sample(&data, |x| uniform.cdf(x), Alternative::TwoSided).is_err());

            let x = [1.0, 2.0];
            let y = [3.0, 4.0];
            assert!(ks_test_2sample(&x, &y, Alternative::TwoSided).is_err());
        }

        #[test]
        fn test_ks_empty_data() {
            let data: [f64; 0] = [];
            let uniform = Uniform::new(0.0, 1.0).unwrap();
            assert!(ks_test_1sample(&data, |x| uniform.cdf(x), Alternative::TwoSided).is_err());
        }

        #[test]
        fn test_ks_non_finite() {
            let data = [1.0, f64::NAN, 3.0];
            let uniform = Uniform::new(0.0, 1.0).unwrap();
            assert!(ks_test_1sample(&data, |x| uniform.cdf(x), Alternative::TwoSided).is_err());
        }

        #[test]
        fn test_ks_d_statistic_bounds() {
            let normal = Normal::new(0.0, 1.0).unwrap();
            let mut rng = rand::thread_rng();
            let data: Vec<f64> = (0..100).map(|_| rng.sample(&normal)).collect();
            let result = ks_test_1sample(&data, |x| normal.cdf(x), Alternative::TwoSided).unwrap();
            // D statistic must be in [0, 1]
            assert!(result.statistic >= 0.0 && result.statistic <= 1.0);
        }
    }
}

// Re-export the public API
#[cfg(feature = "stats")]
pub use ks_test_impl::*;

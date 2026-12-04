//! Stats integration tests (feature-gated)

#[cfg(feature = "stats")]
mod stats_integration_tests {
    use approx::assert_relative_eq;
    use quantcore::rng::{Pcg64, Rng};
    use quantcore::stats::descriptive::{
        cv, five_number_summary, iqr, kurtosis, mad, mean, median, quantile, skewness, std,
        trimmed_mean, variance, DescriptiveConfig, QuantileMethod,
    };
    use quantcore::stats::hypothesis::{
        cohens_d, cohens_d_onesample, hedges_g, ks_test_1sample, ks_test_2sample, t_test_1sample,
        t_test_2sample, t_test_paired, Alternative, TestResult,
    };
    use statrs::distribution::{ContinuousCDF, Normal};

    #[test]
    fn test_descriptive_mean_basic() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_relative_eq!(mean(&data, None).unwrap(), 3.0);
    }

    #[test]
    fn test_descriptive_variance() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        // Sample variance (ddof=1): sum((x-3)^2)/4 = 10/4 = 2.5
        assert_relative_eq!(variance(&data, None).unwrap(), 2.5);

        // Population variance (ddof=0): 10/5 = 2.0
        let config = DescriptiveConfig {
            ddof: 0,
            ..Default::default()
        };
        assert_relative_eq!(variance(&data, Some(&config)).unwrap(), 2.0);
    }

    #[test]
    fn test_descriptive_std() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_relative_eq!(std(&data, None).unwrap(), 2.5_f64.sqrt());
    }

    #[test]
    fn test_descriptive_iqr() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        // With Midpoint (default): Q1=2.5, Q3=6.5, IQR=4.0
        assert_relative_eq!(iqr(&data, None).unwrap(), 4.0);
    }

    #[test]
    fn test_descriptive_median() {
        let data = [1.0, 3.0, 5.0, 7.0, 9.0];
        assert_relative_eq!(median(&data, None).unwrap(), 5.0);

        let data = [1.0, 2.0, 3.0, 4.0];
        // Midpoint: average of 2 and 3 = 2.5
        assert_relative_eq!(median(&data, None).unwrap(), 2.5);
    }

    #[test]
    fn test_descriptive_quantile_methods() {
        let data = [1.0, 2.0, 3.0, 4.0];

        // Linear (R-7): (n-1)*p = 1.5, interpolate 2 and 3 = 2.5
        let config = DescriptiveConfig {
            quantile_method: QuantileMethod::Linear,
            ..Default::default()
        };
        assert_relative_eq!(quantile(&data, 0.5, Some(&config)).unwrap(), 2.5);

        // Midpoint (R-5): (n-1)*p = 1.5, average 2 and 3 = 2.5
        let config = DescriptiveConfig {
            quantile_method: QuantileMethod::Midpoint,
            ..Default::default()
        };
        assert_relative_eq!(quantile(&data, 0.5, Some(&config)).unwrap(), 2.5);

        // Nearest (R-3): round((n+1)*p)-1 = round(2.5)-1 = 2, value = 3
        let config = DescriptiveConfig {
            quantile_method: QuantileMethod::Nearest,
            ..Default::default()
        };
        assert_relative_eq!(quantile(&data, 0.5, Some(&config)).unwrap(), 3.0);

        // Lower (R-2): floor((n+1)*p)-1 = floor(2.5)-1 = 1, value = 2
        let config = DescriptiveConfig {
            quantile_method: QuantileMethod::Lower,
            ..Default::default()
        };
        assert_relative_eq!(quantile(&data, 0.5, Some(&config)).unwrap(), 2.0);

        // Higher (R-6): ceil((n+1)*p)-1 = ceil(2.5)-1 = 2, value = 3
        let config = DescriptiveConfig {
            quantile_method: QuantileMethod::Higher,
            ..Default::default()
        };
        assert_relative_eq!(quantile(&data, 0.5, Some(&config)).unwrap(), 3.0);
    }

    #[test]
    fn test_descriptive_mad() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        // median = 3, abs deviations = [2, 1, 0, 1, 2], median of abs = 1
        assert_relative_eq!(mad(&data, None).unwrap(), 1.0);
    }

    #[test]
    fn test_descriptive_cv() {
        let data = [10.0, 12.0, 14.0, 16.0, 18.0];
        // mean = 14, std ≈ 3.16, cv ≈ 3.16/14 ≈ 0.226
        let cv_val: f64 = cv(&data, None).unwrap();
        assert!((cv_val - 0.225876).abs() < 1e-4);
    }

    #[test]
    fn test_descriptive_skewness_kurtosis() {
        // Symmetric data should have skewness ≈ 0
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        let skew: f64 = skewness(&data, None).unwrap();
        assert!(skew.abs() < 1e-10);

        let kurt: f64 = kurtosis(&data, None).unwrap();
        // Uniform-ish has negative excess kurtosis
        assert!(kurt < 0.0);
    }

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
    fn test_trimmed_mean() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        // 10% trimmed mean removes 1 from each end: [2..9], mean = 5.5
        let trimmed = trimmed_mean(&data, 0.1, None).unwrap();
        assert_relative_eq!(trimmed, 5.5);

        // No trim = regular mean
        let trimmed = trimmed_mean(&data, 0.0, None).unwrap();
        assert_relative_eq!(trimmed, 5.5);
    }

    #[test]
    fn test_t_test_1sample() {
        // Test if mean is significantly different from 0
        let data = [1.0, 2.0, 3.0, 4.0, 5.0]; // mean = 3
        let result = t_test_1sample(&data, 0.0, Alternative::TwoSided, 0.95).unwrap();
        assert!(result.p_value < 0.05); // Should reject null that mean = 0

        // Test with mean = 3 (should not reject)
        let result = t_test_1sample(&data, 3.0, Alternative::TwoSided, 0.95).unwrap();
        assert!(result.p_value > 0.05);
    }

    #[test]
    fn test_t_test_2sample() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [2.0, 3.0, 4.0, 5.0, 6.0];

        // Pooled t-test
        let result = t_test_2sample(&x, &y, true, Alternative::TwoSided, 0.95).unwrap();
        assert!(result.p_value > 0.05); // Means differ by 1, but variance is high

        // Welch t-test
        let result = t_test_2sample(&x, &y, false, Alternative::TwoSided, 0.95).unwrap();
        assert!(result.p_value > 0.05);
    }

    #[test]
    fn test_t_test_paired() {
        // Use data with varying differences to avoid zero variance error
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [2.5, 3.0, 3.5, 5.5, 7.0]; // differences: -1.5, -1, -0.5, -1.5, -2.0 (mean=-1.3)
        let result = t_test_paired(&x, &y, Alternative::TwoSided, 0.95).unwrap();
        assert!(result.p_value < 0.05); // Should reject null of zero mean difference
    }

    #[test]
    fn test_ks_test_1sample() {
        let mut rng = Pcg64::seed_from_u64(42);
        let normal = Normal::new(0.0, 1.0).unwrap();
        // Use Box-Muller transform to generate normal samples from uniform
        let mut data = Vec::with_capacity(100);
        for _ in 0..50 {
            let u1: f64 = rng.next_f64();
            let u2: f64 = rng.next_f64();
            let z0 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
            let z1 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).sin();
            data.push(z0);
            data.push(z1);
        }

        let result = ks_test_1sample(&data, |x| normal.cdf(x), Alternative::TwoSided).unwrap();
        // Data comes from the same distribution, so p-value should be high
        assert!(result.p_value > 0.05);
    }

    #[test]
    fn test_ks_test_2sample() {
        let mut rng1 = Pcg64::seed_from_u64(42);
        let mut rng2 = Pcg64::seed_from_u64(43);
        let _normal = Normal::new(0.0, 1.0).unwrap();

        let mut data1 = Vec::with_capacity(100);
        let mut data2 = Vec::with_capacity(100);
        for _ in 0..50 {
            let u1: f64 = rng1.next_f64();
            let u2: f64 = rng1.next_f64();
            let z0 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
            let z1 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).sin();
            data1.push(z0);
            data1.push(z1);

            let u1: f64 = rng2.next_f64();
            let u2: f64 = rng2.next_f64();
            let z0 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
            let z1 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).sin();
            data2.push(z0);
            data2.push(z1);
        }

        let result = ks_test_2sample(&data1, &data2, Alternative::TwoSided).unwrap();
        // Same distribution, p-value should be high
        assert!(result.p_value > 0.05);
    }

    #[test]
    fn test_effect_sizes() {
        // Use original data for two-sample tests (constant difference is OK for two-sample)
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [2.0, 3.0, 4.0, 5.0, 6.0];

        let d = cohens_d(&x, &y, true);
        assert_relative_eq!(d, -0.632455532, epsilon = 1e-6);

        let g = hedges_g(&x, &y, true);
        assert_relative_eq!(g, -0.57125, epsilon = 1e-5);

        // For one-sample effect size, use a different dataset with non-zero variance
        let diffs = [1.0, 2.0, 3.0, 4.0]; // mean=2.5, sd≈1.29, d=2.5/1.29≈1.936
        let d_one = cohens_d_onesample(&diffs);
        assert_relative_eq!(d_one, 2.5 / 1.290994, epsilon = 1e-4);
    }

    #[test]
    fn test_test_result_methods() {
        let result = TestResult::new(2.5, 0.02, Alternative::TwoSided, "Test");
        assert!(result.reject(0.05));
        assert!(!result.reject(0.01));

        let result = result.with_dof(10.0);
        assert_eq!(result.dof(), Some(10.0));

        let summary = result.summary();
        assert!(summary.contains("Test"));
        assert!(summary.contains("2.5000"));
        assert!(summary.contains("0.0200"));
    }
}

//! Residual diagnostics: ACF, Ljung-Box, Jarque-Bera normality, and ARCH-LM.

/// Residual diagnostic summary.
#[derive(Debug, Clone)]
pub struct ResidualReport {
    pub count: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub skewness: f64,
    pub kurtosis: f64,
    pub acf: Vec<f64>,
    pub ljung_box_q: f64,
    pub jarque_bera: f64,
    pub arch_lm_stat: f64,
}

/// Compute sample autocorrelation up to `max_lag`.
pub fn sample_acf(values: &[f64], max_lag: usize) -> Vec<f64> {
    let n = values.len();
    if n < 2 {
        return Vec::new();
    }
    let mean = values.iter().sum::<f64>() / n as f64;
    let denom: f64 = values.iter().map(|&v| (v - mean).powi(2)).sum();
    if denom <= 1e-18 {
        return vec![0.0; max_lag.min(n - 1)];
    }
    (1..=max_lag.min(n - 1))
        .map(|lag| {
            let num: f64 = (0..(n - lag))
                .map(|i| (values[i] - mean) * (values[i + lag] - mean))
                .sum();
            num / denom
        })
        .collect()
}

/// Analyze standardized or raw residuals.
pub fn analyze_residuals(residuals: &[f64], lags: usize) -> ResidualReport {
    let n = residuals.len().max(1);
    let nf = n as f64;
    let mean = residuals.iter().sum::<f64>() / nf;
    let m2 = residuals.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / nf;
    let std_dev = m2.sqrt().max(1e-12);
    let m3 = residuals
        .iter()
        .map(|&v| ((v - mean) / std_dev).powi(3))
        .sum::<f64>()
        / nf;
    let m4 = residuals
        .iter()
        .map(|&v| ((v - mean) / std_dev).powi(4))
        .sum::<f64>()
        / nf;

    let acf = sample_acf(residuals, lags);
    let ljung_box_q = nf
        * (nf + 2.0)
        * acf
            .iter()
            .enumerate()
            .map(|(idx, &r)| (r * r) / (nf - (idx + 1) as f64).max(1.0))
            .sum::<f64>();

    let jarque_bera = (nf / 6.0) * (m3 * m3 + 0.25 * (m4 - 3.0).powi(2));

    let sq: Vec<f64> = residuals.iter().map(|&r| r * r).collect();
    let sq_acf = sample_acf(&sq, lags.min(5));
    let arch_lm_stat = nf * sq_acf.iter().map(|&r| r * r).sum::<f64>();

    ResidualReport {
        count: residuals.len(),
        mean,
        std_dev,
        skewness: m3,
        kurtosis: m4,
        acf,
        ljung_box_q,
        jarque_bera,
        arch_lm_stat,
    }
}

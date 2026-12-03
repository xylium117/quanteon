//! Parameter identification and Hessian conditioning diagnostics.

use nalgebra::DMatrix;

/// Identification report.
#[derive(Debug, Clone)]
pub struct IdentificationReport {
    pub condition_number: Option<f64>,
    pub correlations: Vec<Vec<f64>>,
    pub weak_identification_warnings: Vec<String>,
}

/// Analyze parameter identification from an estimated covariance matrix.
pub fn analyze_identification(names: &[String], covariance: &[Vec<f64>]) -> IdentificationReport {
    let n = covariance.len();
    if n == 0 {
        return IdentificationReport {
            condition_number: None,
            correlations: Vec::new(),
            weak_identification_warnings: Vec::new(),
        };
    }

    let mut mat = DMatrix::zeros(n, n);
    for i in 0..n {
        for j in 0..n {
            mat[(i, j)] = covariance[i][j];
        }
    }
    let svd = mat.svd(false, false);
    let s_max = svd.singular_values.iter().copied().fold(0.0_f64, f64::max);
    let s_min = svd
        .singular_values
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let cond = if s_min > 1e-18 {
        Some(s_max / s_min)
    } else {
        Some(f64::INFINITY)
    };

    let mut warnings = Vec::new();
    if let Some(c) = cond {
        if c > 1e6 {
            warnings.push(format!(
                "Ill-conditioned covariance matrix (cond = {c:.2e})"
            ));
        }
    }

    let mut corr = vec![vec![0.0_f64; n]; n];
    for i in 0..n {
        for j in 0..n {
            let denom =
                (covariance[i][i].max(0.0).sqrt() * covariance[j][j].max(0.0).sqrt()).max(1e-18);
            let r = (covariance[i][j] / denom).clamp(-1.0, 1.0);
            corr[i][j] = r;
            if i < j && r.abs() > 0.95 {
                warnings.push(format!(
                    "Near-collinear parameters '{}' and '{}' (corr = {r:.3})",
                    names[i], names[j]
                ));
            }
        }
    }

    IdentificationReport {
        condition_number: cond,
        correlations: corr,
        weak_identification_warnings: warnings,
    }
}

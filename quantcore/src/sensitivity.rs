//! Global and local sensitivity analysis.
//!
//! Mirrors `@quanteon/core/sensitivity`:
//! - Sobol–Saltelli variance-based global sensitivity indices (`S_i` first-order and `S_Ti` total-order)
//! - One-At-A-Time (OAT) Tornado perturbation analysis

use rand::Rng;

/// Sobol–Saltelli global sensitivity indices for `d` input parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct SobolIndices {
    /// First-order main-effect indices `S_i = Var(E[Y | X_i]) / Var(Y)`.
    pub first_order: Vec<f64>,
    /// Total-effect indices `S_Ti = E[Var(Y | X_{~i})] / Var(Y)`.
    pub total_order: Vec<f64>,
    /// Estimated unconditional output variance `Var(Y)`.
    pub total_variance: f64,
}

/// Computes Sobol first-order (`S_i`) and total-order (`S_Ti`) indices via Saltelli's
/// radial sampling design (Jansen 1999 estimators) over `bounds` (`[min, max]` per dimension).
pub fn sobol_saltelli_indices<F, R>(
    model: F,
    bounds: &[(f64, f64)],
    base_samples: usize,
    rng: &mut R,
) -> SobolIndices
where
    F: Fn(&[f64]) -> f64,
    R: Rng + ?Sized,
{
    let d = bounds.len();
    let n = base_samples.max(2);
    if d == 0 {
        return SobolIndices {
            first_order: Vec::new(),
            total_order: Vec::new(),
            total_variance: 0.0,
        };
    }

    let sample_row = |rng: &mut R| -> Vec<f64> {
        bounds
            .iter()
            .map(|&(lo, hi)| lo + rng.gen::<f64>() * (hi - lo))
            .collect()
    };

    let a: Vec<Vec<f64>> = (0..n).map(|_| sample_row(rng)).collect();
    let b: Vec<Vec<f64>> = (0..n).map(|_| sample_row(rng)).collect();

    let ya: Vec<f64> = a.iter().map(|row| model(row)).collect();
    let yb: Vec<f64> = b.iter().map(|row| model(row)).collect();

    let mean_y = (ya.iter().sum::<f64>() + yb.iter().sum::<f64>()) / (2.0 * n as f64);
    let var_y = (ya.iter().map(|&y| (y - mean_y).powi(2)).sum::<f64>()
        + yb.iter().map(|&y| (y - mean_y).powi(2)).sum::<f64>())
        / (2.0 * n as f64 - 1.0);

    if var_y <= 1e-18 {
        return SobolIndices {
            first_order: vec![0.0; d],
            total_order: vec![0.0; d],
            total_variance: 0.0,
        };
    }

    let mut first_order = vec![0.0; d];
    let mut total_order = vec![0.0; d];
    let mut ab_row = vec![0.0; d];

    for i in 0..d {
        let mut s_num = 0.0;
        let mut st_num = 0.0;
        for k in 0..n {
            ab_row.copy_from_slice(&a[k]);
            ab_row[i] = b[k][i];
            let y_ab = model(&ab_row);
            // Saltelli (2010) first-order & Jansen (1999) total-order estimators
            s_num += yb[k] * (y_ab - ya[k]);
            st_num += (ya[k] - y_ab).powi(2);
        }
        first_order[i] = (s_num / (n as f64 * var_y)).clamp(-0.1, 1.1);
        total_order[i] = (st_num / (2.0 * n as f64 * var_y)).clamp(0.0, 1.1);
    }

    SobolIndices {
        first_order,
        total_order,
        total_variance: var_y,
    }
}

/// Single bar in a One-At-A-Time (OAT) Tornado chart.
#[derive(Debug, Clone, PartialEq)]
pub struct TornadoBar {
    /// Input variable index.
    pub index: usize,
    /// Model output at the baseline parameter vector.
    pub baseline: f64,
    /// Output when parameter `index` is set to its low bound.
    pub low_output: f64,
    /// Output when parameter `index` is set to its high bound.
    pub high_output: f64,
    /// Total output swing `|high_output - low_output|`.
    pub swing: f64,
}

/// Runs One-At-A-Time (OAT) sensitivity analysis sorted by descending output swing.
pub fn oat_tornado<F>(model: F, baseline: &[f64], bounds: &[(f64, f64)]) -> Vec<TornadoBar>
where
    F: Fn(&[f64]) -> f64,
{
    let base_val = model(baseline);
    let mut bars = Vec::with_capacity(baseline.len());
    let mut probe = baseline.to_vec();

    for (i, &(lo, hi)) in bounds.iter().enumerate() {
        let orig = probe[i];
        probe[i] = lo;
        let low_output = model(&probe);
        probe[i] = hi;
        let high_output = model(&probe);
        probe[i] = orig;

        bars.push(TornadoBar {
            index: i,
            baseline: base_val,
            low_output,
            high_output,
            swing: (high_output - low_output).abs(),
        });
    }

    bars.sort_by(|a, b| b.swing.total_cmp(&a.swing));
    bars
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn test_sobol_linear_additive_and_tornado() {
        let mut rng = StdRng::seed_from_u64(7);
        // f(x0, x1) = 3*x0 + 1*x1 on [0, 1]^2 => S0 ≈ 9/10 = 0.9, S1 ≈ 1/10 = 0.1
        let model = |x: &[f64]| 3.0 * x[0] + x[1];
        let bounds = [(0.0, 1.0), (0.0, 1.0)];
        let idx = sobol_saltelli_indices(model, &bounds, 2000, &mut rng);
        assert!((idx.first_order[0] - 0.9).abs() < 0.08);
        assert!((idx.first_order[1] - 0.1).abs() < 0.08);
        assert!((idx.total_order[0] - 0.9).abs() < 0.08);

        let bars = oat_tornado(model, &[0.5, 0.5], &bounds);
        assert_eq!(bars[0].index, 0);
        assert!((bars[0].swing - 3.0).abs() < 1e-12);
    }
}

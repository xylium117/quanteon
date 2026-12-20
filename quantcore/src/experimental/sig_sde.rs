//! 3.2 Sparse-Tensor Signature SDEs (Sig-SDEs) with Offline–Online Split Calibration.
//!
//! Workflow:
//! 1. **Offline stage:** Precompute truncated Chen path signatures (levels 1–2)
//!    for a fixed driving semimartingale ensemble once. Apply L1-magnitude sparsity
//!    pruning to drop uninformative tensor coordinates.
//! 2. **Online stage:** Fit linear signature-payoff/surface coefficients via fast
//!    closed-form / ridge-regularized least squares against the precomputed expected
//!    signature matrix with **zero path re-simulation inside the calibration loop**.

use crate::advanced::path_signature_level2;

/// Offline precomputed signature feature store with L1-pruned coordinate mask.
#[derive(Debug, Clone)]
pub struct OfflineSignatureCache {
    /// Kept feature indices after L1-threshold pruning.
    pub active_indices: Vec<usize>,
    /// Row-major sparse feature matrix `(n_instruments x n_active)`.
    pub features: Vec<f64>,
    /// Number of active signature basis coordinates.
    pub n_active: usize,
    /// Number of cached paths used in the offline expectation.
    pub n_paths: usize,
    /// Original dense signature dimension `d + d^2`.
    pub dense_dim: usize,
}

impl OfflineSignatureCache {
    /// Builds the offline expected-signature cache from an ensemble of driving paths
    /// evaluated over `payoff_weights` (e.g., option strikes/maturities).
    ///
    /// Applies L1 pruning: drops basis coordinates whose mean absolute signature
    /// magnitude falls below `l1_threshold`.
    pub fn build(paths: &[Vec<Vec<f64>>], l1_threshold: f64) -> Self {
        assert!(!paths.is_empty());
        let n_paths = paths.len();
        let dense_sigs: Vec<Vec<f64>> = paths.iter().map(|p| path_signature_level2(p)).collect();
        let dense_dim = dense_sigs[0].len();

        let mut mean_abs = vec![0.0; dense_dim];
        for sig in &dense_sigs {
            for (k, &val) in sig.iter().enumerate() {
                mean_abs[k] += val.abs() / (n_paths as f64);
            }
        }

        let mut active_indices: Vec<usize> = mean_abs
            .iter()
            .enumerate()
            .filter_map(|(k, &m)| if m >= l1_threshold { Some(k) } else { None })
            .collect();
        if active_indices.is_empty() {
            // Always keep at least the largest coordinate.
            if let Some((best, _)) = mean_abs
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            {
                active_indices.push(best);
            }
        }

        let n_active = active_indices.len();
        let mut features = Vec::with_capacity(n_paths * n_active);
        for sig in &dense_sigs {
            for &idx in &active_indices {
                features.push(sig[idx]);
            }
        }

        Self {
            active_indices,
            features,
            n_active,
            n_paths,
            dense_dim,
        }
    }

    /// Computes expected signature vector across the cached paths (length `n_active`).
    pub fn expected_signature(&self) -> Vec<f64> {
        let mut out = vec![0.0; self.n_active];
        let inv = 1.0 / (self.n_paths as f64);
        for p in 0..self.n_paths {
            let row = &self.features[p * self.n_active..(p + 1) * self.n_active];
            for j in 0..self.n_active {
                out[j] += row[j] * inv;
            }
        }
        out
    }

    /// Online ridge-regularized least-squares calibration:
    ///   `min_theta ||Phi * theta - targets||_2^2 + ridge * ||theta||_2^2`
    /// where `Phi` is the precomputed `(n_instruments x n_active)` design matrix.
    /// Zero path simulation happens inside this function.
    pub fn calibrate_online(
        phi_row_major: &[f64],
        n_instruments: usize,
        n_active: usize,
        targets: &[f64],
        ridge: f64,
    ) -> Vec<f64> {
        assert_eq!(phi_row_major.len(), n_instruments * n_active);
        assert_eq!(targets.len(), n_instruments);

        // Form normal equations: (Phi^T Phi + ridge * I) theta = Phi^T y
        let mut a = vec![0.0; n_active * n_active];
        let mut b = vec![0.0; n_active];
        for r in 0..n_instruments {
            let row = &phi_row_major[r * n_active..(r + 1) * n_active];
            let y = targets[r];
            for i in 0..n_active {
                b[i] += row[i] * y;
                for j in i..n_active {
                    a[i * n_active + j] += row[i] * row[j];
                }
            }
        }
        for i in 0..n_active {
            a[i * n_active + i] += ridge.max(1e-12);
            for j in 0..i {
                a[i * n_active + j] = a[j * n_active + i];
            }
        }

        // Solve symmetric positive definite system via Cholesky factorization.
        let mut l = vec![0.0; n_active * n_active];
        for i in 0..n_active {
            for j in 0..=i {
                let mut sum = a[i * n_active + j];
                for k in 0..j {
                    sum -= l[i * n_active + k] * l[j * n_active + k];
                }
                if i == j {
                    l[i * n_active + j] = sum.max(1e-18).sqrt();
                } else {
                    l[i * n_active + j] = sum / l[j * n_active + j];
                }
            }
        }

        // Forward substitution: L z = b
        let mut z = vec![0.0; n_active];
        for i in 0..n_active {
            let mut sum = b[i];
            for k in 0..i {
                sum -= l[i * n_active + k] * z[k];
            }
            z[i] = sum / l[i * n_active + i];
        }

        // Backward substitution: L^T theta = z
        let mut theta = vec![0.0; n_active];
        for i in (0..n_active).rev() {
            let mut sum = z[i];
            for k in (i + 1)..n_active {
                sum -= l[k * n_active + i] * theta[k];
            }
            theta[i] = sum / l[i * n_active + i];
        }
        theta
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_offline_prune_and_online_calibration_exact_recovery() {
        // Construct 2D paths with 2nd dimension nearly flat so L1 pruning drops it.
        let mut paths = Vec::new();
        for p in 0..16 {
            let scale = 0.05 * ((p as f64) + 1.0);
            let mut path = Vec::new();
            for t in 0..10 {
                let u = (t as f64) / 9.0;
                path.push(vec![scale * u, 1e-6 * u]);
            }
            paths.push(path);
        }

        let cache = OfflineSignatureCache::build(&paths, 1e-4);
        assert!(
            cache.n_active < cache.dense_dim,
            "expected L1 pruning to reduce dimension"
        );

        let esig = cache.expected_signature();
        assert_eq!(esig.len(), cache.n_active);

        let theta_true: Vec<f64> = (0..cache.n_active)
            .map(|i| 0.5 + (i as f64) * 0.25)
            .collect();
        let mut targets = vec![0.0; cache.n_paths];
        for (r, target) in targets.iter_mut().enumerate().take(cache.n_paths) {
            let row = &cache.features[r * cache.n_active..(r + 1) * cache.n_active];
            for j in 0..cache.n_active {
                *target += row[j] * theta_true[j];
            }
        }

        let theta_fit = OfflineSignatureCache::calibrate_online(
            &cache.features,
            cache.n_paths,
            cache.n_active,
            &targets,
            1e-10,
        );
        for (a, b) in theta_true.iter().zip(theta_fit.iter()) {
            assert!((a - b).abs() < 1e-5, "fit mismatch: true={a}, fit={b}");
        }
    }
}

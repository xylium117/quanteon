//! Deep Learning Portfolio Allocator (Pure-Rust MLP + Softmax Simplex)
//!
//! Provides feature extraction from return series, dense neural layers with
//! deterministic Xavier initialization, ReLU/Tanh/Softmax activations, and
//! end-to-end portfolio weight prediction.

use crate::types::{DMatrix, Weights};
use nalgebra::DVector;

#[derive(Debug, Clone)]
pub struct DenseLayer {
    pub weights: DMatrix<f64>,
    pub bias: DVector<f64>,
}

impl DenseLayer {
    /// Deterministic Xavier/Glorot initialization
    pub fn new(in_dim: usize, out_dim: usize, seed: u64) -> Self {
        let scale = (2.0 / ((in_dim + out_dim).max(1) as f64)).sqrt();
        let mut state = seed.wrapping_add(0x9e3779b97f4a7c15);
        let mut weights = DMatrix::zeros(out_dim, in_dim);

        for r in 0..out_dim {
            for c in 0..in_dim {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let u = ((state >> 11) as f64) / ((1u64 << 53) as f64);
                weights[(r, c)] = (u * 2.0 - 1.0) * scale;
            }
        }

        Self {
            weights,
            bias: DVector::zeros(out_dim),
        }
    }

    pub fn forward(&self, input: &DVector<f64>) -> DVector<f64> {
        &self.weights * input + &self.bias
    }
}

/// Numerically stable softmax projecting logits onto the portfolio simplex
pub fn softmax(logits: &DVector<f64>) -> Weights {
    if logits.is_empty() {
        return DVector::zeros(0);
    }
    let max_val = logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut exps = logits.map(|x| (x - max_val).exp());
    let sum = exps.sum();
    if sum > 1e-12 {
        exps /= sum;
    } else {
        exps.fill(1.0 / (logits.len() as f64));
    }
    exps
}

/// Extract per-asset statistical features: [mean, volatility, momentum, downside_vol]
pub fn extract_return_features(returns_window: &[Vec<f64>]) -> DVector<f64> {
    if returns_window.is_empty() {
        return DVector::zeros(0);
    }
    let t_len = returns_window.len();
    let n_assets = returns_window[0].len();
    let mut feats = Vec::with_capacity(n_assets * 4);

    for i in 0..n_assets {
        let mut sum = 0.0;
        for row in returns_window {
            sum += row.get(i).copied().unwrap_or(0.0);
        }
        let mean = sum / (t_len as f64);

        let mut var = 0.0;
        let mut down_var = 0.0;
        for row in returns_window {
            let r = row.get(i).copied().unwrap_or(0.0);
            var += (r - mean).powi(2);
            if r < 0.0 {
                down_var += r * r;
            }
        }
        let vol = (var / (t_len.max(2) - 1) as f64).sqrt();
        let down_vol = (down_var / (t_len as f64)).sqrt();
        let momentum = sum;

        feats.push(mean);
        feats.push(vol);
        feats.push(momentum);
        feats.push(down_vol);
    }

    DVector::from_vec(feats)
}

/// Two-layer neural network portfolio allocator outputting simplex weights
#[derive(Debug, Clone)]
pub struct DeepPortfolioAllocator {
    pub hidden1: DenseLayer,
    pub hidden2: DenseLayer,
    pub output: DenseLayer,
    pub n_assets: usize,
}

impl DeepPortfolioAllocator {
    pub fn new(n_assets: usize, hidden_dim: usize, seed: u64) -> Self {
        let in_dim = n_assets * 4;
        Self {
            hidden1: DenseLayer::new(in_dim, hidden_dim, seed),
            hidden2: DenseLayer::new(hidden_dim, hidden_dim, seed.wrapping_add(1)),
            output: DenseLayer::new(hidden_dim, n_assets, seed.wrapping_add(2)),
            n_assets,
        }
    }

    /// Predict portfolio weights from a lookback window of asset returns
    pub fn predict(&self, returns_window: &[Vec<f64>]) -> Weights {
        let features = extract_return_features(returns_window);
        if features.is_empty() {
            return DVector::from_element(self.n_assets, 1.0 / (self.n_assets.max(1) as f64));
        }
        let h1 = self.hidden1.forward(&features).map(|x| x.tanh());
        let h2 = self.hidden2.forward(&h1).map(|x| x.max(0.0));
        let logits = self.output.forward(&h2);
        softmax(&logits)
    }
}

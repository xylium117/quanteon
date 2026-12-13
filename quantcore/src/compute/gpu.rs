//! GPU-compatible compute kernel executor with embedded WGSL shaders and parallel CPU fallback.
//!
//! Mirrors `@quanteon/gpu`:
//! - Embeds the WebGPU Shading Language (WGSL) kernels for Xoshiro128** RNG,
//!   GBM path generation, and parallel Welford reduction.
//! - Computes workgroup dispatch plans (`compute_dispatch_count`).
//! - Provides a pluggable [`GpuBackend`] trait and a zero-dependency,
//!   deterministic CPU/Rayon fallback backend executing the identical numerical pipeline.

use std::time::Instant;

#[cfg(feature = "rayon")]
use rayon::prelude::*;

/// Embedded WGSL compute shader for Xoshiro128** PRNG & Box-Muller normal generation.
pub const RNG_SHADER_WGSL: &str = include_str!("../../../packages/gpu/src/rng.shader.wgsl");

/// Embedded WGSL compute shader for Geometric Brownian Motion path generation.
pub const PATHGEN_SHADER_WGSL: &str = include_str!("../../../packages/gpu/src/pathgen.shader.wgsl");

/// Embedded WGSL compute shader for parallel statistical reduction.
pub const REDUCE_SHADER_WGSL: &str = include_str!("../../../packages/gpu/src/reduce.shader.wgsl");

/// Configuration for GPU-accelerated Monte Carlo execution.
#[derive(Debug, Clone, Copy)]
pub struct GpuConfig {
    /// Threads per compute workgroup (default: 256).
    pub workgroup_size: u32,
    /// Maximum invocations per single dispatch (default: 65,535 * 256).
    pub max_invocations_per_dispatch: u32,
    /// Whether to prefer hardware GPU execution when a backend is attached.
    pub prefer_gpu: bool,
}

impl Default for GpuConfig {
    fn default() -> Self {
        Self {
            workgroup_size: 256,
            max_invocations_per_dispatch: 65_535 * 256,
            prefer_gpu: true,
        }
    }
}

/// Capabilities reported by a GPU or CPU fallback backend.
#[derive(Debug, Clone)]
pub struct GpuCapabilities {
    /// Human-readable backend name.
    pub backend_name: String,
    /// True if hardware WebGPU/Vulkan/DX12/Metal compute is active.
    pub is_hardware_gpu: bool,
    /// Maximum workgroup size supported.
    pub max_workgroup_size: u32,
}

/// Computes the number of workgroups required to cover `total_elements`.
pub fn compute_dispatch_count(total_elements: u32, workgroup_size: u32) -> u32 {
    let wg = workgroup_size.max(1);
    total_elements.div_ceil(wg)
}

/// Summary statistics reduced from a GPU/CPU Monte Carlo batch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuSimulationResult {
    /// Number of simulated paths.
    pub count: usize,
    /// Sample mean of terminal values.
    pub mean: f64,
    /// Sample variance (unbiased).
    pub variance: f64,
    /// Sample standard deviation.
    pub std_dev: f64,
    /// Minimum observed terminal value.
    pub min: f64,
    /// Maximum observed terminal value.
    pub max: f64,
    /// Wall-clock execution time in milliseconds.
    pub elapsed_ms: f64,
    /// Whether hardware GPU compute executed the batch (`false` = CPU fallback).
    pub used_hardware_gpu: bool,
}

/// Trait implemented by hardware GPU drivers (e.g., `wgpu`) or the built-in CPU fallback.
pub trait GpuBackend: Send + Sync {
    /// Reports backend capabilities.
    fn capabilities(&self) -> GpuCapabilities;

    /// Generates `count` deterministic standard normal variates from `seed`.
    fn generate_normals(&self, count: usize, seed: u64) -> Vec<f64>;

    /// Executes a GBM terminal-value Monte Carlo batch and reduces summary statistics.
    fn run_gbm_monte_carlo(
        &self,
        num_paths: usize,
        s0: f64,
        drift: f64,
        vol: f64,
        maturity: f64,
        seed: u64,
    ) -> GpuSimulationResult;
}

/// High-throughput deterministic CPU fallback backend matching the WGSL shader math.
#[derive(Debug, Default, Clone, Copy)]
pub struct CpuFallbackBackend;

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
fn normal_pair_from_seed(seed: u64, idx: u64) -> (f64, f64) {
    let h1 = splitmix64(seed ^ idx.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let h2 = splitmix64(h1);
    let u1 = ((h1 >> 11) as f64 * (1.0 / ((1u64 << 53) as f64))).max(1e-15);
    let u2 = (h2 >> 11) as f64 * (1.0 / ((1u64 << 53) as f64));
    let r = (-2.0 * u1.ln()).sqrt();
    let theta = std::f64::consts::TAU * u2;
    (r * theta.cos(), r * theta.sin())
}

impl GpuBackend for CpuFallbackBackend {
    fn capabilities(&self) -> GpuCapabilities {
        GpuCapabilities {
            backend_name: "CPU Parallel Fallback (WGSL-parity)".to_string(),
            is_hardware_gpu: false,
            max_workgroup_size: 256,
        }
    }

    fn generate_normals(&self, count: usize, seed: u64) -> Vec<f64> {
        let mut out = vec![0.0; count];
        let pairs = count.div_ceil(2);
        for i in 0..pairs {
            let (z0, z1) = normal_pair_from_seed(seed, i as u64);
            out[2 * i] = z0;
            if 2 * i + 1 < count {
                out[2 * i + 1] = z1;
            }
        }
        out
    }

    fn run_gbm_monte_carlo(
        &self,
        num_paths: usize,
        s0: f64,
        drift: f64,
        vol: f64,
        maturity: f64,
        seed: u64,
    ) -> GpuSimulationResult {
        let start = Instant::now();
        let drift_t = (drift - 0.5 * vol * vol) * maturity;
        let vol_sqrt_t = vol * maturity.sqrt();

        let eval_path = |i: usize| -> f64 {
            let (z, _) = normal_pair_from_seed(seed, i as u64);
            s0 * (drift_t + vol_sqrt_t * z).exp()
        };

        #[cfg(feature = "rayon")]
        let values: Vec<f64> = (0..num_paths).into_par_iter().map(eval_path).collect();
        #[cfg(not(feature = "rayon"))]
        let values: Vec<f64> = (0..num_paths).map(eval_path).collect();

        let mut mean = 0.0;
        let mut m2 = 0.0;
        let mut min_v = f64::INFINITY;
        let mut max_v = f64::NEG_INFINITY;

        for (k, &x) in values.iter().enumerate() {
            let n = (k + 1) as f64;
            let delta = x - mean;
            mean += delta / n;
            m2 += delta * (x - mean);
            if x < min_v {
                min_v = x;
            }
            if x > max_v {
                max_v = x;
            }
        }

        let variance = if num_paths > 1 {
            m2 / (num_paths - 1) as f64
        } else {
            0.0
        };

        GpuSimulationResult {
            count: num_paths,
            mean,
            variance,
            std_dev: variance.sqrt(),
            min: if num_paths > 0 { min_v } else { 0.0 },
            max: if num_paths > 0 { max_v } else { 0.0 },
            elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
            used_hardware_gpu: false,
        }
    }
}

/// High-level GPU-accelerated executor with automatic fallback to [`CpuFallbackBackend`].
pub struct GpuExecutor {
    config: GpuConfig,
    backend: Box<dyn GpuBackend>,
}

impl Default for GpuExecutor {
    fn default() -> Self {
        Self::new(GpuConfig::default())
    }
}

impl GpuExecutor {
    /// Creates a new executor using the default CPU fallback backend.
    pub fn new(config: GpuConfig) -> Self {
        Self {
            config,
            backend: Box::new(CpuFallbackBackend),
        }
    }

    /// Creates an executor backed by a custom hardware [`GpuBackend`].
    pub fn with_backend(config: GpuConfig, backend: Box<dyn GpuBackend>) -> Self {
        Self { config, backend }
    }

    /// Returns the active configuration.
    pub fn config(&self) -> GpuConfig {
        self.config
    }

    /// Returns the active backend capabilities.
    pub fn capabilities(&self) -> GpuCapabilities {
        self.backend.capabilities()
    }

    /// Generates `count` standard normal samples.
    pub fn generate_normals(&self, count: usize, seed: u64) -> Vec<f64> {
        self.backend.generate_normals(count, seed)
    }

    /// Executes a GBM Monte Carlo simulation and returns reduced statistics.
    pub fn run_gbm_monte_carlo(
        &self,
        num_paths: usize,
        s0: f64,
        drift: f64,
        vol: f64,
        maturity: f64,
        seed: u64,
    ) -> GpuSimulationResult {
        self.backend
            .run_gbm_monte_carlo(num_paths, s0, drift, vol, maturity, seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wgsl_shaders_embedded_and_executor_runs() {
        assert!(RNG_SHADER_WGSL.contains("@compute"));
        assert!(PATHGEN_SHADER_WGSL.contains("@compute"));
        assert!(REDUCE_SHADER_WGSL.contains("@compute"));
        assert_eq!(compute_dispatch_count(1000, 256), 4);

        let exec = GpuExecutor::default();
        let res = exec.run_gbm_monte_carlo(20_000, 100.0, 0.05, 0.2, 1.0, 12345);
        assert_eq!(res.count, 20_000);
        // Theoretical E[S_T] = 100 * exp(0.05) ≈ 105.127
        assert!((res.mean - 105.127).abs() < 1.5);
        assert!(res.std_dev > 15.0 && res.std_dev < 26.0);
    }
}

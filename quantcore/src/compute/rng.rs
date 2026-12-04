//! RNG abstraction layer for the computation module.
//!
//! This module provides a unified interface for random number generation
//! that works with the existing quanteon-core RNG infrastructure while
//! adding simulation-specific abstractions like independent sub-streams,
//! parallel RNG management, and sequence generation.

use crate::compute::config::RngAlgorithm;
use crate::rng::{
    ChaCha12, ChaCha8, Pcg64, Philox4x32, Philox4x64, Rng, SplitMix64, XorShift64Star,
};
use core::fmt::Debug;
use std::sync::{Arc, Mutex};

/// A type-erased RNG that can be shared across threads.
///
/// This wraps a concrete RNG in an `Arc<Mutex<...>>` for thread-safe access.
/// The preferred pattern for parallel simulations is to use `RngStream`
/// with independent streams instead of sharing.
#[derive(Clone)]
pub struct SharedRng {
    inner: Arc<Mutex<Box<dyn RngCore>>>,
}

/// Core RNG operations needed for simulation (dyn-compatible subset).
pub trait RngCore: Send + Sync + Debug {
    /// Generate the next 64-bit unsigned integer.
    fn next_u64(&mut self) -> u64;
    /// Generate the next 64-bit floating-point number in [0, 1).
    fn next_f64(&mut self) -> f64;
    /// Fill a byte slice with random bytes.
    fn fill_bytes(&mut self, dest: &mut [u8]);
    /// Get the algorithm name.
    fn algorithm_name(&self) -> &'static str;
    /// Split the RNG into a new independent instance.
    fn split_boxed(&mut self) -> Box<dyn RngCore>;
}

/// Concrete implementation of RngCore for each RNG type.
macro_rules! impl_rng_core {
    ($type:ty) => {
        impl RngCore for $type {
            fn next_u64(&mut self) -> u64 {
                // Use fully qualified trait syntax to call Rng trait method
                <Self as crate::rng::Rng>::next_u64(self)
            }
            fn next_f64(&mut self) -> f64 {
                <Self as crate::rng::Rng>::next_f64(self)
            }
            fn fill_bytes(&mut self, dest: &mut [u8]) {
                <Self as crate::rng::Rng>::fill_bytes(self, dest)
            }
            fn algorithm_name(&self) -> &'static str {
                <$type as crate::rng::Rng>::algorithm_name()
            }
            fn split_boxed(&mut self) -> Box<dyn RngCore> {
                Box::new(self.split())
            }
        }
    };
}

impl_rng_core!(Pcg64);
impl_rng_core!(XorShift64Star);
impl_rng_core!(SplitMix64);
impl_rng_core!(ChaCha8);
impl_rng_core!(ChaCha12);
impl_rng_core!(Philox4x32);
impl_rng_core!(Philox4x64);

impl SharedRng {
    /// Create a new shared RNG from a boxed RngCore.
    pub fn new(rng: Box<dyn RngCore>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(rng)),
        }
    }

    /// Create a shared RNG from an algorithm and seed.
    pub fn from_algorithm(algorithm: RngAlgorithm, seed: u64) -> Self {
        Self::new(algorithm.create_rng_core(seed))
    }

    /// Generate the next u64.
    pub fn next_u64(&self) -> u64 {
        self.inner.lock().unwrap().next_u64()
    }

    /// Generate the next f64 in [0, 1).
    pub fn next_f64(&self) -> f64 {
        self.inner.lock().unwrap().next_f64()
    }

    /// Fill a buffer with random bytes.
    pub fn fill_bytes(&self, dest: &mut [u8]) {
        self.inner.lock().unwrap().fill_bytes(dest);
    }

    /// Get the underlying RNG algorithm name.
    pub fn algorithm_name(&self) -> &'static str {
        self.inner.lock().unwrap().algorithm_name()
    }
}

impl Debug for SharedRng {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SharedRng")
            .field("algorithm", &self.algorithm_name())
            .finish()
    }
}

/// An independent stream of random numbers.
///
/// Each stream is created by splitting from a parent RNG, ensuring
/// statistical independence. This is the recommended way to parallelize
/// Monte Carlo simulations - each thread gets its own stream.
pub struct RngStream {
    rng: Box<dyn RngCore>,
}

impl RngStream {
    /// Create a new stream from a boxed RngCore.
    pub fn new(rng: Box<dyn RngCore>) -> Self {
        Self { rng }
    }

    /// Create a stream from an algorithm and seed.
    pub fn from_algorithm(algorithm: RngAlgorithm, seed: u64) -> Self {
        Self::new(algorithm.create_rng_core(seed))
    }

    /// Split this stream into two independent streams.
    ///
    /// The original stream continues from its current state.
    /// The returned stream starts at a statistically independent position.
    pub fn split(&mut self) -> Self {
        Self::new(self.rng.split_boxed())
    }

    /// Split into `n` independent streams at once.
    pub fn split_n(&mut self, n: usize) -> Vec<Self> {
        (0..n).map(|_| self.split()).collect()
    }

    /// Generate the next u64.
    pub fn next_u64(&mut self) -> u64 {
        self.rng.next_u64()
    }

    /// Generate the next f64 in [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        self.rng.next_f64()
    }

    /// Generate the next f64 in [min, max).
    pub fn next_f64_range(&mut self, min: f64, max: f64) -> f64 {
        min + self.next_f64() * (max - min)
    }

    /// Fill a buffer with random bytes.
    pub fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.rng.fill_bytes(dest);
    }

    /// Generate a vector of `n` uniform f64 values.
    pub fn next_f64_vec(&mut self, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.next_f64()).collect()
    }

    /// Generate a vector of `n` standard normal values using Box-Muller.
    pub fn next_normal_vec(&mut self, n: usize) -> Vec<f64> {
        let mut result = Vec::with_capacity(n);
        while result.len() < n {
            let u1 = self.next_f64();
            let u2 = self.next_f64();
            let z0 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
            let z1 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).sin();
            result.push(z0);
            if result.len() < n {
                result.push(z1);
            }
        }
        result.truncate(n);
        result
    }

    /// Get the RNG algorithm name.
    pub fn algorithm_name(&self) -> &'static str {
        self.rng.algorithm_name()
    }
}

impl Debug for RngStream {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RngStream")
            .field("algorithm", &self.algorithm_name())
            .finish()
    }
}

impl RngCore for RngStream {
    fn next_u64(&mut self) -> u64 {
        self.rng.next_u64()
    }
    fn next_f64(&mut self) -> f64 {
        self.rng.next_f64()
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.rng.fill_bytes(dest)
    }
    fn algorithm_name(&self) -> &'static str {
        self.rng.algorithm_name()
    }
    fn split_boxed(&mut self) -> Box<dyn RngCore> {
        Box::new(self.split())
    }
}

/// A master RNG that can spawn independent streams for parallel execution.
///
/// This uses the split method of the underlying RNG to generate
/// statistically independent streams for each worker.
pub struct MasterRng {
    master: Box<dyn RngCore>,
}

impl MasterRng {
    /// Create a new master RNG from a boxed RngCore.
    pub fn new(master: Box<dyn RngCore>) -> Self {
        Self { master }
    }

    /// Create a master RNG from an algorithm and seed.
    pub fn from_algorithm(algorithm: RngAlgorithm, seed: u64) -> Self {
        Self::new(algorithm.create_rng_core(seed))
    }

    /// Create a master RNG from system entropy.
    pub fn from_entropy(algorithm: RngAlgorithm) -> Self {
        Self::new(algorithm.create_rng_core_from_entropy())
    }

    /// Spawn `n` independent streams.
    pub fn spawn_streams(&mut self, n: usize) -> Vec<RngStream> {
        (0..n)
            .map(|_| RngStream::new(self.master.split_boxed()))
            .collect()
    }

    /// Spawn a single independent stream.
    pub fn spawn_stream(&mut self) -> RngStream {
        RngStream::new(self.master.split_boxed())
    }

    /// Get the underlying RNG algorithm name.
    pub fn algorithm_name(&self) -> &'static str {
        self.master.algorithm_name()
    }
}

impl Debug for MasterRng {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MasterRng")
            .field("algorithm", &self.algorithm_name())
            .finish()
    }
}

/// Generate a sequence of random numbers using a specific RNG algorithm.
///
/// This is a convenience function for simple use cases.
pub fn generate_sequence(algorithm: RngAlgorithm, seed: u64, n: usize) -> Vec<f64> {
    let mut rng = algorithm.create_rng_core(seed);
    let mut result = Vec::with_capacity(n);
    for _ in 0..n {
        result.push(rng.next_f64());
    }
    result
}

/// Generate a sequence of u64 random numbers.
pub fn generate_sequence_u64(algorithm: RngAlgorithm, seed: u64, n: usize) -> Vec<u64> {
    let mut rng = algorithm.create_rng_core(seed);
    let mut result = Vec::with_capacity(n);
    for _ in 0..n {
        result.push(rng.next_u64());
    }
    result
}

/// Create independent RNG streams for parallel processing.
///
/// This function creates `n_threads` independent streams by splitting
/// from a master RNG. Each stream can be used in a separate thread
/// without synchronization overhead.
pub fn create_parallel_streams(
    algorithm: RngAlgorithm,
    seed: u64,
    n_threads: usize,
) -> Vec<RngStream> {
    let mut master = MasterRng::from_algorithm(algorithm, seed);
    master.spawn_streams(n_threads)
}

/// Trait for generating random sequences for simulation.
///
/// This extends the basic `RngCore` trait with simulation-specific
/// sequence generation methods.
pub trait SimulationRng: RngCore {
    /// Generate a vector of `n` standard normal variates.
    fn next_normal_vec(&mut self, n: usize) -> Vec<f64> {
        let mut result = Vec::with_capacity(n);
        while result.len() < n {
            let u1 = self.next_f64();
            let u2 = self.next_f64();
            let z0 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
            let z1 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).sin();
            result.push(z0);
            if result.len() < n {
                result.push(z1);
            }
        }
        result.truncate(n);
        result
    }

    /// Generate antithetic pair: (x, 1-x) for uniform, or (z, -z) for normal.
    fn next_antithetic_f64(&mut self) -> (f64, f64) {
        let u = self.next_f64();
        (u, 1.0 - u)
    }

    /// Generate antithetic normal pair using Box-Muller transform: (z, -z).
    fn next_antithetic_normal(&mut self) -> (f64, f64) {
        let u1 = self.next_f64();
        let u2 = self.next_f64();
        let z = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
        (z, -z)
    }
}

// Implement for all RngCore types
impl<T: RngCore> SimulationRng for T {}

/// A deterministic sequence generator for quasi-Monte Carlo.
///
/// This is a placeholder for QMC sequences (Sobol, Halton, etc.)
/// which will be implemented in a separate module.
pub trait QmcGenerator: Send + Sync + Debug {
    /// The dimension of each point.
    fn dimension(&self) -> usize;

    /// Generate the next point in [0, 1)^d.
    fn next(&mut self) -> Vec<f64>;

    /// Generate `n` points at once.
    fn next_n(&mut self, n: usize) -> Vec<Vec<f64>> {
        (0..n).map(|_| self.next()).collect()
    }

    /// Reset to the beginning of the sequence.
    fn reset(&mut self);

    /// Skip ahead by `n` points.
    fn skip(&mut self, n: usize);

    /// Scramble the sequence with a seed (for randomized QMC).
    fn scramble(&mut self, seed: u64);

    /// Get the sequence name.
    fn name(&self) -> &'static str;
}

/// A simple pseudo-random sequence using the existing RNG infrastructure.
#[derive(Debug)]
pub struct PseudoRandomSequence {
    rng: Box<dyn RngCore>,
    dimension: usize,
}

impl PseudoRandomSequence {
    /// Create a new pseudo-random sequence.
    pub fn new(rng: Box<dyn RngCore>, dimension: usize) -> Self {
        Self { rng, dimension }
    }

    /// Create from algorithm and seed.
    pub fn from_algorithm(algorithm: RngAlgorithm, seed: u64, dimension: usize) -> Self {
        Self::new(algorithm.create_rng_core(seed), dimension)
    }
}

impl crate::compute::traits::RandomSequence for PseudoRandomSequence {
    type Output = Vec<f64>;

    fn next(&mut self) -> Vec<f64> {
        (0..self.dimension).map(|_| self.rng.next_f64()).collect()
    }

    fn next_n(&mut self, n: usize) -> Vec<Vec<f64>> {
        (0..n).map(|_| self.next()).collect()
    }

    fn reset(&mut self) {
        // For true reset, we'd need to store the initial seed
        // This is a limitation of the current design
    }

    fn dimension(&self) -> usize {
        self.dimension
    }

    fn is_deterministic(&self) -> bool {
        true
    }
}

// Re-export the RandomSequence and QmcSequence traits from traits module
pub use crate::compute::traits::{QmcSequence, RandomSequence};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shared_rng() {
        let rng = SharedRng::from_algorithm(RngAlgorithm::Pcg64, 42);
        let _ = rng.next_u64();
        let _ = rng.next_f64();
    }

    #[test]
    fn test_rng_stream() {
        let mut stream = RngStream::from_algorithm(RngAlgorithm::Pcg64, 42);
        let _ = stream.next_u64();
        let _ = stream.next_f64();
    }

    #[test]
    fn test_stream_split() {
        let mut stream = RngStream::from_algorithm(RngAlgorithm::Pcg64, 42);
        let mut stream2 = stream.split();
        let _ = stream.next_u64();
        let _ = stream2.next_u64();
    }

    #[test]
    fn test_master_rng() {
        let mut master = MasterRng::from_algorithm(RngAlgorithm::Pcg64, 42);
        let streams = master.spawn_streams(4);
        assert_eq!(streams.len(), 4);
    }

    #[test]
    fn test_generate_sequence() {
        let seq = generate_sequence(RngAlgorithm::Pcg64, 42, 100);
        assert_eq!(seq.len(), 100);
        for &x in &seq {
            assert!((0.0..1.0).contains(&x));
        }
    }

    #[test]
    fn test_create_parallel_streams() {
        let streams = create_parallel_streams(RngAlgorithm::Pcg64, 42, 4);
        assert_eq!(streams.len(), 4);
        for mut stream in streams {
            let _ = stream.next_f64();
        }
    }

    #[test]
    fn test_simulation_rng() {
        let mut rng = Pcg64::seed_from_u64(42);
        let normals = rng.next_normal_vec(10);
        assert_eq!(normals.len(), 10);
        for &z in &normals {
            assert!(z.is_finite());
        }
    }

    #[test]
    fn test_antithetic() {
        let mut rng = Pcg64::seed_from_u64(42);
        let (u1, u2) = rng.next_antithetic_f64();
        assert!((u1 + u2 - 1.0).abs() < 1e-10);

        let (z1, z2) = rng.next_antithetic_normal();
        assert!((z1 + z2).abs() < 1e-10);
    }

    #[test]
    fn test_pseudo_random_sequence() {
        let mut seq = PseudoRandomSequence::from_algorithm(RngAlgorithm::Pcg64, 42, 3);
        let point = seq.next();
        assert_eq!(point.len(), 3);
        for &v in &point {
            assert!((0.0..1.0).contains(&v));
        }
    }
}

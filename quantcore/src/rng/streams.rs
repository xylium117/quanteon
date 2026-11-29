//! Stream Splitting and Independent Sub-Streams
//!
//! This module provides utilities for creating independent random number
//! streams from a parent RNG, essential for parallel Monte Carlo simulations
//! and reproducible parallel computation.

use core::fmt::Debug;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::rng::{Rng, Seed, SeedableRng};
use crate::rng::seed::FromEntropy;

/// Trait for RNGs that support stream splitting
///
/// This trait extends the basic `Rng` trait with methods for creating
/// independent sub-streams. All RNGs in quanteon-core implement this.
pub trait StreamSplit: Rng {
    /// Create an independent sub-stream from this RNG.
    ///
    /// The returned RNG will produce a statistically independent sequence
    /// from the original. This is essential for parallel Monte Carlo simulations.
    fn split(&mut self) -> Box<dyn Rng>;

    /// Create multiple independent sub-streams at once.
    ///
    /// Note: This is provided as a default implementation. The `Rng` trait
    /// also provides a `split_n` method; use `StreamSplit::split_n` to
    /// explicitly call this version.
    fn split_n(&mut self, n: usize) -> Vec<Box<dyn Rng>> {
        (0..n).map(|_| StreamSplit::split(self)).collect()
    }
}

/// An independent stream that can be used for parallel computation
///
/// This wrapper provides a convenient way to manage multiple independent
/// streams derived from a single master RNG.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct IndependentStream<R: Rng + SeedableRng> {
    rng: R,
    stream_id: u64,
    parent_seed: Seed,
}

impl<R: Rng + SeedableRng> IndependentStream<R> {
    /// Create a new independent stream from an RNG
    pub fn new(rng: R, stream_id: u64, parent_seed: Seed) -> Self {
        Self { rng, stream_id, parent_seed }
    }

    /// Get the underlying RNG
    pub fn rng(&mut self) -> &mut R {
        &mut self.rng
    }

    /// Get the stream ID
    pub fn stream_id(&self) -> u64 {
        self.stream_id
    }

    /// Get the parent seed
    pub fn parent_seed(&self) -> Seed {
        self.parent_seed
    }

    /// Create a child stream from this stream
    pub fn split(&mut self) -> Self {
        let child_rng = self.rng.split();
        Self::new(child_rng, self.stream_id + 1, self.parent_seed)
    }

    /// Create multiple child streams
    pub fn split_n(&mut self, n: usize) -> Vec<Self> {
        (0..n).map(|_| self.split()).collect()
    }
}

impl<R: Rng + SeedableRng> Rng for IndependentStream<R> {
    type State = R::State;

    fn seed_from_u64(seed: u64) -> Self {
        let rng = R::seed_from_u64(seed);
        Self::new(rng, 0, Seed::from_u64(seed))
    }

    fn seed_from_bytes(seed: [u8; 32]) -> Self {
        let rng = R::seed_from_bytes(seed);
        Self::new(rng, 0, Seed::from_bytes(seed))
    }

    fn state(&self) -> Self::State {
        self.rng.state()
    }

    fn set_state(&mut self, state: Self::State) {
        self.rng.set_state(state);
    }

    fn next_u32(&mut self) -> u32 {
        self.rng.next_u32()
    }

    fn next_u64(&mut self) -> u64 {
        self.rng.next_u64()
    }

    fn jump(&mut self, n: u64) {
        self.rng.jump(n);
    }

    fn jump128(&mut self, n: u128) {
        self.rng.jump128(n);
    }

    fn split(&mut self) -> Self {
        self.split()
    }

    fn algorithm_name() -> &'static str {
        R::algorithm_name()
    }

    fn period_log2() -> u32 {
        R::period_log2()
    }

    fn is_cryptographic() -> bool {
        R::is_cryptographic()
    }
}

impl<R: Rng + SeedableRng> SeedableRng for IndependentStream<R> {
    fn from_seed(seed: &Seed) -> Self {
        let rng = R::from_seed(seed);
        Self::new(rng, 0, *seed)
    }
}

/// Stream manager for creating and managing multiple independent streams
///
/// This is useful for parallel Monte Carlo simulations where you need
/// to create many independent streams from a single seed.
#[derive(Debug, Clone)]
pub struct StreamManager<R: Rng + SeedableRng + FromEntropy> {
    master: R,
    next_stream_id: u64,
    master_seed: Seed,
}

impl<R: Rng + SeedableRng + FromEntropy> StreamManager<R> {
    /// Create a new stream manager from a seed
    pub fn new(seed: u64) -> Self {
        let master = R::seed_from_u64(seed);
        Self {
            master,
            next_stream_id: 0,
            master_seed: Seed::from_u64(seed),
        }
    }

    /// Create a new stream manager from bytes
    pub fn from_bytes(seed: [u8; 32]) -> Self {
        let master = R::seed_from_bytes(seed);
        Self {
            master,
            next_stream_id: 0,
            master_seed: Seed::from_bytes(seed),
        }
    }

    /// Create a new stream manager from a Seed
    pub fn from_seed(seed: &Seed) -> Self {
        let master = R::from_seed(seed);
        Self {
            master,
            next_stream_id: 0,
            master_seed: *seed,
        }
    }

    /// Create a new stream manager from entropy
    #[cfg(feature = "std")]
    pub fn from_entropy() -> Self {
        let master = R::from_entropy();
        let master_seed = Seed::from_entropy();
        Self {
            master,
            next_stream_id: 0,
            master_seed,
        }
    }

    /// Get the next independent stream
    pub fn next_stream(&mut self) -> IndependentStream<R> {
        let stream = self.master.split();
        let id = self.next_stream_id;
        self.next_stream_id += 1;
        IndependentStream::new(stream, id, self.master_seed)
    }

    /// Get multiple independent streams at once
    pub fn next_streams(&mut self, n: usize) -> Vec<IndependentStream<R>> {
        (0..n).map(|_| self.next_stream()).collect()
    }

    /// Get the master seed
    pub fn master_seed(&self) -> Seed {
        self.master_seed
    }

    /// Get the number of streams created so far
    pub fn stream_count(&self) -> u64 {
        self.next_stream_id
    }

    /// Reset the stream manager (creates new streams from the same master)
    pub fn reset(&mut self) {
        self.master = R::from_seed(&self.master_seed);
        self.next_stream_id = 0;
    }

    /// Create a deterministic stream for a given index (for reproducibility)
    ///
    /// This creates the same stream every time for the same index,
    /// without affecting the stream sequence.
    pub fn deterministic_stream(&self, index: u64) -> IndependentStream<R> {
        // Create a seed derived from master seed and index
        let mut sm = SplitMix64::seed_from_u64(u64::from_le_bytes(self.master_seed.as_bytes()[0..8].try_into().unwrap()));
        sm.next_u64(); // Advance once
        let mixed = sm.next_u64() ^ index.wrapping_mul(0x9E3779B97F4A7C15);

        let mut seed_bytes = [0u8; 32];
        let val = mixed;
        seed_bytes[0..8].copy_from_slice(&val.to_le_bytes());
        for i in 1..4 {
            let val = sm.next_u64() ^ (index.wrapping_add(i as u64)).wrapping_mul(0x9E3779B97F4A7C15);
            seed_bytes[i*8..(i+1)*8].copy_from_slice(&val.to_le_bytes());
        }

        let seed = Seed::from_bytes(seed_bytes);
        let rng = R::from_seed(&seed);
        IndependentStream::new(rng, index, self.master_seed)
    }
}

/// Parallel RNG iterator for easy parallel processing
///
/// This provides an iterator that yields independent RNGs for parallel
/// processing (e.g., with rayon).
pub struct ParallelRngs<R: Rng + SeedableRng + FromEntropy> {
    manager: StreamManager<R>,
    remaining: usize,
}

impl<R: Rng + SeedableRng + FromEntropy> ParallelRngs<R> {
    /// Create a new parallel RNG iterator
    pub fn new(seed: u64, count: usize) -> Self {
        Self {
            manager: StreamManager::new(seed),
            remaining: count,
        }
    }

    /// Create from bytes
    pub fn from_bytes(seed: [u8; 32], count: usize) -> Self {
        Self {
            manager: StreamManager::from_bytes(seed),
            remaining: count,
        }
    }
}

impl<R: Rng + SeedableRng + FromEntropy> Iterator for ParallelRngs<R> {
    type Item = IndependentStream<R>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            None
        } else {
            self.remaining -= 1;
            Some(self.manager.next_stream())
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<R: Rng + SeedableRng + FromEntropy> ExactSizeIterator for ParallelRngs<R> {}

/// SplitMix64 helper (internal)
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn seed_from_u64(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
}

/// Utilities for working with streams in parallel contexts
pub mod parallel {
    use super::*;
    use crate::rng::{Rng, SeedableRng};
    use crate::rng::seed::FromEntropy;

    /// Run a function in parallel with independent RNGs
    ///
    /// This is a convenience function for parallel Monte Carlo simulations.
    /// It creates `n` independent streams and runs the provided function
    /// with each stream.
    #[cfg(feature = "std")]
    pub fn run_parallel<R: Rng + SeedableRng + FromEntropy + Send + 'static, F, T>(
        seed: u64,
        n: usize,
        f: F,
    ) -> Vec<T>
    where
        F: Fn(&mut IndependentStream<R>) -> T + Send + Sync,
        T: Send,
    {
        let mut manager = StreamManager::<R>::new(seed);
        let streams = manager.next_streams(n);

        #[cfg(feature = "rayon")]
        {
            use rayon::prelude::*;
            streams.into_par_iter().map(|mut s| f(&mut s)).collect()
        }

        #[cfg(not(feature = "rayon"))]
        {
            streams.into_iter().map(|mut s| f(&mut s)).collect()
        }
    }

    /// Run a function in parallel with independent RNGs (from bytes)
    #[cfg(feature = "std")]
    pub fn run_parallel_bytes<R: Rng + SeedableRng + FromEntropy + Send + 'static, F, T>(
        seed: [u8; 32],
        n: usize,
        f: F,
    ) -> Vec<T>
    where
        F: Fn(&mut IndependentStream<R>) -> T + Send + Sync,
        T: Send,
    {
        let mut manager = StreamManager::<R>::from_bytes(seed);
        let streams = manager.next_streams(n);

        #[cfg(feature = "rayon")]
        {
            use rayon::prelude::*;
            streams.into_par_iter().map(|mut s| f(&mut s)).collect()
        }

        #[cfg(not(feature = "rayon"))]
        {
            streams.into_iter().map(|mut s| f(&mut s)).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::{Rng, Pcg64};

    #[test]
    fn test_independent_stream() {
        let mut stream = IndependentStream::<Pcg64>::new(Pcg64::seed_from_u64(42), 0, Seed::from_u64(42));
        let _ = stream.next_u32();
        let _ = stream.next_u64();
        let _ = stream.next_f32();
        let _ = stream.next_f64();

        let mut buf = [0u8; 32];
        stream.fill_bytes(&mut buf);
        assert!(buf.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_independent_stream_split() {
        let mut stream = IndependentStream::<Pcg64>::new(Pcg64::seed_from_u64(42), 0, Seed::from_u64(42));
        let mut child = stream.split();

        let a = stream.next_u64();
        let b = child.next_u64();
        assert_ne!(a, b);
    }

    #[test]
    fn test_stream_manager() {
        let mut manager = StreamManager::<Pcg64>::new(42);

        let mut stream1 = manager.next_stream();
        let mut stream2 = manager.next_stream();

        assert_eq!(stream1.stream_id(), 0);
        assert_eq!(stream2.stream_id(), 1);

        let a = stream1.rng().next_u64();
        let b = stream2.rng().next_u64();
        assert_ne!(a, b);
    }

    #[test]
    fn test_stream_manager_multiple() {
        let mut manager = StreamManager::<Pcg64>::new(42);
        let streams = manager.next_streams(10);

        assert_eq!(streams.len(), 10);
        for (i, stream) in streams.iter().enumerate() {
            assert_eq!(stream.stream_id(), i as u64);
        }

        // All streams should produce different first values
        let mut first_values = Vec::new();
        for mut stream in streams {
            first_values.push(stream.rng().next_u64());
        }
        // Check all unique (very high probability)
        for i in 0..10 {
            for j in i+1..10 {
                assert_ne!(first_values[i], first_values[j]);
            }
        }
    }

    #[test]
    fn test_stream_manager_deterministic() {
        let manager1 = StreamManager::<Pcg64>::new(42);
        let manager2 = StreamManager::<Pcg64>::new(42);

        let mut stream1 = manager1.deterministic_stream(5);
        let mut stream2 = manager2.deterministic_stream(5);

        assert_eq!(stream1.rng().next_u64(), stream2.rng().next_u64());
        assert_eq!(stream1.rng().next_u64(), stream2.rng().next_u64());
    }

    #[test]
    fn test_stream_manager_reset() {
        let mut manager = StreamManager::<Pcg64>::new(42);

        let mut stream1 = manager.next_stream();
        let val1 = stream1.rng().next_u64();

        manager.reset();

        let mut stream2 = manager.next_stream();
        let val2 = stream2.rng().next_u64();

        assert_eq!(val1, val2);
    }

    #[test]
    fn test_parallel_rngs() {
        let parallel = ParallelRngs::<Pcg64>::new(42, 5);
        let streams: Vec<_> = parallel.collect();

        assert_eq!(streams.len(), 5);
        for (i, stream) in streams.iter().enumerate() {
            assert_eq!(stream.stream_id(), i as u64);
        }
    }

    #[test]
    fn test_parallel_rngs_from_bytes() {
        let seed = [42u8; 32];
        let parallel = ParallelRngs::<Pcg64>::from_bytes(seed, 5);
        let streams: Vec<_> = parallel.collect();

        assert_eq!(streams.len(), 5);
    }

    #[test]
    fn test_independent_stream_serialization() {
        let mut stream = IndependentStream::<Pcg64>::new(Pcg64::seed_from_u64(42), 5, Seed::from_u64(42));
        stream.rng().next_u64();
        stream.rng().next_u64();

        let state = stream.state();
        let json = serde_json::to_string(&state).unwrap();
        let restored_state: Pcg64State = serde_json::from_str(&json).unwrap();

        let mut stream2 = IndependentStream::<Pcg64>::new(Pcg64::seed_from_u64(42), 5, Seed::from_u64(42));
        stream2.set_state(restored_state);

        assert_eq!(stream.rng().next_u64(), stream2.rng().next_u64());
    }
}

/// Re-export Pcg64State for test module
use crate::rng::pcg::Pcg64State;
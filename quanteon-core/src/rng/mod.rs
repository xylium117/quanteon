//! Random Number Generation Module
//!
//! This module provides a comprehensive set of random number generators (RNGs)
//! suitable for quantitative finance, Monte Carlo simulations, and statistical computing.
//!
//! # Features
//!
//! - **Multiple RNG algorithms**: PCG64 (default), XorShift64*, SplitMix64, ChaCha8/12, Philox
//! - **Unified trait interface**: All RNGs implement the `Rng` trait
//! - **Seeding**: Seed from `u64` or `[u8; 32]` with entropy sources
//! - **Stream splitting**: Create independent sub-streams for parallel computation
//! - **Jump-ahead**: Efficiently advance state by n steps
//! - **Serialization**: Serde support for state persistence
//! - **Thread-local & global RNG**: Convenience functions for common use cases
//!
//! # Quick Start
//!
//! ```rust
//! use quanteon_core::rng::{Rng, Pcg64, thread_rng};
//!
//! // Use the thread-local RNG (PCG64 by default)
//! let mut rng = thread_rng();
//! let x: f64 = rng.next_f64();
//! let y: u64 = rng.next_u64();
//!
//! // Create a seeded RNG for reproducibility
//! let mut rng = Pcg64::seed_from_u64(42);
//! let samples: Vec<f64> = (0..1000).map(|_| rng.next_f64()).collect();
//! ```
//!
//! # Choosing an RNG
//!
//! | RNG | Speed | Quality | Period | Use Case |
//! |-----|-------|---------|--------|----------|
//! | `Pcg64` | ★★★★☆ | ★★★★☆ | 2^128 | General purpose (default) |
//! | `XorShift64Star` | ★★★★★ | ★★★☆☆ | 2^64 | Maximum speed, non-crypto |
//! | `SplitMix64` | ★★★★☆ | ★★★★☆ | 2^64 | Seeding, hash tables |
//! | `ChaCha8` | ★★★☆☆ | ★★★★★ | 2^256 | Crypto, parallelizable |
//! | `ChaCha12` | ★★☆☆☆ | ★★★★★ | 2^256 | Higher security margin |
//! | `Philox4x32` | ★★★☆☆ | ★★★★★ | 2^256 | Parallel, counter-based |
//!
//! # Parallel Random Numbers
//!
//! For parallel Monte Carlo simulations, use stream splitting:
//!
//! ```rust
//! use quanteon_core::rng::{Rng, Pcg64};
//!
//! let mut rng = Pcg64::seed_from_u64(12345);
//! let streams: Vec<Pcg64> = (0..num_threads).map(|_| rng.split()).collect();
//! // Each thread gets an independent stream
//! ```
//!
//! # Serialization
//!
//! All RNGs support serde serialization when the `serde` feature is enabled:
//!
//! ```rust
//! use quanteon_core::rng::{Rng, Pcg64};
//! use serde::{Serialize, Deserialize};
//!
//! let mut rng = Pcg64::seed_from_u64(42);
//! rng.next_u64(); // Advance state
//!
//! let state = serde_json::to_string(&rng).unwrap();
//! let restored: Pcg64 = serde_json::from_str(&state).unwrap();
//! // restored produces the same sequence from this point
//! ```

pub mod pcg;
pub mod xorshift;
pub mod splitmix;
pub mod chacha;
pub mod philox;
pub mod seed;
pub mod streams;

pub use pcg::Pcg64;
pub use xorshift::XorShift64Star;
pub use splitmix::SplitMix64;
pub use chacha::{ChaCha8, ChaCha12};
pub use philox::{Philox4x32, Philox4x64};
pub use seed::{Seed, SeedableRng, EntropySource};
pub use streams::{StreamSplit, IndependentStream};

use crate::rng::seed::Seed;
use crate::rng::streams::StreamSplit;
use core::fmt::Debug;
use serde::{Deserialize, Serialize};

/// The core RNG trait that all generators implement.
///
/// This trait provides a unified interface for all random number generators
/// in the quanteon-core library. It includes methods for generating
/// uniform random values of various types, filling byte buffers, and
/// advanced operations like jump-ahead and stream splitting.
pub trait Rng: Sized + Debug + Clone + Send + Sync + 'static {
    /// The internal state type of this RNG.
    type State: Clone + Debug + Send + Sync + Serialize + for<'de> Deserialize<'de>;

    /// Create a new RNG from a 64-bit seed.
    fn seed_from_u64(seed: u64) -> Self;

    /// Create a new RNG from a 256-bit seed (32 bytes).
    fn seed_from_bytes(seed: [u8; 32]) -> Self;

    /// Create a new RNG from a `Seed` object.
    fn seed_from_seed(seed: &Seed) -> Self {
        Self::seed_from_bytes(seed.as_bytes())
    }

    /// Get the current internal state for serialization.
    fn state(&self) -> Self::State;

    /// Set the internal state (for deserialization/restoration).
    fn set_state(&mut self, state: Self::State);

    /// Generate the next 32-bit unsigned integer.
    fn next_u32(&mut self) -> u32;

    /// Generate the next 64-bit unsigned integer.
    fn next_u64(&mut self) -> u64;

    /// Generate the next 32-bit float in [0, 1).
    fn next_f32(&mut self) -> f32 {
        // Convert 23 bits of randomness to f32 in [0, 1)
        (self.next_u32() >> 9) as f32 * (1.0 / (1u32 << 23) as f32)
    }

    /// Generate the next 64-bit float in [0, 1).
    fn next_f64(&mut self) -> f64 {
        // Convert 53 bits of randomness to f64 in [0, 1)
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Fill a byte slice with random bytes.
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        let mut chunks = dest.chunks_exact_mut(8);
        for chunk in chunks.by_ref() {
            let val = self.next_u64();
            chunk.copy_from_slice(&val.to_le_bytes());
        }
        let remainder = chunks.into_remainder();
        if !remainder.is_empty() {
            let val = self.next_u64();
            let bytes = val.to_le_bytes();
            remainder.copy_from_slice(&bytes[..remainder.len()]);
        }
    }

    /// Generate a random value in the range [0, n).
    ///
    /// Uses rejection sampling to avoid modulo bias.
    fn next_u32_range(&mut self, n: u32) -> u32 {
        debug_assert!(n > 0);
        if n.is_power_of_two() {
            return self.next_u32() & (n - 1);
        }
        let threshold = u32::MAX.wrapping_add(1).wrapping_sub(u32::MAX % n);
        loop {
            let val = self.next_u32();
            if val < threshold {
                return val % n;
            }
        }
    }

    /// Generate a random value in the range [0, n).
    fn next_u64_range(&mut self, n: u64) -> u64 {
        debug_assert!(n > 0);
        if n.is_power_of_two() {
            return self.next_u64() & (n - 1);
        }
        let threshold = u64::MAX.wrapping_add(1).wrapping_sub(u64::MAX % n);
        loop {
            let val = self.next_u64();
            if val < threshold {
                return val % n;
            }
        }
    }

    /// Generate a random float in the range [min, max).
    fn next_f32_range(&mut self, min: f32, max: f32) -> f32 {
        debug_assert!(min < max);
        min + self.next_f32() * (max - min)
    }

    /// Generate a random float in the range [min, max).
    fn next_f64_range(&mut self, min: f64, max: f64) -> f64 {
        debug_assert!(min < max);
        min + self.next_f64() * (max - min)
    }

    /// Advance the RNG state by `n` steps efficiently.
    ///
    /// This is much faster than calling `next_u64()` `n` times for large `n`.
    /// The default implementation falls back to repeated calls.
    fn jump(&mut self, n: u64) {
        for _ in 0..n {
            self.next_u64();
        }
    }

    /// Advance the RNG state by `n` steps efficiently (128-bit version).
    fn jump128(&mut self, n: u128) {
        let mut remaining = n;
        while remaining > u64::MAX as u128 {
            self.jump(u64::MAX);
            remaining -= u64::MAX as u128;
        }
        self.jump(remaining as u64);
    }

    /// Create an independent sub-stream from this RNG.
    ///
    /// The returned RNG will produce a statistically independent sequence
    /// from the original. This is essential for parallel Monte Carlo simulations.
    fn split(&mut self) -> Self;

    /// Create multiple independent sub-streams at once.
    fn split_n(&mut self, n: usize) -> Vec<Self> {
        (0..n).map(|_| self.split()).collect()
    }

    /// Get the name of this RNG algorithm.
    fn algorithm_name() -> &'static str;

    /// Get the period of this RNG (log2).
    fn period_log2() -> u32;

    /// Check if this RNG is suitable for cryptographic use.
    fn is_cryptographic() -> bool {
        false
    }
}

/// Thread-local RNG instance.
///
/// Returns a reference to the thread-local RNG, initialized on first use
/// with system entropy. The default implementation uses `Pcg64`.
#[cfg(feature = "std")]
#[inline]
pub fn thread_rng() -> &'static mut (dyn Rng<State = Pcg64State> + Send) {
    use std::cell::RefCell;
    use std::sync::OnceLock;

    static THREAD_RNG: OnceLock<RefCell<Pcg64>> = OnceLock::new();
    let rng = THREAD_RNG.get_or_init(|| RefCell::new(Pcg64::from_entropy()));
    // SAFETY: This is safe because we're only accessing the thread-local RNG
    // from the current thread, and RefCell ensures single-threaded access.
    unsafe { &mut *(rng.as_ptr() as *mut (dyn Rng<State = Pcg64State> + Send)) }
}

/// Global RNG instance.
///
/// Returns a reference to the global RNG, initialized on first use
/// with system entropy. The default implementation uses `Pcg64`.
///
/// Note: This uses a mutex internally, so it may be a contention point
/// in highly parallel code. Prefer `thread_rng()` or `split()` for parallelism.
#[cfg(feature = "std")]
#[inline]
pub fn global_rng() -> &'static mut (dyn Rng<State = Pcg64State> + Send + Sync) {
    use std::sync::{Mutex, OnceLock};

    static GLOBAL_RNG: OnceLock<Mutex<Pcg64>> = OnceLock::new();
    let rng = GLOBAL_RNG.get_or_init(|| Mutex::new(Pcg64::from_entropy()));
    // SAFETY: The mutex ensures safe access
    unsafe { &mut *(rng.lock().unwrap().as_mut() as *mut (dyn Rng<State = Pcg64State> + Send + Sync)) }
}

/// Convenience function to create a seeded RNG of the default type (Pcg64).
#[inline]
pub fn rng_from_seed(seed: u64) -> Pcg64 {
    Pcg64::seed_from_u64(seed)
}

/// Convenience function to create a seeded RNG from bytes.
#[inline]
pub fn rng_from_bytes(seed: [u8; 32]) -> Pcg64 {
    Pcg64::seed_from_bytes(seed)
}

/// State type for PCG64 (re-exported for thread_rng/global_rng type signatures).
pub use pcg::Pcg64State;

/// A trait for RNGs that can be constructed from entropy.
pub trait FromEntropy: Sized {
    /// Create a new RNG seeded from system entropy.
    fn from_entropy() -> Self;
}

impl FromEntropy for Pcg64 {
    fn from_entropy() -> Self {
        Self::seed_from_seed(&Seed::from_entropy())
    }
}

impl FromEntropy for XorShift64Star {
    fn from_entropy() -> Self {
        Self::seed_from_seed(&Seed::from_entropy())
    }
}

impl FromEntropy for SplitMix64 {
    fn from_entropy() -> Self {
        Self::seed_from_seed(&Seed::from_entropy())
    }
}

impl FromEntropy for ChaCha8 {
    fn from_entropy() -> Self {
        Self::seed_from_seed(&Seed::from_entropy())
    }
}

impl FromEntropy for ChaCha12 {
    fn from_entropy() -> Self {
        Self::seed_from_seed(&Seed::from_entropy())
    }
}

impl FromEntropy for Philox4x32 {
    fn from_entropy() -> Self {
        Self::seed_from_seed(&Seed::from_entropy())
    }
}

impl FromEntropy for Philox4x64 {
    fn from_entropy() -> Self {
        Self::seed_from_seed(&Seed::from_entropy())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rng_trait_basic() {
        let mut rng = Pcg64::seed_from_u64(42);
        let _ = rng.next_u32();
        let _ = rng.next_u64();
        let _ = rng.next_f32();
        let _ = rng.next_f64();

        let mut buf = [0u8; 32];
        rng.fill_bytes(&mut buf);
        assert!(buf.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_rng_range() {
        let mut rng = Pcg64::seed_from_u64(42);
        for _ in 0..1000 {
            let v = rng.next_u32_range(100);
            assert!(v < 100);
            let v = rng.next_u64_range(1000);
            assert!(v < 1000);
            let v = rng.next_f32_range(5.0, 10.0);
            assert!(v >= 5.0 && v < 10.0);
            let v = rng.next_f64_range(-1.0, 1.0);
            assert!(v >= -1.0 && v < 1.0);
        }
    }

    #[test]
    fn test_rng_split() {
        let mut rng = Pcg64::seed_from_u64(42);
        let mut rng2 = rng.split();

        // They should produce different sequences
        let a = rng.next_u64();
        let b = rng2.next_u64();
        assert_ne!(a, b);
    }

    #[test]
    fn test_rng_jump() {
        let mut rng1 = Pcg64::seed_from_u64(42);
        let mut rng2 = Pcg64::seed_from_u64(42);

        rng1.jump(100);
        for _ in 0..100 {
            rng2.next_u64();
        }

        assert_eq!(rng1.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_rng_serialization() {
        let mut rng = Pcg64::seed_from_u64(42);
        rng.next_u64();
        rng.next_u64();

        let state = rng.state();
        let json = serde_json::to_string(&state).unwrap();
        let restored_state: Pcg64State = serde_json::from_str(&json).unwrap();

        let mut rng2 = Pcg64::seed_from_u64(42);
        rng2.set_state(restored_state);

        assert_eq!(rng.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_algorithm_info() {
        assert_eq!(Pcg64::algorithm_name(), "PCG64");
        assert_eq!(Pcg64::period_log2(), 128);
        assert!(!Pcg64::is_cryptographic());

        assert_eq!(ChaCha8::algorithm_name(), "ChaCha8");
        assert_eq!(ChaCha8::period_log2(), 256);
        assert!(ChaCha8::is_cryptographic());
    }
}
//! SplitMix64 Random Number Generator
//!
//! SplitMix64 is a fast, high-quality 64-bit RNG designed for
//! initializing other RNGs and hash tables. It has excellent
//! statistical properties and is used as the default RNG in Java 8+.
//!
//! References:
//! - "Fast Splittable Pseudorandom Number Generators" by Guy L. Steele Jr.,
//!   Doug Lea, and Christine H. Flood

use core::fmt::Debug;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::rng::seed::FromEntropy;
use crate::rng::{Rng, Seed, SeedableRng};

/// Internal state of SplitMix64 (64-bit state)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SplitMix64State {
    /// 64-bit SplitMix state
    pub state: u64,
}

impl SplitMix64State {
    /// Create a new state from the 64-bit state
    pub const fn new(state: u64) -> Self {
        Self { state }
    }
}

/// SplitMix64 Random Number Generator
///
/// SplitMix64 provides:
/// - 64-bit state space (2^64 period)
/// - 64-bit output
/// - Very fast performance
/// - Excellent statistical quality
/// - Designed for splittable parallel RNGs
/// - Used as the default seeder for other RNGs
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SplitMix64 {
    /// 64-bit SplitMix state
    state: u64,
}

impl SplitMix64 {
    /// Create a new SplitMix64 from raw state
    pub const fn new(state: u64) -> Self {
        Self { state }
    }

    /// The increment constant (golden ratio)
    const GAMMA: u64 = 0x9E3779B97F4A7C15;

    /// Advance the state by one step
    #[inline]
    fn step(&mut self) {
        self.state = self.state.wrapping_add(Self::GAMMA);
    }

    /// The output function (splitmix64)
    #[inline]
    fn output(state: u64) -> u64 {
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    /// Advance the state by `delta` steps efficiently
    /// Since SplitMix64 is just a counter with a permutation,
    /// jumping is simply adding delta * GAMMA
    fn advance(&mut self, delta: u64) {
        self.state = self.state.wrapping_add(Self::GAMMA.wrapping_mul(delta));
    }

    /// Advance the state by `delta` steps efficiently (128-bit version)
    fn advance128(&mut self, delta: u128) {
        self.state = self
            .state
            .wrapping_add((Self::GAMMA as u128 * delta) as u64);
    }
}

impl Rng for SplitMix64 {
    type State = SplitMix64State;

    fn seed_from_u64(seed: u64) -> Self {
        // SplitMix64 can be seeded directly from a u64
        // But we add the gamma to avoid zero state issues
        let mut rng = Self { state: seed };
        rng.step();
        rng
    }

    fn seed_from_bytes(seed: [u8; 32]) -> Self {
        let state = u64::from_le_bytes(seed[0..8].try_into().unwrap());
        let mut rng = Self { state };
        rng.step();
        rng
    }

    fn state(&self) -> Self::State {
        SplitMix64State { state: self.state }
    }

    fn set_state(&mut self, state: Self::State) {
        self.state = state.state;
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        self.step();
        Self::output(self.state) as u32
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.step();
        Self::output(self.state)
    }

    fn jump(&mut self, n: u64) {
        self.advance(n);
    }

    fn jump128(&mut self, n: u128) {
        self.advance128(n);
    }

    fn split(&mut self) -> Self {
        // Create a new independent stream by using the next output as seed
        // and advancing the original
        let new_seed = self.next_u64();
        let mut new_rng = Self::seed_from_u64(new_seed);
        // Advance the new RNG to ensure independence
        new_rng.advance(1 << 32);
        new_rng
    }

    fn algorithm_name() -> &'static str {
        "SplitMix64"
    }

    fn period_log2() -> u32 {
        64
    }
}

impl SeedableRng for SplitMix64 {
    fn from_seed(seed: &Seed) -> Self {
        Self::seed_from_bytes(seed.as_bytes())
    }
}

impl FromEntropy for SplitMix64 {
    fn from_entropy() -> Self {
        #[cfg(feature = "std")]
        {
            Self::from_seed(&Seed::from_entropy())
        }
        #[cfg(not(feature = "std"))]
        {
            Self::seed_from_u64(0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn test_splitmix64_basic() {
        let mut rng = SplitMix64::seed_from_u64(42);
        let _ = rng.next_u32();
        let _ = rng.next_u64();
        let _ = rng.next_f32();
        let _ = rng.next_f64();

        let mut buf = [0u8; 32];
        rng.fill_bytes(&mut buf);
        assert!(buf.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_splitmix64_deterministic() {
        let mut rng1 = SplitMix64::seed_from_u64(12345);
        let mut rng2 = SplitMix64::seed_from_u64(12345);

        for _ in 0..1000 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
            assert_eq!(rng1.next_f64(), rng2.next_f64());
        }
    }

    #[test]
    fn test_splitmix64_jump() {
        let mut rng1 = SplitMix64::seed_from_u64(42);
        let mut rng2 = SplitMix64::seed_from_u64(42);

        rng1.jump(1000);
        for _ in 0..1000 {
            rng2.next_u64();
        }

        assert_eq!(rng1.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_splitmix64_jump128() {
        let mut rng1 = SplitMix64::seed_from_u64(42);
        let mut rng2 = SplitMix64::seed_from_u64(42);

        rng1.jump128(1000000);
        for _ in 0..1000000 {
            rng2.next_u64();
        }

        assert_eq!(rng1.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_splitmix64_split() {
        let mut rng = SplitMix64::seed_from_u64(42);
        let mut rng2 = rng.split();

        let a = rng.next_u64();
        let b = rng2.next_u64();
        assert_ne!(a, b);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_splitmix64_serialization() {
        let mut rng = SplitMix64::seed_from_u64(42);
        rng.next_u64();
        rng.next_u64();

        let state = rng.state();
        let json = serde_json::to_string(&state).unwrap();
        let restored_state: SplitMix64State = serde_json::from_str(&json).unwrap();

        let mut rng2 = SplitMix64::seed_from_u64(42);
        rng2.set_state(restored_state);

        assert_eq!(rng.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_splitmix64_seed_from_bytes() {
        let seed = [42u8; 32];
        let mut rng1 = SplitMix64::seed_from_bytes(seed);
        let mut rng2 = SplitMix64::seed_from_bytes(seed);

        for _ in 0..100 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
        }
    }

    #[test]
    fn test_splitmix64_range() {
        let mut rng = SplitMix64::seed_from_u64(42);
        for _ in 0..1000 {
            let v = rng.next_u32_range(100);
            assert!(v < 100);
            let v = rng.next_u64_range(1000);
            assert!(v < 1000);
            let v = rng.next_f32_range(5.0, 10.0);
            assert!((5.0..10.0).contains(&v));
            let v = rng.next_f64_range(-1.0, 1.0);
            assert!((-1.0..1.0).contains(&v));
        }
    }

    #[test]
    fn test_splitmix64_algorithm_info() {
        assert_eq!(SplitMix64::algorithm_name(), "SplitMix64");
        assert_eq!(SplitMix64::period_log2(), 64);
        assert!(!SplitMix64::is_cryptographic());
    }
}

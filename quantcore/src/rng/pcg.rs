//! PCG64 Random Number Generator
//!
//! PCG (Permuted Congruential Generator) is a fast, statistically good
//! family of random number generators. PCG64 uses a 128-bit state with
//! a 64-bit output permutation.
//!
//! References:
//! - "PCG: A Family of Simple Fast Space-Efficient Statistically Good
//!   Algorithms for Random Number Generation" by Melissa E. O'Neill
//! - <http://www.pcg-random.org/>

use core::fmt::Debug;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::rng::seed::FromEntropy;
use crate::rng::{Rng, Seed, SeedableRng};

/// Internal state of PCG64 (128-bit state)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Pcg64State {
    /// LCG state (128-bit)
    pub state: u128,
    /// LCG increment (128-bit, must be odd for full period)
    pub inc: u128,
}

impl Pcg64State {
    /// Create a new state from the 128-bit state and increment
    pub const fn new(state: u128, inc: u128) -> Self {
        Self { state, inc }
    }
}

/// PCG64 Random Number Generator
///
/// PCG64 provides:
/// - 128-bit state space (2^128 period)
/// - 64-bit output
/// - Excellent statistical quality
/// - Fast performance
/// - Good for general-purpose use (default RNG)
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Pcg64 {
    /// 128-bit LCG state
    state: u128,
    /// 128-bit increment (must be odd for full period)
    inc: u128,
}

impl Pcg64 {
    /// Canonical O'Neill 128-bit multiplier for PCG64 (a === 5 mod 8 -> full 2^128 period, D20).
    const MULTIPLIER: u128 = 0x2360ED051FC65DA44385DF649FCCF645;

    /// Create a new PCG64 from raw state and increment.
    /// Forces `inc` to be odd (`inc | 1`) to guarantee the full `2^128` LCG period.
    pub const fn new(state: u128, inc: u128) -> Self {
        Self {
            state,
            inc: inc | 1,
        }
    }

    /// Canonical PCG64 output permutation (XSL RR 128/64).
    #[inline]
    fn output(state: u128) -> u64 {
        let xorshifted = ((state >> 64) ^ state) as u64;
        let rot = (state >> 122) as u32;
        xorshifted.rotate_right(rot)
    }

    /// Advance the state by one step
    #[inline]
    fn step(&mut self) {
        self.state = self
            .state
            .wrapping_mul(Self::MULTIPLIER)
            .wrapping_add(self.inc);
    }

    /// Advance the state by `delta` steps using the efficient jump function
    fn advance(&mut self, delta: u128) {
        let mut cur_mult = Self::MULTIPLIER;
        let mut cur_plus = self.inc;
        let mut delta = delta;

        while delta > 0 {
            if delta & 1 != 0 {
                self.state = self.state.wrapping_mul(cur_mult).wrapping_add(cur_plus);
            }
            cur_plus = cur_plus.wrapping_mul(cur_mult.wrapping_add(1));
            cur_mult = cur_mult.wrapping_mul(cur_mult);
            delta >>= 1;
        }
    }
}

impl Rng for Pcg64 {
    type State = Pcg64State;

    fn seed_from_u64(seed: u64) -> Self {
        // Use SplitMix64 to expand the 64-bit seed to 128-bit state
        let mut sm = SplitMix64::seed_from_u64(seed);
        let state = sm.next_u64() as u128 | ((sm.next_u64() as u128) << 64);
        let inc = (sm.next_u64() as u128 | ((sm.next_u64() as u128) << 64)) | 1;
        Self { state, inc }
    }

    fn seed_from_bytes(seed: [u8; 32]) -> Self {
        let state = u128::from_le_bytes(seed[0..16].try_into().unwrap());
        let inc = u128::from_le_bytes(seed[16..32].try_into().unwrap()) | 1;
        Self { state, inc }
    }

    fn state(&self) -> Self::State {
        Pcg64State {
            state: self.state,
            inc: self.inc,
        }
    }

    fn set_state(&mut self, state: Self::State) {
        self.state = state.state;
        self.inc = state.inc;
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
        self.advance(n as u128);
    }

    fn jump128(&mut self, n: u128) {
        self.advance(n);
    }

    fn split(&mut self) -> Self {
        // Create a new independent stream by jumping the state
        // and using the current state to seed the new RNG
        let new_state = self.next_u64() as u128 | ((self.next_u64() as u128) << 64);
        let new_inc = (self.next_u64() as u128 | ((self.next_u64() as u128) << 64)) | 1;

        let mut new_rng = Self {
            state: new_state,
            inc: new_inc,
        };
        // Advance the new RNG to ensure independence
        new_rng.advance(1 << 64);
        new_rng
    }

    fn algorithm_name() -> &'static str {
        "PCG64"
    }

    fn period_log2() -> u32 {
        128
    }
}

impl SeedableRng for Pcg64 {
    fn from_seed(seed: &Seed) -> Self {
        Self::seed_from_bytes(seed.as_bytes())
    }
}

impl FromEntropy for Pcg64 {
    fn from_entropy() -> Self {
        #[cfg(feature = "std")]
        {
            Self::from_seed(&Seed::from_entropy())
        }
        #[cfg(not(feature = "std"))]
        {
            // Without std, use a fixed seed (deterministic)
            Self::seed_from_u64(0)
        }
    }
}

/// SplitMix64 helper for seeding (internal use)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn test_pcg64_basic() {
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
    fn test_pcg64_deterministic() {
        let mut rng1 = Pcg64::seed_from_u64(12345);
        let mut rng2 = Pcg64::seed_from_u64(12345);

        for _ in 0..1000 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
            assert_eq!(rng1.next_f64(), rng2.next_f64());
        }
    }

    #[test]
    fn test_pcg64_jump() {
        let mut rng1 = Pcg64::seed_from_u64(42);
        let mut rng2 = Pcg64::seed_from_u64(42);

        rng1.jump(1000);
        for _ in 0..1000 {
            rng2.next_u64();
        }

        assert_eq!(rng1.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_pcg64_jump128() {
        let mut rng1 = Pcg64::seed_from_u64(42);
        let mut rng2 = Pcg64::seed_from_u64(42);

        rng1.jump128(1000000);
        for _ in 0..1000000 {
            rng2.next_u64();
        }

        assert_eq!(rng1.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_pcg64_split() {
        let mut rng = Pcg64::seed_from_u64(42);
        let mut rng2 = rng.split();

        // They should produce different sequences
        let a = rng.next_u64();
        let b = rng2.next_u64();
        assert_ne!(a, b);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_pcg64_serialization() {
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
    fn test_pcg64_seed_from_bytes() {
        let seed = [42u8; 32];
        let mut rng1 = Pcg64::seed_from_bytes(seed);
        let mut rng2 = Pcg64::seed_from_bytes(seed);

        for _ in 0..100 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
        }
    }

    #[test]
    fn test_pcg64_range() {
        let mut rng = Pcg64::seed_from_u64(42);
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
    fn test_pcg64_algorithm_info() {
        assert_eq!(Pcg64::algorithm_name(), "PCG64");
        assert_eq!(Pcg64::period_log2(), 128);
        assert!(!Pcg64::is_cryptographic());
    }
}

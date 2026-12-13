//! Philox Random Number Generator
//!
//! Philox is a counter-based RNG designed for high-performance parallel
//! random number generation. It uses a Feistel network with multiplication
//! and XOR operations.
//!
//! References:
//! - "Parallel Random Numbers: As Easy as 1, 2, 3" by John K. Salmon,
//!   Mark A. Moraes, Ron O. Dror, and David E. Shaw
//! - Random123 library: <https://www.deshawresearch.com/resources_random123.html>

use core::fmt::Debug;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::rng::seed::FromEntropy;
use crate::rng::{Rng, Seed, SeedableRng};

/// Internal state of Philox4x32 (128-bit counter, 128-bit key)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Philox4x32State {
    /// 128-bit counter (4 x u32)
    pub counter: [u32; 4],
    /// 128-bit key (2 x u32)
    pub key: [u32; 2],
}

impl Philox4x32State {
    /// Create a new state
    pub fn new(counter: [u32; 4], key: [u32; 2]) -> Self {
        Self { counter, key }
    }
}

/// Internal state of Philox4x64 (256-bit counter, 256-bit key)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Philox4x64State {
    /// 256-bit counter (4 x u64)
    pub counter: [u64; 4],
    /// 256-bit key (4 x u64)
    pub key: [u64; 4],
}

impl Philox4x64State {
    /// Create a new state
    pub fn new(counter: [u64; 4], key: [u64; 4]) -> Self {
        Self { counter, key }
    }
}

/// Philox4x32 constants (from the Random123 library)
const PHILOX4X32_ROUNDS: u32 = 10;
const PHILOX4X32_MUL0: u64 = 0xD2511F53;
const PHILOX4X32_MUL1: u64 = 0xCD9E8D57;

/// Philox4x32 quarter round
#[inline]
fn philox4x32_round(counter: &mut [u32; 4], key: &[u32; 2]) {
    let hi0 = (counter[0] as u64).wrapping_mul(PHILOX4X32_MUL0);
    let hi1 = (counter[2] as u64).wrapping_mul(PHILOX4X32_MUL1);

    // Low 32 bits of hi1 XORed with counter[1] and key[0]
    counter[0] = (hi1 as u32) ^ counter[1] ^ key[0];
    // High 32 bits of hi1 become counter[1]
    counter[1] = (hi1 >> 32) as u32;
    // Low 32 bits of hi0 XORed with counter[3] and key[1]
    counter[2] = (hi0 as u32) ^ counter[3] ^ key[1];
    // High 32 bits of hi0 become counter[3]
    counter[3] = (hi0 >> 32) as u32;
}

/// Philox4x64 constants
const PHILOX4X64_ROUNDS: u32 = 10;
const PHILOX4X64_MUL0: u128 = 0xD2B74407B1CE6E93;
const PHILOX4X64_MUL1: u128 = 0xCA5A826395121157;

/// Philox4x64 quarter round
#[inline]
fn philox4x64_round(counter: &mut [u64; 4], key: &[u64; 4]) {
    let hi0 = (counter[0] as u128).wrapping_mul(PHILOX4X64_MUL0);
    let hi1 = (counter[2] as u128).wrapping_mul(PHILOX4X64_MUL1);

    // Low 64 bits of hi1 XORed with counter[1] and key[0]
    counter[0] = (hi1 as u64) ^ counter[1] ^ key[0];
    // High 64 bits of hi1 become counter[1]
    counter[1] = (hi1 >> 64) as u64;
    // Low 64 bits of hi0 XORed with counter[3] and key[1]
    counter[2] = (hi0 as u64) ^ counter[3] ^ key[1];
    // High 64 bits of hi0 become counter[3]
    counter[3] = (hi0 >> 64) as u64;

    // Second half of the round
    let hi0 = (counter[0] as u128).wrapping_mul(PHILOX4X64_MUL0);
    let hi1 = (counter[2] as u128).wrapping_mul(PHILOX4X64_MUL1);

    counter[0] = (hi1 as u64) ^ counter[1] ^ key[2];
    counter[1] = (hi1 >> 64) as u64;
    counter[2] = (hi0 as u64) ^ counter[3] ^ key[3];
    counter[3] = (hi0 >> 64) as u64;
}

/// Generate a Philox4x32 block
fn philox4x32_generate(counter: &[u32; 4], key: &[u32; 2]) -> [u32; 4] {
    let mut c = *counter;
    for _ in 0..PHILOX4X32_ROUNDS {
        philox4x32_round(&mut c, key);
    }
    // Add the original counter (as in the original Philox)
    c[0] = c[0].wrapping_add(counter[0]);
    c[1] = c[1].wrapping_add(counter[1]);
    c[2] = c[2].wrapping_add(counter[2]);
    c[3] = c[3].wrapping_add(counter[3]);
    c
}

/// Generate a Philox4x64 block
fn philox4x64_generate(counter: &[u64; 4], key: &[u64; 4]) -> [u64; 4] {
    let mut c = *counter;
    for _ in 0..PHILOX4X64_ROUNDS {
        philox4x64_round(&mut c, key);
    }
    c[0] = c[0].wrapping_add(counter[0]);
    c[1] = c[1].wrapping_add(counter[1]);
    c[2] = c[2].wrapping_add(counter[2]);
    c[3] = c[3].wrapping_add(counter[3]);
    c
}

/// Increment a 4x32 counter
#[inline]
fn philox4x32_increment(counter: &mut [u32; 4]) {
    counter[0] = counter[0].wrapping_add(1);
    if counter[0] == 0 {
        counter[1] = counter[1].wrapping_add(1);
        if counter[1] == 0 {
            counter[2] = counter[2].wrapping_add(1);
            if counter[2] == 0 {
                counter[3] = counter[3].wrapping_add(1);
            }
        }
    }
}

/// Increment a 4x64 counter
#[inline]
fn philox4x64_increment(counter: &mut [u64; 4]) {
    counter[0] = counter[0].wrapping_add(1);
    if counter[0] == 0 {
        counter[1] = counter[1].wrapping_add(1);
        if counter[1] == 0 {
            counter[2] = counter[2].wrapping_add(1);
            if counter[2] == 0 {
                counter[3] = counter[3].wrapping_add(1);
            }
        }
    }
}

/// Philox4x32 Random Number Generator
///
/// Philox4x32 provides:
/// - 128-bit counter + 64-bit key = 192-bit state space (2^192 period effectively)
/// - 32-bit output (4x32 per block)
/// - Excellent statistical quality
/// - Highly parallelizable (counter-based)
/// - Fast SIMD-friendly
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Philox4x32 {
    state: Philox4x32State,
    buffer: [u32; 4],
    buffer_pos: usize,
}

impl Philox4x32 {
    /// Create a new Philox4x32 from raw state
    pub fn new(counter: [u32; 4], key: [u32; 2]) -> Self {
        let mut rng = Self {
            state: Philox4x32State::new(counter, key),
            buffer: [0; 4],
            buffer_pos: 4,
        };
        rng.refill();
        rng
    }

    fn refill(&mut self) {
        self.buffer = philox4x32_generate(&self.state.counter, &self.state.key);
        self.buffer_pos = 0;
        philox4x32_increment(&mut self.state.counter);
    }
}

impl Rng for Philox4x32 {
    type State = Philox4x32State;

    fn seed_from_u64(seed: u64) -> Self {
        let mut sm = SplitMix64::seed_from_u64(seed);
        let counter = [
            sm.next_u64() as u32,
            sm.next_u64() as u32,
            sm.next_u64() as u32,
            sm.next_u64() as u32,
        ];
        let key = [sm.next_u64() as u32, sm.next_u64() as u32];
        Self::new(counter, key)
    }

    fn seed_from_bytes(seed: [u8; 32]) -> Self {
        let counter = [
            u32::from_le_bytes(seed[0..4].try_into().unwrap()),
            u32::from_le_bytes(seed[4..8].try_into().unwrap()),
            u32::from_le_bytes(seed[8..12].try_into().unwrap()),
            u32::from_le_bytes(seed[12..16].try_into().unwrap()),
        ];
        let key = [
            u32::from_le_bytes(seed[16..20].try_into().unwrap()),
            u32::from_le_bytes(seed[20..24].try_into().unwrap()),
        ];
        Self::new(counter, key)
    }

    fn state(&self) -> Self::State {
        self.state
    }

    fn set_state(&mut self, state: Self::State) {
        self.state = state;
        self.buffer_pos = 4;
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        if self.buffer_pos >= 4 {
            self.refill();
        }
        let val = self.buffer[self.buffer_pos];
        self.buffer_pos += 1;
        val
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        let lo = self.next_u32() as u64;
        let hi = self.next_u32() as u64;
        lo | (hi << 32)
    }

    fn jump(&mut self, n: u64) {
        // Jump by advancing the RNG state by n u64 outputs
        // Each next_u64() consumes 2 u32s, so n u64s = 2n u32s
        // Each block produces 4 u32s = 2 u64s
        // State: buffer_pos is next index to read (0-4)

        let n_u32 = n * 2; // Each u64 = 2 u32s
        let remaining_in_buffer = 4 - self.buffer_pos;

        if n_u32 <= remaining_in_buffer as u64 {
            self.buffer_pos += n_u32 as usize;
            return;
        }

        let n_remaining = n_u32 - remaining_in_buffer as u64;
        let full_blocks = n_remaining / 4;
        let partial = n_remaining % 4;

        // Consume remaining in current buffer
        self.buffer_pos = 4;

        // Advance counter by full blocks
        for _ in 0..full_blocks {
            philox4x32_increment(&mut self.state.counter);
        }

        if partial > 0 {
            // Generate one more block for the partial
            self.buffer = philox4x32_generate(&self.state.counter, &self.state.key);
            self.buffer_pos = partial as usize;
            philox4x32_increment(&mut self.state.counter);
        }
    }

    fn jump128(&mut self, n: u128) {
        // n u64s = 2n u32s
        let n_u32 = n * 2;
        let n_u64 = n_u32 as u64;
        let remaining_in_buffer = 4 - self.buffer_pos;

        if n_u64 <= remaining_in_buffer as u64 {
            self.buffer_pos += n_u64 as usize;
            return;
        }

        let n_remaining = n_u64 - remaining_in_buffer as u64;
        let full_blocks = n_remaining / 4;
        let partial = n_remaining % 4;

        self.buffer_pos = 4;

        for _ in 0..full_blocks {
            philox4x32_increment(&mut self.state.counter);
        }

        if partial > 0 {
            self.buffer = philox4x32_generate(&self.state.counter, &self.state.key);
            self.buffer_pos = partial as usize;
            philox4x32_increment(&mut self.state.counter);
        }
    }

    fn split(&mut self) -> Self {
        // Create a new independent stream with a new key
        let new_key = [self.next_u64() as u32, self.next_u64() as u32];
        let mut new_rng = Self::new(self.state.counter, new_key);
        // Advance to ensure independence
        new_rng.jump(1 << 32);
        new_rng
    }

    fn algorithm_name() -> &'static str {
        "Philox4x32"
    }

    fn period_log2() -> u32 {
        128 // counter bits
    }
}

/// Philox4x64 Random Number Generator
///
/// Philox4x64 provides:
/// - 256-bit counter + 256-bit key = 512-bit state space
/// - 64-bit output (4x64 per block)
/// - Excellent statistical quality
/// - Highly parallelizable (counter-based)
/// - Higher precision than 4x32
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Philox4x64 {
    state: Philox4x64State,
    buffer: [u64; 4],
    buffer_pos: usize,
}

impl Philox4x64 {
    /// Create a new Philox4x64 from raw state
    pub fn new(counter: [u64; 4], key: [u64; 4]) -> Self {
        let mut rng = Self {
            state: Philox4x64State::new(counter, key),
            buffer: [0; 4],
            buffer_pos: 4,
        };
        rng.refill();
        rng
    }

    fn refill(&mut self) {
        self.buffer = philox4x64_generate(&self.state.counter, &self.state.key);
        self.buffer_pos = 0;
        philox4x64_increment(&mut self.state.counter);
    }
}

impl Rng for Philox4x64 {
    type State = Philox4x64State;

    fn seed_from_u64(seed: u64) -> Self {
        let mut sm = SplitMix64::seed_from_u64(seed);
        let counter = [sm.next_u64(), sm.next_u64(), sm.next_u64(), sm.next_u64()];
        let key = [sm.next_u64(), sm.next_u64(), sm.next_u64(), sm.next_u64()];
        Self::new(counter, key)
    }

    fn seed_from_bytes(seed: [u8; 32]) -> Self {
        let counter = [
            u64::from_le_bytes(seed[0..8].try_into().unwrap()),
            u64::from_le_bytes(seed[8..16].try_into().unwrap()),
            u64::from_le_bytes(seed[16..24].try_into().unwrap()),
            u64::from_le_bytes(seed[24..32].try_into().unwrap()),
        ];
        // For 4x64 we need 32 bytes for key, but we only have 32 bytes total
        // Use a hash to expand
        let mut sm = SplitMix64::seed_from_u64(u64::from_le_bytes(seed[0..8].try_into().unwrap()));
        let key = [sm.next_u64(), sm.next_u64(), sm.next_u64(), sm.next_u64()];
        Self::new(counter, key)
    }

    fn state(&self) -> Self::State {
        self.state
    }

    fn set_state(&mut self, state: Self::State) {
        self.state = state;
        self.buffer_pos = 4;
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        if self.buffer_pos >= 4 {
            self.refill();
        }
        let val = self.buffer[self.buffer_pos];
        self.buffer_pos += 1;
        val as u32
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        if self.buffer_pos >= 4 {
            self.refill();
        }
        let val = self.buffer[self.buffer_pos];
        self.buffer_pos += 1;
        val
    }

    fn jump(&mut self, n: u64) {
        let remaining_in_buffer = 4 - self.buffer_pos;

        if n <= remaining_in_buffer as u64 {
            self.buffer_pos += n as usize;
            return;
        }

        let n_remaining = n - remaining_in_buffer as u64;
        let full_blocks = n_remaining / 4;
        let partial = n_remaining % 4;

        self.buffer_pos = 4;

        for _ in 0..full_blocks {
            philox4x64_increment(&mut self.state.counter);
        }

        if partial > 0 {
            self.buffer = philox4x64_generate(&self.state.counter, &self.state.key);
            self.buffer_pos = partial as usize;
            philox4x64_increment(&mut self.state.counter);
        }
    }

    fn jump128(&mut self, n: u128) {
        let n_u64 = n as u64;
        let remaining_in_buffer = 4 - self.buffer_pos;

        if n_u64 <= remaining_in_buffer as u64 {
            self.buffer_pos += n_u64 as usize;
            return;
        }

        let n_remaining = n_u64 - remaining_in_buffer as u64;
        let full_blocks = n_remaining / 4;
        let partial = n_remaining % 4;

        self.buffer_pos = 4;

        for _ in 0..full_blocks {
            philox4x64_increment(&mut self.state.counter);
        }

        if partial > 0 {
            self.buffer = philox4x64_generate(&self.state.counter, &self.state.key);
            self.buffer_pos = partial as usize;
            philox4x64_increment(&mut self.state.counter);
        }
    }

    fn split(&mut self) -> Self {
        let new_key = [
            self.next_u64(),
            self.next_u64(),
            self.next_u64(),
            self.next_u64(),
        ];
        let mut new_rng = Self::new(self.state.counter, new_key);
        new_rng.jump(1 << 32);
        new_rng
    }

    fn algorithm_name() -> &'static str {
        "Philox4x64"
    }

    fn period_log2() -> u32 {
        256
    }
}

impl SeedableRng for Philox4x32 {
    fn from_seed(seed: &Seed) -> Self {
        Self::seed_from_bytes(seed.as_bytes())
    }
}

impl FromEntropy for Philox4x32 {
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

impl SeedableRng for Philox4x64 {
    fn from_seed(seed: &Seed) -> Self {
        Self::seed_from_bytes(seed.as_bytes())
    }
}

impl FromEntropy for Philox4x64 {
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
    fn test_philox4x32_basic() {
        let mut rng = Philox4x32::seed_from_u64(42);
        let _ = rng.next_u32();
        let _ = rng.next_u64();
        let _ = rng.next_f32();
        let _ = rng.next_f64();

        let mut buf = [0u8; 32];
        rng.fill_bytes(&mut buf);
        assert!(buf.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_philox4x32_deterministic() {
        let mut rng1 = Philox4x32::seed_from_u64(12345);
        let mut rng2 = Philox4x32::seed_from_u64(12345);

        for _ in 0..1000 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
            assert_eq!(rng1.next_f64(), rng2.next_f64());
        }
    }

    #[test]
    fn test_philox4x32_jump() {
        let mut rng1 = Philox4x32::seed_from_u64(42);
        let mut rng2 = Philox4x32::seed_from_u64(42);

        rng1.jump(100);
        for _ in 0..100 {
            rng2.next_u64();
        }

        assert_eq!(rng1.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_philox4x32_split() {
        let mut rng = Philox4x32::seed_from_u64(42);
        let mut rng2 = rng.split();

        let a = rng.next_u64();
        let b = rng2.next_u64();
        assert_ne!(a, b);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_philox4x32_serialization() {
        let mut rng = Philox4x32::seed_from_u64(42);
        rng.next_u64();
        rng.next_u64();

        let state = rng.state();
        let json = serde_json::to_string(&state).unwrap();
        let restored_state: Philox4x32State = serde_json::from_str(&json).unwrap();

        let mut rng2 = Philox4x32::seed_from_u64(42);
        rng2.set_state(restored_state);

        assert_eq!(rng.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_philox4x32_algorithm_info() {
        assert_eq!(Philox4x32::algorithm_name(), "Philox4x32");
        assert_eq!(Philox4x32::period_log2(), 128);
    }

    #[test]
    fn test_philox4x64_basic() {
        let mut rng = Philox4x64::seed_from_u64(42);
        let _ = rng.next_u32();
        let _ = rng.next_u64();
        let _ = rng.next_f32();
        let _ = rng.next_f64();

        let mut buf = [0u8; 32];
        rng.fill_bytes(&mut buf);
        assert!(buf.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_philox4x64_deterministic() {
        let mut rng1 = Philox4x64::seed_from_u64(12345);
        let mut rng2 = Philox4x64::seed_from_u64(12345);

        for _ in 0..1000 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
            assert_eq!(rng1.next_f64(), rng2.next_f64());
        }
    }

    #[test]
    fn test_philox4x64_jump() {
        let mut rng1 = Philox4x64::seed_from_u64(42);
        let mut rng2 = Philox4x64::seed_from_u64(42);

        rng1.jump(100);
        for _ in 0..100 {
            rng2.next_u64();
        }

        assert_eq!(rng1.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_philox4x64_split() {
        let mut rng = Philox4x64::seed_from_u64(42);
        let mut rng2 = rng.split();

        let a = rng.next_u64();
        let b = rng2.next_u64();
        assert_ne!(a, b);
    }

    #[test]
    fn test_philox4x64_algorithm_info() {
        assert_eq!(Philox4x64::algorithm_name(), "Philox4x64");
        assert_eq!(Philox4x64::period_log2(), 256);
    }
}

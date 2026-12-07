//! ChaCha8 and ChaCha12 Random Number Generators
//!
//! ChaCha is a stream cipher designed by Daniel J. Bernstein.
//! When used as an RNG, it provides cryptographic-quality random numbers
//! with excellent parallelizability (counter-based).
//!
//! References:
//! - "ChaCha, a variant of Salsa20" by Daniel J. Bernstein
//! - RFC 8439: ChaCha20 and Poly1305 for IETF Protocols

use core::fmt::Debug;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::rng::seed::FromEntropy;
use crate::rng::{Rng, Seed, SeedableRng};

/// Internal state of ChaCha (256-bit key, 64-bit counter, 64-bit nonce)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ChaChaState {
    /// 256-bit key (8 x u32)
    pub key: [u32; 8],
    /// 64-bit block counter
    pub counter: u64,
    /// 64-bit nonce (for 96-bit nonce mode, we use 2 words)
    pub nonce: [u32; 2],
    /// Current position within the 8-word (64-bit) output buffer
    #[cfg_attr(feature = "serde", serde(default))]
    pub buffer_pos: u8,
}

impl ChaChaState {
    /// Create a new state
    pub fn new(key: [u32; 8], counter: u64, nonce: [u32; 2]) -> Self {
        Self {
            key,
            counter,
            nonce,
            buffer_pos: 8,
        }
    }
}

/// ChaCha Core Function
///
/// Performs the ChaCha quarter round and double round operations.
#[inline]
fn chacha_quarter_round(x: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    x[a] = x[a].wrapping_add(x[b]);
    x[d] = (x[d] ^ x[a]).rotate_left(16);
    x[c] = x[c].wrapping_add(x[d]);
    x[b] = (x[b] ^ x[c]).rotate_left(12);
    x[a] = x[a].wrapping_add(x[b]);
    x[d] = (x[d] ^ x[a]).rotate_left(8);
    x[c] = x[c].wrapping_add(x[d]);
    x[b] = (x[b] ^ x[c]).rotate_left(7);
}

/// Number of rounds for ChaCha8 and ChaCha12
const CHACHA8_ROUNDS: u32 = 8;
const CHACHA12_ROUNDS: u32 = 12;

/// ChaCha constants (expand 32-byte k)
const CHACHA_CONSTANTS: [u32; 4] = [0x61707865, 0x3320646E, 0x79622D32, 0x6B206574];

/// Run the ChaCha core function
fn chacha_core<const ROUNDS: u32>(key: &[u32; 8], counter: u64, nonce: &[u32; 2]) -> [u32; 16] {
    let mut x = [
        CHACHA_CONSTANTS[0],
        CHACHA_CONSTANTS[1],
        CHACHA_CONSTANTS[2],
        CHACHA_CONSTANTS[3],
        key[0],
        key[1],
        key[2],
        key[3],
        key[4],
        key[5],
        key[6],
        key[7],
        counter as u32,
        (counter >> 32) as u32,
        nonce[0],
        nonce[1],
    ];

    for _ in 0..(ROUNDS / 2) {
        // Column rounds
        chacha_quarter_round(&mut x, 0, 4, 8, 12);
        chacha_quarter_round(&mut x, 1, 5, 9, 13);
        chacha_quarter_round(&mut x, 2, 6, 10, 14);
        chacha_quarter_round(&mut x, 3, 7, 11, 15);
        // Diagonal rounds
        chacha_quarter_round(&mut x, 0, 5, 10, 15);
        chacha_quarter_round(&mut x, 1, 6, 11, 12);
        chacha_quarter_round(&mut x, 2, 7, 8, 13);
        chacha_quarter_round(&mut x, 3, 4, 9, 14);
    }

    // Add the original state
    for (i, item) in x.iter_mut().enumerate() {
        *item = item.wrapping_add(
            [
                CHACHA_CONSTANTS[0],
                CHACHA_CONSTANTS[1],
                CHACHA_CONSTANTS[2],
                CHACHA_CONSTANTS[3],
                key[0],
                key[1],
                key[2],
                key[3],
                key[4],
                key[5],
                key[6],
                key[7],
                counter as u32,
                (counter >> 32) as u32,
                nonce[0],
                nonce[1],
            ][i],
        );
    }

    x
}

/// ChaCha8 Random Number Generator
///
/// ChaCha8 provides:
/// - 256-bit state space (2^256 period)
/// - 64-bit output (512-bit block / 8 = 64 bytes = 8 u64s per block)
/// - Cryptographic quality
/// - 8 rounds (faster, slightly lower security margin)
/// - Highly parallelizable (counter-based)
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ChaCha8 {
    state: ChaChaState,
    buffer: [u64; 8],
    buffer_pos: usize,
}

impl ChaCha8 {
    /// Create a new ChaCha8 from raw state
    pub fn new(key: [u32; 8], counter: u64, nonce: [u32; 2]) -> Self {
        let mut rng = Self {
            state: ChaChaState::new(key, counter, nonce),
            buffer: [0; 8],
            buffer_pos: 8, // Force refill on first call
        };
        rng.refill();
        rng
    }

    /// Refill the buffer with a new ChaCha block
    fn refill(&mut self) {
        let block =
            chacha_core::<CHACHA8_ROUNDS>(&self.state.key, self.state.counter, &self.state.nonce);
        for i in 0..8 {
            self.buffer[i] = u64::from_le_bytes([
                block[2 * i] as u8,
                (block[2 * i] >> 8) as u8,
                (block[2 * i] >> 16) as u8,
                (block[2 * i] >> 24) as u8,
                block[2 * i + 1] as u8,
                (block[2 * i + 1] >> 8) as u8,
                (block[2 * i + 1] >> 16) as u8,
                (block[2 * i + 1] >> 24) as u8,
            ]);
        }
        self.buffer_pos = 0;
        self.state.counter = self.state.counter.wrapping_add(1);
    }
}

impl Rng for ChaCha8 {
    type State = ChaChaState;

    fn seed_from_u64(seed: u64) -> Self {
        // Expand 64-bit seed to 256-bit key using SplitMix64
        let mut sm = SplitMix64::seed_from_u64(seed);
        let mut key = [0u32; 8];
        #[allow(clippy::needless_range_loop)]
        for i in 0..8 {
            key[i] = sm.next_u64() as u32;
        }
        let nonce = [sm.next_u64() as u32, sm.next_u64() as u32];
        Self::new(key, 0, nonce)
    }

    fn seed_from_bytes(seed: [u8; 32]) -> Self {
        let mut key = [0u32; 8];
        for i in 0..8 {
            key[i] = u32::from_le_bytes(seed[4 * i..4 * i + 4].try_into().unwrap());
        }
        let nonce = [0, 0];
        Self::new(key, 0, nonce)
    }

    fn state(&self) -> Self::State {
        let mut s = self.state;
        s.buffer_pos = self.buffer_pos as u8;
        s
    }

    fn set_state(&mut self, state: Self::State) {
        self.state = state;
        if (state.buffer_pos as usize) < 8 && state.counter > 0 {
            self.state.counter = state.counter.wrapping_sub(1);
            self.refill();
            self.buffer_pos = state.buffer_pos as usize;
        } else {
            self.buffer_pos = 8; // Force refill
        }
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        if self.buffer_pos >= 8 {
            self.refill();
        }
        let val = self.buffer[self.buffer_pos];
        self.buffer_pos += 1;
        val as u32
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        if self.buffer_pos >= 8 {
            self.refill();
        }
        let val = self.buffer[self.buffer_pos];
        self.buffer_pos += 1;
        val
    }

    fn jump(&mut self, n: u64) {
        // Jump by advancing the RNG state by n u64 outputs
        // State: counter points to next block to generate, buffer contains block for counter-1
        // buffer_pos is the next index to read from buffer (0-8)

        let remaining_in_buffer = 8 - self.buffer_pos;

        if n <= remaining_in_buffer as u64 {
            // Can satisfy jump from current buffer
            self.buffer_pos += n as usize;
            return;
        }

        // Consume remaining in current buffer
        let n_remaining = n - remaining_in_buffer as u64;
        let full_blocks = n_remaining / 8;
        let partial = n_remaining % 8;

        // After consuming current buffer, buffer is empty (pos=8), counter unchanged
        self.buffer_pos = 8;

        // Advance counter by full blocks (each refill advances counter by 1)
        self.state.counter = self.state.counter.wrapping_add(full_blocks);

        if partial > 0 {
            // Need one more block for the partial
            // Generate block for current counter
            let block = chacha_core::<CHACHA8_ROUNDS>(
                &self.state.key,
                self.state.counter,
                &self.state.nonce,
            );
            for i in 0..8 {
                self.buffer[i] = u64::from_le_bytes([
                    block[2 * i] as u8,
                    (block[2 * i] >> 8) as u8,
                    (block[2 * i] >> 16) as u8,
                    (block[2 * i] >> 24) as u8,
                    block[2 * i + 1] as u8,
                    (block[2 * i + 1] >> 8) as u8,
                    (block[2 * i + 1] >> 16) as u8,
                    (block[2 * i + 1] >> 24) as u8,
                ]);
            }
            self.buffer_pos = partial as usize;
            // refill would have incremented counter, so we do it manually
            self.state.counter = self.state.counter.wrapping_add(1);
        }
        // If partial == 0, buffer_pos stays at 8 (empty), counter already advanced correctly
    }

    fn jump128(&mut self, n: u128) {
        let n_u64 = n as u64;
        let remaining_in_buffer = 8 - self.buffer_pos;

        if n_u64 <= remaining_in_buffer as u64 {
            self.buffer_pos += n_u64 as usize;
            return;
        }

        let n_remaining = n_u64 - remaining_in_buffer as u64;
        let full_blocks = n_remaining / 8;
        let partial = n_remaining % 8;

        self.buffer_pos = 8;
        self.state.counter = self.state.counter.wrapping_add(full_blocks);

        if partial > 0 {
            let block = chacha_core::<CHACHA8_ROUNDS>(
                &self.state.key,
                self.state.counter,
                &self.state.nonce,
            );
            for i in 0..8 {
                self.buffer[i] = u64::from_le_bytes([
                    block[2 * i] as u8,
                    (block[2 * i] >> 8) as u8,
                    (block[2 * i] >> 16) as u8,
                    (block[2 * i] >> 24) as u8,
                    block[2 * i + 1] as u8,
                    (block[2 * i + 1] >> 8) as u8,
                    (block[2 * i + 1] >> 16) as u8,
                    (block[2 * i + 1] >> 24) as u8,
                ]);
            }
            self.buffer_pos = partial as usize;
            self.state.counter = self.state.counter.wrapping_add(1);
        }
    }

    fn split(&mut self) -> Self {
        // Create a new independent stream with a new nonce
        let new_nonce = [self.next_u64() as u32, self.next_u64() as u32];
        let mut new_rng = Self::new(self.state.key, 0, new_nonce);
        // Advance to ensure independence
        new_rng.jump(1 << 32);
        new_rng
    }

    fn algorithm_name() -> &'static str {
        "ChaCha8"
    }

    fn period_log2() -> u32 {
        256
    }

    fn is_cryptographic() -> bool {
        true
    }
}

/// ChaCha12 Random Number Generator
///
/// ChaCha12 provides:
/// - 256-bit state space (2^256 period)
/// - 64-bit output
/// - Cryptographic quality
/// - 12 rounds (higher security margin)
/// - Highly parallelizable (counter-based)
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ChaCha12 {
    state: ChaChaState,
    buffer: [u64; 8],
    buffer_pos: usize,
}

impl ChaCha12 {
    /// Create a new ChaCha12 from raw state
    pub fn new(key: [u32; 8], counter: u64, nonce: [u32; 2]) -> Self {
        let mut rng = Self {
            state: ChaChaState::new(key, counter, nonce),
            buffer: [0; 8],
            buffer_pos: 8,
        };
        rng.refill();
        rng
    }

    fn refill(&mut self) {
        let block =
            chacha_core::<CHACHA12_ROUNDS>(&self.state.key, self.state.counter, &self.state.nonce);
        for i in 0..8 {
            self.buffer[i] = u64::from_le_bytes([
                block[2 * i] as u8,
                (block[2 * i] >> 8) as u8,
                (block[2 * i] >> 16) as u8,
                (block[2 * i] >> 24) as u8,
                block[2 * i + 1] as u8,
                (block[2 * i + 1] >> 8) as u8,
                (block[2 * i + 1] >> 16) as u8,
                (block[2 * i + 1] >> 24) as u8,
            ]);
        }
        self.buffer_pos = 0;
        self.state.counter = self.state.counter.wrapping_add(1);
    }
}

impl Rng for ChaCha12 {
    type State = ChaChaState;

    fn seed_from_u64(seed: u64) -> Self {
        let mut sm = SplitMix64::seed_from_u64(seed);
        let mut key = [0u32; 8];
        #[allow(clippy::needless_range_loop)]
        for i in 0..8 {
            key[i] = sm.next_u64() as u32;
        }
        let nonce = [sm.next_u64() as u32, sm.next_u64() as u32];
        Self::new(key, 0, nonce)
    }

    fn seed_from_bytes(seed: [u8; 32]) -> Self {
        let mut key = [0u32; 8];
        for i in 0..8 {
            key[i] = u32::from_le_bytes(seed[4 * i..4 * i + 4].try_into().unwrap());
        }
        let nonce = [0, 0];
        Self::new(key, 0, nonce)
    }

    fn state(&self) -> Self::State {
        let mut s = self.state;
        s.buffer_pos = self.buffer_pos as u8;
        s
    }

    fn set_state(&mut self, state: Self::State) {
        self.state = state;
        if (state.buffer_pos as usize) < 8 && state.counter > 0 {
            self.state.counter = state.counter.wrapping_sub(1);
            self.refill();
            self.buffer_pos = state.buffer_pos as usize;
        } else {
            self.buffer_pos = 8;
        }
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        if self.buffer_pos >= 8 {
            self.refill();
        }
        let val = self.buffer[self.buffer_pos];
        self.buffer_pos += 1;
        val as u32
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        if self.buffer_pos >= 8 {
            self.refill();
        }
        let val = self.buffer[self.buffer_pos];
        self.buffer_pos += 1;
        val
    }

    fn jump(&mut self, n: u64) {
        let remaining_in_buffer = 8 - self.buffer_pos;

        if n <= remaining_in_buffer as u64 {
            self.buffer_pos += n as usize;
            return;
        }

        let n_remaining = n - remaining_in_buffer as u64;
        let full_blocks = n_remaining / 8;
        let partial = n_remaining % 8;

        self.buffer_pos = 8;
        self.state.counter = self.state.counter.wrapping_add(full_blocks);

        if partial > 0 {
            let block = chacha_core::<CHACHA12_ROUNDS>(
                &self.state.key,
                self.state.counter,
                &self.state.nonce,
            );
            for i in 0..8 {
                self.buffer[i] = u64::from_le_bytes([
                    block[2 * i] as u8,
                    (block[2 * i] >> 8) as u8,
                    (block[2 * i] >> 16) as u8,
                    (block[2 * i] >> 24) as u8,
                    block[2 * i + 1] as u8,
                    (block[2 * i + 1] >> 8) as u8,
                    (block[2 * i + 1] >> 16) as u8,
                    (block[2 * i + 1] >> 24) as u8,
                ]);
            }
            self.buffer_pos = partial as usize;
            self.state.counter = self.state.counter.wrapping_add(1);
        }
    }

    fn jump128(&mut self, n: u128) {
        let n_u64 = n as u64;
        let remaining_in_buffer = 8 - self.buffer_pos;

        if n_u64 <= remaining_in_buffer as u64 {
            self.buffer_pos += n_u64 as usize;
            return;
        }

        let n_remaining = n_u64 - remaining_in_buffer as u64;
        let full_blocks = n_remaining / 8;
        let partial = n_remaining % 8;

        self.buffer_pos = 8;
        self.state.counter = self.state.counter.wrapping_add(full_blocks);

        if partial > 0 {
            let block = chacha_core::<CHACHA12_ROUNDS>(
                &self.state.key,
                self.state.counter,
                &self.state.nonce,
            );
            for i in 0..8 {
                self.buffer[i] = u64::from_le_bytes([
                    block[2 * i] as u8,
                    (block[2 * i] >> 8) as u8,
                    (block[2 * i] >> 16) as u8,
                    (block[2 * i] >> 24) as u8,
                    block[2 * i + 1] as u8,
                    (block[2 * i + 1] >> 8) as u8,
                    (block[2 * i + 1] >> 16) as u8,
                    (block[2 * i + 1] >> 24) as u8,
                ]);
            }
            self.buffer_pos = partial as usize;
            self.state.counter = self.state.counter.wrapping_add(1);
        }
    }

    fn split(&mut self) -> Self {
        let new_nonce = [self.next_u64() as u32, self.next_u64() as u32];
        let mut new_rng = Self::new(self.state.key, 0, new_nonce);
        new_rng.jump(1 << 32);
        new_rng
    }

    fn algorithm_name() -> &'static str {
        "ChaCha12"
    }

    fn period_log2() -> u32 {
        256
    }

    fn is_cryptographic() -> bool {
        true
    }
}

impl SeedableRng for ChaCha8 {
    fn from_seed(seed: &Seed) -> Self {
        Self::seed_from_bytes(seed.as_bytes())
    }
}

impl FromEntropy for ChaCha8 {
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

impl SeedableRng for ChaCha12 {
    fn from_seed(seed: &Seed) -> Self {
        Self::seed_from_bytes(seed.as_bytes())
    }
}

impl FromEntropy for ChaCha12 {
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
    fn test_chacha8_basic() {
        let mut rng = ChaCha8::seed_from_u64(42);
        let _ = rng.next_u32();
        let _ = rng.next_u64();
        let _ = rng.next_f32();
        let _ = rng.next_f64();

        let mut buf = [0u8; 32];
        rng.fill_bytes(&mut buf);
        assert!(buf.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_chacha8_deterministic() {
        let mut rng1 = ChaCha8::seed_from_u64(12345);
        let mut rng2 = ChaCha8::seed_from_u64(12345);

        for _ in 0..1000 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
            assert_eq!(rng1.next_f64(), rng2.next_f64());
        }
    }

    #[test]
    fn test_chacha8_jump() {
        let mut rng1 = ChaCha8::seed_from_u64(42);
        let mut rng2 = ChaCha8::seed_from_u64(42);

        rng1.jump(100);
        for _ in 0..100 {
            rng2.next_u64();
        }

        assert_eq!(rng1.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_chacha8_split() {
        let mut rng = ChaCha8::seed_from_u64(42);
        let mut rng2 = rng.split();

        let a = rng.next_u64();
        let b = rng2.next_u64();
        assert_ne!(a, b);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_chacha8_serialization() {
        let mut rng = ChaCha8::seed_from_u64(42);
        rng.next_u64();
        rng.next_u64();

        let state = rng.state();
        let json = serde_json::to_string(&state).unwrap();
        let restored_state: ChaChaState = serde_json::from_str(&json).unwrap();

        let mut rng2 = ChaCha8::seed_from_u64(42);
        rng2.set_state(restored_state);

        assert_eq!(rng.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_chacha8_seed_from_bytes() {
        let seed = [42u8; 32];
        let mut rng1 = ChaCha8::seed_from_bytes(seed);
        let mut rng2 = ChaCha8::seed_from_bytes(seed);

        for _ in 0..100 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
        }
    }

    #[test]
    fn test_chacha8_range() {
        let mut rng = ChaCha8::seed_from_u64(42);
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
    fn test_chacha8_algorithm_info() {
        assert_eq!(ChaCha8::algorithm_name(), "ChaCha8");
        assert_eq!(ChaCha8::period_log2(), 256);
        assert!(ChaCha8::is_cryptographic());
    }

    #[test]
    fn test_chacha12_basic() {
        let mut rng = ChaCha12::seed_from_u64(42);
        let _ = rng.next_u32();
        let _ = rng.next_u64();
        let _ = rng.next_f32();
        let _ = rng.next_f64();

        let mut buf = [0u8; 32];
        rng.fill_bytes(&mut buf);
        assert!(buf.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_chacha12_deterministic() {
        let mut rng1 = ChaCha12::seed_from_u64(12345);
        let mut rng2 = ChaCha12::seed_from_u64(12345);

        for _ in 0..1000 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
            assert_eq!(rng1.next_f64(), rng2.next_f64());
        }
    }

    #[test]
    fn test_chacha12_jump() {
        let mut rng1 = ChaCha12::seed_from_u64(42);
        let mut rng2 = ChaCha12::seed_from_u64(42);

        println!(
            "Before jump: rng1 counter={}, buffer_pos={}",
            rng1.state.counter, rng1.buffer_pos
        );
        println!(
            "Before jump: rng2 counter={}, buffer_pos={}",
            rng2.state.counter, rng2.buffer_pos
        );

        rng1.jump(100);
        for _ in 0..100 {
            rng2.next_u64();
        }

        println!(
            "After jump: rng1 counter={}, buffer_pos={}",
            rng1.state.counter, rng1.buffer_pos
        );
        println!(
            "After 100 next: rng2 counter={}, buffer_pos={}",
            rng2.state.counter, rng2.buffer_pos
        );

        let v1 = rng1.next_u64();
        let v2 = rng2.next_u64();
        println!("rng1.next_u64() = {}", v1);
        println!("rng2.next_u64() = {}", v2);

        assert_eq!(v1, v2);
    }

    #[test]
    fn test_chacha12_split() {
        let mut rng = ChaCha12::seed_from_u64(42);
        let mut rng2 = rng.split();

        let a = rng.next_u64();
        let b = rng2.next_u64();
        assert_ne!(a, b);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_chacha12_serialization() {
        let mut rng = ChaCha12::seed_from_u64(42);
        rng.next_u64();
        rng.next_u64();

        let state = rng.state();
        let json = serde_json::to_string(&state).unwrap();
        let restored_state: ChaChaState = serde_json::from_str(&json).unwrap();

        let mut rng2 = ChaCha12::seed_from_u64(42);
        rng2.set_state(restored_state);

        assert_eq!(rng.next_u64(), rng2.next_u64());
    }

    #[test]
    fn test_chacha12_algorithm_info() {
        assert_eq!(ChaCha12::algorithm_name(), "ChaCha12");
        assert_eq!(ChaCha12::period_log2(), 256);
        assert!(ChaCha12::is_cryptographic());
    }
}

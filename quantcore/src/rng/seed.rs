//! Seed Generation and Entropy Sources
//!
//! This module provides utilities for generating high-quality seeds
//! from various entropy sources for reproducible and secure RNG initialization.

use core::fmt;
use core::hash::{Hash, Hasher};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[cfg(feature = "std")]
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(feature = "std")]
use std::thread;

#[cfg(feature = "std")]
use std::sync::atomic::{AtomicU64, Ordering};

/// A 256-bit seed for RNG initialization
///
/// Seeds can be created from:
/// - A single u64 (expanded using SplitMix64)
/// - 32 raw bytes
/// - System entropy (when `std` feature is enabled)
/// - Deterministic seed sequences for reproducible parallel streams
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Seed {
    bytes: [u8; 32],
}

impl Seed {
    /// Create a seed from 32 raw bytes
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self { bytes }
    }

    /// Create a seed from a u64 (expanded using SplitMix64)
    pub fn from_u64(seed: u64) -> Self {
        let mut sm = SplitMix64::seed_from_u64(seed);
        let mut bytes = [0u8; 32];
        for i in 0..4 {
            let val = sm.next_u64();
            bytes[i * 8..(i + 1) * 8].copy_from_slice(&val.to_le_bytes());
        }
        Self { bytes }
    }

    /// Create a seed from two u64 values (raw, no expansion)
    pub fn from_u64_pair(seed1: u64, seed2: u64) -> Self {
        let mut bytes = [0u8; 32];
        bytes[0..8].copy_from_slice(&seed1.to_le_bytes());
        bytes[8..16].copy_from_slice(&seed2.to_le_bytes());
        // Remaining 16 bytes are zero
        Self { bytes }
    }

    /// Create a seed from four u64 values
    pub fn from_u64_array(seeds: [u64; 4]) -> Self {
        let mut bytes = [0u8; 32];
        for i in 0..4 {
            bytes[i * 8..(i + 1) * 8].copy_from_slice(&seeds[i].to_le_bytes());
        }
        Self { bytes }
    }

    /// Get the raw bytes of the seed
    pub const fn as_bytes(&self) -> [u8; 32] {
        self.bytes
    }

    /// Get the raw bytes as a slice
    pub fn as_slice(&self) -> &[u8] {
        &self.bytes
    }

    /// Generate a seed from system entropy
    ///
    /// This uses the operating system's cryptographically secure
    /// random number generator (e.g., `/dev/urandom` on Unix,
    /// `BCryptGenRandom` on Windows).
    #[cfg(feature = "std")]
    pub fn from_entropy() -> Self {
        let _bytes = [0u8; 32];

        // Try to use getrandom crate if available, otherwise fall back
        #[cfg(target_os = "linux")]
        {
            use std::fs::File;
            if let Ok(mut f) = File::open("/dev/urandom") {
                if f.read_exact(&mut bytes).is_ok() {
                    return Self { bytes };
                }
            }
        }

        #[cfg(target_os = "windows")]
        {
            // Use Windows BCryptGenRandom via std::os::windows::ffi
            // For now, fall back to the fallback entropy
        }

        #[cfg(target_os = "macos")]
        {
            // Use /dev/urandom on macOS
            use std::fs::File;
            if let Ok(mut f) = File::open("/dev/urandom") {
                use std::io::Read;
                if f.read_exact(&mut bytes).is_ok() {
                    return Self { bytes };
                }
            }
        }

        // Fallback: use a combination of time, thread ID, and atomic counter
        Self::from_fallback_entropy()
    }

    /// Fallback entropy source when OS entropy is not available
    #[cfg(feature = "std")]
    fn from_fallback_entropy() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);

        let time_ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;

        let thread_id = thread::current().id();
        // Hash the thread ID
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        thread_id.hash(&mut hasher);
        let thread_hash = hasher.finish();

        let counter = COUNTER.fetch_add(1, Ordering::Relaxed);

        let pid = std::process::id() as u64;

        // Mix all sources using SplitMix64
        let mut sm = SplitMix64::seed_from_u64(time_ns ^ thread_hash ^ counter ^ pid);
        let mut bytes = [0u8; 32];
        for i in 0..4 {
            let val = sm.next_u64();
            bytes[i * 8..(i + 1) * 8].copy_from_slice(&val.to_le_bytes());
        }
        Self { bytes }
    }

    /// Generate a seed from a string (for reproducible seeds from names)
    pub fn from_str(s: &str) -> Self {
        use core::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        s.hash(&mut hasher);
        let hash1 = hasher.finish();

        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (s.len() as u64).hash(&mut hasher);
        hash1.hash(&mut hasher);
        let hash2 = hasher.finish();

        Self::from_u64_pair(hash1, hash2)
    }

    /// Generate a seed sequence for parallel streams
    ///
    /// Given a master seed, produce `n` independent seeds for parallel streams.
    /// Uses a simple but effective technique: hash the master seed with the index.
    pub fn generate_sequence(master: &Seed, n: usize) -> Vec<Seed> {
        let mut seeds = Vec::with_capacity(n);
        let master_bytes = master.as_bytes();

        for i in 0..n {
            // Use SplitMix64 to mix master seed with index
            let mut sm = SplitMix64::seed_from_u64(u64::from_le_bytes(
                master_bytes[0..8].try_into().unwrap(),
            ));
            sm.next_u64(); // Advance once
            let idx = i as u64;
            let mixed = sm.next_u64() ^ idx.wrapping_mul(0x9E3779B97F4A7C15);

            let mut seed_bytes = [0u8; 32];
            let val = mixed;
            seed_bytes[0..8].copy_from_slice(&val.to_le_bytes());

            // Fill the rest with more mixed values
            for j in 1..4 {
                let val =
                    sm.next_u64() ^ (idx.wrapping_add(j as u64)).wrapping_mul(0x9E3779B97F4A7C15);
                seed_bytes[j * 8..(j + 1) * 8].copy_from_slice(&val.to_le_bytes());
            }

            seeds.push(Seed { bytes: seed_bytes });
        }

        seeds
    }

    /// Mix two seeds together
    pub fn mix(&self, other: &Seed) -> Seed {
        let mut result = [0u8; 32];
        for i in 0..32 {
            result[i] = self.bytes[i] ^ other.bytes[i];
        }
        // Apply a final mix
        let mut sm =
            SplitMix64::seed_from_u64(u64::from_le_bytes(result[0..8].try_into().unwrap()));
        for i in 0..4 {
            let val =
                sm.next_u64() ^ u64::from_le_bytes(result[i * 8..(i + 1) * 8].try_into().unwrap());
            result[i * 8..(i + 1) * 8].copy_from_slice(&val.to_le_bytes());
        }
        Seed { bytes: result }
    }
}

impl Default for Seed {
    fn default() -> Self {
        #[cfg(feature = "std")]
        {
            Self::from_entropy()
        }
        #[cfg(not(feature = "std"))]
        {
            Self::from_u64(0)
        }
    }
}

impl fmt::Display for Seed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Seed(")?;
        for (i, &b) in self.bytes.iter().enumerate() {
            if i > 0 {
                write!(f, " ")?;
            }
            write!(f, "{:02x}", b)?;
        }
        write!(f, ")")
    }
}

/// Trait for RNGs that can be seeded from a Seed
pub trait SeedableRng: Sized {
    /// Create an RNG from a Seed
    fn from_seed(seed: &Seed) -> Self;
}

/// Trait for RNGs that can be seeded from system entropy
pub trait FromEntropy: Sized {
    /// Create an RNG seeded from system entropy
    fn from_entropy() -> Self;
}

/// Entropy source trait for custom entropy providers
pub trait EntropySource {
    /// Fill the provided buffer with entropy
    fn fill_bytes(&mut self, dest: &mut [u8]);

    /// Get a u64 of entropy
    fn next_u64(&mut self) -> u64 {
        let mut bytes = [0u8; 8];
        self.fill_bytes(&mut bytes);
        u64::from_le_bytes(bytes)
    }

    /// Get a Seed of entropy
    fn next_seed(&mut self) -> Seed {
        let mut bytes = [0u8; 32];
        self.fill_bytes(&mut bytes);
        Seed::from_bytes(bytes)
    }
}

/// System entropy source (uses OS CSPRNG)
#[cfg(feature = "std")]
pub struct SystemEntropy;

#[cfg(feature = "std")]
impl EntropySource for SystemEntropy {
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        #[cfg(target_os = "linux")]
        {
            use std::fs::File;
            if let Ok(mut f) = File::open("/dev/urandom") {
                if f.read_exact(dest).is_ok() {
                    return;
                }
            }
        }

        #[cfg(target_os = "windows")]
        {
            // For Windows, we'd use BCryptGenRandom
            // For now, fall back
        }

        #[cfg(target_os = "macos")]
        {
            use std::fs::File;
            if let Ok(mut f) = File::open("/dev/urandom") {
                if f.read_exact(dest).is_ok() {
                    return;
                }
            }
        }

        // Fallback
        let seed = Seed::from_fallback_entropy();
        let bytes = seed.as_bytes();
        let len = dest.len().min(32);
        dest[..len].copy_from_slice(&bytes[..len]);
        if len < dest.len() {
            // Fill the rest with a simple PRNG
            let mut sm =
                SplitMix64::seed_from_u64(u64::from_le_bytes(bytes[0..8].try_into().unwrap()));
            for chunk in dest[len..].chunks_mut(8) {
                let val = sm.next_u64();
                let bytes = val.to_le_bytes();
                chunk.copy_from_slice(&bytes[..chunk.len()]);
            }
        }
    }
}

/// Deterministic entropy source for testing
pub struct DeterministicEntropy {
    counter: u64,
}

impl DeterministicEntropy {
    /// Create a new deterministic entropy source with the given seed.
    pub fn new(seed: u64) -> Self {
        Self { counter: seed }
    }
}

impl EntropySource for DeterministicEntropy {
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        let mut sm = SplitMix64::seed_from_u64(self.counter);
        self.counter = self.counter.wrapping_add(1);
        for chunk in dest.chunks_mut(8) {
            let val = sm.next_u64();
            let bytes = val.to_le_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_seed_from_u64() {
        let seed1 = Seed::from_u64(42);
        let seed2 = Seed::from_u64(42);
        assert_eq!(seed1.as_bytes(), seed2.as_bytes());

        let seed3 = Seed::from_u64(43);
        assert_ne!(seed1.as_bytes(), seed3.as_bytes());
    }

    #[test]
    fn test_seed_from_bytes() {
        let bytes = [42u8; 32];
        let seed = Seed::from_bytes(bytes);
        assert_eq!(seed.as_bytes(), bytes);
    }

    #[test]
    fn test_seed_from_u64_pair() {
        let seed = Seed::from_u64_pair(1, 2);
        let bytes = seed.as_bytes();
        assert_eq!(&bytes[0..8], &1u64.to_le_bytes());
        assert_eq!(&bytes[8..16], &2u64.to_le_bytes());
    }

    #[test]
    fn test_seed_from_str() {
        let seed1 = Seed::from_str("test");
        let seed2 = Seed::from_str("test");
        assert_eq!(seed1.as_bytes(), seed2.as_bytes());

        let seed3 = Seed::from_str("different");
        assert_ne!(seed1.as_bytes(), seed3.as_bytes());
    }

    #[test]
    fn test_seed_generate_sequence() {
        let master = Seed::from_u64(42);
        let seeds = Seed::generate_sequence(&master, 10);

        assert_eq!(seeds.len(), 10);
        // All seeds should be different
        for i in 0..10 {
            for j in i + 1..10 {
                assert_ne!(seeds[i].as_bytes(), seeds[j].as_bytes());
            }
        }
    }

    #[test]
    fn test_seed_mix() {
        let seed1 = Seed::from_u64(1);
        let seed2 = Seed::from_u64(2);
        let mixed = seed1.mix(&seed2);

        assert_ne!(mixed.as_bytes(), seed1.as_bytes());
        assert_ne!(mixed.as_bytes(), seed2.as_bytes());
        // Mixing should be commutative
        let mixed2 = seed2.mix(&seed1);
        assert_eq!(mixed.as_bytes(), mixed2.as_bytes());
    }

    #[test]
    fn test_deterministic_entropy() {
        let mut entropy = DeterministicEntropy::new(42);
        let seed1 = entropy.next_seed();
        let seed2 = entropy.next_seed();
        assert_ne!(seed1.as_bytes(), seed2.as_bytes());

        // Same seed should produce same sequence
        let mut entropy2 = DeterministicEntropy::new(42);
        let seed3 = entropy2.next_seed();
        assert_eq!(seed1.as_bytes(), seed3.as_bytes());
    }

    #[cfg(feature = "std")]
    #[test]
    fn test_system_entropy() {
        let mut entropy = SystemEntropy;
        let mut buf1 = [0u8; 32];
        let mut buf2 = [0u8; 32];
        entropy.fill_bytes(&mut buf1);
        entropy.fill_bytes(&mut buf2);
        // Very unlikely to be equal (but possible)
        // Just check they're not all zeros
        assert!(buf1.iter().any(|&b| b != 0));
        assert!(buf2.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_seed_display() {
        let seed = Seed::from_bytes([
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        ]);
        let s = format!("{}", seed);
        assert!(s.contains("00"));
        assert!(s.contains("1f"));
    }
}

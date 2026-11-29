//! RNG integration tests

use quantcore::rng::{
    thread_rng, ChaCha12, ChaCha8, Pcg64, Philox4x32, Rng, SplitMix64, XorShift64Star,
};

#[test]
fn test_pcg64_basic() {
    let mut rng = Pcg64::seed_from_u64(42);
    let _ = rng.next_u32();
    let _ = rng.next_u64();
    let _ = rng.next_f32();
    let _ = rng.next_f64();
}

#[test]
fn test_pcg64_deterministic() {
    let mut rng1 = Pcg64::seed_from_u64(123);
    let mut rng2 = Pcg64::seed_from_u64(123);
    for _ in 0..100 {
        assert_eq!(rng1.next_u64(), rng2.next_u64());
    }
}

#[test]
fn test_pcg64_split() {
    let mut rng = Pcg64::seed_from_u64(42);
    let mut rng2 = rng.split();
    let a = rng.next_u64();
    let b = rng2.next_u64();
    assert_ne!(a, b);
}

#[test]
fn test_pcg64_jump() {
    let mut rng1 = Pcg64::seed_from_u64(42);
    let mut rng2 = Pcg64::seed_from_u64(42);
    rng1.jump(100);
    for _ in 0..100 {
        rng2.next_u64();
    }
    assert_eq!(rng1.next_u64(), rng2.next_u64());
}

#[test]
fn test_all_rng_algorithms() {
    // PCG64
    let mut rng = Pcg64::seed_from_u64(1);
    assert!(rng.next_f64() >= 0.0 && rng.next_f64() < 1.0);

    // XorShift64*
    let mut rng = XorShift64Star::seed_from_u64(1);
    assert!(rng.next_f64() >= 0.0 && rng.next_f64() < 1.0);

    // SplitMix64
    let mut rng = SplitMix64::seed_from_u64(1);
    assert!(rng.next_f64() >= 0.0 && rng.next_f64() < 1.0);

    // ChaCha8
    let mut rng = ChaCha8::seed_from_u64(1);
    assert!(rng.next_f64() >= 0.0 && rng.next_f64() < 1.0);

    // ChaCha12
    let mut rng = ChaCha12::seed_from_u64(1);
    assert!(rng.next_f64() >= 0.0 && rng.next_f64() < 1.0);

    // Philox4x32
    let mut rng = Philox4x32::seed_from_u64(1);
    assert!(rng.next_f64() >= 0.0 && rng.next_f64() < 1.0);
}

#[test]
fn test_rng_range_methods() {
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
fn test_rng_fill_bytes() {
    let mut rng = Pcg64::seed_from_u64(42);
    let mut buf = [0u8; 32];
    rng.fill_bytes(&mut buf);
    assert!(buf.iter().any(|&b| b != 0));
}

#[test]
fn test_thread_rng() {
    let mut rng = thread_rng();
    let _ = rng.next_u32();
    let _ = rng.next_u64();
    let _ = rng.next_f32();
    let _ = rng.next_f64();
}

#[test]
fn test_rng_algorithm_info() {
    assert_eq!(Pcg64::algorithm_name(), "PCG64");
    assert_eq!(Pcg64::period_log2(), 128);
    assert!(!Pcg64::is_cryptographic());

    assert_eq!(ChaCha8::algorithm_name(), "ChaCha8");
    assert_eq!(ChaCha8::period_log2(), 256);
    assert!(ChaCha8::is_cryptographic());

    assert_eq!(XorShift64Star::algorithm_name(), "XorShift64*");
    assert_eq!(XorShift64Star::period_log2(), 64);
    assert!(!XorShift64Star::is_cryptographic());
}

#[cfg(feature = "serde")]
#[test]
fn test_rng_serialization() {
    use serde::{Deserialize, Serialize};

    let mut rng = Pcg64::seed_from_u64(42);
    rng.next_u64();
    rng.next_u64();

    let state = rng.state();
    let json = serde_json::to_string(&state).unwrap();
    let restored_state: quantcore::rng::Pcg64State = serde_json::from_str(&json).unwrap();

    let mut rng2 = Pcg64::seed_from_u64(42);
    rng2.set_state(restored_state);

    assert_eq!(rng.next_u64(), rng2.next_u64());
}

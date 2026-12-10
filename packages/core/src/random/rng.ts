/**
 * Seeded Pseudo-Random Number Generator
 *
 * Uses a 64-bit Xoshiro256** algorithm for high-quality, fast random number generation.
 * Provides reproducible results across runs with the same seed.
 */

import { simdUniformBatch, simdNormalBatch } from "../simd";

export interface RNGState {
  s: [number, number, number, number];
}

const MASK32 = 0xffffffff;
const MASK64 = BigInt('0xffffffffffffffff');

function rotl(x: bigint, k: number): bigint {
  return (x << BigInt(k)) | (x >> (BigInt(64) - BigInt(k)));
}

function splitmix64(seed: bigint): bigint {
  let z = (seed + BigInt('0x9e3779b97f4a7c15')) & MASK64;
  z = (z ^ (z >> BigInt(30))) * BigInt('0xbf58476d1ce4e5b9');
  z = (z ^ (z >> BigInt(27))) * BigInt('0x94d049bb133111eb');
  return z ^ (z >> BigInt(31));
}

/**
 * Creates a new Xoshiro256** RNG from a seed
 */
export function createRNG(seed?: number | string): () => number {
  let state: [bigint, bigint, bigint, bigint];

  if (seed === undefined || seed === null) {
    // Use crypto.randomValues for true randomness if available
    const array = new BigUint64Array(4);
    if (typeof crypto !== 'undefined' && crypto.getRandomValues) {
      crypto.getRandomValues(array);
    } else {
      // Fallback for environments without crypto
      for (let i = 0; i < 4; i++) {
        array[i] = BigInt(Math.floor(Math.random() * 0x100000000));
      }
    }
    state = [array[0], array[1], array[2], array[3]];
  } else if (typeof seed === 'string') {
    // Hash string seed to 4 64-bit values
    let h = BigInt(0);
    for (let i = 0; i < seed.length; i++) {
      h = (h * BigInt(31) + BigInt(seed.charCodeAt(i))) & MASK64;
    }
    state = [
      splitmix64(h),
      splitmix64(h + BigInt(1)),
      splitmix64(h + BigInt(2)),
      splitmix64(h + BigInt(3)),
    ];
  } else {
    // Numeric seed
    const s = BigInt(seed >>> 0);
    state = [
      splitmix64(s),
      splitmix64(s + BigInt(1)),
      splitmix64(s + BigInt(2)),
      splitmix64(s + BigInt(3)),
    ];
  }

  return function next(): number {
    const [s0, s1, s2, s3] = state;

    const result = (rotl(s1 * BigInt(5), 7) * BigInt(9)) & MASK64;

    const t = s1 << BigInt(17);

    state[2] = s2 ^ s0;
    state[3] = s3 ^ s1;
    state[1] = s1 ^ s2;
    state[0] = s0 ^ s3;

    state[2] = state[2] ^ t;
    state[3] = rotl(state[3], 45);

    // Return as 53-bit float in [0, 1)
    return Number(result & BigInt('0x1fffffffffffff')) / 9007199254740992;
  };
}

/**
 * Creates an RNG that returns raw 32-bit integers
 */
export function createRNGInt32(seed?: number | string): () => number {
  const next = createRNG(seed);
  return () => Math.floor(next() * 0x100000000);
}

/**
 * Creates an RNG with a specific seed for reproducibility
 */
export function createSeededRNG(seed: number): () => number {
  return createRNG(seed);
}

/**
 * Gets the internal state of an RNG (for serialization)
 * Note: This requires access to the closure, so it's mainly for testing
 */
export function getRNGState(rng: () => number): RNGState | null {
  // Cannot access closure state directly in JS
  // This is a placeholder for interface consistency
  return null;
}

/**
 * Creates multiple independent RNGs from a master seed
 * Useful for parallel sampling
 */
export function createRNGStream(masterSeed: number, streamId: number): () => number {
  const master = createRNG(masterSeed);
  // Skip ahead by streamId * 2^64 steps (approximate)
  // For practical purposes, we hash the streamId into the seed
  const streamSeed = (master() * 0x100000000 + master() * 0x100000000) ^ streamId;
  return createRNG(streamSeed);
}

/**
 * Uniform random float in [0, 1)
 */
export function uniform(rng: () => number): number {
  return rng();
}

/**
 * Uniform random float in [min, max)
 */
export function uniformRange(rng: () => number, min: number, max: number): number {
  return min + rng() * (max - min);
}

/**
 * Uniform random integer in [min, max] inclusive
 */
export function uniformInt(rng: () => number, min: number, max: number): number {
  return min + Math.floor(rng() * (max - min + 1));
}

/**
 * Bernoulli trial with probability p
 */
export function bernoulli(rng: () => number, p: number): number {
  return rng() < p ? 1 : 0;
}

/**
 * Generates multiple random numbers at once (batch) - SIMD accelerated
 */
export function generateBatch(rng: () => number, n: number): Float64Array {
  return simdUniformBatch(n, rng);
}

/**
 * Generates multiple normal random numbers at once (batch) - SIMD accelerated
 */
export function generateNormalBatch(rng: () => number, n: number): Float64Array {
  return simdNormalBatch(n, rng);
}

/**
 * Generates multiple random integers at once
 */
export function generateIntBatch(rng: () => number, n: number, min: number, max: number): Int32Array {
  const result = new Int32Array(n);
  const range = max - min + 1;
  for (let i = 0; i < n; i++) {
    result[i] = min + Math.floor(rng() * range);
  }
  return result;
}

/**
 * Shuffles an array in-place using Fisher-Yates
 */
export function shuffle<T>(array: T[], rng: () => number): T[] {
  for (let i = array.length - 1; i > 0; i--) {
    const j = Math.floor(rng() * (i + 1));
    [array[i], array[j]] = [array[j], array[i]];
  }
  return array;
}

/**
 * Creates a seeded RNG for testing purposes
 * Uses a simpler LCG for predictable output
 */
export function createTestRNG(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state * 1664525 + 1013904223) >>> 0;
    return state / 0x100000000;
  };
}

/**
 * Box-Muller transform for normal distribution
 * Returns two independent standard normal variates
 */
export function boxMuller(rng: () => number): [number, number] {
  const u1 = rng();
  const u2 = rng();
  const r = Math.sqrt(-2 * Math.log(u1));
  const theta = 2 * Math.PI * u2;
  return [r * Math.cos(theta), r * Math.sin(theta)];
}

/**
 * Marsaglia polar method for normal distribution (faster, no trig)
 * Returns two independent standard normal variates
 */
export function marsagliaPolar(rng: () => number): [number, number] {
  let u1: number, u2: number, s: number;
  do {
    u1 = 2 * rng() - 1;
    u2 = 2 * rng() - 1;
    s = u1 * u1 + u2 * u2;
  } while (s >= 1 || s === 0);

  const factor = Math.sqrt(-2 * Math.log(s) / s);
  return [u1 * factor, u2 * factor];
}

export { createRNG as default };
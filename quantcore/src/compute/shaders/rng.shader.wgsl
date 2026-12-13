/**
 * Xoshiro256** Random Number Generator - WebGPU Compute Shader
 *
 * Port of the CPU Xoshiro256** implementation to WGSL.
 * Each workgroup maintains its own RNG state for parallel generation.
 *
 * Reference: "Xoshiro256** - A fast, high-quality PRNG" by Vigna, Blackman
 */

// Workgroup size - must match dispatch configuration
const WORKGROUP_SIZE = 256u;

// RNG state: 4 x u32 per workgroup (packed as 2 x u64)
struct RNGState {
  s0: u32,
  s1: u32,
  s2: u32,
  s3: u32,
}

// Uniform parameters for RNG kernel
struct RNGParams {
  n: u32,           // Number of random numbers to generate per workgroup
  seed: u32,        // Base seed
  stream_id: u32,   // Stream ID for independent sequences
  _padding: u32,    // Alignment padding
}

// Output buffer for random numbers
@group(0) @binding(0) var<uniform> params: RNGParams;
@group(0) @binding(1) var<storage, read_write> rng_states: array<RNGState>;
@group(0) @binding(2) var<storage, read_write> output: array<f32>;

// SplitMix64 for seed initialization (produces 64-bit output)
fn splitmix64(x: u64) -> u64 {
  var z = x + 0x9e3779b97f4a7c15u;
  z = (z ^ (z >> 30u)) * 0xbf58476d1ce4e5b9u;
  z = (z ^ (z >> 27u)) * 0x94d049bb133111ebu;
  return z ^ (z >> 31u);
}

// Rotate left for u64
fn rotl64(x: u64, k: u32) -> u64 {
  return (x << k) | (x >> (64u - k));
}

// Xoshiro256** next state - operates on 4 x u32 state
fn xoshiro256starstar(state: ptr<function, array<u32, 4>>) -> u64 {
  let s0 = state[0];
  let s1 = state[1];
  let s2 = state[2];
  let s3 = state[3];

  // result = rotl(s1 * 5, 7) * 9
  let result = rotl64(u64(s1) * 5u, 7u) * 9u;

  let t = u64(s1) << 17u;

  state[2] = s2 ^ s0;
  state[3] = s3 ^ s1;
  state[1] = s1 ^ s2;
  state[0] = s0 ^ s3;

  state[2] = state[2] ^ u32(t & 0xffffffffu);
  state[3] = u32(rotl64(u64(state[3]), 45u));

  return result;
}

// Initialize RNG state for a workgroup using splitmix64
fn init_rng_state(workgroup_id: u32, seed: u32, stream_id: u32) -> array<u32, 4> {
  // Hash the seed and stream_id to create unique state per workgroup
  let base = u64(seed) * 0x100000000u + u64(workgroup_id) * 0x1000000u + u64(stream_id);
  let h = splitmix64(base);

  var state: array<u32, 4>;
  state[0] = u32(h & 0xffffffffu);
  state[1] = u32((h >> 32u) & 0xffffffffu);
  state[2] = u32(splitmix64(h + 1u) & 0xffffffffu);
  state[3] = u32((splitmix64(h + 1u) >> 32u) & 0xffffffffu);

  return state;
}

// Generate n random numbers and store to output
fn generate_batch(state: ptr<function, array<u32, 4>>, base_idx: u32, n: u32) {
  for (var i: u32 = 0u; i < n; i++) {
    let result = xoshiro256starstar(state);
    // Convert to f32 in [0, 1) using 53-bit mantissa
    let mantissa = result & 0x1fffffffffffffu;
    output[base_idx + i] = f32(mantissa) / 9007199254740992.0;
  }
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn main(
  @builtin(workgroup_id) workgroup_id: vec3<u32>,
  @builtin(local_invocation_id) local_id: vec3<u32>
) {
  let global_workgroup_id = workgroup_id.x + workgroup_id.y * workgroup_id.z * 65535u;

  // Each workgroup initializes its own RNG state
  if (local_id.x == 0u) {
    let state = init_rng_state(global_workgroup_id, params.seed, params.stream_id);
    rng_states[global_workgroup_id] = RNGState(state[0], state[1], state[2], state[3]);
  }

  // Synchronize within workgroup
  workgroupBarrier();

  // Only first thread in workgroup generates (for now - can be parallelized further)
  if (local_id.x == 0u) {
    var state = array<u32, 4>(
      rng_states[global_workgroup_id].s0,
      rng_states[global_workgroup_id].s1,
      rng_states[global_workgroup_id].s2,
      rng_states[global_workgroup_id].s3
    );

    let base_idx = global_workgroup_id * params.n;
    generate_batch(&state, base_idx, params.n);

    // Save state back
    rng_states[global_workgroup_id] = RNGState(state[0], state[1], state[2], state[3]);
  }
}

// ============================================================================
// ADVANCED VERSION: Parallel RNG within workgroup using subgroups
// ============================================================================

// Subgroup size (typically 32)
const SUBGROUP_SIZE = 32u;

// Per-thread RNG state for parallel generation
struct ThreadRNGState {
  s0: u32,
  s1: u32,
  s2: u32,
  s3: u32,
}

@group(0) @binding(0) var<uniform> params_parallel: RNGParams;
@group(0) @binding(1) var<storage, read_write> thread_rng_states: array<ThreadRNGState>;
@group(0) @binding(2) var<storage, read_write> output_parallel: array<f32>;

// Initialize per-thread RNG state
fn init_thread_rng_state(global_thread_id: u32, seed: u32, stream_id: u32) -> ThreadRNGState {
  // Use splitmix64 to generate unique state per thread
  let base = u64(seed) * 0x100000000u + u64(global_thread_id) + u64(stream_id) * 0x10000000000u;
  let h = splitmix64(base);

  return ThreadRNGState(
    u32(h & 0xffffffffu),
    u32((h >> 32u) & 0xffffffffu),
    u32(splitmix64(h + 1u) & 0xffffffffu),
    u32((splitmix64(h + 1u) >> 32u) & 0xffffffffu)
  );
}

// Xoshiro256** for per-thread state
fn xoshiro256starstar_thread(state: ptr<function, ThreadRNGState>) -> u64 {
  let s0 = state.s0;
  let s1 = state.s1;
  let s2 = state.s2;
  let s3 = state.s3;

  let result = rotl64(u64(s1) * 5u, 7u) * 9u;

  let t = u64(s1) << 17u;

  state.s2 = s2 ^ s0;
  state.s3 = s3 ^ s1;
  state.s1 = s1 ^ s2;
  state.s0 = s0 ^ s3;

  state.s2 = state.s2 ^ u32(t & 0xffffffffu);
  state.s3 = u32(rotl64(u64(state.s3), 45u));

  return result;
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn main_parallel(
  @builtin(global_invocation_id) global_id: vec3<u32>,
  @builtin(num_workgroups) num_workgroups: vec3<u32>
) {
  let global_thread_id = global_id.x + global_id.y * num_workgroups.x * WORKGROUP_SIZE +
                         global_id.z * num_workgroups.x * num_workgroups.y * WORKGROUP_SIZE * WORKGROUP_SIZE;

  // Each thread initializes its own RNG state
  var state = init_thread_rng_state(global_thread_id, params_parallel.seed, params_parallel.stream_id);

  // Each thread generates params.n numbers
  let base_idx = global_thread_id * params_parallel.n;

  for (var i: u32 = 0u; i < params_parallel.n; i++) {
    let result = xoshiro256starstar_thread(&state);
    let mantissa = result & 0x1fffffffffffffu;
    output_parallel[base_idx + i] = f32(mantissa) / 9007199254740992.0;
  }

  // Save state back for potential reuse
  thread_rng_states[global_thread_id] = state;
}
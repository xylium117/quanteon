/**
 * Pure-WGSL Xoshiro128** Random Number Generator (zero u64 dependencies).
 * Compatible with standard WebGPU / Naga validation across all adapters.
 */

const WORKGROUP_SIZE: u32 = 256u;

struct RNGState {
  s0: u32,
  s1: u32,
  s2: u32,
  s3: u32,
}

struct RNGParams {
  n: u32,
  seed: u32,
  stream_id: u32,
  _padding: u32,
}

@group(0) @binding(0) var<uniform> params: RNGParams;
@group(0) @binding(1) var<storage, read_write> rng_states: array<RNGState>;
@group(0) @binding(2) var<storage, read_write> output: array<f32>;

fn rotl32(x: u32, k: u32) -> u32 {
  return (x << k) | (x >> (32u - k));
}

fn splitmix32(x: u32) -> u32 {
  var z: u32 = x + 0x9e3779b9u;
  z = (z ^ (z >> 16u)) * 0x85ebca6bu;
  z = (z ^ (z >> 13u)) * 0xc2b2ae35u;
  return z ^ (z >> 16u);
}

fn xoshiro128starstar(state: ptr<function, array<u32, 4>>) -> u32 {
  let s0 = (*state)[0];
  let s1 = (*state)[1];
  let s2 = (*state)[2];
  let s3 = (*state)[3];

  let result = rotl32(s1 * 5u, 7u) * 9u;
  let t = s1 << 9u;

  (*state)[2] = s2 ^ s0;
  (*state)[3] = s3 ^ s1;
  (*state)[1] = s1 ^ (*state)[2];
  (*state)[0] = s0 ^ (*state)[3];

  (*state)[2] = (*state)[2] ^ t;
  (*state)[3] = rotl32((*state)[3], 11u);

  return result;
}

fn init_rng_state(workgroup_id: u32, seed: u32, stream_id: u32) -> array<u32, 4> {
  let base = seed ^ (workgroup_id * 0x9e3779b9u) ^ (stream_id * 0x85ebca6bu);
  let s0 = splitmix32(base);
  let s1 = splitmix32(s0);
  let s2 = splitmix32(s1);
  let s3 = splitmix32(s2);
  return array<u32, 4>(s0, s1, s2, s3);
}

fn generate_batch(state: ptr<function, array<u32, 4>>, base_idx: u32, n: u32) {
  for (var i: u32 = 0u; i < n; i = i + 1u) {
    let r = xoshiro128starstar(state);
    output[base_idx + i] = f32(r >> 8u) * (1.0 / 16777216.0);
  }
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn main(
  @builtin(workgroup_id) workgroup_id: vec3<u32>,
  @builtin(local_invocation_id) local_id: vec3<u32>
) {
  let global_wg = workgroup_id.x + workgroup_id.y * 65535u;
  if (local_id.x == 0u) {
    let s = init_rng_state(global_wg, params.seed, params.stream_id);
    rng_states[global_wg] = RNGState(s[0], s[1], s[2], s[3]);
  }
  workgroupBarrier();
  if (local_id.x == 0u) {
    var s = array<u32, 4>(
      rng_states[global_wg].s0,
      rng_states[global_wg].s1,
      rng_states[global_wg].s2,
      rng_states[global_wg].s3
    );
    let base_idx = global_wg * params.n;
    generate_batch(&s, base_idx, params.n);
    rng_states[global_wg] = RNGState(s[0], s[1], s[2], s[3]);
  }
}

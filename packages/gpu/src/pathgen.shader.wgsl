/**
 * Path Generation Compute Shader (Pure WGSL, zero u64 dependencies).
 * Supports GBM (model_type = 0), Heston (1), and Rough Bergomi (2).
 */

const WORKGROUP_SIZE: u32 = 256u;

struct PathGenParams {
  n_paths: u32,
  n_steps: u32,
  dt: f32,
  sqrt_dt: f32,
  drift: f32,
  volatility: f32,
  initial_value: f32,
  model_type: u32,
  kappa: f32,
  theta: f32,
  xi: f32,
  rho: f32,
  v0: f32,
  hurst: f32,
  eta: f32,
  _padding: f32,
}

struct RNGState {
  s0: u32,
  s1: u32,
  s2: u32,
  s3: u32,
}

@group(0) @binding(0) var<uniform> params: PathGenParams;
@group(0) @binding(1) var<storage, read_write> rng_states: array<RNGState>;
@group(0) @binding(2) var<storage, read_write> paths: array<f32>;

fn rotl32(x: u32, k: u32) -> u32 {
  return (x << k) | (x >> (32u - k));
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

fn next_f32(state: ptr<function, array<u32, 4>>) -> f32 {
  let r = xoshiro128starstar(state);
  return max(f32(r >> 8u) * (1.0 / 16777216.0), 1e-7);
}

fn box_muller(state: ptr<function, array<u32, 4>>) -> vec2<f32> {
  let u1 = next_f32(state);
  let u2 = next_f32(state);
  let r = sqrt(-2.0 * log(u1));
  let theta = 6.28318530718 * u2;
  return vec2<f32>(r * cos(theta), r * sin(theta));
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
  let path_idx = global_id.x;
  if (path_idx >= params.n_paths) {
    return;
  }

  var state = array<u32, 4>(
    rng_states[path_idx].s0,
    rng_states[path_idx].s1,
    rng_states[path_idx].s2,
    rng_states[path_idx].s3
  );

  let stride = params.n_steps + 1u;
  let base = path_idx * stride;
  var s = params.initial_value;
  var v = max(params.v0, 1e-8);
  paths[base] = s;

  let rho_bar = sqrt(max(0.0, 1.0 - params.rho * params.rho));
  for (var i: u32 = 1u; i <= params.n_steps; i = i + 1u) {
    let z = box_muller(&state);
    if (params.model_type == 0u) {
      let drift_dt = (params.drift - 0.5 * params.volatility * params.volatility) * params.dt;
      let diff_dt = params.volatility * params.sqrt_dt * z.x;
      s = s * exp(drift_dt + diff_dt);
    } else if (params.model_type == 1u) {
      let v_pos = max(v, 0.0);
      let sqrt_v = sqrt(v_pos);
      let zv = z.x;
      let zs = params.rho * z.x + rho_bar * z.y;
      s = s * exp((params.drift - 0.5 * v_pos) * params.dt + sqrt_v * params.sqrt_dt * zs);
      v = max(v + params.kappa * (params.theta - v_pos) * params.dt + params.xi * sqrt_v * params.sqrt_dt * zv, 0.0);
    } else {
      let v_prev = max(v, 1e-8);
      let zs = params.rho * z.x + rho_bar * z.y;
      s = s * exp((params.drift - 0.5 * v_prev) * params.dt + sqrt(v_prev) * params.sqrt_dt * zs);
      let t_step = f32(i) * params.dt;
      v = clamp(params.v0 * exp(params.eta * params.sqrt_dt * z.x - 0.5 * params.eta * params.eta * t_step), 1e-8, 25.0);
    }
    paths[base + i] = s;
  }

  rng_states[path_idx] = RNGState(state[0], state[1], state[2], state[3]);
}

/**
 * Path Generation Kernels - WebGPU Compute Shaders
 *
 * Implements GPU-accelerated path generation for:
 * - Geometric Brownian Motion (GBM)
 * - Heston Stochastic Volatility Model
 * - Rough Bergomi Model
 */

// Workgroup size
const WORKGROUP_SIZE = 256u;

// ============================================================================
// UNIFORM PARAMETERS
// ============================================================================

struct PathGenParams {
  n_paths: u32,
  n_steps: u32,
  dt: f32,
  sqrt_dt: f32,
  drift: f32,
  volatility: f32,
  initial_value: f32,
  model_type: u32,  // 0=GBM, 1=Heston, 2=RoughBergomi
  // Heston params
  kappa: f32,
  theta: f32,
  xi: f32,
  rho: f32,
  v0: f32,
  // Rough Bergomi params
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

// ============================================================================
// BIND GROUP LAYOUT
// ============================================================================

@group(0) @binding(0) var<uniform> params: PathGenParams;
@group(0) @binding(1) var<storage, read_write> rng_states: array<RNGState>;
@group(0) @binding(2) var<storage, read_write> paths: array<f32>;  // [n_paths * (n_steps + 1)]

// ============================================================================
// RNG HELPERS
// ============================================================================

fn rotl64(x: u64, k: u32) -> u64 {
  return (x << k) | (x >> (64u - k));
}

fn xoshiro256starstar(state: ptr<function, array<u32, 4>>) -> u64 {
  let s0 = state[0];
  let s1 = state[1];
  let s2 = state[2];
  let s3 = state[3];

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

fn next_f32(state: ptr<function, array<u32, 4>>) -> f32 {
  let result = xoshiro256starstar(state);
  let mantissa = result & 0x1fffffffffffffu;
  return f32(mantissa) / 9007199254740992.0;
}

fn next_u32(state: ptr<function, array<u32, 4>>) -> u32 {
  return u32(xoshiro256starstar(state) & 0xffffffffu);
}

// Box-Muller transform for normal distribution
fn box_muller(state: ptr<function, array<u32, 4>>) -> vec2<f32> {
  let u1 = next_f32(state);
  let u2 = next_f32(state);
  let r = sqrt(-2.0 * log(u1));
  let theta = 2.0 * 3.14159265359 * u2;
  return vec2<f32>(r * cos(theta), r * sin(theta));
}

// Marsaglia polar method (faster, no trig)
fn marsaglia_polar(state: ptr<function, array<u32, 4>>) -> vec2<f32> {
  var u1: f32;
  var u2: f32;
  var s: f32;
  loop {
    u1 = 2.0 * next_f32(state) - 1.0;
    u2 = 2.0 * next_f32(state) - 1.0;
    s = u1 * u1 + u2 * u2;
    if (s < 1.0 && s > 0.0) { break; }
  }
  let factor = sqrt(-2.0 * log(s) / s);
  return vec2<f32>(u1 * factor, u2 * factor);
}

// ============================================================================
// GBM PATH GENERATION
// ============================================================================

fn generate_gbm_path(
  state: ptr<function, array<u32, 4>>,
  path_idx: u32,
  n_steps: u32,
  dt: f32,
  sqrt_dt: f32,
  drift: f32,
  volatility: f32,
  initial_value: f32
) {
  let stride = params.n_steps + 1u;
  let base_idx = path_idx * stride;

  // Initial value
  paths[base_idx] = initial_value;

  var S = initial_value;
  for (var step: u32 = 1u; step <= n_steps; step++) {
    let z = marsaglia_polar(state).x;
    S = S * exp((drift - 0.5 * volatility * volatility) * dt + volatility * sqrt_dt * z);
    paths[base_idx + step] = S;
  }
}

// ============================================================================
// HESTON PATH GENERATION (Euler-Maruyama with Full Truncation)
// ============================================================================

fn generate_heston_path(
  state: ptr<function, array<u32, 4>>,
  path_idx: u32,
  n_steps: u32,
  dt: f32,
  sqrt_dt: f32,
  drift: f32,
  volatility: f32,  // Not used directly, v0 is initial variance
  initial_value: f32,
  kappa: f32,
  theta: f32,
  xi: f32,
  rho: f32,
  v0: f32
) {
  let stride = params.n_steps + 1u;
  let base_idx = path_idx * stride;

  paths[base_idx] = initial_value;

  var S = initial_value;
  var v = v0;

  for (var step: u32 = 1u; step <= n_steps; step++) {
    // Generate two correlated normals
    let z1 = marsaglia_polar(state).x;
    let z2 = marsaglia_polar(state).x;
    let z_v = rho * z1 + sqrt(1.0 - rho * rho) * z2;

    // Full truncation scheme for variance
    v = max(v, 0.0);
    v = v + kappa * (theta - v) * dt + xi * sqrt(v) * sqrt_dt * z_v;
    v = max(v, 0.0);

    // Asset price
    S = S * exp((drift - 0.5 * v) * dt + sqrt(v) * sqrt_dt * z1);
    paths[base_idx + step] = S;
  }
}

// ============================================================================
// ROUGH BERGOMI PATH GENERATION (Hybrid Scheme)
// ============================================================================

fn generate_rough_bergomi_path(
  state: ptr<function, array<u32, 4>>,
  path_idx: u32,
  n_steps: u32,
  dt: f32,
  sqrt_dt: f32,
  drift: f32,
  initial_value: f32,
  hurst: f32,
  eta: f32
) {
  let stride = params.n_steps + 1u;
  let base_idx = path_idx * stride;

  paths[base_idx] = initial_value;

  var S = initial_value;
  var v = 1.0;  // Initial variance

  // Precompute kernel weights for rough volatility
  // Using hybrid scheme: exact for near, Euler for far
  var kernel_weights: array<f32, 100>;  // Max 100 steps history
  for (var i: u32 = 0u; i < min(n_steps, 100u); i++) {
    let t = f32(i + 1u) * dt;
    kernel_weights[i] = eta * t.pow(hurst - 0.5);
  }

  for (var step: u32 = 1u; step <= n_steps; step++) {
    let z = marsaglia_polar(state).x;

    // Compute rough volatility using kernel convolution
    // Simplified: using instantaneous variance with memory
    var vol_sum: f32 = 0.0;
    let max_hist = min(step, 100u);
    for (var h: u32 = 0u; h < max_hist; h++) {
      vol_sum += kernel_weights[h] * z;  // Simplified - would need proper kernel
    }

    v = exp(vol_sum - 0.5 * eta * eta * dt);  // Approximate
    S = S * exp((drift - 0.5 * v) * dt + sqrt(v) * sqrt_dt * z);
    paths[base_idx + step] = S;
  }
}

// ============================================================================
// MAIN COMPUTE SHADER
// ============================================================================

@compute @workgroup_size(WORKGROUP_SIZE)
fn main(
  @builtin(global_invocation_id) global_id: vec3<u32>,
  @builtin(num_workgroups) num_workgroups: vec3<u32>
) {
  let global_thread_id = global_id.x + global_id.y * num_workgroups.x * WORKGROUP_SIZE +
                         global_id.z * num_workgroups.x * num_workgroups.y * WORKGROUP_SIZE * WORKGROUP_SIZE;

  if (global_thread_id >= params.n_paths) {
    return;
  }

  // Load RNG state for this thread
  var state = array<u32, 4>(
    rng_states[global_thread_id].s0,
    rng_states[global_thread_id].s1,
    rng_states[global_thread_id].s2,
    rng_states[global_thread_id].s3
  );

  // Dispatch based on model type
  switch (params.model_type) {
    case 0u: {  // GBM
      generate_gbm_path(
        &state,
        global_thread_id,
        params.n_steps,
        params.dt,
        params.sqrt_dt,
        params.drift,
        params.volatility,
        params.initial_value
      );
    }
    case 1u: {  // Heston
      generate_heston_path(
        &state,
        global_thread_id,
        params.n_steps,
        params.dt,
        params.sqrt_dt,
        params.drift,
        params.volatility,
        params.initial_value,
        params.kappa,
        params.theta,
        params.xi,
        params.rho,
        params.v0
      );
    }
    case 2u: {  // Rough Bergomi
      generate_rough_bergomi_path(
        &state,
        global_thread_id,
        params.n_steps,
        params.dt,
        params.sqrt_dt,
        params.drift,
        params.initial_value,
        params.hurst,
        params.eta
      );
    }
    default: {
      // Fallback to GBM
      generate_gbm_path(
        &state,
        global_thread_id,
        params.n_steps,
        params.dt,
        params.sqrt_dt,
        params.drift,
        params.volatility,
        params.initial_value
      );
    }
  }

  // Save RNG state back
  rng_states[global_thread_id] = RNGState(state[0], state[1], state[2], state[3]);
}

// ============================================================================
// TERMINAL VALUE ONLY KERNEL (for European options)
// ============================================================================

@group(0) @binding(0) var<uniform> terminal_params: PathGenParams;
@group(0) @binding(1) var<storage, read_write> terminal_rng_states: array<RNGState>;
@group(0) @binding(2) var<storage, read_write> terminal_values: array<f32>;  // [n_paths]

@compute @workgroup_size(WORKGROUP_SIZE)
fn main_terminal(
  @builtin(global_invocation_id) global_id: vec3<u32>,
  @builtin(num_workgroups) num_workgroups: vec3<u32>
) {
  let global_thread_id = global_id.x + global_id.y * num_workgroups.x * WORKGROUP_SIZE +
                         global_id.z * num_workgroups.x * num_workgroups.y * WORKGROUP_SIZE * WORKGROUP_SIZE;

  if (global_thread_id >= terminal_params.n_paths) {
    return;
  }

  var state = array<u32, 4>(
    terminal_rng_states[global_thread_id].s0,
    terminal_rng_states[global_thread_id].s1,
    terminal_rng_states[global_thread_id].s2,
    terminal_rng_states[global_thread_id].s3
  );

  var S = terminal_params.initial_value;
  let dt = terminal_params.dt;
  let sqrt_dt = terminal_params.sqrt_dt;
  let drift = terminal_params.drift;
  let vol = terminal_params.volatility;

  for (var step: u32 = 0u; step < terminal_params.n_steps; step++) {
    let z = marsaglia_polar(&state).x;
    S = S * exp((drift - 0.5 * vol * vol) * dt + vol * sqrt_dt * z);
  }

  terminal_values[global_thread_id] = S;

  terminal_rng_states[global_thread_id] = RNGState(state[0], state[1], state[2], state[3]);
}
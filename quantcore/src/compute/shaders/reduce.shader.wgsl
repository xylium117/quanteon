/**
 * Parallel Reduction Kernels - WebGPU Compute Shaders
 *
 * Implements efficient parallel reduction for Monte Carlo statistics:
 * - Welford's online algorithm for mean/variance
 * - Min/Max reduction
 * - Sum/Count reduction
 * - Histogram computation
 */

const WORKGROUP_SIZE = 256u;
const SUBGROUP_SIZE = 32u;

// ============================================================================
// UNIFORM PARAMETERS
// ============================================================================

struct ReduceParams {
  n: u32,           // Number of elements
  _padding: vec3<u32>,
}

// ============================================================================
// SHARED MEMORY FOR WARP-LEVEL REDUCTION
// ============================================================================

// Welford state for parallel variance computation
struct WelfordState {
  count: f32,
  mean: f32,
  m2: f32,      // Sum of squared differences
  min_val: f32,
  max_val: f32,
}

// ============================================================================
// BIND GROUPS
// ============================================================================

// Input data buffer
@group(0) @binding(0) var<storage, read> input: array<f32>;
@group(0) @binding(1) var<uniform> params: ReduceParams;
// Output: single WelfordState per workgroup
@group(0) @binding(2) var<storage, read_write> partial_results: array<WelfordState>;

// ============================================================================
// SUBGROUP REDUCTION HELPERS
// ============================================================================

// Subgroup shuffle for reduction
fn subgroup_reduce_add(val: f32) -> f32 {
  var result = val;
  for (var offset: u32 = 16u; offset > 0u; offset >>= 1u) {
    result += subgroupShuffleDown(result, offset);
  }
  return result;
}

fn subgroup_reduce_min(val: f32) -> f32 {
  var result = val;
  for (var offset: u32 = 16u; offset > 0u; offset >>= 1u) {
    result = min(result, subgroupShuffleDown(result, offset));
  }
  return result;
}

fn subgroup_reduce_max(val: f32) -> f32 {
  var result = val;
  for (var offset: u32 = 16u; offset > 0u; offset >>= 1u) {
    result = max(result, subgroupShuffleDown(result, offset));
  }
  return result;
}

// ============================================================================
// WELFORD COMBINE (for merging partial results)
// ============================================================================

fn welford_combine(a: WelfordState, b: WelfordState) -> WelfordState {
  if (a.count == 0.0) { return b; }
  if (b.count == 0.0) { return a; }

  let delta = b.mean - a.mean;
  let total_count = a.count + b.count;
  let new_mean = a.mean + delta * (b.count / total_count);
  let new_m2 = a.m2 + b.m2 + delta * delta * (a.count * b.count / total_count);

  return WelfordState(
    total_count,
    new_mean,
    new_m2,
    min(a.min_val, b.min_val),
    max(a.max_val, b.max_val)
  );
}

// ============================================================================
// FIRST PASS: WORKGROUP-LEVEL REDUCTION
// ============================================================================

@compute @workgroup_size(WORKGROUP_SIZE)
fn main_reduce_welford(
  @builtin(global_invocation_id) global_id: vec3<u32>,
  @builtin(local_invocation_id) local_id: vec3<u32>,
  @builtin(workgroup_id) workgroup_id: vec3<u32>,
  @builtin(num_workgroups) num_workgroups: vec3<u32>
) {
  let global_idx = global_id.x + global_id.y * num_workgroups.x * WORKGROUP_SIZE +
                   global_id.z * num_workgroups.x * num_workgroups.y * WORKGROUP_SIZE * WORKGROUP_SIZE;

  let workgroup_idx = workgroup_id.x + workgroup_id.y * num_workgroups.x +
                      workgroup_id.z * num_workgroups.x * num_workgroups.y;

  // Thread-local Welford state
  var local_state = WelfordState(0.0, 0.0, 0.0, 3.4028235e38, -3.4028235e38);  // max/min f32

  // Strided loop for each thread
  var idx = global_idx;
  while (idx < params.n) {
    let x = input[idx];
    let count = local_state.count + 1.0;
    let delta = x - local_state.mean;
    let new_mean = local_state.mean + delta / count;
    let new_m2 = local_state.m2 + delta * (x - new_mean);

    local_state = WelfordState(
      count,
      new_mean,
      new_m2,
      min(local_state.min_val, x),
      max(local_state.max_val, x)
    );

    idx += WORKGROUP_SIZE * num_workgroups.x * num_workgroups.y * num_workgroups.z;
  }

  // Subgroup reduction
  var sub_state = local_state;
  sub_state.mean = subgroup_reduce_add(local_state.mean * local_state.count) / subgroup_reduce_add(local_state.count);
  sub_state.count = subgroup_reduce_add(local_state.count);
  // M2 requires special handling - use shuffle to combine
  // For simplicity, do full workgroup reduction in shared memory

  // Shared memory for workgroup reduction
  var<workgroup> shared_states: array<WelfordState, WORKGROUP_SIZE>;
  shared_states[local_id.x] = local_state;
  workgroupBarrier();

  // Tree reduction in shared memory
  for (var stride: u32 = WORKGROUP_SIZE / 2u; stride > 0u; stride >>= 1u) {
    if (local_id.x < stride) {
      shared_states[local_id.x] = welford_combine(shared_states[local_id.x], shared_states[local_id.x + stride]);
    }
    workgroupBarrier();
  }

  // First thread writes partial result
  if (local_id.x == 0u) {
    partial_results[workgroup_idx] = shared_states[0];
  }
}

// ============================================================================
// SECOND PASS: FINAL REDUCTION (single workgroup)
// ============================================================================

@group(0) @binding(0) var<storage, read> partial_input: array<WelfordState>;
@group(0) @binding(1) var<uniform> final_params: ReduceParams;
@group(0) @binding(2) var<storage, read_write> final_result: WelfordState;

@compute @workgroup_size(WORKGROUP_SIZE)
fn main_final_reduce(
  @builtin(local_invocation_id) local_id: vec3<u32>
) {
  var state = WelfordState(0.0, 0.0, 0.0, 3.4028235e38, -3.4028235e38);

  // Each thread reduces a portion of partial results
  var idx = local_id.x;
  while (idx < final_params.n) {
    state = welford_combine(state, partial_input[idx]);
    idx += WORKGROUP_SIZE;
  }

  // Shared memory reduction
  var<workgroup> shared_states: array<WelfordState, WORKGROUP_SIZE>;
  shared_states[local_id.x] = state;
  workgroupBarrier();

  for (var stride: u32 = WORKGROUP_SIZE / 2u; stride > 0u; stride >>= 1u) {
    if (local_id.x < stride) {
      shared_states[local_id.x] = welford_combine(shared_states[local_id.x], shared_states[local_id.x + stride]);
    }
    workgroupBarrier();
  }

  if (local_id.x == 0u) {
    final_result = shared_states[0];
  }
}

// ============================================================================
// MIN/MAX ONLY REDUCTION (faster for extreme values)
// ============================================================================

@group(0) @binding(0) var<storage, read> minmax_input: array<f32>;
@group(0) @binding(1) var<uniform> minmax_params: ReduceParams;
@group(0) @binding(2) var<storage, read_write> minmax_partial: array<vec2<f32>>;  // [min, max]

@compute @workgroup_size(WORKGROUP_SIZE)
fn main_minmax(
  @builtin(global_invocation_id) global_id: vec3<u32>,
  @builtin(local_invocation_id) local_id: vec3<u32>,
  @builtin(workgroup_id) workgroup_id: vec3<u32>,
  @builtin(num_workgroups) num_workgroups: vec3<u32>
) {
  let global_idx = global_id.x + global_id.y * num_workgroups.x * WORKGROUP_SIZE +
                   global_id.z * num_workgroups.x * num_workgroups.y * WORKGROUP_SIZE * WORKGROUP_SIZE;

  let workgroup_idx = workgroup_id.x + workgroup_id.y * num_workgroups.x +
                      workgroup_id.z * num_workgroups.x * num_workgroups.y;

  var local_min = 3.4028235e38;
  var local_max = -3.4028235e38;

  var idx = global_idx;
  while (idx < minmax_params.n) {
    let x = minmax_input[idx];
    local_min = min(local_min, x);
    local_max = max(local_max, x);
    idx += WORKGROUP_SIZE * num_workgroups.x * num_workgroups.y * num_workgroups.z;
  }

  // Subgroup reduction
  local_min = subgroup_reduce_min(local_min);
  local_max = subgroup_reduce_max(local_max);

  // Shared memory for workgroup result
  var<workgroup> shared_min: array<f32, WORKGROUP_SIZE>;
  var<workgroup> shared_max: array<f32, WORKGROUP_SIZE>;

  if (local_id.x % SUBGROUP_SIZE == 0u) {
    shared_min[local_id.x / SUBGROUP_SIZE] = local_min;
    shared_max[local_id.x / SUBGROUP_SIZE] = local_max;
  }
  workgroupBarrier();

  if (local_id.x < WORKGROUP_SIZE / SUBGROUP_SIZE) {
    local_min = shared_min[local_id.x];
    local_max = shared_max[local_id.x];
  } else {
    local_min = 3.4028235e38;
    local_max = -3.4028235e38;
  }

  // Final workgroup reduction
  for (var stride: u32 = WORKGROUP_SIZE / SUBGROUP_SIZE / 2u; stride > 0u; stride >>= 1u) {
    if (local_id.x < stride) {
      shared_min[local_id.x] = min(shared_min[local_id.x], shared_min[local_id.x + stride]);
      shared_max[local_id.x] = max(shared_max[local_id.x], shared_max[local_id.x + stride]);
    }
    workgroupBarrier();
  }

  if (local_id.x == 0u) {
    minmax_partial[workgroup_idx] = vec2<f32>(shared_min[0], shared_max[0]);
  }
}

// ============================================================================
// SUM/COUNT REDUCTION (simple)
// ============================================================================

@group(0) @binding(0) var<storage, read> sum_input: array<f32>;
@group(0) @binding(1) var<uniform> sum_params: ReduceParams;
@group(0) @binding(2) var<storage, read_write> sum_partial: array<vec2<f32>>;  // [sum, count]

@compute @workgroup_size(WORKGROUP_SIZE)
fn main_sum(
  @builtin(global_invocation_id) global_id: vec3<u32>,
  @builtin(local_invocation_id) local_id: vec3<u32>,
  @builtin(workgroup_id) workgroup_id: vec3<u32>,
  @builtin(num_workgroups) num_workgroups: vec3<u32>
) {
  let global_idx = global_id.x + global_id.y * num_workgroups.x * WORKGROUP_SIZE +
                   global_id.z * num_workgroups.x * num_workgroups.y * WORKGROUP_SIZE * WORKGROUP_SIZE;

  let workgroup_idx = workgroup_id.x + workgroup_id.y * num_workgroups.x +
                      workgroup_id.z * num_workgroups.x * num_workgroups.y;

  var local_sum = 0.0;
  var local_count = 0.0;

  var idx = global_idx;
  while (idx < sum_params.n) {
    local_sum += sum_input[idx];
    local_count += 1.0;
    idx += WORKGROUP_SIZE * num_workgroups.x * num_workgroups.y * num_workgroups.z;
  }

  // Subgroup reduction
  local_sum = subgroup_reduce_add(local_sum);
  local_count = subgroup_reduce_add(local_count);

  // Shared memory
  var<workgroup> shared_sum: array<f32, WORKGROUP_SIZE>;
  var<workgroup> shared_count: array<f32, WORKGROUP_SIZE>;

  if (local_id.x % SUBGROUP_SIZE == 0u) {
    shared_sum[local_id.x / SUBGROUP_SIZE] = local_sum;
    shared_count[local_id.x / SUBGROUP_SIZE] = local_count;
  }
  workgroupBarrier();

  if (local_id.x < WORKGROUP_SIZE / SUBGROUP_SIZE) {
    local_sum = shared_sum[local_id.x];
    local_count = shared_count[local_id.x];
  } else {
    local_sum = 0.0;
    local_count = 0.0;
  }

  for (var stride: u32 = WORKGROUP_SIZE / SUBGROUP_SIZE / 2u; stride > 0u; stride >>= 1u) {
    if (local_id.x < stride) {
      shared_sum[local_id.x] += shared_sum[local_id.x + stride];
      shared_count[local_id.x] += shared_count[local_id.x + stride];
    }
    workgroupBarrier();
  }

  if (local_id.x == 0u) {
    sum_partial[workgroup_idx] = vec2<f32>(shared_sum[0], shared_count[0]);
  }
}

// ============================================================================
// HISTOGRAM COMPUTATION
// ============================================================================

struct HistogramParams {
  n: u32,
  n_bins: u32,
  min_val: f32,
  max_val: f32,
  _padding: u32,
}

@group(0) @binding(0) var<storage, read> hist_input: array<f32>;
@group(0) @binding(1) var<uniform> hist_params: HistogramParams;
@group(0) @binding(2) var<storage, read_write> hist_output: array<u32>;  // [n_bins]

@compute @workgroup_size(WORKGROUP_SIZE)
fn main_histogram(
  @builtin(global_invocation_id) global_id: vec3<u32>,
  @builtin(local_invocation_id) local_id: vec3<u32>,
  @builtin(workgroup_id) workgroup_id: vec3<u32>,
  @builtin(num_workgroups) num_workgroups: vec3<u32>
) {
  let global_idx = global_id.x + global_id.y * num_workgroups.x * WORKGROUP_SIZE +
                   global_id.z * num_workgroups.x * num_workgroups.y * WORKGROUP_SIZE * WORKGROUP_SIZE;

  // Shared memory for local histogram
  var<workgroup> local_hist: array<u32, 256>;  // Max 256 bins per workgroup

  // Initialize local histogram
  if (local_id.x < hist_params.n_bins) {
    local_hist[local_id.x] = 0u;
  }
  workgroupBarrier();

  var idx = global_idx;
  while (idx < hist_params.n) {
    let x = hist_input[idx];
    if (x >= hist_params.min_val && x <= hist_params.max_val) {
      let bin_width = (hist_params.max_val - hist_params.min_val) / f32(hist_params.n_bins);
      let bin = u32((x - hist_params.min_val) / bin_width);
      let clamped_bin = min(bin, hist_params.n_bins - 1u);
      atomicAdd(&local_hist[clamped_bin], 1u);
    }
    idx += WORKGROUP_SIZE * num_workgroups.x * num_workgroups.y * num_workgroups.z;
  }
  workgroupBarrier();

  // Atomic add to global histogram
  if (local_id.x < hist_params.n_bins) {
    atomicAdd(&hist_output[local_id.x], local_hist[local_id.x]);
  }
}
/**
 * Parallel Welford Reduction Kernel (Pure WGSL using workgroup shared memory).
 * Zero subgroup extension dependency; compiles on all WebGPU adapters.
 */

const WORKGROUP_SIZE: u32 = 256u;

struct ReduceParams {
  n: u32,
  _pad0: u32,
  _pad1: u32,
  _pad2: u32,
}

struct WelfordState {
  count: f32,
  mean: f32,
  m2: f32,
  min_val: f32,
  max_val: f32,
}

@group(0) @binding(0) var<storage, read> input: array<f32>;
@group(0) @binding(1) var<uniform> params: ReduceParams;
@group(0) @binding(2) var<storage, read_write> partial_results: array<WelfordState>;

var<workgroup> shared_states: array<WelfordState, WORKGROUP_SIZE>;

fn welford_combine(a: WelfordState, b: WelfordState) -> WelfordState {
  if (a.count == 0.0) { return b; }
  if (b.count == 0.0) { return a; }
  let delta = b.mean - a.mean;
  let total = a.count + b.count;
  let new_mean = a.mean + delta * (b.count / total);
  let new_m2 = a.m2 + b.m2 + delta * delta * (a.count * b.count / total);
  return WelfordState(
    total,
    new_mean,
    new_m2,
    min(a.min_val, b.min_val),
    max(a.max_val, b.max_val)
  );
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn main_reduce_welford(
  @builtin(global_invocation_id) global_id: vec3<u32>,
  @builtin(local_invocation_id) local_id: vec3<u32>,
  @builtin(workgroup_id) workgroup_id: vec3<u32>,
  @builtin(num_workgroups) num_workgroups: vec3<u32>
) {
  let stride = num_workgroups.x * WORKGROUP_SIZE;
  var local_state = WelfordState(0.0, 0.0, 0.0, 3.4028235e38, -3.4028235e38);

  var idx = global_id.x;
  while (idx < params.n) {
    let x = input[idx];
    let n1 = local_state.count + 1.0;
    let delta = x - local_state.mean;
    let new_mean = local_state.mean + delta / n1;
    let delta2 = x - new_mean;
    local_state = WelfordState(
      n1,
      new_mean,
      local_state.m2 + delta * delta2,
      min(local_state.min_val, x),
      max(local_state.max_val, x)
    );
    idx = idx + stride;
  }

  shared_states[local_id.x] = local_state;
  workgroupBarrier();

  var offset: u32 = WORKGROUP_SIZE / 2u;
  while (offset > 0u) {
    if (local_id.x < offset) {
      shared_states[local_id.x] = welford_combine(
        shared_states[local_id.x],
        shared_states[local_id.x + offset]
      );
    }
    workgroupBarrier();
    offset = offset >> 1u;
  }

  if (local_id.x == 0u) {
    partial_results[workgroup_id.x] = shared_states[0];
  }
}

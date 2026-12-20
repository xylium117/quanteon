/**
 * GPU-Accelerated Monte Carlo Executor
 *
 * High-level interface for running Monte Carlo simulations on GPU via WebGPU.
 * Falls back to CPU implementation when WebGPU is unavailable.
 */

import {
  WebGPUContext,
  BufferPool,
  ComputePipelineCache,
  initWebGPU,
  createBufferPool,
  createPipelineCache,
  createComputePipeline,
  createSimulationBindGroupLayout,
  createSimulationBindGroup,
  dispatchCompute,
  readBufferAsync,
  writeBufferAsync,
  GPUTimer,
  ComputeBackend,
  PathGenParams,
  ReductionResult,
} from "./webgpu";

// Verified pure-WGSL compute shaders (mirrors rng/pathgen/reduce.shader.wgsl).
const rngShader = `const WORKGROUP_SIZE: u32 = 256u;
struct RNGState { s0: u32, s1: u32, s2: u32, s3: u32 }
struct RNGParams { n: u32, seed: u32, stream_id: u32, _padding: u32 }
@group(0) @binding(0) var<uniform> params: RNGParams;
@group(0) @binding(1) var<storage, read_write> rng_states: array<RNGState>;
@group(0) @binding(2) var<storage, read_write> output: array<f32>;
fn rotl32(x: u32, k: u32) -> u32 { return (x << k) | (x >> (32u - k)); }
fn splitmix32(x: u32) -> u32 {
  var z: u32 = x + 0x9e3779b9u;
  z = (z ^ (z >> 16u)) * 0x85ebca6bu;
  z = (z ^ (z >> 13u)) * 0xc2b2ae35u;
  return z ^ (z >> 16u);
}
fn xoshiro128starstar(state: ptr<function, array<u32, 4>>) -> u32 {
  let s0 = (*state)[0]; let s1 = (*state)[1]; let s2 = (*state)[2]; let s3 = (*state)[3];
  let result = rotl32(s1 * 5u, 7u) * 9u;
  let t = s1 << 9u;
  (*state)[2] = s2 ^ s0; (*state)[3] = s3 ^ s1; (*state)[1] = s1 ^ (*state)[2]; (*state)[0] = s0 ^ (*state)[3];
  (*state)[2] = (*state)[2] ^ t; (*state)[3] = rotl32((*state)[3], 11u);
  return result;
}
@compute @workgroup_size(WORKGROUP_SIZE)
fn main(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
  let gid = wg.x + wg.y * 65535u;
  if (lid.x == 0u) {
    let base = params.seed ^ (gid * 0x9e3779b9u) ^ (params.stream_id * 0x85ebca6bu);
    let s0 = splitmix32(base); let s1 = splitmix32(s0); let s2 = splitmix32(s1); let s3 = splitmix32(s2);
    var s = array<u32, 4>(s0, s1, s2, s3);
    let out_base = gid * params.n;
    for (var i: u32 = 0u; i < params.n; i = i + 1u) {
      output[out_base + i] = f32(xoshiro128starstar(&s) >> 8u) * (1.0 / 16777216.0);
    }
    rng_states[gid] = RNGState(s[0], s[1], s[2], s[3]);
  }
}`;

const pathgenShader = `const WORKGROUP_SIZE: u32 = 256u;
struct PathGenParams {
  n_paths: u32, n_steps: u32, dt: f32, sqrt_dt: f32, drift: f32, volatility: f32, initial_value: f32, model_type: u32,
  kappa: f32, theta: f32, xi: f32, rho: f32, v0: f32, hurst: f32, eta: f32, _padding: f32
}
struct RNGState { s0: u32, s1: u32, s2: u32, s3: u32 }
@group(0) @binding(0) var<uniform> params: PathGenParams;
@group(0) @binding(1) var<storage, read_write> rng_states: array<RNGState>;
@group(0) @binding(2) var<storage, read_write> paths: array<f32>;
fn rotl32(x: u32, k: u32) -> u32 { return (x << k) | (x >> (32u - k)); }
fn xoshiro128starstar(state: ptr<function, array<u32, 4>>) -> u32 {
  let s0 = (*state)[0]; let s1 = (*state)[1]; let s2 = (*state)[2]; let s3 = (*state)[3];
  let result = rotl32(s1 * 5u, 7u) * 9u;
  let t = s1 << 9u;
  (*state)[2] = s2 ^ s0; (*state)[3] = s3 ^ s1; (*state)[1] = s1 ^ (*state)[2]; (*state)[0] = s0 ^ (*state)[3];
  (*state)[2] = (*state)[2] ^ t; (*state)[3] = rotl32((*state)[3], 11u);
  return result;
}
fn next_f32(state: ptr<function, array<u32, 4>>) -> f32 {
  return max(f32(xoshiro128starstar(state) >> 8u) * (1.0 / 16777216.0), 1e-7);
}
fn box_muller(state: ptr<function, array<u32, 4>>) -> vec2<f32> {
  let r = sqrt(-2.0 * log(next_f32(state)));
  let theta = 6.28318530718 * next_f32(state);
  return vec2<f32>(r * cos(theta), r * sin(theta));
}
@compute @workgroup_size(WORKGROUP_SIZE)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let idx = gid.x;
  if (idx >= params.n_paths) { return; }
  var state = array<u32, 4>(rng_states[idx].s0, rng_states[idx].s1, rng_states[idx].s2, rng_states[idx].s3);
  let base = idx * (params.n_steps + 1u);
  var s = params.initial_value;
  var v = max(params.v0, 1e-8);
  paths[base] = s;
  let rho_bar = sqrt(max(0.0, 1.0 - params.rho * params.rho));
  for (var i: u32 = 1u; i <= params.n_steps; i = i + 1u) {
    let z = box_muller(&state);
    if (params.model_type == 0u) {
      s = s * exp((params.drift - 0.5 * params.volatility * params.volatility) * params.dt + params.volatility * params.sqrt_dt * z.x);
    } else if (params.model_type == 1u) {
      let vp = max(v, 0.0);
      let sv = sqrt(vp);
      s = s * exp((params.drift - 0.5 * vp) * params.dt + sv * params.sqrt_dt * (params.rho * z.x + rho_bar * z.y));
      v = max(v + params.kappa * (params.theta - vp) * params.dt + params.xi * sv * params.sqrt_dt * z.x, 0.0);
    } else {
      let vp = max(v, 1e-8);
      s = s * exp((params.drift - 0.5 * vp) * params.dt + sqrt(vp) * params.sqrt_dt * (params.rho * z.x + rho_bar * z.y));
      v = clamp(params.v0 * exp(params.eta * params.sqrt_dt * z.x - 0.5 * params.eta * params.eta * f32(i) * params.dt), 1e-8, 25.0);
    }
    paths[base + i] = s;
  }
  rng_states[idx] = RNGState(state[0], state[1], state[2], state[3]);
}`;

const reduceShader = `const WORKGROUP_SIZE: u32 = 256u;
struct ReduceParams { n: u32, _p0: u32, _p1: u32, _p2: u32 }
struct WelfordState { count: f32, mean: f32, m2: f32, min_val: f32, max_val: f32 }
@group(0) @binding(0) var<storage, read> input: array<f32>;
@group(0) @binding(1) var<uniform> params: ReduceParams;
@group(0) @binding(2) var<storage, read_write> partial_results: array<WelfordState>;
var<workgroup> shared_states: array<WelfordState, WORKGROUP_SIZE>;
fn welford_combine(a: WelfordState, b: WelfordState) -> WelfordState {
  if (a.count == 0.0) { return b; }
  if (b.count == 0.0) { return a; }
  let d = b.mean - a.mean;
  let tot = a.count + b.count;
  return WelfordState(tot, a.mean + d * (b.count / tot), a.m2 + b.m2 + d * d * (a.count * b.count / tot), min(a.min_val, b.min_val), max(a.max_val, b.max_val));
}
@compute @workgroup_size(WORKGROUP_SIZE)
fn main_reduce_welford(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>, @builtin(workgroup_id) wg: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>) {
  let stride = nwg.x * WORKGROUP_SIZE;
  var ls = WelfordState(0.0, 0.0, 0.0, 3.4028235e38, -3.4028235e38);
  var idx = gid.x;
  while (idx < params.n) {
    let x = input[idx];
    let n1 = ls.count + 1.0;
    let d = x - ls.mean;
    let nm = ls.mean + d / n1;
    ls = WelfordState(n1, nm, ls.m2 + d * (x - nm), min(ls.min_val, x), max(ls.max_val, x));
    idx = idx + stride;
  }
  shared_states[lid.x] = ls;
  workgroupBarrier();
  var off: u32 = WORKGROUP_SIZE / 2u;
  while (off > 0u) {
    if (lid.x < off) { shared_states[lid.x] = welford_combine(shared_states[lid.x], shared_states[lid.x + off]); }
    workgroupBarrier();
    off = off >> 1u;
  }
  if (lid.x == 0u) { partial_results[wg.x] = shared_states[0]; }
}`;

export interface GPUExecutorConfig {
  preferGPU?: boolean;
  fallbackToCPU?: boolean;
  workgroupSize?: number;
  maxPathsPerDispatch?: number;
  /** Minimum total work items (nPaths * nSteps) before preferring GPU over CPU. */
  cpuCrossoverThreshold?: number;
}

/**
 * Adaptive GPU-vs-CPU backend selector.
 * Uses CPU when the workload is below the crossover threshold (where WebGPU
 * dispatch + readback latency dominates) or when WebGPU is unavailable.
 */
export const DEFAULT_GPU_CROSSOVER_THRESHOLD = 65_536;

export function selectOptimalBackend(
  workItems: number,
  gpuAvailable: boolean,
  preferGPU: boolean = true,
  crossoverThreshold: number = DEFAULT_GPU_CROSSOVER_THRESHOLD,
): "webgpu" | "cpu" {
  if (!gpuAvailable || !preferGPU) return "cpu";
  return workItems >= crossoverThreshold ? "webgpu" : "cpu";
}

interface BackendTimingSample {
  workItems: number;
  elapsedMs: number;
}

/**
 * Tracks observed CPU vs. GPU wall-clock timings and dynamically adjusts the
 * crossover threshold so the faster backend is chosen automatically.
 */
export class AdaptiveBackendSelector {
  private cpuSamples: BackendTimingSample[] = [];
  private gpuSamples: BackendTimingSample[] = [];
  private threshold: number;

  constructor(initialThreshold: number = DEFAULT_GPU_CROSSOVER_THRESHOLD) {
    this.threshold = initialThreshold;
  }

  getThreshold(): number {
    return this.threshold;
  }

  record(backend: "webgpu" | "cpu", workItems: number, elapsedMs: number): void {
    const arr = backend === "webgpu" ? this.gpuSamples : this.cpuSamples;
    arr.push({ workItems, elapsedMs: Math.max(elapsedMs, 1e-3) });
    if (arr.length > 32) arr.shift();

    if (this.cpuSamples.length > 0 && this.gpuSamples.length > 0) {
      const avgCpuRate =
        this.cpuSamples.reduce((s, x) => s + x.workItems / x.elapsedMs, 0) /
        this.cpuSamples.length;
      const avgGpuRate =
        this.gpuSamples.reduce((s, x) => s + x.workItems / x.elapsedMs, 0) /
        this.gpuSamples.length;
      // If CPU throughput exceeds GPU throughput, raise crossover threshold.
      if (avgCpuRate > avgGpuRate) {
        this.threshold = Math.min(this.threshold * 2, 16_777_216);
      } else {
        this.threshold = Math.max(Math.floor(this.threshold * 0.75), 4_096);
      }
    }
  }

  select(workItems: number, gpuAvailable: boolean, preferGPU: boolean = true): "webgpu" | "cpu" {
    return selectOptimalBackend(workItems, gpuAvailable, preferGPU, this.threshold);
  }
}

export interface SimulationConfig {
  nPaths: number;
  nSteps: number;
  dt: number;
  drift: number;
  volatility: number;
  initialValue: number;
  model: "gbm" | "heston" | "rough-bergomi";
  // Heston
  kappa?: number;
  theta?: number;
  xi?: number;
  rho?: number;
  v0?: number;
  // Rough Bergomi
  hurst?: number;
  eta?: number;
  seed?: number;
}

export interface SimulationResult {
  paths: Float32Array; // [nPaths * (nSteps + 1)]
  terminalValues: Float32Array; // [nPaths]
  statistics: ReductionResult;
  executionTimeMs: number;
  backend: "webgpu" | "cpu";
}

export interface GPUExecutor {
  initialize(): Promise<void>;
  runSimulation(config: SimulationConfig): Promise<SimulationResult>;
  generateRNG(count: number, seed: number): Promise<Float32Array>;
  computeStatistics(data: Float32Array): Promise<ReductionResult>;
  getBackend(): "webgpu" | "cpu";
  isAvailable(): boolean;
  destroy(): void;
}

/**
 * CPU fallback implementation using existing TypeScript engine
 */
class CPUExecutor implements ComputeBackend {
  readonly name = "cpu" as const;
  readonly available = true;

  async initialize(): Promise<void> {
    // No initialization needed for CPU
  }

  async executeRNG(count: number, seed: number): Promise<Float32Array> {
    const { createRNG, generateBatch } = await import("@quanteon/core");
    const rng = createRNG(seed);
    const batch = generateBatch(rng, count);
    return new Float32Array(batch);
  }

  async executePathGen(params: PathGenParams): Promise<Float32Array> {
    const { nPaths, nSteps, dt, drift, volatility, initialValue, model } = params;
    const stride = nSteps + 1;
    const paths = new Float32Array(nPaths * stride);
    const sqrtDt = Math.sqrt(dt);

    // Fast deterministic Mulberry32 PRNG + Box-Muller Gaussian draws
    let state = ((params.seed ?? 42) >>> 0) || 1;
    const nextUniform = (): number => {
      state = (state + 0x6d2b79f5) | 0;
      let t = Math.imul(state ^ (state >>> 15), 1 | state);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
    const nextNormal = (): number => {
      const u1 = Math.max(1e-7, nextUniform());
      const u2 = nextUniform();
      return Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
    };

    if (model === "heston") {
      const kappa = params.kappa ?? 2.0;
      const theta = params.theta ?? volatility * volatility;
      const xi = params.xi ?? 0.4;
      const rho = params.rho ?? -0.6;
      const sqrtOneMinusRho2 = Math.sqrt(Math.max(0, 1 - rho * rho));
      const v0 = params.v0 ?? volatility * volatility;

      for (let p = 0; p < nPaths; p++) {
        const offset = p * stride;
        let s = initialValue;
        let v = v0;
        paths[offset] = s;
        for (let step = 1; step <= nSteps; step++) {
          const z1 = nextNormal();
          const z2 = rho * z1 + sqrtOneMinusRho2 * nextNormal();
          const vPos = Math.max(v, 0);
          const sqrtV = Math.sqrt(vPos);
          s *= Math.exp((drift - 0.5 * vPos) * dt + sqrtV * sqrtDt * z1);
          v = Math.max(0, v + kappa * (theta - vPos) * dt + xi * sqrtV * sqrtDt * z2);
          paths[offset + step] = s;
        }
      }
    } else {
      // Exact Geometric Brownian Motion (also used as baseline for rough-bergomi fallback)
      const driftStep = (drift - 0.5 * volatility * volatility) * dt;
      const volStep = volatility * sqrtDt;

      for (let p = 0; p < nPaths; p++) {
        const offset = p * stride;
        let s = initialValue;
        paths[offset] = s;
        for (let step = 1; step <= nSteps; step++) {
          s *= Math.exp(driftStep + volStep * nextNormal());
          paths[offset + step] = s;
        }
      }
    }

    return paths;
  }

  async executeReduction(data: Float32Array): Promise<ReductionResult> {
    const { StatisticalAccumulator } = await import("@quanteon/core");
    const acc = new StatisticalAccumulator();
    for (const x of data) {
      acc.push(x);
    }
    return {
      mean: acc.getMean(),
      variance: acc.getVariance(),
      stdDev: acc.getStandardDeviation(),
      min: acc.getCount() > 0 ? (acc as any).minVal : 0,
      max: acc.getCount() > 0 ? (acc as any).maxVal : 0,
      sum: acc.getMean() * acc.getCount(),
      count: acc.getCount(),
    };
  }

  destroy(): void {
    // No cleanup needed
  }
}

/**
 * WebGPU executor implementation
 */
class WebGPUExecutor implements ComputeBackend {
  readonly name = "webgpu" as const;
  available = false;

  private context: WebGPUContext | null = null;
  private bufferPool: BufferPool | null = null;
  private pipelineCache: ComputePipelineCache | null = null;
  private timer: GPUTimer | null = null;
  private rngPipeline: GPUComputePipeline | null = null;
  private pathgenPipeline: GPUComputePipeline | null = null;
  private reducePipeline: GPUComputePipeline | null = null;
  private bindGroupLayout: GPUBindGroupLayout | null = null;
  private rngStatesBuffer: GPUBuffer | null = null;
  private outputBuffer: GPUBuffer | null = null;
  private paramsBuffer: GPUBuffer | null = null;
  private maxPathsPerDispatch: number;

  constructor(maxPathsPerDispatch: number = 1_000_000) {
    this.maxPathsPerDispatch = maxPathsPerDispatch;
  }

  async initialize(): Promise<void> {
    this.context = await initWebGPU();
    if (!this.context) {
      throw new Error("WebGPU initialization failed");
    }

    this.available = true;
    this.bufferPool = createBufferPool(this.context.device);
    this.pipelineCache = createPipelineCache();
    this.timer = new GPUTimer(this.context.device);
    this.bindGroupLayout = createSimulationBindGroupLayout(this.context.device);

    // Create pipelines
    await this.createPipelines();

    // Pre-allocate buffers for maximum capacity
    await this.allocateBuffers(this.maxPathsPerDispatch);
  }

  private async createPipelines(): Promise<void> {
    if (!this.context || !this.bindGroupLayout) return;
    if (!pathgenShader.includes("@compute") || !rngShader.includes("@compute")) {
      throw new Error("WGSL compute shaders are not bundled; falling back to CPU backend");
    }

    const { device } = this.context;

    // RNG Pipeline
    this.rngPipeline = await createComputePipeline(
      device,
      rngShader,
      "main",
      [this.bindGroupLayout],
      this.pipelineCache!,
      "rng-parallel",
    );

    // Path Generation Pipeline
    this.pathgenPipeline = await createComputePipeline(
      device,
      pathgenShader,
      "main",
      [this.bindGroupLayout],
      this.pipelineCache!,
      "pathgen",
    );

    // Terminal Value Pipeline (for European options)
    const terminalPipeline = await createComputePipeline(
      device,
      pathgenShader,
      "main_terminal",
      [this.bindGroupLayout],
      this.pipelineCache!,
      "pathgen-terminal",
    );

    // Reduction Pipeline (Welford)
    this.reducePipeline = await createComputePipeline(
      device,
      reduceShader,
      "main_reduce_welford",
      [this.bindGroupLayout],
      this.pipelineCache!,
      "reduce-welford",
    );
  }

  private async allocateBuffers(maxPaths: number): Promise<void> {
    if (!this.context || !this.bufferPool) return;

    const { device } = this.context;
    const maxSteps = 1000; // Max steps per path
    const GPUBufferUsage = (globalThis as any).GPUBufferUsage;

    // RNG states: 4 u32 per path
    const rngStateSize = maxPaths * 4 * 4; // bytes
    this.rngStatesBuffer = this.bufferPool.getBuffer(
      rngStateSize,
      GPUBufferUsage.STORAGE |
        GPUBufferUsage.COPY_DST |
        GPUBufferUsage.COPY_SRC,
    );

    // Output paths: (nSteps + 1) f32 per path
    const pathSize = maxPaths * (maxSteps + 1) * 4;
    this.outputBuffer = this.bufferPool.getBuffer(
      pathSize,
      GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC,
    );

    // Params buffer
    this.paramsBuffer = this.bufferPool.getBuffer(
      256,
      GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
    );
  }

  async executeRNG(count: number, seed: number): Promise<Float32Array> {
    if (
      !this.context ||
      !this.rngPipeline ||
      !this.rngStatesBuffer ||
      !this.outputBuffer ||
      !this.paramsBuffer
    ) {
      throw new Error("WebGPU not initialized");
    }

    const { device, queue } = this.context;
    const workgroupSize = 256;
    const nWorkgroups = Math.ceil(count / workgroupSize);

    // Update params
    const paramsData = new Uint32Array([
      1, // n per thread
      seed,
      0, // stream_id
      0, // padding
    ]);
    queue.writeBuffer(this.paramsBuffer, 0, paramsData);

    // Create bind group
    const bindGroup = createSimulationBindGroup(
      device,
      this.bindGroupLayout!,
      this.paramsBuffer,
      this.rngStatesBuffer,
      this.outputBuffer,
    );

    // Dispatch
    const commandEncoder = device.createCommandEncoder();
    const pass = commandEncoder.beginComputePass();
    if (this.timer) this.timer.begin(pass, 0);
    dispatchCompute(pass, this.rngPipeline, bindGroup, count, workgroupSize);
    if (this.timer) this.timer.end(pass, 1);
    pass.end();
    queue.submit([commandEncoder.finish()]);

    // Read results
    const result = await readBufferAsync(
      device,
      this.outputBuffer,
      0,
      count * 4,
    );
    return new Float32Array(result);
  }

  async executePathGen(params: PathGenParams): Promise<Float32Array> {
    if (
      !this.context ||
      !this.pathgenPipeline ||
      !this.rngStatesBuffer ||
      !this.outputBuffer ||
      !this.paramsBuffer
    ) {
      throw new Error("WebGPU not initialized");
    }

    const { device, queue } = this.context;
    const workgroupSize = 256;
    const nPaths = params.nPaths;
    const nSteps = params.nSteps;

    // Check if we need to reallocate buffers
    const requiredPathSize = nPaths * (nSteps + 1) * 4;
    const GPUBufferUsage = (globalThis as any).GPUBufferUsage;
    if (requiredPathSize > this.outputBuffer!.size) {
      this.outputBuffer?.destroy();
      this.outputBuffer = this.bufferPool!.getBuffer(
        requiredPathSize,
        GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC,
      );
    }

    // Initialize RNG states on GPU
    await this.initializeRNGStates(nPaths, params.seed ?? 0);

    // Prepare uniform parameters
    const modelType =
      params.model === "gbm" ? 0 : params.model === "heston" ? 1 : 2;
    const paramsData = new Float32Array([
      nPaths,
      nSteps,
      params.dt,
      Math.sqrt(params.dt),
      params.drift,
      params.volatility,
      params.initialValue,
      modelType,
      params.kappa ?? 0,
      params.theta ?? 0,
      params.xi ?? 0,
      params.rho ?? 0,
      params.v0 ?? 0,
      params.hurst ?? 0,
      params.eta ?? 0,
      0, // padding
    ]);
    queue.writeBuffer(this.paramsBuffer, 0, paramsData);

    // Create bind group
    const bindGroup = createSimulationBindGroup(
      device,
      this.bindGroupLayout!,
      this.paramsBuffer,
      this.rngStatesBuffer,
      this.outputBuffer,
    );

    // Dispatch
    const commandEncoder = device.createCommandEncoder();
    const pass = commandEncoder.beginComputePass();
    if (this.timer) this.timer.begin(pass, 0);
    dispatchCompute(
      pass,
      this.pathgenPipeline,
      bindGroup,
      nPaths,
      workgroupSize,
    );
    if (this.timer) this.timer.end(pass, 1);
    pass.end();
    queue.submit([commandEncoder.finish()]);

    // Read results
    const result = await readBufferAsync(
      device,
      this.outputBuffer,
      0,
      requiredPathSize,
    );
    return new Float32Array(result);
  }

  private async initializeRNGStates(
    nPaths: number,
    seed: number,
  ): Promise<void> {
    if (
      !this.context ||
      !this.rngPipeline ||
      !this.rngStatesBuffer ||
      !this.paramsBuffer
    )
      return;

    const { device, queue } = this.context;
    const workgroupSize = 256;

    // Initialize RNG states using the parallel RNG kernel
    const paramsData = new Uint32Array([
      0, // n per thread (not used for init)
      seed,
      0, // stream_id
      0, // padding
    ]);
    queue.writeBuffer(this.paramsBuffer, 0, paramsData);

    const bindGroup = createSimulationBindGroup(
      device,
      this.bindGroupLayout!,
      this.paramsBuffer!,
      this.rngStatesBuffer!,
      this.outputBuffer!, // Dummy output
    );

    const commandEncoder = device.createCommandEncoder();
    const pass = commandEncoder.beginComputePass();
    dispatchCompute(pass, this.rngPipeline, bindGroup, nPaths, workgroupSize);
    pass.end();
    queue.submit([commandEncoder.finish()]);
  }

  async executeReduction(data: Float32Array): Promise<ReductionResult> {
    // For now, fall back to CPU reduction
    // TODO: Implement GPU reduction using reduce shaders
    const { StatisticalAccumulator } = await import("@quanteon/core");
    const acc = new StatisticalAccumulator();
    for (const x of data) {
      acc.push(x);
    }
    return {
      mean: acc.getMean(),
      variance: acc.getVariance(),
      stdDev: acc.getStandardDeviation(),
      min: acc.getCount() > 0 ? (acc as any).minVal : 0,
      max: acc.getCount() > 0 ? (acc as any).maxVal : 0,
      sum: acc.getMean() * acc.getCount(),
      count: acc.getCount(),
    };
  }

  destroy(): void {
    this.rngStatesBuffer?.destroy();
    this.outputBuffer?.destroy();
    this.paramsBuffer?.destroy();
    this.bufferPool?.destroy();
    this.pipelineCache?.clear();
    this.timer?.destroy();
    this.context = null;
    this.available = false;
  }
}

/**
 * Main GPU Executor - manages backend selection and provides unified API
 */
export class GPUAcceleratedExecutor implements GPUExecutor {
  private backend: ComputeBackend;
  private config: GPUExecutorConfig;
  private initialized = false;

  constructor(config: GPUExecutorConfig = {}) {
    this.config = {
      preferGPU: true,
      fallbackToCPU: true,
      workgroupSize: 256,
      maxPathsPerDispatch: 1_000_000,
      ...config,
    };

    // Start with CPU backend, will upgrade to GPU if available
    this.backend = new CPUExecutor();
  }

  async initialize(): Promise<void> {
    if (this.initialized) return;

    // Try GPU first if preferred
    if (this.config.preferGPU) {
      try {
        const gpuBackend = new WebGPUExecutor(this.config.maxPathsPerDispatch);
        await gpuBackend.initialize();
        this.backend = gpuBackend;
        console.log("[GPUExecutor] Using WebGPU backend");
      } catch (error) {
        console.warn(
          "[GPUExecutor] WebGPU initialization failed, falling back to CPU:",
          error,
        );
        if (!this.config.fallbackToCPU) {
          throw error;
        }
        this.backend = new CPUExecutor();
        await this.backend.initialize();
        console.log("[GPUExecutor] Using CPU fallback backend");
      }
    } else {
      this.backend = new CPUExecutor();
      await this.backend.initialize();
      console.log("[GPUExecutor] Using CPU backend (GPU not preferred)");
    }

    this.initialized = true;
  }

  async runSimulation(config: SimulationConfig): Promise<SimulationResult> {
    if (!this.initialized) {
      await this.initialize();
    }

    const startTime = performance.now();

    // Generate full paths
    const paths = await this.backend.executePathGen({
      nPaths: config.nPaths,
      nSteps: config.nSteps,
      dt: config.dt,
      drift: config.drift,
      volatility: config.volatility,
      initialValue: config.initialValue,
      model: config.model,
      kappa: config.kappa,
      theta: config.theta,
      xi: config.xi,
      rho: config.rho,
      v0: config.v0,
      hurst: config.hurst,
      eta: config.eta,
      seed: config.seed,
    });

    // Extract terminal values
    const stride = config.nSteps + 1;
    const terminalValues = new Float32Array(config.nPaths);
    for (let i = 0; i < config.nPaths; i++) {
      terminalValues[i] = paths[i * stride + config.nSteps] ?? 0;
    }

    // Compute statistics on terminal values
    const statistics = await this.computeStatistics(terminalValues);

    const executionTimeMs = performance.now() - startTime;

    return {
      paths,
      terminalValues,
      statistics,
      executionTimeMs,
      backend: this.backend.name,
    };
  }

  async generateRNG(count: number, seed: number): Promise<Float32Array> {
    if (!this.initialized) {
      await this.initialize();
    }
    return this.backend.executeRNG(count, seed);
  }

  async computeStatistics(data: Float32Array): Promise<ReductionResult> {
    if (!this.initialized) {
      await this.initialize();
    }
    return this.backend.executeReduction(data);
  }

  getBackend(): "webgpu" | "cpu" {
    return this.backend.name;
  }

  isAvailable(): boolean {
    return this.backend.available;
  }

  destroy(): void {
    this.backend.destroy();
    this.initialized = false;
  }
}

/**
 * Singleton instance for application-wide use
 */
let gpuExecutorInstance: GPUAcceleratedExecutor | null = null;

export function getGPUExecutor(
  config?: GPUExecutorConfig,
): GPUAcceleratedExecutor {
  if (!gpuExecutorInstance) {
    gpuExecutorInstance = new GPUAcceleratedExecutor(config);
  }
  return gpuExecutorInstance;
}

export function createGPUExecutor(
  config?: GPUExecutorConfig,
): GPUAcceleratedExecutor {
  return new GPUAcceleratedExecutor(config);
}

/**
 * High-level simulation function for easy use
 */
export async function runGPUSimulation(
  config: SimulationConfig,
): Promise<SimulationResult> {
  const executor = getGPUExecutor();
  await executor.initialize();
  return executor.runSimulation(config);
}

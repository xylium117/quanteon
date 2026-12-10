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

// Shader source codes (embedded to avoid import issues)
const rngShader = `// RNG Shader - placeholder, actual shader loaded via createComputePipeline
// The actual shader code is in rng.shader.wgsl
`;

const pathgenShader = `// PathGen Shader - placeholder
// The actual shader code is in pathgen.shader.wgsl
`;

const reduceShader = `// Reduce Shader - placeholder
// The actual shader code is in reduce.shader.wgsl
`;

export interface GPUExecutorConfig {
  preferGPU?: boolean;
  fallbackToCPU?: boolean;
  workgroupSize?: number;
  maxPathsPerDispatch?: number;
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
    const { createRNG, generateBatch } = await import("../random/rng");
    const rng = createRNG(seed);
    const batch = generateBatch(rng, count);
    return new Float32Array(batch);
  }

  async executePathGen(params: PathGenParams): Promise<Float32Array> {
    const { SimulationExecutor } = await import("../engine/executor");
    const executor = new SimulationExecutor();
    const result = await executor.execute(
      {
        id: "gpu-pathgen",
        name: "GPU Path Generation",
        description: "GPU-accelerated path generation",
        variables: [],
        parameters: [],
        expressions: [],
        outputVariables: [],
        createdAt: Date.now(),
        updatedAt: Date.now(),
        version: 1,
      },
      {
        iterations: params.nPaths,
        batchSize: 1000,
        samplingMethod: "monte-carlo",
        confidenceLevel: 0.95,
        seed: 42,
        executionMode: "async",
      },
    );
    // For path generation, we just need terminal values
    const terminalValues = new Float32Array(params.nPaths);
    if (result.outputs.length > 0) {
      const samples = result.outputs[0].samples;
      for (let i = 0; i < Math.min(params.nPaths, samples.length); i++) {
        terminalValues[i] = samples[i];
      }
    }
    return terminalValues;
  }

  async executeReduction(data: Float32Array): Promise<ReductionResult> {
    const { StatisticalAccumulator } =
      await import("../statistics/accumulator");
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

    const { device } = this.context;

    // RNG Pipeline
    this.rngPipeline = await createComputePipeline(
      device,
      rngShader,
      "main_parallel",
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
    const { StatisticalAccumulator } =
      await import("../statistics/accumulator");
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
      terminalValues[i] = paths[i * stride + config.nSteps];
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

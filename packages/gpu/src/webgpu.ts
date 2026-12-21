/**
 * WebGPU Context Management
 *
 * Provides device initialization, buffer management, and compute pipeline creation
 * for GPU-accelerated Monte Carlo simulations.
 */

export interface WebGPUContext {
  device: GPUDevice;
  queue: GPUQueue;
  adapter: GPUAdapter;
  limits: GPUSupportedLimits;
  features: GPUSupportedFeatures;
}

export interface BufferPool {
  getBuffer(size: number, usage: number): GPUBuffer;
  returnBuffer(buffer: GPUBuffer): void;
  destroy(): void;
}

export interface ComputePipelineCache {
  get(key: string): GPUComputePipeline | undefined;
  set(key: string, pipeline: GPUComputePipeline): void;
  clear(): void;
}

/**
 * Default WebGPU configuration optimized for compute workloads
 */
export const DEFAULT_WEBGPU_CONFIG = {
  powerPreference: "high-performance" as GPUPowerPreference,
  requiredFeatures: [
    "shader-f16",
    "subgroups",
    "timestamp-query",
    "pipeline-statistics-query",
  ] as GPUFeatureName[],
  requiredLimits: {
    maxComputeWorkgroupStorageSize: 16384,
    maxComputeInvocationsPerWorkgroup: 256,
    maxComputeWorkgroupSizeX: 256,
    maxComputeWorkgroupSizeY: 256,
    maxComputeWorkgroupSizeZ: 64,
    maxStorageBufferBindingSize: 256 * 1024 * 1024, // 256 MB
    maxBufferSize: 1024 * 1024 * 1024, // 1 GB
  } as Record<string, number>,
};

/**
 * Initialize WebGPU context with optimal settings for compute
 */
export async function initWebGPU(
  config?: Partial<typeof DEFAULT_WEBGPU_CONFIG>,
): Promise<WebGPUContext | null> {
  if (typeof navigator === "undefined" || !navigator.gpu) {
    console.warn("WebGPU not supported in this browser");
    return null;
  }

  const mergedConfig = {
    ...DEFAULT_WEBGPU_CONFIG,
    ...config,
  } as typeof DEFAULT_WEBGPU_CONFIG;

  try {
    const adapter = await navigator.gpu.requestAdapter({
      powerPreference: mergedConfig.powerPreference,
    });

    if (!adapter) {
      console.warn("No WebGPU adapter found");
      return null;
    }

    const requiredFeatures = mergedConfig.requiredFeatures.filter((f) =>
      adapter.features.has(f),
    );
    const requiredLimits = mergedConfig.requiredLimits;

    const device = await adapter.requestDevice({
      requiredFeatures,
      requiredLimits,
    });

    // Handle device loss
    device.lost.then((info: GPUDeviceLostInfo) => {
      console.warn(`WebGPU device lost: ${info.reason} - ${info.message}`);
    });

    return {
      device,
      queue: device.queue,
      adapter,
      limits: device.limits,
      features: device.features,
    };
  } catch (error) {
    console.error("Failed to initialize WebGPU:", error);
    return null;
  }
}

/**
 * Create a buffer pool for efficient buffer reuse
 */
export function createBufferPool(device: GPUDevice): BufferPool {
  const pools = new Map<number, GPUBuffer[]>();

  function getKey(size: number, usage: GPUBufferUsageFlags): number {
    // Round up to nearest 4KB for pooling
    const roundedSize = Math.ceil(size / 4096) * 4096;
    return (roundedSize << 8) | usage;
  }

  return {
    getBuffer(size: number, usage: GPUBufferUsageFlags): GPUBuffer {
      const key = getKey(size, usage);
      const pool = pools.get(key);
      if (pool && pool.length > 0) {
        return pool.pop()!;
      }
      return device.createBuffer({
        size,
        usage,
      });
    },

    returnBuffer(buffer: GPUBuffer): void {
      const key = getKey(buffer.size, buffer.usage);
      if (!pools.has(key)) {
        pools.set(key, []);
      }
      pools.get(key)!.push(buffer);
    },

    destroy(): void {
      for (const pool of pools.values()) {
        for (const buffer of pool) {
          buffer.destroy();
        }
      }
      pools.clear();
    },
  };
}

/**
 * Create a compute pipeline cache
 */
export function createPipelineCache(): ComputePipelineCache {
  const cache = new Map<string, GPUComputePipeline>();

  return {
    get(key: string): GPUComputePipeline | undefined {
      return cache.get(key);
    },

    set(key: string, pipeline: GPUComputePipeline): void {
      cache.set(key, pipeline);
    },

    clear(): void {
      for (const pipeline of cache.values()) {
        // Pipelines don't need explicit destruction in WebGPU
      }
      cache.clear();
    },
  };
}

/**
 * Compile a compute shader and create pipeline
 */
export async function createComputePipeline(
  device: GPUDevice,
  shaderCode: string,
  entryPoint: string,
  bindGroupLayouts: GPUBindGroupLayout[] | "auto",
  cache?: ComputePipelineCache,
  cacheKey?: string,
): Promise<GPUComputePipeline> {
  if (cache && cacheKey) {
    const cached = cache.get(cacheKey);
    if (cached) return cached;
  }

  const shaderModule = device.createShaderModule({
    code: shaderCode,
  });

  const pipeline = await device.createComputePipelineAsync({
    layout:
      bindGroupLayouts === "auto"
        ? "auto"
        : device.createPipelineLayout({
            bindGroupLayouts,
          }),
    compute: {
      module: shaderModule,
      entryPoint,
    },
  });

  if (cache && cacheKey) {
    cache.set(cacheKey, pipeline);
  }

  return pipeline;
}

/**
 * Create bind group layout for common simulation patterns
 */
export function createSimulationBindGroupLayout(
  device: GPUDevice,
): GPUBindGroupLayout {
  const GPUShaderStage = (globalThis as any).GPUShaderStage;
  return device.createBindGroupLayout({
    entries: [
      // Uniform parameters (time steps, drift, volatility, etc.)
      {
        binding: 0,
        visibility: GPUShaderStage.COMPUTE,
        buffer: { type: "uniform" },
      },
      // RNG state buffer (4 u32 per workgroup)
      {
        binding: 1,
        visibility: GPUShaderStage.COMPUTE,
        buffer: { type: "storage", hasDynamicOffset: false },
      },
      // Output paths buffer
      {
        binding: 2,
        visibility: GPUShaderStage.COMPUTE,
        buffer: { type: "storage" },
      },
      // Optional: additional parameters
      {
        binding: 3,
        visibility: GPUShaderStage.COMPUTE,
        buffer: { type: "uniform" },
      },
    ],
  });
}

/**
 * Create bind group for simulation
 */
export function createSimulationBindGroup(
  device: GPUDevice,
  layout: GPUBindGroupLayout,
  paramsBuffer: GPUBuffer,
  rngStateBuffer: GPUBuffer,
  outputBuffer: GPUBuffer,
  extraParamsBuffer?: GPUBuffer,
): GPUBindGroup {
  const entries: GPUBindGroupEntry[] = [
    { binding: 0, resource: { buffer: paramsBuffer } },
    { binding: 1, resource: { buffer: rngStateBuffer } },
    { binding: 2, resource: { buffer: outputBuffer } },
  ];

  if (extraParamsBuffer) {
    entries.push({ binding: 3, resource: { buffer: extraParamsBuffer } });
  }

  return device.createBindGroup({
    layout,
    entries,
  });
}

/**
 * Dispatch compute workgroups optimally
 */
export function dispatchCompute(
  pass: GPUComputePassEncoder,
  pipeline: GPUComputePipeline,
  bindGroup: GPUBindGroup,
  totalWorkItems: number,
  workgroupSize: number = 256,
): void {
  pass.setPipeline(pipeline);
  pass.setBindGroup(0, bindGroup);
  const workgroupCount = Math.ceil(totalWorkItems / workgroupSize);
  pass.dispatchWorkgroups(workgroupCount);
}

/**
 * Read buffer back to CPU (async)
 */
export async function readBufferAsync(
  device: GPUDevice,
  buffer: GPUBuffer,
  offset: number = 0,
  size?: number,
): Promise<ArrayBuffer> {
  const GPUBufferUsage = (globalThis as any).GPUBufferUsage;
  const GPUMapMode = (globalThis as any).GPUMapMode;
  const readBuffer = device.createBuffer({
    size: size ?? buffer.size,
    usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST,
  });

  const commandEncoder = device.createCommandEncoder();
  commandEncoder.copyBufferToBuffer(
    buffer,
    offset,
    readBuffer,
    0,
    size ?? buffer.size,
  );
  device.queue.submit([commandEncoder.finish()]);

  await readBuffer.mapAsync(GPUMapMode.READ);
  const result = readBuffer.getMappedRange(0, size ?? buffer.size);
  const copy = result.slice(0);
  readBuffer.unmap();
  readBuffer.destroy();

  return copy;
}

/**
 * Write data to buffer (async)
 */
export async function writeBufferAsync(
  device: GPUDevice,
  buffer: GPUBuffer,
  data: ArrayBuffer | ArrayBufferView,
  offset: number = 0,
): Promise<void> {
  device.queue.writeBuffer(buffer, offset, data);
}

/**
 * Check if WebGPU is available and suitable for compute
 */
export function checkWebGPUSupport(): { supported: boolean; reason?: string } {
  if (typeof navigator === "undefined" || !navigator.gpu) {
    return { supported: false, reason: "WebGPU not available in this browser" };
  }

  // Note: Actual adapter/device check requires async, this is a quick sync check
  return { supported: true };
}

/**
 * Get optimal workgroup size for a given device
 */
export function getOptimalWorkgroupSize(device: GPUDevice): number {
  const maxWorkgroupSize = device.limits.maxComputeWorkgroupSizeX;
  // Use 256 as default, but respect device limits
  return Math.min(256, maxWorkgroupSize);
}

/**
 * Calculate dispatch dimensions for 1D, 2D, or 3D work
 */
export function calculateDispatch(
  totalItems: number | [number, number] | [number, number, number],
  workgroupSize: number | [number, number] | [number, number, number] = 256,
): [number, number, number] {
  if (typeof totalItems === "number") {
    const wgSize =
      typeof workgroupSize === "number" ? workgroupSize : workgroupSize[0];
    return [Math.ceil(totalItems / wgSize), 1, 1];
  }

  if (Array.isArray(workgroupSize)) {
    const wg0 = workgroupSize[0];
    const wg1 = workgroupSize[1];
    const wg2 = workgroupSize[2] ?? 1;
    const ti0 = totalItems[0];
    const ti1 = totalItems[1];
    const ti2 = totalItems[2] ?? 1;
    return [Math.ceil(ti0 / wg0), Math.ceil(ti1 / wg1), Math.ceil(ti2 / wg2)];
  }

  const wg = workgroupSize;
  const ti0 = totalItems[0];
  const ti1 = totalItems[1];
  const ti2 = totalItems[2] ?? 1;
  return [Math.ceil(ti0 / wg), Math.ceil(ti1 / wg), Math.ceil(ti2 / wg)];
}

/**
 * Timer query support for performance measurement
 */
export class GPUTimer {
  private device: GPUDevice;
  private querySet: GPUQuerySet | null = null;
  private resolveBuffer: GPUBuffer | null = null;
  private timestamps: number[] = [];
  private GPUBufferUsage = (globalThis as any).GPUBufferUsage;
  private GPUMapMode = (globalThis as any).GPUMapMode;

  constructor(device: GPUDevice) {
    this.device = device;
    if (device.features.has("timestamp-query")) {
      this.querySet = device.createQuerySet({
        type: "timestamp",
        count: 100,
      });
      this.resolveBuffer = device.createBuffer({
        size: 100 * 8, // 8 bytes per timestamp
        usage: this.GPUBufferUsage.QUERY_RESOLVE | this.GPUBufferUsage.COPY_SRC,
      });
    }
  }

  begin(pass: GPUComputePassEncoder, index: number = 0): void {
    if (this.querySet && "writeTimestamp" in pass) {
      (pass as any).writeTimestamp(this.querySet, index);
    }
  }

  end(pass: GPUComputePassEncoder, index: number = 1): void {
    if (this.querySet && "writeTimestamp" in pass) {
      (pass as any).writeTimestamp(this.querySet, index);
    }
  }

  async resolve(): Promise<number[]> {
    if (!this.querySet || !this.resolveBuffer) {
      return [];
    }

    const commandEncoder = this.device.createCommandEncoder();
    commandEncoder.resolveQuerySet(
      this.querySet,
      0,
      100,
      this.resolveBuffer,
      0,
    );
    this.device.queue.submit([commandEncoder.finish()]);

    await this.resolveBuffer.mapAsync(this.GPUMapMode.READ);
    const data = new BigInt64Array(this.resolveBuffer.getMappedRange());
    this.timestamps = Array.from(data).map(Number);
    this.resolveBuffer.unmap();

    return this.timestamps;
  }

  getElapsedMs(beginIndex: number = 0, endIndex: number = 1): number {
    if (this.timestamps.length > endIndex) {
      // Timestamp is in nanoseconds
      return (
        ((this.timestamps[endIndex] ?? 0) - (this.timestamps[beginIndex] ?? 0)) / 1_000_000
      );
    }
    return 0;
  }

  destroy(): void {
    this.querySet?.destroy?.();
    this.resolveBuffer?.destroy();
  }
}

/**
 * Fallback CPU executor interface for when WebGPU is unavailable
 */
export interface ComputeBackend {
  readonly name: "webgpu" | "cpu";
  readonly available: boolean;
  initialize(): Promise<void>;
  executeRNG(count: number, seed: number): Promise<Float32Array>;
  executePathGen(params: PathGenParams): Promise<Float32Array>;
  executeReduction(data: Float32Array): Promise<ReductionResult>;
  destroy(): void;
}

export interface PathGenParams {
  nPaths: number;
  nSteps: number;
  dt: number;
  drift: number;
  volatility: number;
  initialValue: number;
  model: "gbm" | "heston" | "rough-bergomi";
  // Heston params
  kappa?: number;
  theta?: number;
  xi?: number;
  rho?: number;
  v0?: number;
  // Rough Bergomi params
  hurst?: number;
  eta?: number;
  seed?: number;
}

export interface ReductionResult {
  mean: number;
  variance: number;
  stdDev: number;
  min: number;
  max: number;
  sum: number;
  count: number;
}

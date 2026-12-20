/**
 * GPU Acceleration Module
 *
 * WebGPU-accelerated Monte Carlo simulation with CPU fallback.
 * Provides high-performance path generation, RNG, and statistics.
 */

// WebGPU context and utilities
export {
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
  getOptimalWorkgroupSize,
  calculateDispatch,
  checkWebGPUSupport,
  DEFAULT_WEBGPU_CONFIG,
} from "./webgpu";

export type {
  WebGPUContext,
  BufferPool,
  ComputePipelineCache,
  ComputeBackend,
  PathGenParams,
  ReductionResult,
} from "./webgpu";

// GPU Executor & Adaptive CPU/GPU Selection
export {
  GPUAcceleratedExecutor,
  AdaptiveBackendSelector,
  selectOptimalBackend,
  DEFAULT_GPU_CROSSOVER_THRESHOLD,
  getGPUExecutor,
  createGPUExecutor,
  runGPUSimulation,
} from "./gpuExecutor";

export type {
  GPUExecutorConfig,
  SimulationConfig,
  SimulationResult,
  GPUExecutor,
} from "./gpuExecutor";

/**
 * Check if GPU acceleration is available
 */
export async function isGPUAccelerationAvailable(): Promise<boolean> {
  if (typeof navigator === "undefined" || !navigator.gpu) return false;
  try {
    const adapter = await navigator.gpu.requestAdapter({
      powerPreference: "high-performance",
    });
    return adapter !== null;
  } catch {
    return false;
  }
}

/**
 * Get GPU device info for debugging
 */
export async function getGPUInfo(): Promise<{
  available: boolean;
  adapter?: GPUAdapter;
  device?: GPUDevice;
  limits?: GPUSupportedLimits;
  features?: GPUSupportedFeatures;
} | null> {
  if (typeof navigator === "undefined" || !navigator.gpu) return { available: false };

  try {
    const adapter = await navigator.gpu.requestAdapter({
      powerPreference: "high-performance",
    });
    if (!adapter) return { available: false };

    const device = await adapter.requestDevice();
    return {
      available: true,
      adapter,
      device,
      limits: device.limits,
      features: device.features,
    };
  } catch {
    return { available: false };
  }
}

/**
 * Benchmark GPU vs CPU performance
 */
export async function benchmarkGPUvsCPU(
  nPaths: number = 100000,
  nSteps: number = 100,
): Promise<{
  cpuTimeMs: number;
  gpuTimeMs: number;
  speedup: number;
  cpuResult: import("./gpuExecutor").SimulationResult;
  gpuResult: import("./gpuExecutor").SimulationResult;
}> {
  const { createGPUExecutor } = await import("./gpuExecutor");
  const { SimulationExecutor } = await import("@quanteon/core");

  const config = {
    nPaths,
    nSteps,
    dt: 1 / 252,
    drift: 0.05,
    volatility: 0.2,
    initialValue: 100,
    model: "gbm" as const,
  };

  // CPU benchmark
  const cpuExecutor = new SimulationExecutor();
  const cpuStart = performance.now();
  await cpuExecutor.execute(
    {
      id: "benchmark",
      name: "Benchmark",
      description: "GPU vs CPU benchmark",
      variables: [],
      parameters: [],
      expressions: [],
      outputVariables: [],
      createdAt: Date.now(),
      updatedAt: Date.now(),
      version: 1,
    },
    {
      iterations: config.nPaths,
      batchSize: 1000,
      samplingMethod: "monte-carlo",
      confidenceLevel: 0.95,
      seed: 42,
      executionMode: "async",
    },
  );
  const cpuTimeMs = performance.now() - cpuStart;

  // GPU benchmark
  const gpuExecutor = createGPUExecutor({
    preferGPU: true,
    fallbackToCPU: false,
  });
  try {
    await gpuExecutor.initialize();
    const gpuStart = performance.now();
    const gpuResult = await gpuExecutor.runSimulation(config);
    const gpuTimeMs = performance.now() - gpuStart;

    return {
      cpuTimeMs,
      gpuTimeMs,
      speedup: cpuTimeMs / gpuTimeMs,
      cpuResult: {
        paths: new Float32Array(),
        terminalValues: new Float32Array(),
        statistics: {
          mean: 0,
          variance: 0,
          stdDev: 0,
          min: 0,
          max: 0,
          sum: 0,
          count: 0,
        },
        executionTimeMs: cpuTimeMs,
        backend: "cpu",
      },
      gpuResult,
    };
  } catch (error) {
    return {
      cpuTimeMs,
      gpuTimeMs: -1,
      speedup: 0,
      cpuResult: {
        paths: new Float32Array(),
        terminalValues: new Float32Array(),
        statistics: {
          mean: 0,
          variance: 0,
          stdDev: 0,
          min: 0,
          max: 0,
          sum: 0,
          count: 0,
        },
        executionTimeMs: cpuTimeMs,
        backend: "cpu",
      },
      gpuResult: {
        paths: new Float32Array(),
        terminalValues: new Float32Array(),
        statistics: {
          mean: 0,
          variance: 0,
          stdDev: 0,
          min: 0,
          max: 0,
          sum: 0,
          count: 0,
        },
        executionTimeMs: 0,
        backend: "cpu",
      },
    };
  } finally {
    gpuExecutor.destroy();
  }
}

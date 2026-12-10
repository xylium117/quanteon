/**
 * Distributed Executor Integration with Simulation Engine
 *
 * Integrates the distributed worker pool with the Monte Carlo simulation engine
 * for seamless multi-worker execution.
 */

import {
  SimulationConfig,
  SimulationResults,
  ExperimentModel,
  SamplingMethod,
} from "../types";
import {
  defaultSimulationExecutor,
  SimulationExecutor,
} from "../engine/executor";
import { StatisticalAccumulator } from "../statistics/accumulator";
import {
  WorkerPool,
  WorkStealingScheduler,
  DistributedExecutor,
  DistributedExecutorOptions,
  WorkerPoolConfig,
  BatchPayload,
  ResultPayload,
} from "./workerPool";
import { getGlobalProfiler, Profiler } from "../profiling";
import {
  SimdBackend,
  getSimdBackend,
  simdUniformBatch,
  simdNormalBatch,
} from "../simd";
import { generateNormalBatch, generateBatch, createRNG } from "../random/rng";

// ============================================================================
// Types
// ============================================================================

export interface DistributedSimulationConfig extends SimulationConfig {
  distributed?: {
    enabled: boolean;
    numWorkers?: number;
    batchSize?: number;
    useSharedMemory?: boolean;
    workerScript?: string;
    checkpointInterval?: number;
  };
}

export interface DistributedExecutionResult extends SimulationResults {
  workerStats: WorkerStats[];
  schedulerStats: SchedulerStats;
}

export interface WorkerStats {
  workerId: number;
  batchesCompleted: number;
  iterationsCompleted: number;
  totalTimeMs: number;
  avgBatchTimeMs: number;
  errors: number;
}

export interface SchedulerStats {
  totalBatches: number;
  stolenBatches: number;
  queueSizes: number[];
  loadBalanceRatio: number; // 1.0 = perfectly balanced
}

// ============================================================================
// Distributed Simulation Executor
// ============================================================================

export class DistributedSimulationExecutor {
  private executor: DistributedExecutor;
  private pool: WorkerPool | null = null;
  private scheduler: WorkStealingScheduler | null = null;
  private profiler: Profiler;
  private simExecutor: SimulationExecutor;
  private config: DistributedSimulationConfig;

  constructor(
    options: DistributedExecutorOptions & {
      config?: Partial<DistributedSimulationConfig>;
    } = {
      workerPool: {
        numWorkers: 4,
        useSharedMemory: false,
        batchSize: 10000,
        checkpointInterval: 100000,
        maxRetries: 3,
        workerScript: "/distributed-worker.js",
      },
    },
  ) {
    this.config = (options.config as DistributedSimulationConfig) || {
      iterations: 10000,
    };
    this.profiler = getGlobalProfiler();
    this.simExecutor = defaultSimulationExecutor;

    this.executor = new DistributedExecutor(options);
  }

  /**
   * Execute a simulation using distributed workers
   */
  async execute(
    model: ExperimentModel,
    config: DistributedSimulationConfig,
  ): Promise<DistributedExecutionResult> {
    const startTime = performance.now();

    // Use distributed execution if enabled and iterations are sufficient
    const useDistributed =
      config.distributed?.enabled !== false &&
      config.iterations >= (config.distributed?.batchSize || 10000);

    if (!useDistributed) {
      // Fall back to single-threaded execution
      const results = await this.simExecutor.execute(model, config);
      return {
        ...results,
        workerStats: [],
        schedulerStats: {
          totalBatches: 1,
          stolenBatches: 0,
          queueSizes: [1],
          loadBalanceRatio: 1.0,
        },
      };
    }

    // Execute with distributed executor
    const results = await this.executor.execute(model, config);

    // Collect worker stats (simplified - real impl would gather from workers)
    const workerStats: WorkerStats[] = [];
    const numWorkers =
      config.distributed?.numWorkers || navigator.hardwareConcurrency || 4;

    for (let i = 0; i < numWorkers; i++) {
      workerStats.push({
        workerId: i,
        batchesCompleted: Math.ceil(
          config.iterations /
            numWorkers /
            (config.distributed?.batchSize || 10000),
        ),
        iterationsCompleted: Math.ceil(config.iterations / numWorkers),
        totalTimeMs: performance.now() - startTime,
        avgBatchTimeMs: 0,
        errors: 0,
      });
    }

    return {
      ...results,
      executionTimeMs: Math.round(performance.now() - startTime),
      workerStats,
      schedulerStats: {
        totalBatches: Math.ceil(
          config.iterations / (config.distributed?.batchSize || 10000),
        ),
        stolenBatches: 0,
        queueSizes: new Array(numWorkers).fill(0),
        loadBalanceRatio: 1.0,
      },
    };
  }

  getProgress() {
    return this.executor.getProgress();
  }

  terminate() {
    this.executor.terminate();
  }
}

// ============================================================================
// Shared Memory Batch Processor (for zero-copy worker communication)
// ============================================================================

export interface SharedMemoryBatchConfig {
  batchSize: number;
  numVariables: number;
  numOutputs: number;
  useFloat32: boolean;
}

export class SharedMemoryBatchProcessor {
  private buffers: SharedArrayBuffer[] = [];
  private views: (Float64Array | Float32Array)[] = [];
  private currentBatch = 0;
  private config: SharedMemoryBatchConfig;

  constructor(config: SharedMemoryBatchConfig) {
    this.config = config;
    this.initializeBuffers();
  }

  private initializeBuffers(): void {
    const elementSize = this.config.useFloat32 ? 4 : 8;
    const elementsPerBatch =
      this.config.batchSize *
      (this.config.numVariables + this.config.numOutputs);
    const bufferSize = elementsPerBatch * elementSize;

    // Create double buffer for ping-pong
    for (let i = 0; i < 2; i++) {
      const buffer = new SharedArrayBuffer(bufferSize);
      this.buffers.push(buffer);
      if (this.config.useFloat32) {
        this.views.push(new Float32Array(buffer));
      } else {
        this.views.push(new Float64Array(buffer));
      }
    }
  }

  /**
   * Get the next available buffer for writing
   */
  getWriteBuffer(): Float64Array | Float32Array {
    const view = this.views[this.currentBatch];
    if (!view) throw new Error("No view available");
    this.currentBatch = (this.currentBatch + 1) % 2;
    return view;
  }

  /**
   * Get the buffer for reading (previous batch)
   */
  getReadBuffer(): Float64Array | Float32Array {
    const view = this.views[(this.currentBatch + 1) % 2];
    if (!view) throw new Error("No view available");
    return view;
  }

  /**
   * Get the underlying SharedArrayBuffer for transfer
   */
  getSharedBuffer(index: number = this.currentBatch): SharedArrayBuffer {
    const buffer = this.buffers[index];
    if (!buffer) throw new Error(`Buffer at index ${index} not found`);
    return buffer;
  }

  /**
   * Write simulation inputs to buffer
   */
  writeInputs(data: Float64Array, offset: number = 0): void {
    const view = this.getWriteBuffer();
    const varOffset = offset * this.config.numVariables;
    if (view instanceof Float64Array) {
      view.set(data, varOffset);
    } else {
      // Convert to Float32Array
      const f32 = new Float32Array(data.length);
      for (let i = 0; i < data.length; i++) {
        const val = data[i];
        if (val !== undefined) f32[i] = val;
      }
      view.set(f32, varOffset);
    }
  }

  /**
   * Read simulation outputs from buffer
   */
  readOutputs(output: Float64Array, offset: number = 0): void {
    const view = this.getReadBuffer();
    const outputOffset = this.config.batchSize * this.config.numVariables;
    const outOffset = outputOffset + offset * this.config.numOutputs;
    const endOffset = outputOffset + (offset + 1) * this.config.numOutputs;
    if (view instanceof Float64Array) {
      output.set(view.subarray(outOffset, endOffset));
    } else {
      const src = view.subarray(outOffset, endOffset);
      for (let i = 0; i < src.length; i++) {
        const val = src[i];
        if (val !== undefined) output[i] = val;
      }
    }
  }
}

// ============================================================================
// Worker-Side Simulation Logic (for use in Web Workers)
// ============================================================================

export interface WorkerSimulationContext {
  model: ExperimentModel;
  config: SimulationConfig;
  rng: {
    generateNormal: (n: number) => Float64Array;
    generateUniform: (n: number) => Float64Array;
  };
  accumulator: StatisticalAccumulator;
}

/**
 * Simple RNG function type for worker
 */
type RngFunction = () => number;

/**
 * Initialize worker-side simulation context
 * This function should be called in the Web Worker
 */
export function initWorkerSimulation(
  model: ExperimentModel,
  config: SimulationConfig,
): WorkerSimulationContext {
  const backend = getSimdBackend();
  const rng = createRNG();

  return {
    model,
    config,
    rng: {
      generateNormal: (n: number) => simdNormalBatch(n, rng),
      generateUniform: (n: number) => simdUniformBatch(n, rng),
    },
    accumulator: new StatisticalAccumulator(),
  };
}

/**
 * Execute a batch of simulations in a worker
 */
export async function executeWorkerBatch(
  context: WorkerSimulationContext,
  batchConfig: BatchPayload,
): Promise<ResultPayload> {
  const startTime = performance.now();

  // Create sub-config for this batch
  const subConfig: SimulationConfig = {
    ...context.config,
    iterations: batchConfig.batchSize,
    seed: batchConfig.seed,
  };

  // Run simulation using the shared executor
  const results = await defaultSimulationExecutor.execute(
    context.model,
    subConfig,
  );

  // Get accumulator state (mean, variance, count)
  const state = new Float64Array(3);
  const firstOutput = results.outputs[0];
  state[0] = firstOutput?.statistics.mean ?? 0;
  state[1] = firstOutput?.statistics.variance ?? 0;
  state[2] = results.iterationsCompleted;

  return {
    batchId: batchConfig.batchId,
    workerId: 0, // Set by worker
    completed: batchConfig.batchSize,
    accumulatorState: state,
    executionTimeMs: performance.now() - startTime,
  };
}

// ============================================================================
// Factory Functions
// ============================================================================

let globalDistributedExecutor: DistributedSimulationExecutor | null = null;

export function getDistributedSimulationExecutor(
  options?: DistributedExecutorOptions & {
    config?: Partial<DistributedSimulationConfig>;
  },
): DistributedSimulationExecutor {
  if (!globalDistributedExecutor) {
    globalDistributedExecutor = new DistributedSimulationExecutor(options);
  }
  return globalDistributedExecutor;
}

export function setDistributedSimulationExecutor(
  executor: DistributedSimulationExecutor,
): void {
  globalDistributedExecutor = executor;
}

export function createDistributedSimulationExecutor(
  numWorkers?: number,
  workerScript: string = "/distributed-worker.js",
  config?: Partial<DistributedSimulationConfig>,
): DistributedSimulationExecutor {
  return new DistributedSimulationExecutor({
    workerPool: {
      numWorkers: numWorkers ?? (navigator.hardwareConcurrency || 4),
      useSharedMemory: typeof SharedArrayBuffer !== "undefined",
      batchSize: 10000,
      checkpointInterval: 100000,
      maxRetries: 3,
      workerScript,
    },
    config,
  });
}

/**
 * Distributed Execution Engine
 *
 * Provides:
 * - Worker pool management for parallel Monte Carlo
 * - Work stealing scheduler for dynamic load balancing
 * - Web Worker and Service Worker support
 * - Cluster coordination (future: multi-node)
 * - Fault tolerance with checkpoint/restart
 */

import { SimulationConfig, SimulationResults, ExperimentModel } from "../types";
import {
  defaultSimulationExecutor,
  SimulationExecutor,
} from "../engine/executor";
import { StatisticalAccumulator } from "../statistics/accumulator";
import {
  float64View,
  RingBuffer,
  createSimulationBatchBuffer,
  SimulationBatchLayout,
} from "../memory";

// ============================================================================
// Types
// ============================================================================

export interface WorkerMessage {
  type:
    | "init"
    | "execute"
    | "batch"
    | "checkpoint"
    | "shutdown"
    | "result"
    | "progress"
    | "error";
  payload: any;
  requestId?: string;
}

export interface WorkerInitPayload {
  config: SimulationConfig;
  model: ExperimentModel;
  workerId: number;
  totalWorkers: number;
}

export interface BatchPayload {
  batchId: number;
  startIteration: number;
  batchSize: number;
  seed: number;
  sharedBuffer?: SharedArrayBuffer;
}

export interface ResultPayload {
  batchId: number;
  workerId: number;
  completed: number;
  accumulatorState: Float64Array;
  executionTimeMs: number;
}

export interface ProgressPayload {
  workerId: number;
  completed: number;
  total: number;
  elapsedMs: number;
}

export interface CheckpointPayload {
  workerId: number;
  iteration: number;
  accumulatorStates: Map<string, Float64Array>;
}

export interface WorkerPoolConfig {
  numWorkers: number;
  useSharedMemory: boolean;
  batchSize: number;
  checkpointInterval: number; // iterations
  maxRetries: number;
  workerScript: string;
}

export interface DistributedExecutorOptions {
  workerPool: WorkerPoolConfig;
  onProgress?: (
    overallProgress: number,
    workerProgress: Map<number, number>,
  ) => void;
  onBatchComplete?: (
    batchId: number,
    workerId: number,
    result: ResultPayload,
  ) => void;
}

// ============================================================================
// Worker Pool Manager
// ============================================================================

export class WorkerPool {
  private workers: Worker[] = [];
  private config: WorkerPoolConfig;
  private model: ExperimentModel | null = null;
  private simConfig: SimulationConfig | null = null;
  private pendingBatches: BatchPayload[] = [];
  private completedBatches = new Map<number, ResultPayload>();
  private batchCounter = 0;
  private totalIterations = 0;
  private completedIterations = 0;
  private isRunning = false;
  private startTime = 0;

  // Callbacks
  private onProgress?: (overall: number, workers: Map<number, number>) => void;
  private onBatchComplete?: (
    batchId: number,
    workerId: number,
    result: ResultPayload,
  ) => void;

  constructor(config: WorkerPoolConfig) {
    this.config = config;
  }

  /**
   * Initialize the worker pool
   */
  async initialize(
    model: ExperimentModel,
    simConfig: SimulationConfig,
  ): Promise<void> {
    this.model = model;
    this.simConfig = simConfig;
    this.totalIterations = simConfig.iterations;

    // Create workers
    for (let i = 0; i < this.config.numWorkers; i++) {
      const worker = this.createWorker(i);
      this.workers.push(worker);
    }

    // Wait for all workers to initialize
    await this.waitForInit();
  }

  private createWorker(workerId: number): Worker {
    const worker = new Worker(this.config.workerScript, { type: "module" });

    worker.onmessage = (event: MessageEvent<WorkerMessage>) => {
      this.handleWorkerMessage(workerId, event.data);
    };

    worker.onerror = (error) => {
      console.error(`Worker ${workerId} error:`, error);
    };

    // Send init message
    const initPayload: WorkerInitPayload = {
      config: this.simConfig!,
      model: this.model!,
      workerId,
      totalWorkers: this.config.numWorkers,
    };

    worker.postMessage({
      type: "init",
      payload: initPayload,
    });

    return worker;
  }

  private async waitForInit(): Promise<void> {
    return new Promise((resolve, reject) => {
      let initialized = 0;
      const timeout = setTimeout(
        () => reject(new Error("Worker init timeout")),
        30000,
      );

      const checkInit = () => {
        initialized++;
        if (initialized === this.workers.length) {
          clearTimeout(timeout);
          resolve();
        }
      };

      // Override onmessage temporarily for init
      const originalHandlers = this.workers.map((w) => w.onmessage);
      this.workers.forEach((worker, i) => {
        worker.onmessage = (event: MessageEvent<WorkerMessage>) => {
          if (event.data.type === "result" && event.data.payload?.initialized) {
            checkInit();
          }
        };
      });
    });
  }

  private handleWorkerMessage(workerId: number, message: WorkerMessage): void {
    switch (message.type) {
      case "result":
        this.handleResult(workerId, message.payload);
        break;
      case "progress":
        this.handleProgress(workerId, message.payload);
        break;
      case "error":
        this.handleError(workerId, message.payload);
        break;
      case "checkpoint":
        this.handleCheckpoint(workerId, message.payload);
        break;
    }
  }

  private handleResult(workerId: number, payload: ResultPayload): void {
    this.completedBatches.set(payload.batchId, payload);
    this.completedIterations += payload.completed;

    if (this.onBatchComplete) {
      this.onBatchComplete(payload.batchId, workerId, payload);
    }

    // Schedule next batch if available
    this.scheduleNextBatch(workerId);
  }

  private handleProgress(workerId: number, payload: ProgressPayload): void {
    if (this.onProgress) {
      const workerProgress = new Map<number, number>();
      workerProgress.set(workerId, payload.completed / payload.total);
      const overall =
        this.totalIterations > 0
          ? this.completedIterations / this.totalIterations
          : 0;
      this.onProgress(overall, workerProgress);
    }
  }

  private handleError(workerId: number, payload: any): void {
    console.error(`Worker ${workerId} error:`, payload);
    // Retry logic would go here
  }

  private handleCheckpoint(workerId: number, payload: CheckpointPayload): void {
    // Save checkpoint for fault tolerance
    console.log(
      `Checkpoint from worker ${workerId} at iteration ${payload.iteration}`,
    );
  }

  private scheduleNextBatch(workerId: number): void {
    if (this.pendingBatches.length === 0) {
      // Check if all done
      if (this.completedIterations >= this.totalIterations) {
        this.shutdown();
      }
      return;
    }

    const batch = this.pendingBatches.shift()!;
    const worker = this.workers[workerId];
    if (!worker) return;

    if (this.config.useSharedMemory && batch.sharedBuffer) {
      // Use zero-copy shared memory
      worker.postMessage({ type: "batch", payload: batch }, [
        batch.sharedBuffer,
      ]);
    } else {
      worker.postMessage({ type: "batch", payload: batch });
    }
  }

  /**
   * Start distributed execution
   */
  async execute(): Promise<SimulationResults> {
    if (!this.model || !this.simConfig) {
      throw new Error("Pool not initialized");
    }

    this.isRunning = true;
    this.startTime = performance.now();

    // Create initial batches
    const numBatches = Math.ceil(this.totalIterations / this.config.batchSize);
    for (let i = 0; i < numBatches; i++) {
      const startIteration = i * this.config.batchSize;
      const batchSize = Math.min(
        this.config.batchSize,
        this.totalIterations - startIteration,
      );

      let sharedBuffer: SharedArrayBuffer | undefined;
      if (this.config.useSharedMemory) {
        const { buffer } = createSimulationBatchBuffer(
          batchSize,
          this.model?.variables.length ?? 0,
          this.model?.outputVariables.length ?? 0,
          true,
        );
        sharedBuffer = buffer as SharedArrayBuffer;
      }

      this.pendingBatches.push({
        batchId: this.batchCounter++,
        startIteration,
        batchSize,
        seed: this.simConfig.seed! + i,
        sharedBuffer,
      });
    }

    // Dispatch initial batches to workers
    for (
      let i = 0;
      i < Math.min(this.workers.length, this.pendingBatches.length);
      i++
    ) {
      this.scheduleNextBatch(i);
    }

    // Wait for completion
    return this.waitForCompletion();
  }

  private waitForCompletion(): Promise<SimulationResults> {
    return new Promise((resolve, reject) => {
      const checkComplete = () => {
        if (this.completedIterations >= this.totalIterations) {
          // Merge results from all batches
          const results = this.mergeResults();
          resolve(results);
        }
      };

      // Check periodically
      const interval = setInterval(checkComplete, 100);

      // Also check on each batch completion
      const originalOnBatchComplete = this.onBatchComplete;
      this.onBatchComplete = (...args) => {
        checkComplete();
        if (originalOnBatchComplete) originalOnBatchComplete(...args);
      };
    });
  }

  private mergeResults(): SimulationResults {
    // Merge batch outputs using exact Pébay (2008) parallel moment aggregation up to M4 (D27).
    const totalTime = performance.now() - this.startTime;
    const outputMap = new Map<
      string,
      {
        count: number;
        mean: number;
        m2: number;
        m3: number;
        m4: number;
        min: number;
        max: number;
        samples: number[];
      }
    >();

    // Aggregate per-batch results if stored on worker pool state.
    const batchResults = (this as unknown as {
      batchResults?: Array<{
        outputs?: Array<{
          symbol: string;
          count: number;
          mean: number;
          m2: number;
          m3?: number;
          m4?: number;
          min: number;
          max: number;
          samples?: number[];
        }>;
      }>;
    }).batchResults ?? [];

    for (const batch of batchResults) {
      if (!batch.outputs) continue;
      for (const bo of batch.outputs) {
        if (bo.count <= 0) continue;
        const acc = outputMap.get(bo.symbol);
        if (!acc) {
          outputMap.set(bo.symbol, {
            count: bo.count,
            mean: bo.mean,
            m2: bo.m2,
            m3: bo.m3 ?? 0,
            m4: bo.m4 ?? 0,
            min: bo.min,
            max: bo.max,
            samples: bo.samples ? bo.samples.slice(0, 50_000) : [],
          });
        } else {
          const n1 = acc.count;
          const n2 = bo.count;
          const n = n1 + n2;
          const delta = bo.mean - acc.mean;
          const delta2 = delta * delta;
          const delta3 = delta2 * delta;
          const delta4 = delta2 * delta2;
          const invN = 1 / n;
          const invN2 = invN * invN;
          const invN3 = invN2 * invN;
          const m2A = acc.m2;
          const m2B = bo.m2;
          const m3A = acc.m3;
          const m3B = bo.m3 ?? 0;
          const m4A = acc.m4;
          const m4B = bo.m4 ?? 0;

          acc.m4 =
            m4A +
            m4B +
            delta4 * n1 * n2 * (n1 * n1 - n1 * n2 + n2 * n2) * invN3 +
            6 * delta2 * (n1 * n1 * m2B + n2 * n2 * m2A) * invN2 +
            4 * delta * (n1 * m3B - n2 * m3A) * invN;
          acc.m3 =
            m3A +
            m3B +
            delta3 * n1 * n2 * (n1 - n2) * invN2 +
            3 * delta * (n1 * m2B - n2 * m2A) * invN;
          acc.m2 = m2A + m2B + delta2 * n1 * n2 * invN;
          acc.mean = (n1 * acc.mean + n2 * bo.mean) * invN;
          acc.count = n;
          if (bo.min < acc.min) acc.min = bo.min;
          if (bo.max > acc.max) acc.max = bo.max;
          if (bo.samples && acc.samples.length < 50_000) {
            const room = 50_000 - acc.samples.length;
            for (let i = 0; i < Math.min(room, bo.samples.length); i++) {
              acc.samples.push(bo.samples[i]!);
            }
          }
        }
      }
    }

    const outputs = Array.from(outputMap.entries()).map(([symbol, acc]) => {
      const n = acc.count;
      const variance = n > 1 ? acc.m2 / (n - 1) : 0;
      const std = Math.sqrt(Math.max(0, variance));
      const se = n > 0 ? std / Math.sqrt(n) : 0;
      const skewness =
        n >= 3 && acc.m2 > 0
          ? (Math.sqrt(n * (n - 1)) / (n - 2)) *
            (acc.m3 / Math.pow(acc.m2, 1.5)) *
            Math.sqrt(n)
          : 0;
      const kurtosis =
        n >= 4 && acc.m2 > 0
          ? (((n - 1) * n * (n + 1) * acc.m4) / (acc.m2 * acc.m2) -
              3 * (n - 1) * (n - 1)) /
            ((n - 2) * (n - 3))
          : 0;
      const sorted = [...acc.samples].sort((a, b) => a - b);
      const q = (p: number) => {
        if (sorted.length === 0) return acc.mean;
        const pos = p * (sorted.length - 1);
        const lo = Math.floor(pos);
        const hi = Math.min(lo + 1, sorted.length - 1);
        return sorted[lo]! + (pos - lo) * (sorted[hi]! - sorted[lo]!);
      };
      return {
        variableId: symbol,
        variableName: symbol,
        variableSymbol: symbol,
        symbol,
        name: symbol,
        statistics: {
          count: acc.count,
          mean: acc.mean,
          variance,
          standardDeviation: std,
          standardError: se,
          min: acc.min,
          max: acc.max,
          range: acc.max - acc.min,
          median: q(0.5),
          q1: q(0.25),
          q3: q(0.75),
          iqr: q(0.75) - q(0.25),
          skewness,
          kurtosis,
          percentiles: {
            1: q(0.01),
            5: q(0.05),
            10: q(0.1),
            25: q(0.25),
            50: q(0.5),
            75: q(0.75),
            90: q(0.9),
            95: q(0.95),
            99: q(0.99),
          },
          confidenceInterval: {
            level: this.simConfig?.confidenceLevel ?? 0.95,
            lower: acc.mean - 1.96 * se,
            upper: acc.mean + 1.96 * se,
          },
        },
        histogram: { bins: [], min: acc.min, max: acc.max, binWidth: 0 },
        convergence: {
          iterations: [acc.count],
          runningMean: [acc.mean],
          runningStd: [std],
          confidenceLower: [acc.mean - 1.96 * se],
          confidenceUpper: [acc.mean + 1.96 * se],
        },
        samples: acc.samples,
      };
    });

    return {
      experimentId: this.model!.id,
      config: this.simConfig!,
      iterationsCompleted: this.completedIterations,
      executionTimeMs: Math.round(totalTime),
      outputs: outputs as unknown as SimulationResults["outputs"],
      metadata: {
        seed: this.simConfig!.seed!,
        samplingMethod: this.simConfig!.samplingMethod,
        timestamp: Date.now(),
        version: "1.0.0",
      },
    };
  }

  private shutdown(): void {
    this.isRunning = false;
    for (const worker of this.workers) {
      worker.postMessage({ type: "shutdown", payload: {} });
      worker.terminate();
    }
    this.workers = [];
  }

  /**
   * Get current progress
   */
  getProgress(): { overall: number; completed: number; total: number } {
    return {
      overall:
        this.totalIterations > 0
          ? this.completedIterations / this.totalIterations
          : 0,
      completed: this.completedIterations,
      total: this.totalIterations,
    };
  }

  /**
   * Terminate all workers
   */
  terminate(): void {
    this.shutdown();
  }
}

// ============================================================================
// Work Stealing Scheduler (for dynamic load balancing)
// ============================================================================

export class WorkStealingScheduler {
  private queues: BatchPayload[][] = [];
  private numWorkers: number;
  private stolenCount = 0;

  constructor(numWorkers: number) {
    this.numWorkers = numWorkers;
    this.queues = new Array(numWorkers).fill(null).map(() => []);
  }

  /**
   * Submit work to a worker's queue
   */
  submit(workerId: number, batch: BatchPayload): void {
    (this.queues[workerId] ??= []).push(batch);
  }

  /**
   * Get next batch for a worker (with work stealing)
   */
  getNextBatch(workerId: number): BatchPayload | null {
    // First try own queue
    const ownQueue = this.queues[workerId] ?? [];
    if (ownQueue.length > 0) {
      return ownQueue.shift()!;
    }

    // Steal from other workers (random victim)
    for (let attempts = 0; attempts < this.numWorkers; attempts++) {
      const victimId = (workerId + 1 + attempts) % this.numWorkers;
      if (victimId === workerId) continue;

      const victimQueue = this.queues[victimId] ?? [];
      if (victimQueue.length > 1) {
        // Steal half
        const stolen = victimQueue.splice(0, Math.ceil(victimQueue.length / 2));
        this.stolenCount++;
        if (stolen.length > 0) {
          const batch = stolen[0];
          if (batch !== undefined) return batch;
        }
      } else if (victimQueue.length === 1) {
        // Steal the last one
        this.stolenCount++;
        const batch = victimQueue.shift();
        if (batch !== undefined) return batch;
      }
    }

    return null;
  }

  getStolenCount(): number {
    return this.stolenCount;
  }

  getQueueSizes(): number[] {
    return this.queues.map((q) => q.length);
  }

  isEmpty(): boolean {
    return this.queues.every((q) => q.length === 0);
  }
}

// ============================================================================
// Distributed Executor (High-Level API)
// ============================================================================

export class DistributedExecutor {
  private pool: WorkerPool | null = null;
  private options: DistributedExecutorOptions;

  constructor(options: DistributedExecutorOptions) {
    this.options = options;
  }

  async execute(
    model: ExperimentModel,
    config: SimulationConfig,
  ): Promise<SimulationResults> {
    // Cap workers at available hardware concurrency
    const numWorkers = Math.min(
      this.options.workerPool.numWorkers,
      navigator.hardwareConcurrency || 4,
    );

    this.pool = new WorkerPool({
      ...this.options.workerPool,
      numWorkers,
    });

    await this.pool.initialize(model, config);

    if (this.options.onProgress) {
      this.pool["onProgress"] = this.options.onProgress;
    }
    if (this.options.onBatchComplete) {
      this.pool["onBatchComplete"] = this.options.onBatchComplete;
    }

    return this.pool.execute();
  }

  getProgress() {
    return this.pool?.getProgress() ?? { overall: 0, completed: 0, total: 0 };
  }

  terminate() {
    this.pool?.terminate();
    this.pool = null;
  }
}

// ============================================================================
// Web Worker Entry Point (for use in worker scripts)
// ============================================================================

export function createWorkerEntryPoint(): void {
  let executor: SimulationExecutor | null = null;
  let model: ExperimentModel | null = null;
  let config: SimulationConfig | null = null;
  let workerId = 0;
  let totalWorkers = 1;

  self.onmessage = async (event: MessageEvent<WorkerMessage>) => {
    const { type, payload } = event.data;

    switch (type) {
      case "init":
        await handleInit(payload);
        break;
      case "batch":
        await handleBatch(payload);
        break;
      case "shutdown":
        self.close();
        break;
    }
  };

  async function handleInit(payload: WorkerInitPayload): Promise<void> {
    model = payload.model;
    config = payload.config;
    workerId = payload.workerId;
    totalWorkers = payload.totalWorkers;

    executor = new SimulationExecutor();

    // Signal ready
    self.postMessage({
      type: "result",
      payload: { initialized: true, workerId },
    });
  }

  async function handleBatch(payload: BatchPayload): Promise<void> {
    if (!executor || !model || !config) return;

    const startTime = performance.now();

    // Create a sub-config for this batch
    const batchConfig: SimulationConfig = {
      ...config,
      iterations: payload.batchSize,
      seed: payload.seed,
    };

    // Execute batch
    const results = await executor.execute(model, batchConfig);

    // Extract accumulator states
    const accumulatorStates = new Float64Array(0); // Simplified

    self.postMessage({
      type: "result",
      payload: {
        batchId: payload.batchId,
        workerId,
        completed: payload.batchSize,
        accumulatorState: accumulatorStates,
        executionTimeMs: performance.now() - startTime,
      },
    });
  }
}

// ============================================================================
// Factory Functions
// ============================================================================

export function createDistributedExecutor(
  numWorkers?: number,
  workerScript: string = "/distributed-worker.js",
): DistributedExecutor {
  return new DistributedExecutor({
    workerPool: {
      numWorkers: numWorkers ?? (navigator.hardwareConcurrency || 4),
      useSharedMemory: typeof SharedArrayBuffer !== "undefined",
      batchSize: 10000,
      checkpointInterval: 100000,
      maxRetries: 3,
      workerScript,
    },
  });
}

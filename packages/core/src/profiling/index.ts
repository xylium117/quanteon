/**
 * Profiling & Auto-Tuning Infrastructure
 *
 * Provides:
 * - Performance profiling with flamegraph support
 * - Microbenchmarks for hot paths (RNG, Welford, portfolio math, expression evaluation)
 * - Auto-tuning for optimal batch sizes, worker counts, SIMD/WASM/GPU backend selection
 * - Integration with Chrome DevTools Performance API
 */

import { StatisticalAccumulator } from "../statistics/accumulator";
import { SimdBackend, getSimdBackend } from "../simd";
import { getGlobalJIT, JITEvaluator } from "../jit/expressionJIT";
import { ExpressionNode, EvaluationContext } from "../types";

// ============================================================================
// Types
// ============================================================================

export interface ProfileEvent {
  name: string;
  category: ProfileCategory;
  startTime: number;
  endTime: number;
  duration: number;
  metadata?: Record<string, any>;
  stackTrace?: string[];
}

export type ProfileCategory =
  | "rng"
  | "welford"
  | "portfolio"
  | "expression"
  | "simulation"
  | "gpu"
  | "memory"
  | "jit"
  | "distributed"
  | "custom";

export interface ProfileSession {
  id: string;
  name: string;
  startTime: number;
  endTime?: number;
  events: ProfileEvent[];
  metadata: Record<string, any>;
}

export interface BenchmarkResult {
  name: string;
  category: ProfileCategory;
  iterations: number;
  totalTimeMs: number;
  meanTimeUs: number;
  medianTimeUs: number;
  minTimeUs: number;
  maxTimeUs: number;
  stdDevUs: number;
  throughputPerSec: number;
  metadata?: Record<string, any>;
}

export interface AutoTuneConfig {
  targetBackend: "auto" | "scalar" | "wasm-simd" | "gpu";
  targetIterations: number;
  maxTimeMs: number;
  warmupIterations: number;
}

export interface AutoTuneResult {
  optimalBatchSize: number;
  optimalWorkerCount: number;
  optimalBackend: SimdBackend;
  estimatedThroughput: number;
  benchmarkResults: BenchmarkResult[];
}

// ============================================================================
// Profiler Class
// ============================================================================

export class Profiler {
  private currentSession: ProfileSession | null = null;
  private enabled = false;
  private maxEvents = 10000;
  private eventBuffer: ProfileEvent[] = [];
  private usePerformanceObserver = false;

  constructor(options: { enabled?: boolean; maxEvents?: number } = {}) {
    this.enabled = options.enabled ?? true;
    this.maxEvents = options.maxEvents ?? 10000;

    // Check for PerformanceObserver support
    if (typeof PerformanceObserver !== "undefined") {
      this.usePerformanceObserver = true;
    }
  }

  /**
   * Start a new profiling session
   */
  startSession(name: string, metadata: Record<string, any> = {}): string {
    const id = `session_${Date.now()}_${Math.random().toString(36).slice(2)}`;
    this.currentSession = {
      id,
      name,
      startTime: performance.now(),
      events: [],
      metadata,
    };
    return id;
  }

  /**
   * End the current profiling session
   */
  endSession(): ProfileSession | null {
    if (!this.currentSession) return null;

    this.currentSession.endTime = performance.now();
    const session = this.currentSession;
    this.currentSession = null;
    return session;
  }

  /**
   * Record a profile event manually
   */
  recordEvent(
    name: string,
    category: ProfileCategory,
    startTime: number,
    endTime: number,
    metadata?: Record<string, any>,
  ): void {
    if (!this.enabled) return;

    const event: ProfileEvent = {
      name,
      category,
      startTime,
      endTime,
      duration: endTime - startTime,
      metadata,
    };

    if (this.currentSession) {
      this.currentSession.events.push(event);
      if (this.currentSession.events.length > this.maxEvents) {
        this.currentSession.events.shift();
      }
    } else {
      this.eventBuffer.push(event);
      if (this.eventBuffer.length > this.maxEvents) {
        this.eventBuffer.shift();
      }
    }
  }

  /**
   * Time a synchronous function
   */
  timeSync<T>(
    name: string,
    category: ProfileCategory,
    fn: () => T,
    metadata?: Record<string, any>,
  ): T {
    const start = performance.now();
    try {
      return fn();
    } finally {
      const end = performance.now();
      this.recordEvent(name, category, start, end, metadata);
    }
  }

  /**
   * Time an asynchronous function
   */
  async timeAsync<T>(
    name: string,
    category: ProfileCategory,
    fn: () => Promise<T>,
    metadata?: Record<string, any>,
  ): Promise<T> {
    const start = performance.now();
    try {
      return await fn();
    } finally {
      const end = performance.now();
      this.recordEvent(name, category, start, end, metadata);
    }
  }

  /**
   * Create a scoped timer (RAII pattern)
   */
  scope(
    name: string,
    category: ProfileCategory,
    metadata?: Record<string, any>,
  ): ProfileScope {
    return new ProfileScope(this, name, category, metadata);
  }

  /**
   * Get current session events
   */
  getEvents(): ProfileEvent[] {
    return this.currentSession?.events ?? this.eventBuffer;
  }

  /**
   * Export as Chrome DevTools trace format
   */
  exportChromeTrace(): string {
    const events = this.getEvents();
    const traceEvents = events.map((e) => ({
      name: e.name,
      cat: e.category,
      ph: "X", // Complete event
      ts: e.startTime * 1000, // Convert to microseconds
      dur: e.duration * 1000,
      pid: 1,
      tid: 1,
      args: e.metadata || {},
    }));

    return JSON.stringify({ traceEvents }, null, 2);
  }

  /**
   * Export as flamegraph-compatible format
   */
  exportFlamegraph(): string {
    const events = this.getEvents();
    // Group by stack trace (simplified - real impl would capture actual stacks)
    const stacks = new Map<string, number>();

    for (const event of events) {
      const key = `${event.category}:${event.name}`;
      stacks.set(key, (stacks.get(key) || 0) + event.duration);
    }

    // Format: func_a;func_b;func_c duration
    const lines: string[] = [];
    for (const [key, duration] of stacks.entries()) {
      lines.push(`${key} ${duration.toFixed(3)}`);
    }

    return lines.join("\n");
  }

  /**
   * Get summary statistics by category
   */
  getCategoryStats(): Record<
    ProfileCategory,
    { count: number; totalTime: number; avgTime: number }
  > {
    const events = this.getEvents();
    const stats: Record<string, { count: number; totalTime: number }> = {};

    for (const event of events) {
      const cat = event.category;
      if (!stats[cat]) stats[cat] = { count: 0, totalTime: 0 };
      stats[cat].count++;
      stats[cat].totalTime += event.duration;
    }

    const result: Record<
      ProfileCategory,
      { count: number; totalTime: number; avgTime: number }
    > = {} as any;
    for (const [cat, data] of Object.entries(stats)) {
      result[cat as ProfileCategory] = {
        count: data.count,
        totalTime: data.totalTime,
        avgTime: data.totalTime / data.count,
      };
    }

    return result;
  }

  enable(): void {
    this.enabled = true;
  }

  disable(): void {
    this.enabled = false;
  }

  isEnabled(): boolean {
    return this.enabled;
  }

  clear(): void {
    this.eventBuffer = [];
    if (this.currentSession) {
      this.currentSession.events = [];
    }
  }
}

// ============================================================================
// Profile Scope (RAII timer)
// ============================================================================

export class ProfileScope {
  private profiler: Profiler;
  private name: string;
  private category: ProfileCategory;
  private metadata?: Record<string, any>;
  private startTime: number;
  private ended = false;

  constructor(
    profiler: Profiler,
    name: string,
    category: ProfileCategory,
    metadata?: Record<string, any>,
  ) {
    this.profiler = profiler;
    this.name = name;
    this.category = category;
    this.metadata = metadata;
    this.startTime = performance.now();
  }

  end(): void {
    if (this.ended) return;
    this.ended = true;
    const endTime = performance.now();
    this.profiler.recordEvent(
      this.name,
      this.category,
      this.startTime,
      endTime,
      this.metadata,
    );
  }
}

// ============================================================================
// Global Profiler Instance
// ============================================================================

let globalProfiler: Profiler | null = null;

export function getGlobalProfiler(options?: {
  enabled?: boolean;
  maxEvents?: number;
}): Profiler {
  if (!globalProfiler) {
    globalProfiler = new Profiler(options);
  }
  return globalProfiler;
}

export function setGlobalProfiler(profiler: Profiler): void {
  globalProfiler = profiler;
}

// ============================================================================
// Microbenchmarks
// ============================================================================

export class BenchmarkRunner {
  private profiler: Profiler;

  constructor(profiler?: Profiler) {
    this.profiler = profiler || getGlobalProfiler();
  }

  /**
   * Run a microbenchmark
   */
  async runBenchmark(
    name: string,
    category: ProfileCategory,
    fn: () => void | Promise<void>,
    options: {
      iterations?: number;
      warmupIterations?: number;
      maxTimeMs?: number;
    } = {},
  ): Promise<BenchmarkResult> {
    const iterations = options.iterations ?? 1000;
    const warmupIterations =
      options.warmupIterations ?? Math.min(100, iterations / 10);
    const maxTimeMs = options.maxTimeMs ?? 30000;

    // Warmup
    for (let i = 0; i < warmupIterations; i++) {
      await fn();
    }

    // Timed runs
    const times: number[] = [];
    const startTime = performance.now();

    for (let i = 0; i < iterations; i++) {
      const iterStart = performance.now();
      await fn();
      const iterEnd = performance.now();
      times.push(iterEnd - iterStart);

      // Check time budget
      if (performance.now() - startTime > maxTimeMs) {
        break;
      }
    }

    // Calculate statistics
    const sortedTimes = [...times].sort((a, b) => a - b);
    const totalTimeMs = sortedTimes.reduce((a, b) => a + b, 0);
    const meanTimeMs =
      sortedTimes.length > 0 ? totalTimeMs / sortedTimes.length : 0;
    let medianTimeMs = 0;
    let minTimeMs = 0;
    let maxTimeMs_ = 0;

    if (sortedTimes.length > 0) {
      medianTimeMs = sortedTimes[Math.floor(sortedTimes.length / 2)]!;
      minTimeMs = sortedTimes[0]!;
      maxTimeMs_ = sortedTimes[sortedTimes.length - 1]!;
    }

    // Standard deviation
    const variance =
      sortedTimes.length > 0
        ? sortedTimes.reduce((sum, t) => sum + Math.pow(t - meanTimeMs, 2), 0) /
          sortedTimes.length
        : 0;
    const stdDevMs = Math.sqrt(variance);

    return {
      name,
      category,
      iterations: sortedTimes.length,
      totalTimeMs,
      meanTimeUs: meanTimeMs * 1000,
      medianTimeUs: medianTimeMs * 1000,
      minTimeUs: minTimeMs * 1000,
      maxTimeUs: maxTimeMs_ * 1000,
      stdDevUs: stdDevMs * 1000,
      throughputPerSec:
        sortedTimes.length > 0 ? sortedTimes.length / (totalTimeMs / 1000) : 0,
    };
  }

  /**
   * Benchmark RNG generation
   */
  async benchmarkRNG(
    backend: SimdBackend | string,
    batchSize: number = 10000,
  ): Promise<BenchmarkResult> {
    const { createRNG } = await import("../random/rng");
    const { simdNormalBatch } = await import("../simd");

    // Set the backend for this benchmark
    if (typeof backend === "string") {
      const { setSimdBackend } = await import("../simd");
      setSimdBackend(backend as any);
    }

    const rng = createRNG(42);

    return this.runBenchmark(
      `RNG_${backend}_batch${batchSize}`,
      "rng",
      () => {
        simdNormalBatch(batchSize, rng);
      },
      { iterations: 100 },
    );
  }

  /**
   * Benchmark Welford accumulation
   */
  async benchmarkWelford(
    backend: SimdBackend | string,
    batchSize: number = 10000,
  ): Promise<BenchmarkResult> {
    const { simdWelfordBatch } = await import("../simd");
    const { createRNG } = await import("../random/rng");
    const { simdNormalBatch } = await import("../simd");

    // Set the backend for this benchmark
    if (typeof backend === "string") {
      const { setSimdBackend } = await import("../simd");
      setSimdBackend(backend as any);
    }

    const rng = createRNG(42);
    const data = simdNormalBatch(batchSize, rng);
    const mean = 0;
    const m2 = 0;
    const m3 = 0;
    const m4 = 0;
    const count = 0;

    return this.runBenchmark(
      `Welford_${backend}_batch${batchSize}`,
      "welford",
      () => {
        simdWelfordBatch(mean, m2, m3, m4, data, count);
      },
      { iterations: 100 },
    );
  }

  /**
   * Benchmark portfolio variance computation
   */
  async benchmarkPortfolioVariance(
    backend: SimdBackend | string,
    nAssets: number = 100,
  ): Promise<BenchmarkResult> {
    const { simdQuadraticForm } = await import("../simd");

    // Set the backend for this benchmark
    if (typeof backend === "string") {
      const { setSimdBackend } = await import("../simd");
      setSimdBackend(backend as any);
    }

    const weights = new Float64Array(nAssets).fill(1 / nAssets);
    const cov = new Float64Array(nAssets * nAssets);
    for (let i = 0; i < nAssets * nAssets; i++) cov[i] = Math.random() * 0.01;

    return this.runBenchmark(
      `PortfolioVar_${backend}_n${nAssets}`,
      "portfolio",
      () => {
        simdQuadraticForm(weights, cov, nAssets);
      },
      { iterations: 100 },
    );
  }

  /**
   * Benchmark expression evaluation (interpreter vs JIT)
   */
  async benchmarkExpression(
    expression: ExpressionNode,
    context: EvaluationContext,
    useJIT: boolean = false,
  ): Promise<BenchmarkResult> {
    const { evaluateNode } = await import("../expression/parser");
    const { getGlobalJIT } = await import("../jit/expressionJIT");

    const name = useJIT
      ? `Expression_JIT_${expression.type}`
      : `Expression_Interp_${expression.type}`;
    const category: ProfileCategory = "expression";

    if (useJIT) {
      const jit = getGlobalJIT();
      const fn = await jit.getFunction(expression);

      return this.runBenchmark(
        name,
        category,
        () => {
          fn(context);
        },
        { iterations: 10000 },
      );
    } else {
      return this.runBenchmark(
        name,
        category,
        () => {
          evaluateNode(expression, context);
        },
        { iterations: 10000 },
      );
    }
  }

  /**
   * Run full benchmark suite
   */
  async runFullSuite(
    backends: (SimdBackend | string)[] = ["scalar", "wasm-simd"],
  ): Promise<BenchmarkResult[]> {
    const results: BenchmarkResult[] = [];

    for (const backend of backends) {
      // RNG benchmarks
      results.push(await this.benchmarkRNG(backend, 10000));
      results.push(await this.benchmarkRNG(backend, 100000));

      // Welford benchmarks
      results.push(await this.benchmarkWelford(backend, 10000));
      results.push(await this.benchmarkWelford(backend, 100000));

      // Portfolio benchmarks
      results.push(await this.benchmarkPortfolioVariance(backend, 50));
      results.push(await this.benchmarkPortfolioVariance(backend, 200));
    }

    return results;
  }
}

// ============================================================================
// Auto-Tuner
// ============================================================================

export class AutoTuner {
  private profiler: Profiler;
  private benchmarkRunner: BenchmarkRunner;

  constructor(profiler?: Profiler) {
    this.profiler = profiler || getGlobalProfiler();
    this.benchmarkRunner = new BenchmarkRunner(this.profiler);
  }

  /**
   * Auto-tune for optimal configuration
   */
  async tune(config: AutoTuneConfig): Promise<AutoTuneResult> {
    const backends: (SimdBackend | string)[] =
      config.targetBackend === "auto"
        ? ["scalar", "wasm-simd"]
        : [config.targetBackend];

    const results: BenchmarkResult[] = [];

    // Test different batch sizes
    const batchSizes = [1000, 10000, 50000, 100000, 500000];
    const workerCounts = [1, 2, 4, 8, navigator.hardwareConcurrency || 4];

    let bestThroughput = 0;
    let optimalBatchSize = 10000;
    let optimalWorkerCount = 1;
    let optimalBackend: SimdBackend | string = "scalar";

    for (const backend of backends) {
      for (const batchSize of batchSizes) {
        // Benchmark RNG as proxy for overall throughput
        const rngResult = await this.benchmarkRunner.benchmarkRNG(
          backend,
          batchSize,
        );

        // Benchmark Welford
        const welfordResult = await this.benchmarkRunner.benchmarkWelford(
          backend,
          batchSize,
        );

        // Combined throughput estimate
        const combinedThroughput = Math.min(
          rngResult.throughputPerSec,
          welfordResult.throughputPerSec,
        );

        results.push(rngResult, welfordResult);

        if (combinedThroughput > bestThroughput) {
          bestThroughput = combinedThroughput;
          optimalBatchSize = batchSize;
          optimalBackend = backend;
        }
      }
    }

    // For worker count, we'd need to test distributed execution
    // Simplified: use hardware concurrency
    optimalWorkerCount = navigator.hardwareConcurrency || 4;

    return {
      optimalBatchSize,
      optimalWorkerCount,
      optimalBackend: optimalBackend as SimdBackend,
      estimatedThroughput: bestThroughput,
      benchmarkResults: results,
    };
  }

  /**
   * Quick tune for a specific workload
   */
  async quickTune(
    workloadType: "rng" | "welford" | "portfolio" | "expression",
    backend?: SimdBackend | string,
  ): Promise<{ batchSize: number; backend: SimdBackend | string }> {
    const backends: (SimdBackend | string)[] = backend
      ? [backend]
      : ["scalar", "wasm-simd"];
    const batchSizes = [1000, 10000, 50000, 100000, 500000];

    let best = {
      batchSize: 10000,
      backend: "scalar" as SimdBackend | string,
      throughput: 0,
    };

    for (const b of backends) {
      for (const batchSize of batchSizes) {
        let result: BenchmarkResult;

        switch (workloadType) {
          case "rng":
            result = await this.benchmarkRunner.benchmarkRNG(b, batchSize);
            break;
          case "welford":
            result = await this.benchmarkRunner.benchmarkWelford(b, batchSize);
            break;
          case "portfolio":
            result = await this.benchmarkRunner.benchmarkPortfolioVariance(
              b,
              100,
            );
            break;
          case "expression":
            // Would need an expression to benchmark
            continue;
        }

        if (result.throughputPerSec > best.throughput) {
          best = { batchSize, backend: b, throughput: result.throughputPerSec };
        }
      }
    }

    return { batchSize: best.batchSize, backend: best.backend };
  }
}

// ============================================================================
// Performance Markers (for integration with browser Performance API)
// ============================================================================

export function markStart(name: string): void {
  if (typeof performance !== "undefined" && performance.mark) {
    performance.mark(`${name}-start`);
  }
}

export function markEnd(name: string): void {
  if (typeof performance !== "undefined" && performance.mark) {
    performance.mark(`${name}-end`);
    performance.measure(name, `${name}-start`, `${name}-end`);
  }
}

export function measure(
  name: string,
  startMark: string,
  endMark: string,
): number {
  if (typeof performance !== "undefined" && performance.measure) {
    performance.measure(name, startMark, endMark);
    const entries = performance.getEntriesByName(name, "measure");
    if (entries.length > 0) {
      const entry = entries[entries.length - 1];
      if (entry) return entry.duration;
    }
  }
  return 0;
}

export function getPerformanceEntries(): PerformanceEntry[] {
  if (typeof performance !== "undefined") {
    return performance.getEntries();
  }
  return [];
}

export function clearPerformanceMarks(): void {
  if (typeof performance !== "undefined") {
    performance.clearMarks();
    performance.clearMeasures();
  }
}

// Benchmarks
export * from "./benchmarks";

/**
 * Performance Telemetry Integration Demo
 *
 * Demonstrates the complete performance optimization pipeline:
 * - SIMD/WASM SIMD Acceleration
 * - Zero-Copy Architecture
 * - JIT Compilation
 * - Distributed Execution
 * - Profiling & Auto-Tuning
 */

import {
  // Core types
  ExperimentModel,
  SimulationConfig,
  EvaluationContext,
  RandomVariable,
  DeterministicParameter,
  OutputVariable,
} from "./types";

import {
  // SIMD
  getSimdBackend,
  isSimdSupported,
  getSimdInfo,
  simdUniformBatch,
  simdNormalBatch,
  simdWelfordBatch,
  simdQuadraticForm,
} from "./simd";

import {
  // Memory
  createSimulationBatchBuffer,
  Float64ArrayPool,
  RingBuffer,
  RingBufferConfig,
  SimulationBatchLayout,
} from "./memory";

import {
  // JIT
  getGlobalJIT,
  getJITIntegratedEvaluator,
  getSimulationJITIntegration,
  JITIntegratedEvaluator,
  SimulationJITIntegration,
  HotPathDetector,
} from "./jit";

import {
  // Distributed
  getDistributedSimulationExecutor,
  DistributedSimulationExecutor,
  createDistributedSimulationExecutor,
  SharedMemoryBatchProcessor,
} from "./distributed";

import {
  // Profiling
  getGlobalProfiler,
  Profiler,
  ComprehensiveBenchmarkSuite,
  AutoTuner,
  AutoTuneConfig,
  markStart,
  markEnd,
} from "./profiling";

import { parseExpression, BUILTIN_FUNCTIONS } from "./expression/parser";
import { defaultSimulationExecutor } from "./engine/executor";
import { StatisticalAccumulator } from "./statistics/accumulator";
import { createRNG } from "./random/rng";

// ============================================================================
// Demo: Complete Performance Pipeline
// ============================================================================

export async function runTelemetryDemo(): Promise<void> {
  console.log("=".repeat(60));
  console.log("QUANTEON PERFORMANCE TELEMETRY DEMO");
  console.log("=".repeat(60));

  // ---------------------------------------------------------------------------
  // 1. SIMD/WASM SIMD Acceleration
  // ---------------------------------------------------------------------------
  console.log("\n[1] SIMD/WASM SIMD Acceleration");
  console.log("-".repeat(40));

  const backend = getSimdBackend();
  const simdInfo = getSimdInfo();
  console.log(`  Active backend: ${simdInfo.backend}`);
  console.log(`  SIMD supported: ${simdInfo.simdSupported}`);

  // Quick SIMD ops demo
  const n = 10000;
  const rng = createRNG(42);
  const data = simdUniformBatch(n, rng);
  const normal = simdNormalBatch(n, rng);
  console.log(`  Generated ${n} uniform + normal variates`);

  // Welford batch
  const welfordResult = simdWelfordBatch(0, 0, 0, 0, data, 0);
  console.log(
    `  Welford: mean=${welfordResult.mean.toFixed(6)}, var=${(welfordResult.m2 / welfordResult.n).toFixed(6)}`,
  );

  // Quadratic form
  const x = new Float64Array([1, 2, 3]);
  const A = new Float64Array([1, 0.5, 0.2, 0.5, 1, 0.3, 0.2, 0.3, 1]);
  const quadResult = simdQuadraticForm(x, A, 3);
  console.log(`  Quadratic form result: ${quadResult.toFixed(6)}`);

  // ---------------------------------------------------------------------------
  // 2. Zero-Copy Architecture
  // ---------------------------------------------------------------------------
  console.log("\n[2] Zero-Copy Architecture");
  console.log("-".repeat(40));

  // Memory pool
  const pool = new Float64ArrayPool({
    initialSize: 10,
    maxSize: 1000,
  });
  const arr = pool.acquire(1000);
  arr.fill(1.5);
  console.log(`  Pool: acquired ${arr.length} elements`);
  pool.release(arr);
  const poolStats = pool.getStats();
  console.log(`  Pool stats: totalAllocated=${poolStats.totalAllocated}`);

  // Ring buffer
  const ringConfig: RingBufferConfig = { capacity: 1024, elementSize: 8 };
  const ring = new RingBuffer(ringConfig);
  const testData = new Float64Array([1, 2, 3, 4, 5]);
  ring.tryPush(testData);
  const outBuffer = new Float64Array(5);
  ring.tryPop(outBuffer);
  console.log(`  Ring buffer: wrote 5, read ${outBuffer.length}`);

  // Structured simulation buffer
  const { buffer, layout } = createSimulationBatchBuffer(1000, 5, 3, true);
  console.log(
    `  SharedArrayBuffer: ${buffer.byteLength} bytes, uniformMatrix=${layout.uniformMatrix.length}, outputMatrix=${layout.outputMatrix.length}`,
  );

  // ---------------------------------------------------------------------------
  // 3. JIT Compilation
  // ---------------------------------------------------------------------------
  console.log("\n[3] JIT Compilation");
  console.log("-".repeat(40));

  const jitEvaluator = getJITIntegratedEvaluator({
    enableAutoCompile: true,
    warmThreshold: 10,
    hotThreshold: 1000,
  });

  // Parse some expressions
  const expressions = [
    "x + y * z",
    "exp(-r * T) * max(0, S - K)",
    "S * N(d1) - K * exp(-r * T) * N(d2)",
  ];

  const context: EvaluationContext = {
    variables: {
      x: 1,
      y: 2,
      z: 3,
      S: 100,
      K: 100,
      r: 0.05,
      T: 1,
      d1: 0.5,
      d2: 0.4,
    },
    functions: { ...BUILTIN_FUNCTIONS },
    randomVariables: {},
  };

  // Warmup and evaluate
  for (const exprStr of expressions) {
    const expr = parseExpression(exprStr).ast;
    await jitEvaluator.precompile(expr);

    // Run a few times to trigger JIT
    for (let i = 0; i < 20; i++) {
      await jitEvaluator.evaluate(expr, context);
    }
  }

  const stats = jitEvaluator.getStats();
  console.log(
    `  JIT Stats: compilations=${stats.totalCompilations}, cacheHitRate=${(stats.cacheHitRate * 100).toFixed(1)}%`,
  );
  console.log(`  Tier distribution:`, stats.tierDistribution);

  // Hot path detection
  const detector = new HotPathDetector(5);
  for (const exprStr of expressions) {
    const expr = parseExpression(exprStr).ast;
    for (let i = 0; i < 10; i++) {
      const start = performance.now();
      await jitEvaluator.evaluate(expr, context);
      detector.record(exprStr, performance.now() - start);
    }
  }
  console.log(`  Hot paths detected:`, detector.getHotPaths().length);

  // Simulation JIT integration
  const simJIT = getSimulationJITIntegration(jitEvaluator, {
    enableForPayoffEvaluation: true,
    enableForGreeks: true,
    warmupIterations: 50,
  });

  simJIT.registerPayoff("european_call", "exp(-r * T) * max(0, S - K)");
  simJIT.registerGreeks("bs_greeks", [
    "N(d1)", // delta
    "K * T * exp(-r*T) * n(d2)", // theta (simplified)
    "S * sqrt(T) * n(d1)", // vega
  ]);

  await simJIT.warmup(context);
  console.log(`  Simulation JIT warmed up`);

  // ---------------------------------------------------------------------------
  // 4. Distributed Execution
  // ---------------------------------------------------------------------------
  console.log("\n[4] Distributed Execution");
  console.log("-".repeat(40));

  // Create a simple model for distributed execution
  const model: ExperimentModel = {
    id: "distributed_demo",
    name: "Distributed GBM Demo",
    description: "Geometric Brownian Motion for distributed execution demo",
    createdAt: Date.now(),
    updatedAt: Date.now(),
    version: 1,
    variables: [
      {
        id: "v1",
        name: "z",
        symbol: "z",
        distribution: "normal",
        parameters: { mean: 0, std: 1 },
        description: "Random normal",
      },
    ],
    parameters: [
      {
        id: "p1",
        name: "S0",
        symbol: "S0",
        value: 100,
        description: "Initial stock price",
      },
      { id: "p2", name: "mu", symbol: "mu", value: 0.05, description: "Drift" },
      {
        id: "p3",
        name: "sigma",
        symbol: "sigma",
        value: 0.2,
        description: "Volatility",
      },
      {
        id: "p4",
        name: "T",
        symbol: "T",
        value: 1,
        description: "Time to maturity",
      },
    ],
    expressions: [
      {
        id: "e1",
        name: "Terminal Price",
        symbol: "ST",
        formula: "S0 * exp((mu - 0.5*sigma^2)*T + sigma*sqrt(T)*z)",
        dependencies: ["S0", "mu", "sigma", "T", "z"],
        description: "GBM terminal price",
      },
    ],
    outputVariables: [
      {
        id: "o1",
        name: "ST",
        symbol: "ST",
        expressionId: "e1",
        description: "Terminal stock price",
      },
    ],
    constraints: [],
  };

  const distConfig: SimulationConfig = {
    iterations: 50000,
    samplingMethod: "monte-carlo",
    seed: 42,
    executionMode: "async",
    confidenceLevel: 0.95,
    batchSize: 10000,
  };

  // Note: Actual distributed execution requires Web Workers setup
  // This shows the API structure
  const distExecutor = createDistributedSimulationExecutor(
    4,
    "/distributed-worker.js",
    distConfig,
  );

  console.log(`  Distributed executor created with 4 workers`);
  console.log(`  Shared memory: ${typeof SharedArrayBuffer !== "undefined"}`);
  console.log(`  Batch size: 10000`);

  // Shared memory batch processor
  const batchProcessor = new SharedMemoryBatchProcessor({
    batchSize: 10000,
    numVariables: 5,
    numOutputs: 1,
    useFloat32: false,
  });
  console.log(`  Shared memory batch processor ready`);

  // ---------------------------------------------------------------------------
  // 5. Profiling & Auto-Tuning
  // ---------------------------------------------------------------------------
  console.log("\n[5] Profiling & Auto-Tuning");
  console.log("-".repeat(40));

  const profiler = getGlobalProfiler({ enabled: true });

  // Profile a simulation run
  profiler.startSession("telemetry_demo");

  markStart("simulation_run");
  const results = await defaultSimulationExecutor.execute(model, {
    iterations: 10000,
    samplingMethod: "monte-carlo",
    seed: 42,
    executionMode: "async",
    confidenceLevel: 0.95,
    batchSize: 1000,
  });
  markEnd("simulation_run");

  const session = profiler.endSession();
  console.log(`  Profiled session: ${session?.events.length || 0} events`);

  if (session) {
    const catStats = profiler.getCategoryStats();
    console.log(`  Category stats:`, Object.keys(catStats));

    // Export trace for Chrome DevTools
    const trace = profiler.exportChromeTrace();
    console.log(`  Chrome trace: ${trace.length} chars`);

    // Export flamegraph
    const flamegraph = profiler.exportFlamegraph();
    console.log(`  Flamegraph: ${flamegraph.split("\n").length} entries`);
  }

  // Auto-tuning
  console.log("\n  Running auto-tuner...");
  const tuner = new AutoTuner(profiler);
  const tuneConfig: AutoTuneConfig = {
    targetBackend: "auto",
    targetIterations: 100000,
    maxTimeMs: 10000,
    warmupIterations: 10,
  };

  // Note: Full auto-tune takes time, doing quick tune instead
  const quickTune = await tuner.quickTune("rng");
  console.log(
    `  Quick tune (RNG): batchSize=${quickTune.batchSize}, backend=${quickTune.backend}`,
  );

  // Comprehensive benchmarks
  console.log("\n  Running comprehensive benchmarks...");
  const benchmarkSuite = new ComprehensiveBenchmarkSuite({
    backends: ["scalar", "wasm-simd"],
    iterations: {
      rng: 5,
      welford: 5,
      portfolio: 5,
      expression: 100,
      simulation: 1,
    },
    batchSizes: [1000, 10000],
    portfolioSizes: [50, 100],
    warmupIterations: 3,
    maxTimePerBenchmarkMs: 3000,
  });

  // Run a subset for demo
  const rngResults = await benchmarkSuite.runAll();
  console.log(`  Completed ${rngResults.length} benchmarks`);

  // Print results
  for (const r of rngResults) {
    console.log(
      `    ${r.name}: ${r.meanTimeUs.toFixed(2)} µs (${(r.throughputPerSec / 1e6).toFixed(2)} M/s)`,
    );
  }

  console.log("\n" + "=".repeat(60));
  console.log("TELEMETRY DEMO COMPLETE");
  console.log("=".repeat(60));
}

// ============================================================================
// Export for external use
// ============================================================================

export type {
  // Re-export key types
  ExperimentModel,
  SimulationConfig,
  EvaluationContext,
  RandomVariable,
  DeterministicParameter,
  OutputVariable,
  StatisticalAccumulator,
};

// Re-export all performance modules
export * from "./simd";
export * from "./memory";
export * from "./jit";
export * from "./distributed";
export * from "./profiling";

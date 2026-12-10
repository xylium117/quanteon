/**
 * Comprehensive Benchmark Suite
 *
 * Compares performance across different backends:
 * - Scalar (plain JavaScript)
 * - WASM SIMD (f64x2)
 * - GPU/WebGPU (when available)
 *
 * Benchmarks key hot paths:
 * - RNG generation
 * - Welford online algorithm
 * - Portfolio math (quadratic form, covariance operations)
 * - Expression evaluation (interpreter vs JIT)
 * - Monte Carlo simulation end-to-end
 */

import { BenchmarkRunner, BenchmarkResult } from "./index";
import { getSimdBackend, getSimdInfo, setSimdBackend } from "../simd";
import {
  ExpressionNode,
  EvaluationContext,
  SimulationConfig,
  ExperimentModel,
  DeterministicParameter,
  ParsedExpression,
} from "../types";
import { parseExpression } from "../expression/parser";
import { defaultSimulationExecutor } from "../engine/executor";
import { getGlobalJIT } from "../jit/expressionJIT";
import { getGlobalProfiler } from "./index";

// Backend name type
type BackendName = "scalar" | "wasm-simd" | "gpu";

// ============================================================================
// Benchmark Suite Configuration
// ============================================================================

export interface BenchmarkSuiteConfig {
  backends: BackendName[];
  iterations: {
    rng: number;
    welford: number;
    portfolio: number;
    expression: number;
    simulation: number;
  };
  batchSizes: number[];
  portfolioSizes: number[];
  warmupIterations: number;
  maxTimePerBenchmarkMs: number;
}

export const DEFAULT_BENCHMARK_CONFIG: BenchmarkSuiteConfig = {
  backends: ["scalar", "wasm-simd"],
  iterations: {
    rng: 100,
    welford: 100,
    portfolio: 100,
    expression: 10000,
    simulation: 10,
  },
  batchSizes: [1000, 10000, 100000],
  portfolioSizes: [50, 100, 200],
  warmupIterations: 10,
  maxTimePerBenchmarkMs: 30000,
};

// ============================================================================
// Benchmark Suite
// ============================================================================

export class ComprehensiveBenchmarkSuite {
  private runner: BenchmarkRunner;
  private config: BenchmarkSuiteConfig;
  private results: BenchmarkResult[] = [];

  constructor(config: Partial<BenchmarkSuiteConfig> = {}) {
    this.config = { ...DEFAULT_BENCHMARK_CONFIG, ...config };
    this.runner = new BenchmarkRunner(getGlobalProfiler());
  }

  /**
   * Run all benchmarks
   */
  async runAll(): Promise<BenchmarkResult[]> {
    this.results = [];

    console.log("Starting comprehensive benchmark suite...");
    console.log("Backends:", this.config.backends);

    // Check available backends
    const availableBackends = this.config.backends.filter((b) =>
      this.isBackendAvailable(b),
    );
    console.log("Available backends:", availableBackends);

    for (const backend of availableBackends) {
      setSimdBackend(backend);
      console.log(`\n=== Benchmarking ${backend} ===`);

      // RNG benchmarks
      for (const batchSize of this.config.batchSizes) {
        console.log(`  RNG batch=${batchSize}...`);
        this.results.push(await this.runner.benchmarkRNG(backend, batchSize));
      }

      // Welford benchmarks
      for (const batchSize of this.config.batchSizes) {
        console.log(`  Welford batch=${batchSize}...`);
        this.results.push(
          await this.runner.benchmarkWelford(backend, batchSize),
        );
      }

      // Portfolio benchmarks
      for (const nAssets of this.config.portfolioSizes) {
        console.log(`  Portfolio n=${nAssets}...`);
        this.results.push(
          await this.runner.benchmarkPortfolioVariance(backend, nAssets),
        );
      }

      // Expression benchmarks
      console.log("  Expression evaluation...");
      await this.benchmarkExpressions(backend);
    }

    // Run JIT vs Interpreter comparison
    console.log("\n=== JIT vs Interpreter Comparison ===");
    await this.benchmarkJITvsInterpreter();

    // Run end-to-end simulation benchmarks
    console.log("\n=== End-to-End Simulation ===");
    await this.benchmarkSimulation();

    console.log("\n=== Benchmark Complete ===");
    this.printSummary();

    return this.results;
  }

  /**
   * Check if a backend is available
   */
  private isBackendAvailable(backend: BackendName): boolean {
    if (backend === "scalar") return true;
    if (backend === "wasm-simd") {
      // Check if WASM SIMD is supported
      try {
        return (
          typeof WebAssembly !== "undefined" &&
          typeof WebAssembly.validate === "function"
        );
      } catch {
        return false;
      }
    }
    if (backend === "gpu") {
      // Check if WebGPU is available
      return typeof navigator !== "undefined" && "gpu" in navigator;
    }
    return false;
  }

  /**
   * Benchmark expression evaluation (JIT vs Interpreter)
   */
  private async benchmarkExpressions(backend: BackendName): Promise<void> {
    const expressions: { name: string; expr: string }[] = [
      { name: "simple", expr: "x + y * z" },
      { name: "medium", expr: "sin(x) * cos(y) + exp(z)" },
      { name: "complex", expr: "max(0, S - K) * exp(-r * T)" },
      { name: "black_scholes", expr: "S * N(d1) - K * exp(-r * T) * N(d2)" },
      {
        name: "nested",
        expr: "exp(-r * T) * max(0, S * exp((r - 0.5*v^2)*T + v*sqrt(T)*z) - K)",
      },
    ];

    const context: EvaluationContext = {
      variables: {
        x: 1.5,
        y: 2.5,
        z: 0.5,
        S: 100,
        K: 100,
        r: 0.05,
        T: 1,
        v: 0.2,
      },
      functions: {},
      randomVariables: {},
    };

    // Add required functions
    const { BUILTIN_FUNCTIONS } = await import("../expression/parser");
    context.functions = { ...BUILTIN_FUNCTIONS };

    for (const { name, expr } of expressions) {
      const parsed = parseExpression(expr);
      const node = parsed.ast;

      // Interpreter
      const interpResult = await this.runner.benchmarkExpression(
        node,
        context,
        false,
      );
      interpResult.name = `Expr_Interp_${name}_${backend}`;
      this.results.push(interpResult);

      // JIT (if backend supports it)
      if (backend !== "scalar" || true) {
        // JIT works on all backends
        const jitResult = await this.runner.benchmarkExpression(
          node,
          context,
          true,
        );
        jitResult.name = `Expr_JIT_${name}_${backend}`;
        this.results.push(jitResult);
      }
    }
  }

  /**
   * Benchmark JIT vs Interpreter more thoroughly
   */
  private async benchmarkJITvsInterpreter(): Promise<void> {
    const jit = getGlobalJIT();
    const parsed = parseExpression(
      "exp(-r * T) * max(0, S * exp((r - 0.5*v^2)*T + v*sqrt(T)*z) - K)",
    );
    const node = parsed.ast;

    const context: EvaluationContext = {
      variables: { S: 100, K: 100, r: 0.05, T: 1, v: 0.2, z: 0.5 },
      functions: {},
      randomVariables: {},
    };

    const { BUILTIN_FUNCTIONS } = await import("../expression/parser");
    context.functions = { ...BUILTIN_FUNCTIONS };

    // Warm up JIT
    for (let i = 0; i < 1000; i++) {
      await jit.getFunction(node);
    }

    // Benchmark interpreter
    const { evaluateNode } = await import("../expression/parser");
    const interpResult = await this.runner.runBenchmark(
      "JIT_vs_Interp_Interpreter",
      "expression",
      () => {
        evaluateNode(node, context);
      },
      { iterations: 100000, warmupIterations: 1000 },
    );
    this.results.push(interpResult);

    // Benchmark JIT (after warmup)
    const fn = await jit.getFunction(node);
    const jitResult = await this.runner.runBenchmark(
      "JIT_vs_Interp_JIT",
      "expression",
      () => {
        fn(context);
      },
      { iterations: 100000, warmupIterations: 1000 },
    );
    this.results.push(jitResult);

    const speedup = interpResult.meanTimeUs / jitResult.meanTimeUs;
    console.log(`  JIT Speedup: ${speedup.toFixed(2)}x`);
  }

  /**
   * Benchmark end-to-end simulation
   */
  private async benchmarkSimulation(): Promise<void> {
    // Simple GBM model for benchmarking
    const model: ExperimentModel = {
      id: "bench_gbm",
      name: "Benchmark GBM",
      description: "GBM benchmark",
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
        {
          id: "p2",
          name: "mu",
          symbol: "mu",
          value: 0.05,
          description: "Drift",
        },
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
        {
          id: "p5",
          name: "dt",
          symbol: "dt",
          value: 1 / 252,
          description: "Time step",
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

    const configs: SimulationConfig[] = [
      {
        iterations: 10000,
        samplingMethod: "monte-carlo",
        seed: 42,
        executionMode: "async",
        confidenceLevel: 0.95,
        batchSize: 1000,
      },
      {
        iterations: 100000,
        samplingMethod: "monte-carlo",
        seed: 42,
        executionMode: "async",
        confidenceLevel: 0.95,
        batchSize: 1000,
      },
      {
        iterations: 1000000,
        samplingMethod: "monte-carlo",
        seed: 42,
        executionMode: "async",
        confidenceLevel: 0.95,
        batchSize: 1000,
      },
    ];

    for (const config of configs) {
      for (const backend of this.config.backends) {
        if (!this.isBackendAvailable(backend)) continue;
        setSimdBackend(backend);

        const result = await this.runner.runBenchmark(
          `Sim_${backend}_iter${config.iterations}`,
          "simulation",
          async () => {
            await defaultSimulationExecutor.execute(model, config);
          },
          {
            iterations: this.config.iterations.simulation,
            warmupIterations: this.config.warmupIterations,
            maxTimeMs: this.config.maxTimePerBenchmarkMs,
          },
        );
        this.results.push(result);
      }
    }
  }

  /**
   * Print benchmark summary
   */
  printSummary(): void {
    console.log("\n" + "=".repeat(80));
    console.log("BENCHMARK SUMMARY");
    console.log("=".repeat(80));

    // Group by category
    const byCategory = new Map<string, BenchmarkResult[]>();
    for (const r of this.results) {
      if (!byCategory.has(r.category)) byCategory.set(r.category, []);
      byCategory.get(r.category)!.push(r);
    }

    for (const [category, results] of byCategory.entries()) {
      console.log(`\n${category.toUpperCase()}:`);
      console.log("-".repeat(60));

      // Group by backend
      const byBackend = new Map<string, BenchmarkResult[]>();
      for (const r of results) {
        const backend = r.name.split("_")[1] || "unknown";
        if (!byBackend.has(backend)) byBackend.set(backend, []);
        byBackend.get(backend)!.push(r);
      }

      for (const [backend, backendResults] of byBackend.entries()) {
        console.log(`  ${backend}:`);
        for (const r of backendResults) {
          console.log(
            `    ${r.name}: ${r.meanTimeUs.toFixed(2)} µs (${(r.throughputPerSec / 1e6).toFixed(2)} M ops/s)`,
          );
        }
      }
    }

    // Speedup summary
    console.log("\n" + "=".repeat(80));
    console.log("SPEEDUP SUMMARY (WASM SIMD vs Scalar)");
    console.log("=".repeat(80));

    for (const category of ["rng", "welford", "portfolio", "expression"]) {
      const scalar = this.results.filter(
        (r) => r.category === category && r.name.includes("scalar"),
      );
      const wasm = this.results.filter(
        (r) => r.category === category && r.name.includes("wasm-simd"),
      );

      if (scalar.length > 0 && wasm.length > 0) {
        const scalarAvg =
          scalar.reduce((a, b) => a + b.meanTimeUs, 0) / scalar.length;
        const wasmAvg =
          wasm.reduce((a, b) => a + b.meanTimeUs, 0) / wasm.length;
        const speedup = scalarAvg / wasmAvg;
        console.log(
          `  ${category}: ${speedup.toFixed(2)}x ${speedup > 1 ? "faster" : "slower"}`,
        );
      }
    }
  }

  /**
   * Get all results
   */
  getResults(): BenchmarkResult[] {
    return this.results;
  }

  /**
   * Export results as JSON
   */
  exportJSON(): string {
    return JSON.stringify(this.results, null, 2);
  }

  /**
   * Export results as CSV
   */
  exportCSV(): string {
    const headers = [
      "name",
      "category",
      "iterations",
      "totalTimeMs",
      "meanTimeUs",
      "medianTimeUs",
      "minTimeUs",
      "maxTimeUs",
      "stdDevUs",
      "throughputPerSec",
    ];

    const rows = this.results.map((r) => [
      r.name,
      r.category,
      r.iterations,
      r.totalTimeMs,
      r.meanTimeUs,
      r.medianTimeUs,
      r.minTimeUs,
      r.maxTimeUs,
      r.stdDevUs,
      r.throughputPerSec,
    ]);

    return [headers.join(","), ...rows.map((r) => r.join(","))].join("\n");
  }
}

// ============================================================================
// Quick Benchmark Functions
// ============================================================================

/**
 * Quick benchmark for a specific operation
 */
export async function quickBenchmark(
  name: string,
  fn: () => void | Promise<void>,
  options: { iterations?: number; warmup?: number } = {},
): Promise<BenchmarkResult> {
  const runner = new BenchmarkRunner(getGlobalProfiler());
  return runner.runBenchmark(name, "custom", fn, {
    iterations: options.iterations ?? 1000,
    warmupIterations: options.warmup ?? 100,
  });
}

/**
 * Compare two functions
 */
export async function compareFunctions(
  name: string,
  fnA: () => void | Promise<void>,
  fnB: () => void | Promise<void>,
  iterations: number = 10000,
): Promise<{ a: BenchmarkResult; b: BenchmarkResult; speedup: number }> {
  const runner = new BenchmarkRunner(getGlobalProfiler());

  const [resultA, resultB] = await Promise.all([
    runner.runBenchmark(`${name}_A`, "custom", fnA, { iterations }),
    runner.runBenchmark(`${name}_B`, "custom", fnB, { iterations }),
  ]);

  return {
    a: resultA,
    b: resultB,
    speedup: resultA.meanTimeUs / resultB.meanTimeUs,
  };
}

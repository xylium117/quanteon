/**
 * Core Monte Carlo Simulation Execution Engine
 */

import type {
  ExperimentModel,
  SimulationConfig,
  SimulationResults,
  OutputResults,
  SamplingMethod,
} from "../types";
import { createSeededRNG, createRNG } from "../random/rng";
import { getDistribution } from "../distributions";
import { getSamplingStrategy } from "../sampling/strategies";
import { solveExpressionOrder, evaluateNode } from "../expression/parser";
import { StatisticalAccumulator } from "../statistics/accumulator";

export interface ProgressCallbackData {
  currentIteration: number;
  totalIterations: number;
  elapsedMs: number;
  estimatedRemainingMs: number;
  progress: number;
  temporaryResults?: OutputResults[];
}

export type ProgressCallback = (data: ProgressCallbackData) => void;

export class SimulationExecutor {
  private isCancelled: boolean = false;
  private isPaused: boolean = false;

  public cancel(): void {
    this.isCancelled = true;
  }

  public pause(): void {
    this.isPaused = true;
  }

  public resume(): void {
    this.isPaused = false;
  }

  /**
   * Executes a full simulation experiment
   */
  public async execute(
    model: ExperimentModel,
    config: SimulationConfig,
    onProgress?: ProgressCallback,
  ): Promise<SimulationResults> {
    this.isCancelled = false;
    this.isPaused = false;

    const startTime = performance.now();
    const effectiveSeed = config.seed ?? Math.floor(Math.random() * 2147483647);
    const rng = createSeededRNG(effectiveSeed);

    // 1. Resolve and validate expressions
    const exprOrder = solveExpressionOrder(
      model.expressions.map((e) => ({ symbol: e.symbol, formula: e.formula })),
    );

    if (exprOrder.errors.length > 0) {
      throw new Error(`Model expression error: ${exprOrder.errors.join("; ")}`);
    }

    // 2. Prepare random variable samplers
    const numVars = model.variables.length;
    const varNames = model.variables.map((v) => v.symbol);
    const varDistributions = model.variables.map((v) =>
      getDistribution(v.distribution),
    );

    // 3. Setup statistical accumulators for output variables
    const outputMap = new Map<
      string,
      { accumulator: StatisticalAccumulator; name: string; symbol: string }
    >();
    for (const outVar of model.outputVariables) {
      outputMap.set(outVar.symbol, {
        accumulator: new StatisticalAccumulator(),
        name: outVar.name,
        symbol: outVar.symbol,
      });
    }

    // If no explicit output variables, track all expressions
    if (outputMap.size === 0) {
      for (const expr of model.expressions) {
        outputMap.set(expr.symbol, {
          accumulator: new StatisticalAccumulator(),
          name: expr.name,
          symbol: expr.symbol,
        });
      }
    }

    const totalIterations = config.iterations;
    const defaultBatch = Math.max(50, Math.ceil(totalIterations / 60));
    const batchSize = Math.max(50, Math.min(config.batchSize || defaultBatch, 2000));
    let completed = 0;

    // Sampling strategy for multidimensional inputs
    const samplingStrategy = getSamplingStrategy(config.samplingMethod);

    // Convergence snapshot interval
    const snapshotInterval = Math.max(10, Math.floor(totalIterations / 100));

    // Chunked loop to prevent UI blocking
    while (completed < totalIterations) {
      if (this.isCancelled) {
        throw new Error("Simulation was cancelled by user");
      }

      while (this.isPaused) {
        await new Promise((res) => setTimeout(res, 50));
        if (this.isCancelled) {
          throw new Error("Simulation was cancelled while paused");
        }
      }

      const currentBatch = Math.min(batchSize, totalIterations - completed);

      // Generate raw uniform matrix: batchSize rows x numVars cols
      const uniformMatrix = samplingStrategy.generate(
        currentBatch,
        numVars,
        rng,
      );

      // Process batch
      for (let i = 0; i < currentBatch; i++) {
        const iter = completed + i;

        // Context for formula evaluation
        const varValues: Record<string, number> = {};

        // A. Sample random variables
        for (let d = 0; d < numVars; d++) {
          const varConfig = model.variables[d]!;
          const dist = varDistributions[d]!;
          const u = uniformMatrix[i * numVars + d]!;

          // Use inverse-CDF quantile transform for all structured/QMC/variance-reduction strategies
          // (avoids Box-Muller degeneracy () => u and ensures Sobol/Halton/Faure/antithetic are respected).
          let sampleVal: number;
          if (config.samplingMethod !== "monte-carlo") {
            const uClamped = Math.min(Math.max(u, 1e-12), 1 - 1e-12);
            if (typeof dist.quantile === "function") {
              sampleVal = dist.quantile(uClamped, varConfig.parameters);
            } else {
              sampleVal = dist.sample(varConfig.parameters, rng);
            }
          } else {
            sampleVal = dist.sample(varConfig.parameters, rng);
          }

          varValues[varConfig.symbol] = sampleVal;
        }

        // B. Add deterministic parameters
        for (const p of model.parameters) {
          varValues[p.symbol] = p.value;
        }

        // C. Evaluate expressions in dependency order
        for (const expr of exprOrder.ordered) {
          const val = evaluateNode(expr.ast, {
            variables: varValues,
            functions: {},
            randomVariables: {},
          });
          varValues[expr.symbol] = val;
        }

        // D. Accumulate output values
        for (const [symbol, out] of outputMap.entries()) {
          const outVal = varValues[symbol];
          if (outVal !== undefined && !isNaN(outVal)) {
            out.accumulator.push(outVal);
          }
        }

        // Convergence snapshot
        if (
          (iter + 1) % snapshotInterval === 0 ||
          iter + 1 === totalIterations
        ) {
          for (const out of outputMap.values()) {
            out.accumulator.recordConvergenceSnapshot(config.confidenceLevel);
          }
        }
      }

      completed += currentBatch;

      const elapsed = performance.now() - startTime;
      const rate = completed / (elapsed / 1000); // iterations per second
      const remainingIterations = totalIterations - completed;
      const estRemainingMs = rate > 0 ? (remainingIterations / rate) * 1000 : 0;

      if (onProgress) {
        onProgress({
          currentIteration: completed,
          totalIterations,
          elapsedMs: elapsed,
          estimatedRemainingMs: estRemainingMs,
          progress: Math.min(
            100,
            Math.round((completed / totalIterations) * 100),
          ),
        });
      }

      // Yield event loop briefly
      if (completed < totalIterations) {
        await new Promise((res) => setTimeout(res, 0));
      }
    }

    const totalExecutionTime = performance.now() - startTime;

    // 4. Assemble final results
    const outputs: OutputResults[] = [];
    for (const [symbol, out] of outputMap.entries()) {
      const stats = out.accumulator.computeDescriptiveStatistics(
        config.confidenceLevel,
      );
      const hist = out.accumulator.computeHistogram();
      const conv = out.accumulator.getConvergenceData();
      const samples = out.accumulator.getStoredSamples();

      outputs.push({
        variableId: symbol,
        variableName: out.name,
        variableSymbol: symbol,
        samples,
        statistics: stats,
        histogram: hist,
        convergence: conv,
      });
    }

    return {
      experimentId: model.id,
      config,
      iterationsCompleted: completed,
      executionTimeMs: Math.round(totalExecutionTime),
      outputs,
      metadata: {
        seed: effectiveSeed,
        samplingMethod: config.samplingMethod,
        timestamp: Date.now(),
        version: "1.0.0",
      },
    };
  }
}

export const defaultSimulationExecutor = new SimulationExecutor();

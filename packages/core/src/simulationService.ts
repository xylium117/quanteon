/**
 * Local Simulation Service
 *
 * Full TypeScript implementation of Monte Carlo simulation engine.
 * Replaces the Rust backend API with native browser execution.
 * Provides progress callbacks, cancellation, pause/resume support.
 */

import type {
  ExperimentModel,
  SimulationConfig,
  SimulationResults,
  SimulationStatus,
  OutputResults,
  SamplingMethod,
  StoredExperiment,
} from "../types";
import {
  SimulationExecutor,
  type ProgressCallbackData,
} from "../engine/executor";
import { StatisticalAccumulator } from "../statistics/accumulator";
import { getDistribution } from "../distributions";
import { getSamplingStrategy } from "../sampling/strategies";
import {
  solveExpressionOrder,
  evaluateNode,
  parseExpression,
} from "../expression/parser";
import { createSeededRNG } from "../random/rng";

// ============================================================================
// Service Types
// ============================================================================

export interface LocalSimulationOptions {
  onProgress?: (data: ProgressCallbackData) => void;
  onComplete?: (results: SimulationResults) => void;
  onError?: (error: Error) => void;
  onCancel?: () => void;
}

export interface SimulationJob {
  id: string;
  model: ExperimentModel;
  config: SimulationConfig;
  status: SimulationStatus;
  results: SimulationResults | null;
  error: Error | null;
  startTime: number;
  abortController: AbortController;
}

// ============================================================================
// Local Simulation Service Class
// ============================================================================

export class LocalSimulationService {
  private currentJob: SimulationJob | null = null;
  private jobHistory: SimulationJob[] = [];
  private maxHistorySize = 50;

  /**
   * Run a simulation with full progress tracking
   */
  async runSimulation(
    model: ExperimentModel,
    config: SimulationConfig,
    options: LocalSimulationOptions = {},
  ): Promise<SimulationResults> {
    const jobId = `sim_${Date.now()}_${Math.random().toString(36).slice(2, 9)}`;
    const abortController = new AbortController();

    const initialStatus: SimulationStatus = {
      state: "running",
      progress: 0,
      currentIteration: 0,
      totalIterations: config.iterations,
      elapsedMs: 0,
      estimatedRemainingMs: 0,
    };

    const job: SimulationJob = {
      id: jobId,
      model,
      config,
      status: initialStatus,
      results: null,
      error: null,
      startTime: performance.now(),
      abortController,
    };

    this.currentJob = job;
    this.addToHistory(job);

    try {
      const executor = new SimulationExecutor();

      const handleProgress = (data: ProgressCallbackData) => {
        if (abortController.signal.aborted) {
          executor.cancel();
          throw new Error("Simulation cancelled");
        }

        job.status = {
          state: "running",
          progress: data.progress,
          currentIteration: data.currentIteration,
          totalIterations: data.totalIterations,
          elapsedMs: data.elapsedMs,
          estimatedRemainingMs: data.estimatedRemainingMs,
        };

        options.onProgress?.(data);
      };

      const results = await executor.execute(model, config, handleProgress);

      job.results = results;
      job.status = {
        state: "completed",
        progress: 100,
        currentIteration: config.iterations,
        totalIterations: config.iterations,
        elapsedMs: results.executionTimeMs,
        estimatedRemainingMs: 0,
      };

      this.currentJob = null;
      options.onComplete?.(results);
      return results;
    } catch (err: unknown) {
      const error = err instanceof Error ? err : new Error(String(err));

      if (error.message === "Simulation cancelled") {
        job.status = { ...job.status, state: "cancelled" };
        options.onCancel?.();
      } else {
        job.error = error;
        job.status = {
          ...job.status,
          state: "error",
          error: error.message,
        };
        options.onError?.(error);
      }

      this.currentJob = null;
      throw error;
    }
  }

  /**
   * Cancel the currently running simulation
   */
  cancel(): void {
    if (this.currentJob) {
      this.currentJob.abortController.abort();
      // The executor will throw on next check
    }
  }

  /**
   * Pause the currently running simulation
   */
  pause(): void {
    if (this.currentJob) {
      // Note: SimulationExecutor handles pause internally
      // We could extend it to support external pause
      this.currentJob.status = {
        ...this.currentJob.status,
        state: "paused",
      };
    }
  }

  /**
   * Resume a paused simulation
   */
  resume(): void {
    if (this.currentJob && this.currentJob.status.state === "paused") {
      this.currentJob.status = {
        ...this.currentJob.status,
        state: "running",
      };
    }
  }

  /**
   * Get current job status
   */
  getCurrentJob(): SimulationJob | null {
    return this.currentJob;
  }

  /**
   * Get job history
   */
  getHistory(): SimulationJob[] {
    return [...this.jobHistory];
  }

  /**
   * Clear history
   */
  clearHistory(): void {
    this.jobHistory = [];
  }

  /**
   * Run multiple simulations in batch (for sensitivity analysis, etc.)
   */
  async runBatch(
    models: ExperimentModel[],
    config: SimulationConfig,
    options: LocalSimulationOptions & {
      onJobComplete?: (index: number, results: SimulationResults) => void;
      concurrency?: number;
    } = {},
  ): Promise<SimulationResults[]> {
    const results: SimulationResults[] = [];
    const concurrency = options.concurrency ?? 1;

    for (let i = 0; i < models.length; i += concurrency) {
      const batch = models.slice(i, i + concurrency);
      const promises = batch.map((model, batchIndex) =>
        this.runSimulation(model, config, {
          ...options,
          onComplete: (r) => {
            options.onJobComplete?.(i + batchIndex, r);
          },
        }),
      );

      const batchResults = await Promise.all(promises);
      results.push(...batchResults);
    }

    return results;
  }

  /**
   * Validate model before running
   */
  validateModel(model: ExperimentModel): { valid: boolean; errors: string[] } {
    const errors: string[] = [];

    // Check for at least one variable
    if (!model.variables || model.variables.length === 0) {
      errors.push("Model must have at least one random variable");
    }

    // Validate each variable's distribution
    for (const variable of model.variables) {
      try {
        const dist = getDistribution(variable.distribution);
        const paramError = validateDistributionParameters(
          dist,
          variable.parameters,
        );
        if (paramError) {
          errors.push(`Variable '${variable.symbol}': ${paramError}`);
        }
      } catch {
        errors.push(
          `Variable '${variable.symbol}': Unknown distribution '${variable.distribution}'`,
        );
      }
    }

    // Validate expressions
    if (model.expressions && model.expressions.length > 0) {
      const exprResult = solveExpressionOrder(
        model.expressions.map((e) => ({
          symbol: e.symbol,
          formula: e.formula,
        })),
      );
      if (exprResult.errors.length > 0) {
        errors.push(...exprResult.errors);
      }
    }

    // Check output variables reference valid expressions
    if (model.outputVariables && model.outputVariables.length > 0) {
      const exprSymbols = new Set(model.expressions.map((e) => e.symbol));
      for (const out of model.outputVariables) {
        if (!exprSymbols.has(out.symbol)) {
          errors.push(
            `Output variable '${out.symbol}' does not match any expression`,
          );
        }
      }
    }

    return { valid: errors.length === 0, errors };
  }

  /**
   * Estimate execution time based on model complexity and iterations
   */
  estimateExecutionTime(
    model: ExperimentModel,
    config: SimulationConfig,
  ): number {
    const baseTimePerIteration = 0.001; // ms per iteration for simple model
    const varFactor = Math.max(1, model.variables.length * 0.1);
    const exprFactor = Math.max(1, model.expressions.length * 0.2);
    const samplingFactor =
      config.samplingMethod === "latin-hypercube" ? 1.5 : 1;

    return Math.round(
      baseTimePerIteration *
        config.iterations *
        varFactor *
        exprFactor *
        samplingFactor,
    );
  }

  private addToHistory(job: SimulationJob): void {
    this.jobHistory.unshift(job);
    if (this.jobHistory.length > this.maxHistorySize) {
      this.jobHistory.pop();
    }
  }
}

// ============================================================================
// Helper Functions
// ============================================================================

function validateDistributionParameters(
  dist: ReturnType<typeof getDistribution>,
  params: Record<string, number>,
): string | null {
  for (const p of dist.parameters) {
    const val = params[p.name] ?? p.defaultValue;
    if (typeof val !== "number" || isNaN(val)) {
      return `Parameter ${p.label} must be a valid number`;
    }
    if (p.validator && !p.validator(val)) {
      return `Invalid value for ${p.label}: ${val}`;
    }
    if (p.min !== undefined && val < p.min) {
      return `${p.label} cannot be less than ${p.min}`;
    }
    if (p.max !== undefined && val > p.max) {
      return `${p.label} cannot be greater than ${p.max}`;
    }
  }
  return null;
}

// ============================================================================
// Singleton Instance
// ============================================================================

let simulationServiceInstance: LocalSimulationService | null = null;

export function getSimulationService(): LocalSimulationService {
  if (!simulationServiceInstance) {
    simulationServiceInstance = new LocalSimulationService();
  }
  return simulationServiceInstance;
}

export function createSimulationService(): LocalSimulationService {
  return new LocalSimulationService();
}

export default LocalSimulationService;

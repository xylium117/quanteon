/**
 * React hooks for Quanteon Simulation API
 * Replaces local Web Worker simulation with backend API calls
 */

import { useState, useCallback, useRef, useEffect } from "react";
import { getApiClient, QuanteonApiClient, ApiError } from "@/api";
import type {
  ExperimentModel,
  SimulationConfig,
  SimulationResults,
  SimulationStatus,
  OutputResults,
  DescriptiveStatistics,
  HistogramData,
  ConvergenceData,
} from "@quanteon/core";

// ============================================================================
// Types
// ============================================================================

export interface UseSimulationApiReturn {
  // State
  status: SimulationStatus;
  results: SimulationResults | null;
  error: ApiError | null;

  // Actions
  runSimulation: (
    model: ExperimentModel,
    config: SimulationConfig,
  ) => Promise<void>;
  pauseSimulation: () => void;
  resumeSimulation: () => void;
  cancelSimulation: () => void;
  resetSimulation: () => void;

  // Real-time updates
  isConnected: boolean;
}

// ============================================================================
// Helper Functions
// ============================================================================

function transformBackendResults(
  backendResult: MonteCarloResult,
  config: SimulationConfig,
  experimentId: string,
): SimulationResults {
  // Transform backend Monte Carlo result to frontend SimulationResults format
  const finalValues = backendResult.final_values;
  const n = finalValues.length;

  // Calculate statistics
  const mean = finalValues.reduce((a, b) => a + b, 0) / n;
  const variance =
    finalValues.reduce((a, b) => a + Math.pow(b - mean, 2), 0) / n;
  const std = Math.sqrt(variance);

  // Sort for percentiles
  const sorted = [...finalValues].sort((a, b) => a - b);
  const percentiles: Record<number, number> = {
    1: sorted[Math.floor(0.01 * n)],
    5: sorted[Math.floor(0.05 * n)],
    10: sorted[Math.floor(0.1 * n)],
    25: sorted[Math.floor(0.25 * n)],
    50: sorted[Math.floor(0.5 * n)],
    75: sorted[Math.floor(0.75 * n)],
    90: sorted[Math.floor(0.9 * n)],
    95: sorted[Math.floor(0.95 * n)],
    99: sorted[Math.floor(0.99 * n)],
  };

  const statistics: DescriptiveStatistics = {
    count: n,
    mean,
    median: percentiles[50],
    variance,
    standardDeviation: std,
    standardError: std / Math.sqrt(n),
    min: sorted[0],
    max: sorted[n - 1],
    q1: percentiles[25],
    q3: percentiles[75],
    iqr: percentiles[75] - percentiles[25],
    skewness: 0, // Would need proper calculation
    kurtosis: 0, // Would need proper calculation
    confidenceInterval: {
      lower: mean - 1.96 * (std / Math.sqrt(n)),
      upper: mean + 1.96 * (std / Math.sqrt(n)),
      level: config.confidenceLevel,
    },
    percentiles,
  };

  // Create histogram
  const binCount = Math.min(50, Math.max(10, Math.floor(Math.sqrt(n))));
  const range = sorted[n - 1] - sorted[0];
  const binWidth = range / binCount;
  const bins: number[] = [];
  const counts: number[] = [];
  const density: number[] = [];

  for (let i = 0; i < binCount; i++) {
    const binStart = sorted[0] + i * binWidth;
    const binEnd = binStart + binWidth;
    bins.push(binStart);
    const count = finalValues.filter(
      (v) => v >= binStart && (i === binCount - 1 ? v <= binEnd : v < binEnd),
    ).length;
    counts.push(count);
    density.push(count / (n * binWidth));
  }

  const binEdges = [...bins, bins[bins.length - 1] + binWidth];

  const histogram: HistogramData = {
    bins,
    counts,
    density,
    binWidth,
    binEdges,
  };

  // Create convergence data from paths
  const paths = backendResult.paths || [];
  const convergence: ConvergenceData = {
    iteration: [],
    runningMean: [],
    runningStd: [],
    confidenceLower: [],
    confidenceUpper: [],
  };

  if (paths.length > 0) {
    const pathLength = paths[0].length;
    for (let i = 0; i < pathLength; i++) {
      const valuesAtStep = paths.map((p) => p[i]);
      const stepMean =
        valuesAtStep.reduce((a, b) => a + b, 0) / valuesAtStep.length;
      const stepVariance =
        valuesAtStep.reduce((a, b) => a + Math.pow(b - stepMean, 2), 0) /
        valuesAtStep.length;
      const stepStd = Math.sqrt(stepVariance);
      const stepSe = stepStd / Math.sqrt(valuesAtStep.length);

      convergence.iteration.push(i + 1);
      convergence.runningMean.push(stepMean);
      convergence.runningStd.push(stepStd);
      convergence.confidenceLower.push(stepMean - 1.96 * stepSe);
      convergence.confidenceUpper.push(stepMean + 1.96 * stepSe);
    }
  }

  return {
    experimentId,
    config,
    iterationsCompleted: config.iterations,
    executionTimeMs: backendResult.execution_time_ms,
    outputs: [
      {
        variableId: "output_1",
        variableName: "Portfolio Value",
        variableSymbol: "V_T",
        samples: finalValues,
        statistics,
        histogram,
        convergence,
      },
    ],
    metadata: {
      seed: config.seed || Date.now(),
      samplingMethod: config.samplingMethod,
      timestamp: Date.now(),
      version: "1.0.0",
    },
  };
}

// Type for backend Monte Carlo result
interface MonteCarloResult {
  paths: number[][];
  final_values: number[];
  statistics: {
    mean: number;
    std: number;
    min: number;
    max: number;
    percentiles: Record<string, number>;
  };
  execution_time_ms: number;
}

// ============================================================================
// Main Hook
// ============================================================================

export function useSimulationApi(): UseSimulationApiReturn {
  const apiClient = getApiClient();
  const wsRef = useRef<WebSocket | null>(null);
  const jobIdRef = useRef<string | null>(null);

  const [status, setStatus] = useState<SimulationStatus>({
    state: "idle",
    progress: 0,
    currentIteration: 0,
    totalIterations: 0,
    elapsedMs: 0,
    estimatedRemainingMs: 0,
  });

  const [results, setResults] = useState<SimulationResults | null>(null);
  const [error, setError] = useState<ApiError | null>(null);
  const [isConnected, setIsConnected] = useState(false);

  // Cleanup WebSocket on unmount
  useEffect(() => {
    return () => {
      wsRef.current?.close();
    };
  }, []);

  const runSimulation = useCallback(
    async (model: ExperimentModel, config: SimulationConfig) => {
      setError(null);
      setResults(null);

      setStatus({
        state: "running",
        progress: 0,
        currentIteration: 0,
        totalIterations: config.iterations,
        elapsedMs: 0,
        estimatedRemainingMs: 0,
      });

      try {
        // Prepare Monte Carlo request from model
        // For now, use a simplified request - in production this would map model variables
        const mcRequest = {
          n_paths: config.iterations,
          n_steps: 1, // Single step for final value
          initial_value: 100, // Would extract from model
          drift: 0.05,
          volatility: 0.2,
          time_horizon: 1,
          seed: config.seed || undefined,
          stream: false,
        };

        const backendResult = await apiClient.runMonteCarlo(mcRequest);
        const transformedResults = transformBackendResults(
          backendResult,
          config,
          model.id,
        );

        setResults(transformedResults);
        setStatus({
          state: "completed",
          progress: 100,
          currentIteration: config.iterations,
          totalIterations: config.iterations,
          elapsedMs: backendResult.execution_time_ms,
          estimatedRemainingMs: 0,
        });
      } catch (err) {
        const apiError =
          err instanceof ApiError ? err : new ApiError(String(err));
        setError(apiError);
        setStatus((prev) => ({
          ...prev,
          state: "error",
          error: apiError.message,
        }));
      }
    },
    [apiClient],
  );

  const pauseSimulation = useCallback(() => {
    // Backend doesn't support pause for simple requests, but we can track locally
    setStatus((prev) => ({ ...prev, state: "paused" }));
  }, []);

  const resumeSimulation = useCallback(() => {
    setStatus((prev) => ({ ...prev, state: "running" }));
  }, []);

  const cancelSimulation = useCallback(() => {
    if (wsRef.current) {
      wsRef.current.close();
      wsRef.current = null;
    }
    if (jobIdRef.current) {
      // Could send cancel request to backend
      jobIdRef.current = null;
    }
    setStatus((prev) => ({ ...prev, state: "cancelled" }));
  }, []);

  const resetSimulation = useCallback(() => {
    cancelSimulation();
    setResults(null);
    setError(null);
    setStatus({
      state: "idle",
      progress: 0,
      currentIteration: 0,
      totalIterations: 0,
      elapsedMs: 0,
      estimatedRemainingMs: 0,
    });
  }, [cancelSimulation]);

  return {
    status,
    results,
    error,
    runSimulation,
    pauseSimulation,
    resumeSimulation,
    cancelSimulation,
    resetSimulation,
    isConnected,
  };
}

// ============================================================================
// Distribution Hooks
// ============================================================================

export function useDistributions() {
  const apiClient = getApiClient();
  const [distributions, setDistributions] = useState<DistributionInfo[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const fetchDistributions = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await apiClient.listDistributions();
      setDistributions(data.items);
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(String(err)));
    } finally {
      setLoading(false);
    }
  }, [apiClient]);

  useEffect(() => {
    fetchDistributions();
  }, [fetchDistributions]);

  return { distributions, loading, error, refetch: fetchDistributions };
}

export function useDistribution(name: string) {
  const apiClient = getApiClient();
  const [distribution, setDistribution] = useState<DistributionInfo | null>(
    null,
  );
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  useEffect(() => {
    if (!name) return;

    const fetchDistribution = async () => {
      setLoading(true);
      setError(null);
      try {
        const data = await apiClient.getDistribution(name);
        setDistribution(data);
      } catch (err) {
        setError(err instanceof ApiError ? err : new ApiError(String(err)));
      } finally {
        setLoading(false);
      }
    };

    fetchDistribution();
  }, [apiClient, name]);

  return { distribution, loading, error };
}

export function useSampleDistribution() {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const sample = useCallback(
    async (
      name: string,
      parameters: Record<string, unknown>,
      n: number,
      seed?: number,
    ) => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.sampleDistribution(name, parameters, n, seed);
      } catch (err) {
        const apiError =
          err instanceof ApiError ? err : new ApiError(String(err));
        setError(apiError);
        return [];
      } finally {
        setLoading(false);
      }
    },
    [apiClient],
  );

  return { sample, loading, error };
}

// Import DistributionInfo from client
import type { DistributionInfo } from "@/api/client";

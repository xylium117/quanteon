/**
 * Global Simulation & Application State Store
 * Uses Quanteon Backend API for computation
 */

import React, {
  createContext,
  useContext,
  useState,
  useEffect,
  useCallback,
  useRef,
} from "react";
import type {
  ExperimentModel,
  SimulationConfig,
  SimulationResults,
  SimulationStatus,
  StoredExperiment,
  ViewMode,
} from "../types";
import { DEFAULT_SIMULATION_CONFIG } from "../types";
import { EXAMPLE_EXPERIMENTS } from "../experiments/examples";
import { getApiClient, QuanteonApiClient, ApiError } from "@/api";
import type { MonteCarloRequest, MonteCarloResult } from "@/api/client";

const STORAGE_KEY_EXPERIMENTS = "quanteon_saved_experiments";
const STORAGE_KEY_ACTIVE_MODEL = "quanteon_active_model";
const STORAGE_KEY_SETTINGS = "quanteon_app_settings";

export interface AppSettings {
  defaultIterations: number;
  defaultConfidence: number;
  defaultSamplingMethod:
    | "monte-carlo"
    | "stratified"
    | "latin-hypercube"
    | "antithetic"
    | "importance";
  decimalPrecision: number;
  theme: "dark" | "light";
  apiUrl: string;
  useBackendApi: boolean;
  enableWebWorker?: boolean;
  autoSave?: boolean;
  showTooltips?: boolean;
  animationsEnabled?: boolean;
}

export const DEFAULT_APP_SETTINGS: AppSettings = {
  defaultIterations: 10000,
  defaultConfidence: 0.95,
  defaultSamplingMethod: "monte-carlo",
  decimalPrecision: 4,
  theme: "dark",
  apiUrl: import.meta.env.VITE_API_URL || "http://localhost:8080",
  useBackendApi: true,
};

interface SimulationContextValue {
  activeView: ViewMode;
  setActiveView: (view: ViewMode) => void;
  model: ExperimentModel;
  setModel: (model: ExperimentModel) => void;
  updateModel: (updater: (prev: ExperimentModel) => ExperimentModel) => void;
  config: SimulationConfig;
  updateConfig: (patch: Partial<SimulationConfig>) => void;
  status: SimulationStatus;
  results: SimulationResults | null;
  savedExperiments: StoredExperiment[];
  settings: AppSettings;
  updateSettings: (patch: Partial<AppSettings>) => void;

  // Simulation actions
  runSimulation: () => Promise<void>;
  pauseSimulation: () => void;
  resumeSimulation: () => void;
  cancelSimulation: () => void;
  resetSimulation: () => void;

  // Management actions
  loadExperiment: (exp: ExperimentModel | StoredExperiment) => void;
  saveCurrentExperiment: (tags?: string[]) => void;
  deleteExperiment: (id: string) => void;
  duplicateExperiment: (id: string) => void;
}

const SimulationContext: React.Context<SimulationContextValue | null> =
  ((globalThis as Record<string, unknown>).__QUANTEON_SIM_CONTEXT__ as React.Context<SimulationContextValue | null>) ??
  (((globalThis as Record<string, unknown>).__QUANTEON_SIM_CONTEXT__ =
    createContext<SimulationContextValue | null>(null)) as React.Context<SimulationContextValue | null>);

// Transform backend results to frontend format
function transformBackendResults(
  backendResult: MonteCarloResult,
  config: SimulationConfig,
  experimentId: string,
): SimulationResults {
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

  const statistics = {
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
    skewness: 0,
    kurtosis: 0,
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

  const histogram = {
    bins,
    counts,
    density,
    binWidth,
    binEdges,
  };

  // Create convergence data from paths
  const paths = backendResult.paths || [];
  const convergence = {
    iteration: [] as number[],
    runningMean: [] as number[],
    runningStd: [] as number[],
    confidenceLower: [] as number[],
    confidenceUpper: [] as number[],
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

export const SimulationProvider: React.FC<{ children: React.ReactNode }> = ({
  children,
}) => {
  const [activeView, setActiveView] = useState<ViewMode>("overview");

  // Load saved experiments from storage or initialize with built-in examples
  const [savedExperiments, setSavedExperiments] = useState<StoredExperiment[]>(
    () => {
      try {
        const stored = localStorage.getItem(STORAGE_KEY_EXPERIMENTS);
        if (stored) {
          return JSON.parse(stored);
        }
      } catch {
        // ignore
      }
      return EXAMPLE_EXPERIMENTS.map((m) => ({
        id: m.id,
        model: m,
        tags: ["example"],
        isFavorite: m.id === "example-portfolio-loss",
      }));
    },
  );

  // Active Model
  const [model, setModel] = useState<ExperimentModel>(() => {
    try {
      const stored = localStorage.getItem(STORAGE_KEY_ACTIVE_MODEL);
      if (stored) {
        return JSON.parse(stored);
      }
    } catch {
      // ignore
    }
    return EXAMPLE_EXPERIMENTS[2]; // Default to portfolio loss model
  });

  // Simulation Configuration
  const [config, setConfig] = useState<SimulationConfig>(() => ({
    ...DEFAULT_SIMULATION_CONFIG,
    iterations: 10000,
    samplingMethod: "monte-carlo",
    executionMode: "worker",
  }));

  // App Settings
  const [settings, setSettings] = useState<AppSettings>(() => {
    try {
      const stored = localStorage.getItem(STORAGE_KEY_SETTINGS);
      if (stored) return { ...DEFAULT_APP_SETTINGS, ...JSON.parse(stored) };
    } catch {
      // ignore
    }
    return DEFAULT_APP_SETTINGS;
  });

  // Simulation Status
  const [status, setStatus] = useState<SimulationStatus>({
    state: "idle",
    progress: 0,
    currentIteration: 0,
    totalIterations: config.iterations,
    elapsedMs: 0,
    estimatedRemainingMs: 0,
  });

  // Simulation Results
  const [results, setResults] = useState<SimulationResults | null>(null);

  // API Client
  const apiClientRef = useRef<QuanteonApiClient | null>(null);
  const jobIdRef = useRef<string | null>(null);

  // Initialize API client when settings change
  useEffect(() => {
    apiClientRef.current = getApiClient();
    // Update base URL if changed
    if (apiClientRef.current && settings.apiUrl) {
      // The client is a singleton, so we'd need to recreate it
      // For now, we'll use the default
    }
  }, [settings.apiUrl]);

  // Persist saved experiments
  useEffect(() => {
    try {
      localStorage.setItem(
        STORAGE_KEY_EXPERIMENTS,
        JSON.stringify(savedExperiments),
      );
    } catch (e) {
      console.warn("Failed to save experiments to localStorage:", e);
    }
  }, [savedExperiments]);

  // Persist active model
  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY_ACTIVE_MODEL, JSON.stringify(model));
    } catch (e) {
      console.warn("Failed to save active model to localStorage:", e);
    }
  }, [model]);

  // Persist settings
  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY_SETTINGS, JSON.stringify(settings));
    } catch (e) {
      console.warn("Failed to save settings to localStorage:", e);
    }
  }, [settings]);

  const updateModel = useCallback(
    (updater: (prev: ExperimentModel) => ExperimentModel) => {
      setModel(updater);
    },
    [],
  );

  const updateConfig = useCallback((patch: Partial<SimulationConfig>) => {
    setConfig((prev) => ({ ...prev, ...patch }));
  }, []);

  const updateSettings = useCallback((patch: Partial<AppSettings>) => {
    setSettings((prev) => ({ ...prev, ...patch }));
  }, []);

  // Build Monte Carlo request from model
  const buildMonteCarloRequest = useCallback(
    (model: ExperimentModel, config: SimulationConfig): MonteCarloRequest => {
      // Extract parameters from model variables
      // For now, use a simplified model - in production this would map properly
      const driftVar = model.variables.find(
        (v) => v.symbol === "mu" || v.name.includes("Drift"),
      );
      const volVar = model.variables.find(
        (v) => v.symbol === "sigma" || v.name.includes("Volatility"),
      );
      const initialVar = model.variables.find(
        (v) => v.symbol === "S0" || v.name.includes("Initial"),
      );

      return {
        n_paths: config.iterations,
        n_steps: 1,
        initial_value: initialVar?.parameters.value || 100,
        drift: driftVar?.parameters.value || 0.05,
        volatility: volVar?.parameters.value || 0.2,
        time_horizon: 1,
        seed: config.seed || undefined,
        stream: false,
      };
    },
    [],
  );

  // Run Simulation using Backend API
  const runSimulation = useCallback(async () => {
    const apiClient = apiClientRef.current || getApiClient();

    setStatus({
      state: "running",
      progress: 0,
      currentIteration: 0,
      totalIterations: config.iterations,
      elapsedMs: 0,
      estimatedRemainingMs: 0,
    });

    try {
      const mcRequest = buildMonteCarloRequest(model, config);

      if (settings.useBackendApi) {
        // Use backend API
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

        // Update stored experiment results if existing
        setSavedExperiments((prev) =>
          prev.map((exp) =>
            exp.id === model.id ? { ...exp, results: transformedResults } : exp,
          ),
        );
      } else {
        // Fallback to local worker (would need SimulationRunner import)
        // For now, throw error if backend disabled
        throw new Error(
          "Local simulation not available. Enable backend API in settings.",
        );
      }
    } catch (err: unknown) {
      const message =
        err instanceof ApiError ? err.message : (err as Error).message;
      if (message !== "Simulation cancelled") {
        setStatus((prev) => ({
          ...prev,
          state: "error",
          error: message,
        }));
      } else {
        setStatus((prev) => ({
          ...prev,
          state: "cancelled",
        }));
      }
    }
  }, [model, config, settings.useBackendApi, buildMonteCarloRequest]);

  const pauseSimulation = useCallback(() => {
    // Backend doesn't support pause for simple requests
    // For async jobs, we could send a cancel and resume later
    setStatus((prev) => ({ ...prev, state: "paused" }));
  }, []);

  const resumeSimulation = useCallback(() => {
    setStatus((prev) => ({ ...prev, state: "running" }));
  }, []);

  const cancelSimulation = useCallback(() => {
    // Could send cancel to backend for async jobs
    if (jobIdRef.current) {
      jobIdRef.current = null;
    }
    setStatus((prev) => ({ ...prev, state: "cancelled" }));
  }, []);

  const resetSimulation = useCallback(() => {
    cancelSimulation();
    setResults(null);
    setStatus({
      state: "idle",
      progress: 0,
      currentIteration: 0,
      totalIterations: config.iterations,
      elapsedMs: 0,
      estimatedRemainingMs: 0,
    });
  }, [config.iterations, cancelSimulation]);

  const loadExperiment = useCallback(
    (exp: ExperimentModel | StoredExperiment) => {
      if ("model" in exp) {
        setModel(exp.model);
        if (exp.results) {
          setResults(exp.results);
        } else {
          setResults(null);
        }
      } else {
        setModel(exp);
        setResults(null);
      }
      setStatus({
        state: "idle",
        progress: 0,
        currentIteration: 0,
        totalIterations: config.iterations,
        elapsedMs: 0,
        estimatedRemainingMs: 0,
      });
    },
    [config.iterations],
  );

  const saveCurrentExperiment = useCallback(
    (tags: string[] = ["user"]) => {
      const newEntry: StoredExperiment = {
        id: model.id,
        model: { ...model, updatedAt: Date.now() },
        results: results || undefined,
        tags,
        isFavorite: false,
      };

      setSavedExperiments((prev) => {
        const exists = prev.findIndex((e) => e.id === model.id);
        if (exists >= 0) {
          const updated = [...prev];
          updated[exists] = newEntry;
          return updated;
        }
        return [newEntry, ...prev];
      });
    },
    [model, results],
  );

  const deleteExperiment = useCallback((id: string) => {
    setSavedExperiments((prev) => prev.filter((e) => e.id !== id));
  }, []);

  const duplicateExperiment = useCallback(
    (id: string) => {
      const target = savedExperiments.find((e) => e.id === id);
      if (!target) return;

      const duplicated: StoredExperiment = {
        ...target,
        id: `${target.id}-copy-${Date.now().toString().slice(-4)}`,
        model: {
          ...target.model,
          id: `${target.model.id}-copy-${Date.now().toString().slice(-4)}`,
          name: `${target.model.name} (Copy)`,
          createdAt: Date.now(),
          updatedAt: Date.now(),
        },
        results: undefined,
      };

      setSavedExperiments((prev) => [duplicated, ...prev]);
    },
    [savedExperiments],
  );

  return (
    <SimulationContext.Provider
      value={{
        activeView,
        setActiveView,
        model,
        setModel,
        updateModel,
        config,
        updateConfig,
        status,
        results,
        savedExperiments,
        settings,
        updateSettings,
        runSimulation,
        pauseSimulation,
        resumeSimulation,
        cancelSimulation,
        resetSimulation,
        loadExperiment,
        saveCurrentExperiment,
        deleteExperiment,
        duplicateExperiment,
      }}
    >
      {children}
    </SimulationContext.Provider>
  );
};

export function useSimulation(): SimulationContextValue {
  const context = useContext(SimulationContext);
  if (!context) {
    throw new Error("useSimulation must be used within a SimulationProvider");
  }
  return context;
}

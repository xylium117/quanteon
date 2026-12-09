/**
 * Global Simulation & Application State Store
 * Uses Local TypeScript Simulation Engine (no Rust backend required)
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
import {
  getSimulationService,
  LocalSimulationService,
  type LocalSimulationOptions,
} from "../services/simulationService";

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
  ((globalThis as Record<string, unknown>)
    .__QUANTEON_SIM_CONTEXT__ as React.Context<SimulationContextValue | null>) ??
  (((globalThis as Record<string, unknown>).__QUANTEON_SIM_CONTEXT__ =
    createContext<SimulationContextValue | null>(
      null,
    )) as React.Context<SimulationContextValue | null>);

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

  // Local Simulation Service
  const simulationServiceRef = useRef<LocalSimulationService | null>(null);

  // Initialize simulation service
  useEffect(() => {
    simulationServiceRef.current = getSimulationService();
  }, []);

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

  // Run Simulation using Local Engine
  const runSimulation = useCallback(async () => {
    const service = simulationServiceRef.current || getSimulationService();

    // Validate model before running
    const validation = service.validateModel(model);
    if (!validation.valid) {
      setStatus({
        state: "error",
        progress: 0,
        currentIteration: 0,
        totalIterations: config.iterations,
        elapsedMs: 0,
        estimatedRemainingMs: 0,
        error: validation.errors.join(", "),
      });
      return;
    }

    setStatus({
      state: "running",
      progress: 0,
      currentIteration: 0,
      totalIterations: config.iterations,
      elapsedMs: 0,
      estimatedRemainingMs: 0,
    });

    try {
      const results = await service.runSimulation(model, config, {
        onProgress: (data) => {
          setStatus({
            state: "running",
            progress: data.progress,
            currentIteration: data.currentIteration,
            totalIterations: data.totalIterations,
            elapsedMs: data.elapsedMs,
            estimatedRemainingMs: data.estimatedRemainingMs,
          });
        },
        onComplete: (simResults) => {
          setResults(simResults);
          setStatus({
            state: "completed",
            progress: 100,
            currentIteration: config.iterations,
            totalIterations: config.iterations,
            elapsedMs: simResults.executionTimeMs,
            estimatedRemainingMs: 0,
          });

          // Update stored experiment results if existing
          setSavedExperiments((prev) =>
            prev.map((exp) =>
              exp.id === model.id ? { ...exp, results: simResults } : exp,
            ),
          );
        },
        onError: (error) => {
          setStatus((prev) => ({
            ...prev,
            state: "error",
            error: error.message,
          }));
        },
        onCancel: () => {
          setStatus((prev) => ({
            ...prev,
            state: "cancelled",
          }));
        },
      });

      // Results are handled via onComplete callback
    } catch (err: unknown) {
      const error = err instanceof Error ? err : new Error(String(err));
      if (error.message !== "Simulation cancelled") {
        setStatus((prev) => ({
          ...prev,
          state: "error",
          error: error.message,
        }));
      } else {
        setStatus((prev) => ({
          ...prev,
          state: "cancelled",
        }));
      }
    }
  }, [model, config]);

  const pauseSimulation = useCallback(() => {
    const service = simulationServiceRef.current || getSimulationService();
    service.pause();
    setStatus((prev) => ({ ...prev, state: "paused" }));
  }, []);

  const resumeSimulation = useCallback(() => {
    const service = simulationServiceRef.current || getSimulationService();
    service.resume();
    setStatus((prev) => ({ ...prev, state: "running" }));
  }, []);

  const cancelSimulation = useCallback(() => {
    const service = simulationServiceRef.current || getSimulationService();
    service.cancel();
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

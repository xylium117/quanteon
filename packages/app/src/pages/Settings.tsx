/**
 * User & Laboratory Settings Module
 */

import React from "react";
import {
  useSimulation,
  MetricCard,
  QuickActionCard,
  ThemeSwitcher,
} from "@quanteon/ui";
import {
  Settings,
  Moon,
  Sun,
  Database,
  Cpu,
  Sliders,
  CheckCircle2,
  Palette,
  Keyboard,
  Terminal,
  Shield,
  Bell,
  Globe,
  Trash2,
  Download,
  Upload,
  RotateCcw,
  Sparkles,
  Zap,
  BarChart3,
} from "lucide-react";

export const SettingsPage: React.FC = () => {
  const { settings, updateSettings, updateConfig, savedExperiments } =
    useSimulation();

  const handleClearCache = () => {
    if (
      confirm(
        "Are you sure you want to clear stored experiments and reset to defaults?",
      )
    ) {
      localStorage.removeItem("quanteon_saved_experiments");
      localStorage.removeItem("quanteon_active_model");
      window.location.reload();
    }
  };

  const handleExportAll = () => {
    const dataStr =
      "data:text/json;charset=utf-8," +
      encodeURIComponent(JSON.stringify(savedExperiments, null, 2));
    const downloadAnchor = document.createElement("a");
    downloadAnchor.setAttribute("href", dataStr);
    downloadAnchor.setAttribute(
      "download",
      `quanteon_experiments_${new Date().toISOString().split("T")[0]}.json`,
    );
    document.body.appendChild(downloadAnchor);
    downloadAnchor.click();
    downloadAnchor.remove();
  };

  const handleImport = (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = (e) => {
      try {
        const data = JSON.parse(e.target?.result as string);
        if (Array.isArray(data)) {
          localStorage.setItem(
            "quanteon_saved_experiments",
            JSON.stringify(data),
          );
          window.location.reload();
        } else {
          alert("Invalid file format. Expected an array of experiments.");
        }
      } catch {
        alert("Failed to parse JSON file.");
      }
    };
    reader.readAsText(file);
  };

  return (
    <div className="flex flex-col gap-6 p-6 max-w-4xl mx-auto">
      <div className="border-b border-quanteon-border pb-4">
        <div className="flex items-center gap-2">
          <Settings className="h-5 w-5 text-quanteon-primary" />
          <h1 className="text-xl font-bold text-quanteon-text-primary">
            Laboratory Settings & Preferences
          </h1>
        </div>
        <p className="text-xs text-quanteon-text-secondary mt-1">
          Configure computational thresholds, sampling defaults, number
          precision, and environment parameters.
        </p>
      </div>

      {/* Summary Stats */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
        <MetricCard
          value={savedExperiments.length}
          label="Saved Experiments"
          icon={Database}
          color="primary"
        />
        <MetricCard
          value={settings.defaultIterations.toLocaleString()}
          label="Default Iterations"
          icon={Zap}
          color="secondary"
        />
        <MetricCard
          value={`${(settings.defaultConfidence * 100).toFixed(0)}%`}
          label="Default Confidence"
          icon={BarChart3}
          color="highlight"
        />
        <MetricCard
          value={settings.decimalPrecision}
          label="Display Precision"
          icon={Terminal}
          color="warning"
        />
      </div>

      <div className="flex flex-col gap-5">
        {/* Appearance & Theme */}
        <div className="glass-panel rounded-2xl p-5 flex flex-col gap-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <h3 className="text-sm font-semibold text-quanteon-text-primary flex items-center gap-2">
              <Palette className="h-4 w-4 text-quanteon-primary" />
              <span>Neon Glass Colour Themes</span>
            </h3>
            <ThemeSwitcher />
          </div>
          <p className="text-xs text-quanteon-text-secondary">
            Switch between 5 futuristic glassmorphic palettes (Cyber Cyan, Plasma Violet, Emerald Matrix, Solar Amber, Arctic Glass) or toggle base polarity below.
          </p>
          <div className="flex items-center gap-3 flex-wrap">
            <button
              type="button"
              onClick={() => updateSettings({ theme: "dark" })}
              className={`flex items-center gap-2 px-4 py-2 rounded-xl border text-xs font-semibold transition-all ${
                settings.theme === "dark"
                  ? "bg-quanteon-primary text-quanteon-bg border-quanteon-primary shadow-[0_0_16px_rgba(var(--quanteon-primary-rgb),0.3)]"
                  : "bg-quanteon-bg/60 border-quanteon-border text-quanteon-text-secondary hover:border-quanteon-primary/50"
              }`}
            >
              <Moon className="h-3.5 w-3.5" />
              <span>Scientific Dark (Default)</span>
            </button>
            <button
              type="button"
              onClick={() => updateSettings({ theme: "light" })}
              className={`flex items-center gap-2 px-4 py-2 rounded-xl border text-xs font-semibold transition-all ${
                settings.theme === "light"
                  ? "bg-quanteon-primary text-quanteon-bg border-quanteon-primary shadow-[0_0_16px_rgba(var(--quanteon-primary-rgb),0.3)]"
                  : "bg-quanteon-bg/60 border-quanteon-border text-quanteon-text-secondary hover:border-quanteon-primary/50"
              }`}
            >
              <Sun className="h-3.5 w-3.5" />
              <span>Laboratory Light</span>
            </button>
          </div>
        </div>

        {/* Computational Engine Defaults */}
        <div className="rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border flex flex-col gap-4">
          <h3 className="text-sm font-semibold text-quanteon-text-primary flex items-center gap-2">
            <Cpu className="h-4 w-4 text-quanteon-secondary" />
            <span>Computational Engine Defaults</span>
          </h3>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4 text-xs">
            <div className="flex flex-col gap-1.5">
              <label className="text-quanteon-text-primary font-medium">
                Default Iterations (N)
              </label>
              <input
                type="number"
                min={100}
                max={1000000}
                value={settings.defaultIterations}
                onChange={(e) => {
                  const val = parseInt(e.target.value) || 1000;
                  updateSettings({ defaultIterations: val });
                  updateConfig({ iterations: val });
                }}
                className="rounded bg-quanteon-bg px-3 py-1.5 font-mono text-quanteon-text-primary border border-quanteon-border"
              />
              <span className="text-[10px] text-quanteon-text-secondary">
                Iterations pre-populated for new models
              </span>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-quanteon-text-primary font-medium">
                Default Confidence Level (α)
              </label>
              <select
                value={settings.defaultConfidence}
                onChange={(e) => {
                  const val = parseFloat(e.target.value);
                  updateSettings({ defaultConfidence: val });
                  updateConfig({ confidenceLevel: val });
                }}
                className="rounded bg-quanteon-bg px-3 py-1.5 text-quanteon-text-primary border border-quanteon-border font-mono"
              >
                <option value={0.9}>90% (Z ≈ 1.645)</option>
                <option value={0.95}>95% (Z ≈ 1.960)</option>
                <option value={0.99}>99% (Z ≈ 2.576)</option>
              </select>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-quanteon-text-primary font-medium">
                Numerical Display Precision
              </label>
              <input
                type="number"
                min={2}
                max={8}
                value={settings.decimalPrecision}
                onChange={(e) =>
                  updateSettings({
                    decimalPrecision: parseInt(e.target.value) || 4,
                  })
                }
                className="rounded bg-quanteon-bg px-3 py-1.5 font-mono text-quanteon-text-primary border border-quanteon-border"
              />
              <span className="text-[10px] text-quanteon-text-secondary">
                Decimals displayed in statistical summary tables
              </span>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-quanteon-text-primary font-medium">
                Default Sampling Strategy
              </label>
              <select
                value={settings.defaultSamplingMethod}
                onChange={(e) =>
                  updateSettings({
                    defaultSamplingMethod: e.target.value as any,
                  })
                }
                className="rounded bg-quanteon-bg px-3 py-1.5 text-quanteon-text-primary border border-quanteon-border"
              >
                <option value="monte-carlo">Standard Monte Carlo (IID)</option>
                <option value="latin-hypercube">Latin Hypercube (LHS)</option>
                <option value="stratified">Stratified Sampling</option>
                <option value="antithetic">Antithetic Variates</option>
                <option value="importance">Importance Sampling</option>
              </select>
            </div>
          </div>
        </div>

        {/* Keyboard Shortcuts Reference */}
        <div className="rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border flex flex-col gap-4">
          <h3 className="text-sm font-semibold text-quanteon-text-primary flex items-center gap-2">
            <Keyboard className="h-4 w-4 text-quanteon-highlight" />
            <span>Keyboard Shortcuts</span>
          </h3>
          <div className="grid grid-cols-2 md:grid-cols-3 gap-3 text-xs">
            {[
              { keys: "⌘ K", desc: "Open Command Palette" },
              { keys: "⌘ B", desc: "Toggle Sidebar" },
              { keys: "⌘ 1-8", desc: "Switch Views" },
              { keys: "⌘ Enter", desc: "Run Simulation" },
              { keys: "⌘ Space", desc: "Pause/Resume" },
              { keys: "Esc", desc: "Cancel / Close" },
              { keys: "⌘ Shift R", desc: "Reset Simulation" },
              { keys: "⌘ Shift 1-3", desc: "Load Recent Experiment" },
              { keys: "⌘ ?", desc: "Show Shortcuts" },
            ].map((s, i) => (
              <div
                key={i}
                className="flex items-center gap-2 p-2 rounded bg-quanteon-bg border border-quanteon-border"
              >
                <kbd className="px-2 py-0.5 rounded text-[10px] font-mono bg-quanteon-bg-elevated border border-quanteon-border text-quanteon-text-secondary">
                  {s.keys}
                </kbd>
                <span className="text-quanteon-text-secondary">{s.desc}</span>
              </div>
            ))}
          </div>
        </div>

        {/* Data Management */}
        <div className="rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border flex flex-col gap-4">
          <h3 className="text-sm font-semibold text-quanteon-text-primary flex items-center gap-2">
            <Database className="h-4 w-4 text-quanteon-warning" />
            <span>Data Management</span>
          </h3>
          <p className="text-xs text-quanteon-text-secondary">
            All models and simulation results are safely stored in browser local
            storage for complete privacy and offline operation.
          </p>

          <div className="flex flex-wrap gap-3 pt-2">
            <QuickActionCard
              icon={Download}
              title="Export All Experiments"
              description="Download JSON backup"
              color="primary"
              size="sm"
              onClick={handleExportAll}
            />
            <QuickActionCard
              icon={Upload}
              title="Import Experiments"
              description="Restore from JSON file"
              color="secondary"
              size="sm"
              onClick={() => document.getElementById("import-file")?.click()}
            />
            <QuickActionCard
              icon={RotateCcw}
              title="Reset to Defaults"
              description="Clear all settings"
              color="warning"
              size="sm"
              onClick={() => {
                if (confirm("Reset all settings to defaults?")) {
                  localStorage.removeItem("quanteon_settings");
                  window.location.reload();
                }
              }}
            />
            <QuickActionCard
              icon={Trash2}
              title="Clear All Data"
              description="Delete experiments & cache"
              color="error"
              size="sm"
              onClick={handleClearCache}
            />
          </div>

          {/* Hidden file input for import */}
          <input
            id="import-file"
            type="file"
            accept=".json"
            onChange={handleImport}
            className="hidden"
          />
        </div>

        {/* Advanced Settings */}
        <div className="rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border flex flex-col gap-4">
          <h3 className="text-sm font-semibold text-quanteon-text-primary flex items-center gap-2">
            <Shield className="h-4 w-4 text-quanteon-error" />
            <span>Advanced</span>
          </h3>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4 text-xs">
            <div className="flex flex-col gap-1.5">
              <label className="text-quanteon-text-primary font-medium flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={settings.enableWebWorker ?? true}
                  onChange={(e) =>
                    updateSettings({ enableWebWorker: e.target.checked })
                  }
                  className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
                />
                <span>Enable Web Worker Execution</span>
              </label>
              <span className="text-[10px] text-quanteon-text-secondary pl-6">
                Offloads simulation to background thread
              </span>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-quanteon-text-primary font-medium flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={settings.autoSave ?? true}
                  onChange={(e) =>
                    updateSettings({ autoSave: e.target.checked })
                  }
                  className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
                />
                <span>Auto-Save Experiments</span>
              </label>
              <span className="text-[10px] text-quanteon-text-secondary pl-6">
                Automatically persist model changes
              </span>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-quanteon-text-primary font-medium flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={settings.showTooltips ?? true}
                  onChange={(e) =>
                    updateSettings({ showTooltips: e.target.checked })
                  }
                  className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
                />
                <span>Show Chart Tooltips</span>
              </label>
              <span className="text-[10px] text-quanteon-text-secondary pl-6">
                Display interactive tooltips on hover
              </span>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-quanteon-text-primary font-medium flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={settings.animationsEnabled ?? true}
                  onChange={(e) =>
                    updateSettings({ animationsEnabled: e.target.checked })
                  }
                  className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
                />
                <span>Enable Animations</span>
              </label>
              <span className="text-[10px] text-quanteon-text-secondary pl-6">
                Framer Motion transitions and chart animations
              </span>
            </div>
          </div>
        </div>

        {/* About */}
        <div className="rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border flex flex-col gap-3">
          <h3 className="text-sm font-semibold text-quanteon-text-primary flex items-center gap-2">
            <Sparkles className="h-4 w-4 text-quanteon-primary" />
            <span>About QUANTEON</span>
          </h3>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-4 text-xs">
            <div className="flex flex-col gap-1 bg-quanteon-bg p-3 rounded border border-quanteon-border">
              <span className="font-semibold text-quanteon-text-primary">
                Version
              </span>
              <span className="font-mono text-quanteon-secondary">1.0.0</span>
            </div>
            <div className="flex flex-col gap-1 bg-quanteon-bg p-3 rounded border border-quanteon-border">
              <span className="font-semibold text-quanteon-text-primary">
                Engine
              </span>
              <span className="font-mono text-quanteon-secondary">
                Rust/WASM Monte Carlo
              </span>
            </div>
            <div className="flex flex-col gap-1 bg-quanteon-bg p-3 rounded border border-quanteon-border">
              <span className="font-semibold text-quanteon-text-primary">
                Distributions
              </span>
              <span className="font-mono text-quanteon-secondary">
                18 Built-in Types
              </span>
            </div>
          </div>
          <p className="text-[10px] text-quanteon-text-secondary pt-2 border-t border-quanteon-border">
            QUANTEON Probabilistic Computing Laboratory — Construct multivariate
            stochastic models, configure non-parametric distributions, execute
            high-throughput Monte Carlo experiments, and analyze tail risk with
            mathematical precision.
          </p>
        </div>
      </div>
    </div>
  );
};

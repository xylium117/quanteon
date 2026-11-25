/**
 * User & Laboratory Settings Module
 */

import React from 'react';
import { useSimulation } from '../store/SimulationContext';
import { Settings, Moon, Sun, Database, Cpu, Sliders, CheckCircle2 } from 'lucide-react';

export const SettingsPage: React.FC = () => {
  const { settings, updateSettings, updateConfig } = useSimulation();

  const handleClearCache = () => {
    if (confirm('Are you sure you want to clear stored experiments and reset to defaults?')) {
      localStorage.removeItem('quanteon_saved_experiments');
      localStorage.removeItem('quanteon_active_model');
      window.location.reload();
    }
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
          Configure computational thresholds, sampling defaults, number precision, and environment parameters.
        </p>
      </div>

      <div className="flex flex-col gap-5">
        {/* Appearance & Theme */}
        <div className="rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border flex flex-col gap-3">
          <h3 className="text-sm font-semibold text-quanteon-text-primary flex items-center gap-2">
            <Moon className="h-4 w-4 text-quanteon-primary" />
            <span>Visual Theme</span>
          </h3>
          <div className="flex items-center gap-3">
            <button
              type="button"
              onClick={() => updateSettings({ theme: 'dark' })}
              className={`flex items-center gap-2 px-4 py-2 rounded-lg border text-xs font-semibold ${
                settings.theme === 'dark'
                  ? 'bg-quanteon-primary text-quanteon-bg border-quanteon-primary'
                  : 'bg-quanteon-bg border-quanteon-border text-quanteon-text-secondary'
              }`}
            >
              <Moon className="h-3.5 w-3.5" />
              <span>Scientific Dark (Default)</span>
            </button>
            <button
              type="button"
              onClick={() => updateSettings({ theme: 'light' })}
              className={`flex items-center gap-2 px-4 py-2 rounded-lg border text-xs font-semibold ${
                settings.theme === 'light'
                  ? 'bg-quanteon-primary text-quanteon-bg border-quanteon-primary'
                  : 'bg-quanteon-bg border-quanteon-border text-quanteon-text-secondary'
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
              <label className="text-quanteon-text-primary font-medium">Default Iterations (N)</label>
              <input
                type="number"
                value={settings.defaultIterations}
                onChange={(e) => {
                  const val = parseInt(e.target.value) || 1000;
                  updateSettings({ defaultIterations: val });
                  updateConfig({ iterations: val });
                }}
                className="rounded bg-quanteon-bg px-3 py-1.5 font-mono text-quanteon-text-primary border border-quanteon-border"
              />
              <span className="text-[10px] text-quanteon-text-secondary">Iterations pre-populated for new models</span>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-quanteon-text-primary font-medium">Default Confidence Level (α)</label>
              <select
                value={settings.defaultConfidence}
                onChange={(e) => {
                  const val = parseFloat(e.target.value);
                  updateSettings({ defaultConfidence: val });
                  updateConfig({ confidenceLevel: val });
                }}
                className="rounded bg-quanteon-bg px-3 py-1.5 text-quanteon-text-primary border border-quanteon-border font-mono"
              >
                <option value={0.90}>90% (Z ≈ 1.645)</option>
                <option value={0.95}>95% (Z ≈ 1.960)</option>
                <option value={0.99}>99% (Z ≈ 2.576)</option>
              </select>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-quanteon-text-primary font-medium">Numerical Display Precision</label>
              <input
                type="number"
                min={2}
                max={8}
                value={settings.decimalPrecision}
                onChange={(e) => updateSettings({ decimalPrecision: parseInt(e.target.value) || 4 })}
                className="rounded bg-quanteon-bg px-3 py-1.5 font-mono text-quanteon-text-primary border border-quanteon-border"
              />
              <span className="text-[10px] text-quanteon-text-secondary">Decimals displayed in statistical summary tables</span>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-quanteon-text-primary font-medium">Default Sampling Strategy</label>
              <select
                value={settings.defaultSamplingMethod}
                onChange={(e) => updateSettings({ defaultSamplingMethod: e.target.value as any })}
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

        {/* Persistence & Cache Management */}
        <div className="rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border flex flex-col gap-3">
          <h3 className="text-sm font-semibold text-quanteon-text-primary flex items-center gap-2">
            <Database className="h-4 w-4 text-quanteon-warning" />
            <span>Persistence & Local Storage</span>
          </h3>
          <p className="text-xs text-quanteon-text-secondary">
            All models and simulation results are safely stored in browser local storage for complete privacy and offline operation.
          </p>

          <div className="pt-2">
            <button
              type="button"
              onClick={handleClearCache}
              className="rounded-lg bg-quanteon-error/15 text-quanteon-error border border-quanteon-error/30 px-4 py-2 text-xs font-semibold hover:bg-quanteon-error hover:text-white transition-colors"
            >
              Reset All Saved Models & Cache
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};

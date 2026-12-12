import React from "react";
import { Palette, Cpu, Trash2, Check, Sparkles } from "lucide-react";
import { useSimulation } from "@quanteon/ui";
import { GlassCard, NeonButton, RangeControl } from "../components/GlassPrimitives";
import { APP_THEMES, type AppThemeId } from "../components/ThemeModal";

export const SettingsPage: React.FC<{
  activeTheme: AppThemeId;
  onThemeChange: (id: AppThemeId) => void;
}> = ({ activeTheme, onThemeChange }) => {
  const { settings, updateSettings, updateConfig } = useSimulation();

  const handleResetWorkspace = () => {
    window.localStorage.removeItem("quanteon_saved_experiments");
    window.localStorage.removeItem("quanteon_active_model");
    window.location.reload();
  };

  return (
    <div className="flex flex-col gap-5 max-w-4xl">
      <div>
        <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
          Laboratory Settings & Neon Themes
        </h1>
        <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
          Customize your frosted glass colour theme, Monte Carlo engine defaults, and local workspace storage.
        </p>
      </div>

      {/* 5 Neon Colour Themes */}
      <GlassCard
        title="Neon Glassmorphic Colour Themes"
        subtitle="Applies instantly across all panels, floating modals, and Recharts data visualizations"
        icon={Palette}
        accent="primary"
      >
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
          {APP_THEMES.map((opt) => {
            const active = opt.id === activeTheme;
            return (
              <button
                key={opt.id}
                type="button"
                onClick={() => onThemeChange(opt.id)}
                className={`flex flex-col gap-2.5 rounded-2xl border p-3.5 text-left transition-all cursor-pointer ${
                  active
                    ? "border-[var(--q-primary)] bg-[color-mix(in_srgb,var(--q-primary)_14%,transparent)] q-neon-glow"
                    : "border-[var(--q-border)] bg-[var(--q-bg-input)] hover:border-[var(--q-border-strong)]"
                }`}
              >
                <div
                  className="flex h-11 w-full items-center justify-between rounded-xl px-3 border border-white/10"
                  style={{ background: opt.previewBg }}
                >
                  <div className="flex items-center gap-1.5">
                    {opt.swatches.map((hex) => (
                      <span
                        key={hex}
                        className="h-3.5 w-3.5 rounded-full ring-1 ring-white/25"
                        style={{ backgroundColor: hex }}
                      />
                    ))}
                  </div>
                  {active && (
                    <span className="flex h-5 w-5 items-center justify-center rounded-full bg-[var(--q-primary)] text-slate-950">
                      <Check className="h-3 w-3 stroke-[3]" />
                    </span>
                  )}
                </div>
                <div>
                  <div className="text-xs font-bold text-[var(--q-text)]">{opt.name}</div>
                  <div className="mt-0.5 text-[11px] text-[var(--q-text-muted)]">{opt.tagline}</div>
                </div>
              </button>
            );
          })}
        </div>
      </GlassCard>

      {/* Engine Defaults */}
      <GlassCard
        title="Default Simulation Thresholds"
        subtitle="Baseline configuration for new Simulation Studio runs"
        icon={Cpu}
        accent="secondary"
      >
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-5">
          <RangeControl
            label="Default Iterations (N)"
            value={settings.defaultIterations}
            min={1000}
            max={50000}
            step={1000}
            format={(v) => v.toLocaleString()}
            onChange={(v) => {
              updateSettings({ defaultIterations: v });
              updateConfig({ iterations: v });
            }}
          />
          <RangeControl
            label="Confidence Interval"
            value={settings.defaultConfidence * 100}
            min={80}
            max={99}
            step={1}
            format={(v) => `${v.toFixed(0)}%`}
            onChange={(v) => {
              updateSettings({ defaultConfidence: v / 100 });
              updateConfig({ confidenceLevel: v / 100 });
            }}
          />
        </div>
      </GlassCard>

      {/* Reset */}
      <GlassCard title="Workspace Storage" icon={Sparkles} accent="danger">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <p className="text-xs text-[var(--q-text-muted)]">
            Clear locally persisted experiments and restore default presets.
          </p>
          <NeonButton variant="danger" size="sm" onClick={handleResetWorkspace}>
            <Trash2 className="h-3.5 w-3.5" />
            Reset Local Cache
          </NeonButton>
        </div>
      </GlassCard>
    </div>
  );
};

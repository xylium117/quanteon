import React, { useEffect, useState } from "react";
import { Check, Palette, Sparkles } from "lucide-react";
import { FloatingModal } from "./GlassPrimitives";

export type AppThemeId =
  | "cyber-cyan"
  | "plasma-violet"
  | "emerald-matrix"
  | "solar-amber"
  | "arctic-glass";

export interface AppThemeOption {
  id: AppThemeId;
  name: string;
  tagline: string;
  swatches: [string, string, string];
  previewBg: string;
}

export const APP_THEMES: AppThemeOption[] = [
  {
    id: "cyber-cyan",
    name: "Cyber Cyan",
    tagline: "Deep obsidian void with electric cyan & emerald highlights",
    swatches: ["#22d3ee", "#34d399", "#a78bfa"],
    previewBg: "linear-gradient(135deg, #040711 0%, #0d1d35 100%)",
  },
  {
    id: "plasma-violet",
    name: "Plasma Violet",
    tagline: "Ultraviolet cosmic glass with magenta & electric blue",
    swatches: ["#c084fc", "#f472b6", "#38bdf8"],
    previewBg: "linear-gradient(135deg, #070412 0%, #241142 100%)",
  },
  {
    id: "emerald-matrix",
    name: "Emerald Matrix",
    tagline: "Terminal quant green with cyber teal & acid lime",
    swatches: ["#10b981", "#22d3ee", "#a3e635"],
    previewBg: "linear-gradient(135deg, #030b08 0%, #0b2b1e 100%)",
  },
  {
    id: "solar-amber",
    name: "Solar Amber",
    tagline: "Warm molten gold with crimson & sky contrast",
    swatches: ["#f59e0b", "#fb7185", "#38bdf8"],
    previewBg: "linear-gradient(135deg, #0d0804 0%, #301b0a 100%)",
  },
  {
    id: "arctic-glass",
    name: "Arctic Glass",
    tagline: "Frosted daylight crystal with precision cobalt & violet",
    swatches: ["#0284c7", "#059669", "#7c3aed"],
    previewBg: "linear-gradient(135deg, #eef4fb 0%, #d8e8fa 100%)",
  },
];

const STORAGE_KEY = "quanteon-neon-theme";

export function useQuanteonAppTheme() {
  const [theme, setTheme] = useState<AppThemeId>(() => {
    if (typeof window === "undefined") return "cyber-cyan";
    const saved = window.localStorage.getItem(STORAGE_KEY) as AppThemeId | null;
    return APP_THEMES.some((t) => t.id === saved) ? saved! : "cyber-cyan";
  });

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    window.localStorage.setItem(STORAGE_KEY, theme);
  }, [theme]);

  return {
    theme,
    setTheme,
    currentTheme: APP_THEMES.find((t) => t.id === theme) ?? APP_THEMES[0]!,
  };
}

export const ThemePickerModal: React.FC<{
  open: boolean;
  onClose: () => void;
  theme: AppThemeId;
  onSelect: (id: AppThemeId) => void;
}> = ({ open, onClose, theme, onSelect }) => (
  <FloatingModal
    open={open}
    onClose={onClose}
    title={
      <span className="inline-flex items-center gap-2">
        <Sparkles className="h-4 w-4 text-[var(--q-primary)]" />
        Neon Glass Colour Themes
      </span>
    }
    subtitle="Instantly re-theme all frosted glass surfaces, glows, and Recharts visualizations."
    maxWidth="max-w-xl"
  >
    <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
      {APP_THEMES.map((opt) => {
        const active = opt.id === theme;
        return (
          <button
            key={opt.id}
            type="button"
            onClick={() => {
              onSelect(opt.id);
            }}
            className={`group relative flex flex-col gap-2.5 rounded-2xl border p-3.5 text-left transition-all cursor-pointer ${
              active
                ? "border-[var(--q-primary)] bg-[color-mix(in_srgb,var(--q-primary)_12%,transparent)] q-neon-glow"
                : "border-[var(--q-border)] bg-[var(--q-bg-input)] hover:border-[var(--q-border-strong)]"
            }`}
          >
            <div
              className="flex h-12 w-full items-center justify-between rounded-xl px-3 border border-white/10"
              style={{ background: opt.previewBg }}
            >
              <div className="flex items-center gap-1.5">
                {opt.swatches.map((hex) => (
                  <span
                    key={hex}
                    className="h-4 w-4 rounded-full shadow-sm ring-1 ring-white/25"
                    style={{ backgroundColor: hex }}
                  />
                ))}
              </div>
              {active && (
                <span className="flex h-6 w-6 items-center justify-center rounded-full bg-[var(--q-primary)] text-slate-950">
                  <Check className="h-3.5 w-3.5 stroke-[3]" />
                </span>
              )}
            </div>
            <div>
              <div className="text-sm font-semibold text-[var(--q-text)]">
                {opt.name}
              </div>
              <div className="mt-0.5 text-[11px] leading-relaxed text-[var(--q-text-muted)]">
                {opt.tagline}
              </div>
            </div>
          </button>
        );
      })}
    </div>
  </FloatingModal>
);

export const ThemeButton: React.FC<{
  currentTheme: AppThemeOption;
  onClick: () => void;
}> = ({ currentTheme, onClick }) => (
  <button
    type="button"
    onClick={onClick}
    className="q-glass inline-flex items-center gap-2 rounded-xl px-3 py-1.5 text-xs font-semibold text-[var(--q-text)] hover:border-[var(--q-primary)] transition-all cursor-pointer"
    title="Switch Neon Glass Theme"
  >
    <Palette className="h-3.5 w-3.5 text-[var(--q-primary)]" />
    <span className="hidden sm:inline">{currentTheme.name}</span>
    <span className="flex items-center gap-0.5">
      {currentTheme.swatches.map((hex) => (
        <span
          key={hex}
          className="h-2.5 w-2.5 rounded-full"
          style={{ backgroundColor: hex }}
        />
      ))}
    </span>
  </button>
);

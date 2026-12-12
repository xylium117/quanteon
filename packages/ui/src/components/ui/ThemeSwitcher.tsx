import React, { useEffect, useState } from "react";
import { Palette, Check, Sparkles } from "lucide-react";
import { Modal } from "./Modal";

export type QuanteonThemeId =
  | "cyber-cyan"
  | "plasma-violet"
  | "emerald-matrix"
  | "solar-amber"
  | "arctic-glass";

export interface QuanteonThemeOption {
  id: QuanteonThemeId;
  name: string;
  tagline: string;
  primary: string;
  secondary: string;
  bg: string;
}

export const QUANTEON_THEMES: QuanteonThemeOption[] = [
  {
    id: "cyber-cyan",
    name: "Cyber Cyan",
    tagline: "Obsidian & electric cyan neon",
    primary: "#00d4ff",
    secondary: "#a78bfa",
    bg: "#05080f",
  },
  {
    id: "plasma-violet",
    name: "Plasma Violet",
    tagline: "Cosmic indigo & magenta pulse",
    primary: "#e879f9",
    secondary: "#22d3ee",
    bg: "#090512",
  },
  {
    id: "emerald-matrix",
    name: "Emerald Matrix",
    tagline: "Deep terminal green & aqua",
    primary: "#10b981",
    secondary: "#84cc16",
    bg: "#040d0a",
  },
  {
    id: "solar-amber",
    name: "Solar Amber",
    tagline: "Warm obsidian & solar gold",
    primary: "#f59e0b",
    secondary: "#fb7185",
    bg: "#0f0a05",
  },
  {
    id: "arctic-glass",
    name: "Arctic Glass",
    tagline: "Frosted daylight & ice blue",
    primary: "#0284c7",
    secondary: "#7c3aed",
    bg: "#eef4fb",
  },
];

const THEME_STORAGE_KEY = "quanteon-neon-theme";

export function useQuanteonTheme() {
  const [themeId, setThemeId] = useState<QuanteonThemeId>(() => {
    if (typeof window === "undefined") return "cyber-cyan";
    const saved = window.localStorage.getItem(THEME_STORAGE_KEY) as QuanteonThemeId | null;
    return QUANTEON_THEMES.some((t) => t.id === saved) ? saved! : "cyber-cyan";
  });

  useEffect(() => {
    document.documentElement.dataset.theme = themeId;
    window.localStorage.setItem(THEME_STORAGE_KEY, themeId);
  }, [themeId]);

  return { themeId, setThemeId, themes: QUANTEON_THEMES };
}

export const ThemeSwitcher: React.FC<{ className?: string }> = ({ className }) => {
  const { themeId, setThemeId, themes } = useQuanteonTheme();
  const [open, setOpen] = useState(false);
  const current = themes.find((t) => t.id === themeId) ?? themes[0]!;

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className={`glass-panel inline-flex items-center gap-2 px-3 py-1.5 rounded-xl text-xs sm:text-sm font-medium text-quanteon-text-primary hover:border-quanteon-primary transition-all cursor-pointer ${className ?? ""}`}
        aria-label="Switch neon theme"
      >
        <span
          className="w-2.5 h-2.5 rounded-full shrink-0"
          style={{
            backgroundColor: current.primary,
            boxShadow: `0 0 10px ${current.primary}`,
          }}
        />
        <Palette className="w-4 h-4 text-quanteon-primary" />
        <span className="hidden sm:inline">{current.name}</span>
      </button>

      <Modal
        open={open}
        onClose={() => setOpen(false)}
        title="Neon Glassmorphic Themes"
        description="Choose a colour theme for the Quanteon quantitative workspace."
        size="md"
      >
        <div className="grid grid-cols-1 gap-3">
          {themes.map((t) => {
            const active = t.id === themeId;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => {
                  setThemeId(t.id);
                  setOpen(false);
                }}
                className={`flex items-center justify-between gap-4 p-3.5 rounded-xl border text-left transition-all cursor-pointer ${
                  active
                    ? "border-quanteon-primary bg-quanteon-primary/10"
                    : "border-quanteon-border/60 bg-quanteon-bg-secondary/40 hover:border-quanteon-primary/50"
                }`}
              >
                <div className="flex items-center gap-3 min-w-0">
                  <div
                    className="w-10 h-10 rounded-lg border border-white/15 flex items-center justify-center shrink-0"
                    style={{
                      background: `radial-gradient(circle at top left, ${t.primary}55, ${t.bg})`,
                      boxShadow: active ? `0 0 16px ${t.primary}66` : undefined,
                    }}
                  >
                    <Sparkles className="w-4 h-4" style={{ color: t.primary }} />
                  </div>
                  <div className="min-w-0">
                    <div className="font-semibold text-sm text-quanteon-text-primary truncate">
                      {t.name}
                    </div>
                    <div className="text-xs text-quanteon-text-secondary truncate">
                      {t.tagline}
                    </div>
                  </div>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <span
                    className="w-3 h-3 rounded-full"
                    style={{ backgroundColor: t.primary }}
                  />
                  <span
                    className="w-3 h-3 rounded-full"
                    style={{ backgroundColor: t.secondary }}
                  />
                  {active && <Check className="w-4 h-4 text-quanteon-primary ml-1" />}
                </div>
              </button>
            );
          })}
        </div>
      </Modal>
    </>
  );
};

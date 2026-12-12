import React, { useMemo, useState } from "react";
import { Search, ArrowRight, type LucideIcon } from "lucide-react";
import type { ViewMode } from "@quanteon/core";
import { FloatingModal } from "./GlassPrimitives";

export interface NavItemDef {
  id: ViewMode;
  label: string;
  group: "Core Studio" | "Quant Engines";
  description: string;
  icon: LucideIcon;
  badge?: string;
}

export const CommandModal: React.FC<{
  open: boolean;
  onClose: () => void;
  items: NavItemDef[];
  activeView: ViewMode;
  onSelect: (id: ViewMode) => void;
}> = ({ open, onClose, items, activeView, onSelect }) => {
  const [query, setQuery] = useState("");

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (i) =>
        i.label.toLowerCase().includes(q) ||
        i.description.toLowerCase().includes(q) ||
        i.group.toLowerCase().includes(q),
    );
  }, [items, query]);

  return (
    <FloatingModal
      open={open}
      onClose={onClose}
      title="Command Palette"
      subtitle="Jump directly to any Quanteon studio, optimizer, or research engine"
      maxWidth="max-w-lg"
    >
      <div className="relative mb-4">
        <Search className="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2 text-[var(--q-text-muted)]" />
        <input
          autoFocus
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Search modules (e.g. Rough Volatility, Backtest, Portfolio, VaR)..."
          className="q-input w-full rounded-xl py-2.5 pl-10 pr-4 text-sm"
        />
      </div>

      <div className="flex flex-col gap-1.5 max-h-80 overflow-y-auto pr-1">
        {filtered.map((item) => {
          const Icon = item.icon;
          const active = item.id === activeView;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => {
                onSelect(item.id);
                setQuery("");
                onClose();
              }}
              className={`flex items-center justify-between gap-3 rounded-xl border px-3.5 py-2.5 text-left transition-all cursor-pointer ${
                active
                  ? "border-[var(--q-primary)] bg-[color-mix(in_srgb,var(--q-primary)_14%,transparent)]"
                  : "border-transparent hover:border-[var(--q-border)] hover:bg-white/5"
              }`}
            >
              <div className="flex items-center gap-3 min-w-0">
                <Icon className="h-4 w-4 shrink-0 text-[var(--q-primary)]" />
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="text-sm font-semibold text-[var(--q-text)]">
                      {item.label}
                    </span>
                    <span className="rounded-md border border-[var(--q-border)] px-1.5 py-0.5 text-[10px] font-mono text-[var(--q-text-muted)]">
                      {item.group}
                    </span>
                  </div>
                  <p className="truncate text-xs text-[var(--q-text-muted)]">
                    {item.description}
                  </p>
                </div>
              </div>
              <ArrowRight className="h-3.5 w-3.5 shrink-0 text-[var(--q-text-muted)]" />
            </button>
          );
        })}
        {filtered.length === 0 && (
          <div className="py-8 text-center text-xs text-[var(--q-text-muted)]">
            No matching modules found.
          </div>
        )}
      </div>
    </FloatingModal>
  );
};

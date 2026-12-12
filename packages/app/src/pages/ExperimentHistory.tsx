import React, { useMemo, useState } from "react";
import {
  History,
  Play,
  Trash2,
  Download,
  Search,
  GitCompare,
  Sparkles,
} from "lucide-react";
import type { StoredExperiment } from "@quanteon/core";
import { useSimulation } from "@quanteon/ui";
import {
  GlassCard,
  StatTile,
  NeonButton,
  FloatingModal,
} from "../components/GlassPrimitives";

export const ExperimentHistoryPage: React.FC = () => {
  const {
    savedExperiments,
    loadExperiment,
    deleteExperiment,
    setActiveView,
  } = useSimulation();

  const [query, setQuery] = useState("");
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [compareOpen, setCompareOpen] = useState(false);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return savedExperiments;
    return savedExperiments.filter(
      (e) =>
        e.model.name.toLowerCase().includes(q) ||
        e.model.description?.toLowerCase().includes(q),
    );
  }, [savedExperiments, query]);

  const toggleSelect = (id: string) => {
    setSelectedIds((prev) =>
      prev.includes(id)
        ? prev.filter((x) => x !== id)
        : prev.length < 2
          ? [...prev, id]
          : [prev[1]!, id],
    );
  };

  const compared: StoredExperiment[] = useMemo(
    () => savedExperiments.filter((e) => selectedIds.includes(e.id)),
    [savedExperiments, selectedIds],
  );

  const handleExportJSON = () => {
    const blob = new Blob([JSON.stringify(savedExperiments, null, 2)], {
      type: "application/json",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `quanteon_experiments_${new Date().toISOString().slice(0, 10)}.json`;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            Experiment History & Comparison
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Manage saved stochastic runs, compare results side-by-side in floating glass modals, or export JSON archives.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <NeonButton
            variant="secondary"
            disabled={compared.length < 2}
            onClick={() => setCompareOpen(true)}
          >
            <GitCompare className="h-3.5 w-3.5" />
            Compare ({compared.length}/2)
          </NeonButton>
          <NeonButton variant="secondary" onClick={handleExportJSON}>
            <Download className="h-3.5 w-3.5" />
            Export JSON
          </NeonButton>
        </div>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
        <StatTile label="Total Saved Runs" value={savedExperiments.length} icon={History} accent="primary" />
        <StatTile
          label="Computed Runs"
          value={savedExperiments.filter((e) => !!e.results).length}
          icon={Sparkles}
          accent="secondary"
        />
        <StatTile
          label="Selected for Diff"
          value={`${compared.length} / 2`}
          icon={GitCompare}
          accent="accent"
        />
      </div>

      <GlassCard
        title="Experiment Ledger"
        icon={History}
        action={
          <div className="relative">
            <Search className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--q-text-muted)]" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Filter experiments..."
              className="q-input rounded-xl py-1.5 pl-8 pr-3 text-xs"
            />
          </div>
        }
      >
        {filtered.length === 0 ? (
          <div className="py-12 text-center text-xs text-[var(--q-text-muted)]">
            No saved experiments yet. Run a model in Simulation Studio and click Save.
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            {filtered.map((exp) => {
              const checked = selectedIds.includes(exp.id);
              const mean = exp.results?.outputs[0]?.statistics.mean;
              return (
                <div
                  key={exp.id}
                  className={`flex flex-col justify-between rounded-2xl border p-4 transition-all ${
                    checked
                      ? "border-[var(--q-primary)] bg-[color-mix(in_srgb,var(--q-primary)_10%,transparent)]"
                      : "border-[var(--q-border)] bg-[var(--q-bg-input)]"
                  }`}
                >
                  <div className="flex items-start justify-between gap-3">
                    <label className="flex items-start gap-2.5 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={checked}
                        onChange={() => toggleSelect(exp.id)}
                        className="mt-1 h-4 w-4 rounded"
                      />
                      <div>
                        <div className="text-sm font-bold text-[var(--q-text)]">
                          {exp.model.name}
                        </div>
                        <div className="mt-0.5 text-[11px] text-[var(--q-text-muted)]">
                          {exp.model.variables.length} vars ·{" "}
                          {(exp.results?.iterationsCompleted ?? 10000).toLocaleString()} paths ·{" "}
                          {exp.results?.metadata.samplingMethod ?? "latin-hypercube"}
                        </div>
                      </div>
                    </label>
                    <span className="rounded-full border border-[var(--q-border)] px-2 py-0.5 font-mono text-[10px] text-[var(--q-primary)]">
                      {mean !== undefined ? `μ = ${mean.toFixed(3)}` : "Saved"}
                    </span>
                  </div>

                  <div className="mt-4 flex items-center justify-end gap-2">
                    <NeonButton
                      size="sm"
                      variant="secondary"
                      onClick={() => {
                        loadExperiment(exp);
                        setActiveView("studio");
                      }}
                    >
                      <Play className="h-3 w-3" />
                      Load
                    </NeonButton>
                    <NeonButton
                      size="sm"
                      variant="danger"
                      onClick={() => deleteExperiment(exp.id)}
                    >
                      <Trash2 className="h-3 w-3" />
                    </NeonButton>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </GlassCard>

      <FloatingModal
        open={compareOpen}
        onClose={() => setCompareOpen(false)}
        title="Side-by-Side Experiment Comparison"
        subtitle="Comparing configuration and output statistics across selected runs"
        maxWidth="max-w-2xl"
      >
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          {compared.map((exp) => {
            const s = exp.results?.outputs[0]?.statistics;
            return (
              <div
                key={exp.id}
                className="rounded-2xl border border-[var(--q-border)] bg-[var(--q-bg-input)] p-4"
              >
                <div className="text-sm font-bold text-[var(--q-primary)]">
                  {exp.model.name}
                </div>
                <div className="mt-2 flex flex-col gap-1.5 text-xs font-mono">
                  <div className="flex justify-between">
                    <span className="text-[var(--q-text-muted)]">Iterations:</span>
                    <span>{(exp.results?.iterationsCompleted ?? 10000).toLocaleString()}</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-[var(--q-text-muted)]">Sampling:</span>
                    <span>{exp.results?.metadata.samplingMethod ?? "latin-hypercube"}</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-[var(--q-text-muted)]">Mean:</span>
                    <span>{s ? s.mean.toFixed(4) : "—"}</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-[var(--q-text-muted)]">StdDev:</span>
                    <span>{s ? s.standardDeviation.toFixed(4) : "—"}</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-[var(--q-text-muted)]">P5 / P95:</span>
                    <span>
                      {s
                        ? `${(s.percentiles[5] ?? s.min).toFixed(2)} / ${(s.percentiles[95] ?? s.max).toFixed(2)}`
                        : "—"}
                    </span>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </FloatingModal>
    </div>
  );
};

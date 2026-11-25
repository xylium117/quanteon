/**
 * Overview Dashboard Page
 */

import React, { useMemo } from 'react';
import {
  FlaskConical,
  BarChart3,
  Layers,
  Activity,
  Play,
  Clock,
  Sparkles,
  ArrowUpRight,
  TrendingUp,
  Cpu,
  Layers3,
  FolderOpen,
} from 'lucide-react';
import { useSimulation } from '../store/SimulationContext';
import { ResponsiveContainer, BarChart, Bar, XAxis, YAxis, Tooltip, CartesianGrid } from 'recharts';
import { EXAMPLE_EXPERIMENTS } from '../experiments/examples';

export const OverviewPage: React.FC = () => {
  const {
    savedExperiments,
    results,
    model,
    loadExperiment,
    setActiveView,
    runSimulation,
  } = useSimulation();

  // Summary Metrics
  const totalExperiments = savedExperiments.length;
  const totalIterations = savedExperiments.reduce((sum, e) => sum + (e.results?.iterationsCompleted || 0), 0) +
    (results?.iterationsCompleted || 0);
  const totalSimulationsExecuted = savedExperiments.filter((e) => !!e.results).length + (results ? 1 : 0);
  const avgExecutionTime = savedExperiments.length > 0
    ? Math.round(savedExperiments.reduce((sum, e) => sum + (e.results?.executionTimeMs || 0), 0) / Math.max(1, totalSimulationsExecuted))
    : 0;

  // Chart: Distribution Types Used across saved models
  const distributionUsageData = useMemo(() => {
    const counts: Record<string, number> = {};
    for (const exp of savedExperiments) {
      for (const v of exp.model.variables) {
        counts[v.distribution] = (counts[v.distribution] || 0) + 1;
      }
    }
    return Object.entries(counts).map(([name, count]) => ({
      name,
      count,
    }));
  }, [savedExperiments]);

  // Chart: Experiment Performance (Iterations vs Execution Time)
  const performanceData = useMemo(() => {
    return savedExperiments
      .filter((e) => !!e.results)
      .slice(0, 6)
      .map((e) => ({
        name: e.model.name.length > 18 ? e.model.name.slice(0, 15) + '...' : e.model.name,
        iterations: (e.results?.iterationsCompleted || 10000) / 1000,
        timeMs: e.results?.executionTimeMs || 50,
      }));
  }, [savedExperiments]);

  return (
    <div className="flex flex-col gap-6 p-6 max-w-7xl mx-auto">
      {/* Top Banner / Welcome */}
      <div className="flex flex-wrap items-center justify-between gap-4 rounded-2xl bg-gradient-to-r from-quanteon-bg-elevated via-quanteon-bg-elevated to-quanteon-primary/10 p-6 border border-quanteon-border shadow-lg">
        <div className="flex flex-col gap-1.5 max-w-2xl">
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-quanteon-primary">
            <Sparkles className="h-4 w-4" />
            <span>Probabilistic Computing Laboratory</span>
          </div>
          <h1 className="text-2xl font-bold text-quanteon-text-primary tracking-tight">
            QUANTEON Simulation Laboratory
          </h1>
          <p className="text-sm text-quanteon-text-secondary leading-relaxed">
            Construct multivariate stochastic models, configure non-parametric distributions, execute high-throughput Monte Carlo experiments, and analyze tail risk with mathematical precision.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <button
            type="button"
            onClick={() => setActiveView('studio')}
            className="flex items-center gap-2 rounded-xl bg-quanteon-primary px-4 py-2.5 text-sm font-semibold text-quanteon-bg hover:bg-quanteon-primary/90 transition-all shadow-md active:scale-95"
          >
            <FlaskConical className="h-4 w-4" />
            <span>Open Studio</span>
          </button>
          <button
            type="button"
            onClick={() => setActiveView('lab')}
            className="flex items-center gap-2 rounded-xl bg-quanteon-bg-elevated px-4 py-2.5 text-sm font-semibold text-quanteon-text-primary border border-quanteon-border hover:bg-quanteon-border/60 transition-all"
          >
            <Layers className="h-4 w-4" />
            <span>Probability Lab</span>
          </button>
        </div>
      </div>

      {/* Summary KPI Cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
        <div className="rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border flex flex-col gap-1">
          <div className="flex items-center justify-between text-xs text-quanteon-text-secondary">
            <span>Total Experiments</span>
            <FolderOpen className="h-4 w-4 text-quanteon-primary" />
          </div>
          <span className="text-2xl font-bold text-quanteon-text-primary font-mono">{totalExperiments}</span>
          <span className="text-[11px] text-quanteon-text-secondary">Models configured</span>
        </div>

        <div className="rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border flex flex-col gap-1">
          <div className="flex items-center justify-between text-xs text-quanteon-text-secondary">
            <span>Iterations Executed</span>
            <Cpu className="h-4 w-4 text-quanteon-secondary" />
          </div>
          <span className="text-2xl font-bold text-quanteon-text-primary font-mono">{totalIterations.toLocaleString()}</span>
          <span className="text-[11px] text-quanteon-secondary font-medium">100% numerical computation</span>
        </div>

        <div className="rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border flex flex-col gap-1">
          <div className="flex items-center justify-between text-xs text-quanteon-text-secondary">
            <span>Simulations Run</span>
            <Play className="h-4 w-4 text-quanteon-highlight" />
          </div>
          <span className="text-2xl font-bold text-quanteon-text-primary font-mono">{totalSimulationsExecuted}</span>
          <span className="text-[11px] text-quanteon-text-secondary">Active experiments</span>
        </div>

        <div className="rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border flex flex-col gap-1">
          <div className="flex items-center justify-between text-xs text-quanteon-text-secondary">
            <span>Avg Compute Time</span>
            <Clock className="h-4 w-4 text-quanteon-warning" />
          </div>
          <span className="text-2xl font-bold text-quanteon-text-primary font-mono">{avgExecutionTime} ms</span>
          <span className="text-[11px] text-quanteon-text-secondary">Web Worker execution</span>
        </div>
      </div>

      {/* Visual Analytics Grid */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {/* A. Distribution Types Overview */}
        <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold text-quanteon-text-primary">Distribution Types Across Models</h3>
              <p className="text-xs text-quanteon-text-secondary">Frequencies of random variable distributions configured</p>
            </div>
            <button
              type="button"
              onClick={() => setActiveView('distributions')}
              className="text-xs text-quanteon-primary hover:underline flex items-center gap-1"
            >
              <span>Explore all 18</span>
              <ArrowUpRight className="h-3 w-3" />
            </button>
          </div>

          <div className="h-56 w-full">
            <ResponsiveContainer width="100%" height="100%">
              <BarChart data={distributionUsageData} margin={{ top: 10, right: 10, left: -20, bottom: 20 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#253247" opacity={0.6} />
                <XAxis dataKey="name" stroke="#91A0B5" tick={{ fill: '#91A0B5', fontSize: 10 }} interval={0} angle={-30} textAnchor="end" />
                <YAxis stroke="#91A0B5" tick={{ fill: '#91A0B5', fontSize: 11 }} allowDecimals={false} />
                <Tooltip
                  contentStyle={{ backgroundColor: '#141C2A', borderColor: '#253247', borderRadius: '8px', color: '#EDF2FA', fontSize: '12px' }}
                />
                <Bar dataKey="count" fill="#6C8CFF" radius={[4, 4, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </div>
        </div>

        {/* B. Execution Time vs Scale */}
        <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold text-quanteon-text-primary">Experiment Computational Scaling</h3>
              <p className="text-xs text-quanteon-text-secondary">Runtime in milliseconds across simulated models</p>
            </div>
            <span className="text-xs font-mono text-quanteon-secondary">Multithreaded</span>
          </div>

          <div className="h-56 w-full">
            <ResponsiveContainer width="100%" height="100%">
              <BarChart data={performanceData} margin={{ top: 10, right: 10, left: -20, bottom: 20 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#253247" opacity={0.6} />
                <XAxis dataKey="name" stroke="#91A0B5" tick={{ fill: '#91A0B5', fontSize: 10 }} interval={0} angle={-30} textAnchor="end" />
                <YAxis stroke="#91A0B5" tick={{ fill: '#91A0B5', fontSize: 11 }} />
                <Tooltip
                  contentStyle={{ backgroundColor: '#141C2A', borderColor: '#253247', borderRadius: '8px', color: '#EDF2FA', fontSize: '12px' }}
                  formatter={(val, name) => [name === 'timeMs' ? `${val} ms` : `${val}k iters`, name === 'timeMs' ? 'Compute Time' : 'Iterations']}
                />
                <Bar dataKey="timeMs" fill="#32D6C0" radius={[4, 4, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </div>
        </div>
      </div>

      {/* C. Recent Experiments Table */}
      <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold text-quanteon-text-primary">Recent Experiment Library</h3>
            <p className="text-xs text-quanteon-text-secondary">Quickly load, configure, or execute standard probabilistic models</p>
          </div>
          <button
            type="button"
            onClick={() => setActiveView('history')}
            className="text-xs text-quanteon-primary hover:underline flex items-center gap-1"
          >
            <span>View all in History</span>
            <ArrowUpRight className="h-3 w-3" />
          </button>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs text-quanteon-text-secondary">
            <thead className="border-b border-quanteon-border bg-quanteon-bg/60 text-quanteon-text-primary font-medium">
              <tr>
                <th className="py-2.5 px-3">Experiment Name</th>
                <th className="py-2.5 px-3">Random Variables</th>
                <th className="py-2.5 px-3">Iterations</th>
                <th className="py-2.5 px-3">Primary Output</th>
                <th className="py-2.5 px-3">Mean</th>
                <th className="py-2.5 px-3">Status</th>
                <th className="py-2.5 px-3 text-right">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-quanteon-border/60">
              {savedExperiments.slice(0, 5).map((exp) => {
                const outResult = exp.results?.outputs[0];
                const isCurrent = exp.model.id === model.id;

                return (
                  <tr key={exp.id} className="hover:bg-quanteon-bg/40 transition-colors">
                    <td className="py-3 px-3 font-medium text-quanteon-text-primary">
                      <div className="flex items-center gap-2">
                        {isCurrent && <span className="h-1.5 w-1.5 rounded-full bg-quanteon-primary" />}
                        <span className="truncate max-w-[220px]">{exp.model.name}</span>
                      </div>
                    </td>
                    <td className="py-3 px-3 font-mono">
                      {exp.model.variables.map((v) => v.symbol).join(', ')}
                    </td>
                    <td className="py-3 px-3 font-mono">
                      {(exp.results?.iterationsCompleted || 10000).toLocaleString()}
                    </td>
                    <td className="py-3 px-3">
                      {exp.model.outputVariables[0]?.name || 'Output'}
                    </td>
                    <td className="py-3 px-3 font-mono text-quanteon-secondary font-semibold">
                      {outResult ? outResult.statistics.mean.toFixed(3) : '—'}
                    </td>
                    <td className="py-3 px-3">
                      <span className="rounded-full bg-quanteon-bg px-2 py-0.5 text-[10px] border border-quanteon-border text-quanteon-text-primary">
                        {exp.results ? 'Computed' : 'Ready'}
                      </span>
                    </td>
                    <td className="py-3 px-3 text-right">
                      <button
                        type="button"
                        onClick={() => {
                          loadExperiment(exp);
                          setActiveView('studio');
                        }}
                        className="rounded-lg bg-quanteon-primary/10 px-2.5 py-1 text-xs font-semibold text-quanteon-primary hover:bg-quanteon-primary hover:text-quanteon-bg transition-all"
                      >
                        Load in Studio
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};

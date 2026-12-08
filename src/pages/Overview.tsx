/**
 * Overview Dashboard Page
 */

import React, { useMemo } from "react";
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
  Zap,
  Database,
  Search,
} from "lucide-react";
import { useSimulation } from "../store/SimulationContext";
import { EXAMPLE_EXPERIMENTS } from "../experiments/examples";
import {
  MetricCard,
  ActivityFeed,
  type ActivityItem,
  DistributionDonut,
  PerformanceScatter,
  ExperimentTable,
  QuickActionCard,
} from "../components/dashboard";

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
  const totalIterations =
    savedExperiments.reduce(
      (sum, e) => sum + (e.results?.iterationsCompleted || 0),
      0,
    ) + (results?.iterationsCompleted || 0);
  const totalSimulationsExecuted =
    savedExperiments.filter((e) => !!e.results).length + (results ? 1 : 0);
  const avgExecutionTime =
    savedExperiments.length > 0
      ? Math.round(
          savedExperiments.reduce(
            (sum, e) => sum + (e.results?.executionTimeMs || 0),
            0,
          ) / Math.max(1, totalSimulationsExecuted),
        )
      : 0;

  // Distribution usage data for donut chart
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

  // Performance data for scatter plot
  const performanceData = useMemo(() => {
    return savedExperiments
      .filter((e) => !!e.results)
      .slice(0, 10)
      .map((e) => ({
        name:
          e.model.name.length > 18
            ? e.model.name.slice(0, 15) + "..."
            : e.model.name,
        iterations: e.results?.iterationsCompleted || 10000,
        timeMs: e.results?.executionTimeMs || 50,
      }));
  }, [savedExperiments]);

  // Experiment table data
  const experimentTableData = useMemo(() => {
    return savedExperiments.map((exp) => ({
      id: exp.id,
      name: exp.model.name,
      description: `Model with ${exp.model.variables.length} variables`,
      variables: exp.model.variables.map((v) => v.symbol),
      iterations:
        exp.results?.iterationsCompleted ||
        (exp.model as { settings?: { iterations?: number } }).settings
          ?.iterations ||
        10000,
      primaryOutput: exp.model.outputVariables[0]?.name || "Output",
      mean: exp.results?.outputs[0]?.statistics?.mean ?? null,
      status: exp.results ? ("computed" as const) : ("ready" as const),
      executionTimeMs: exp.results?.executionTimeMs,
      createdAt: exp.model.createdAt || Date.now(),
      updatedAt: exp.model.updatedAt || Date.now(),
    }));
  }, [savedExperiments]);

  // Activity feed items
  const activityItems = useMemo(() => {
    const items: ActivityItem[] = [];
    for (const exp of savedExperiments.slice(0, 5)) {
      if (exp.results) {
        items.push({
          id: `activity-${exp.id}`,
          timestamp: exp.model.updatedAt || Date.now(),
          title: `Simulation completed: ${exp.model.name}`,
          description: `${exp.results.iterationsCompleted.toLocaleString()} iterations in ${exp.results.executionTimeMs}ms`,
          status: "completed" as const,
          metadata: {
            variables: exp.model.variables.length,
            output: exp.model.outputVariables[0]?.name || "Output",
          },
          onClick: () => {
            loadExperiment(exp);
            setActiveView("studio");
          },
        });
      }
    }
    if (results) {
      items.unshift({
        id: "activity-current",
        timestamp: Date.now(),
        title: "Current model ready",
        description: `${model.variables.length} variables configured`,
        status: "pending" as const,
        metadata: {
          iterations:
            (model as { settings?: { iterations?: number } }).settings
              ?.iterations || 10000,
        },
        onClick: () => setActiveView("studio"),
      });
    }
    return items;
  }, [savedExperiments, results, model, loadExperiment, setActiveView]);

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
            Construct multivariate stochastic models, configure non-parametric
            distributions, execute high-throughput Monte Carlo experiments, and
            analyze tail risk with mathematical precision.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <button
            type="button"
            onClick={() => setActiveView("studio")}
            className="inline-flex items-center gap-2 rounded-xl bg-quanteon-primary/15 border border-quanteon-primary/30 px-4 py-2.5 text-sm font-medium text-quanteon-primary hover:bg-quanteon-primary hover:text-quanteon-bg transition-all shadow-sm hover:shadow-quanteon-primary/20"
          >
            <FlaskConical className="h-4 w-4" />
            <span>Open Studio</span>
          </button>
          <button
            type="button"
            onClick={() => setActiveView("lab")}
            className="inline-flex items-center gap-2 rounded-xl bg-quanteon-secondary/15 border border-quanteon-secondary/30 px-4 py-2.5 text-sm font-medium text-quanteon-secondary hover:bg-quanteon-secondary hover:text-quanteon-bg transition-all shadow-sm hover:shadow-quanteon-secondary/20"
          >
            <Layers className="h-4 w-4" />
            <span>Probability Lab</span>
          </button>
        </div>
      </div>

      {/* Summary KPI Cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
        <MetricCard
          value={totalExperiments}
          label="Total Experiments"
          icon={FolderOpen}
          color="primary"
          size="md"
          onClick={() => setActiveView("history")}
        />
        <MetricCard
          value={totalIterations.toLocaleString()}
          label="Iterations Executed"
          icon={Cpu}
          color="secondary"
          size="md"
          trend={{ value: 12.5, positive: true, label: "vs last session" }}
        />
        <MetricCard
          value={totalSimulationsExecuted}
          label="Simulations Run"
          icon={Play}
          color="highlight"
          size="md"
        />
        <MetricCard
          value={`${avgExecutionTime} ms`}
          label="Avg Compute Time"
          icon={Clock}
          color="warning"
          size="md"
        />
      </div>

      {/* Visual Analytics Grid */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {/* A. Distribution Types Overview */}
        <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold text-quanteon-text-primary">
                Distribution Types Across Models
              </h3>
              <p className="text-xs text-quanteon-text-secondary">
                Frequencies of random variable distributions configured
              </p>
            </div>
            <button
              type="button"
              onClick={() => setActiveView("distributions")}
              className="text-xs text-quanteon-primary hover:underline flex items-center gap-1"
            >
              <span>Explore all 18</span>
              <ArrowUpRight className="h-3 w-3" />
            </button>
          </div>

          <div className="h-56 w-full">
            <DistributionDonut
              data={distributionUsageData}
              height={224}
              innerRadius={50}
              outerRadius={80}
              showLegend={true}
              showLabels={true}
            />
          </div>
        </div>

        {/* B. Execution Time vs Scale */}
        <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold text-quanteon-text-primary">
                Experiment Computational Scaling
              </h3>
              <p className="text-xs text-quanteon-text-secondary">
                Runtime vs iterations across simulated models
              </p>
            </div>
            <span className="text-xs font-mono text-quanteon-secondary">
              Multithreaded
            </span>
          </div>

          <div className="h-56 w-full">
            <PerformanceScatter
              data={performanceData}
              height={224}
              logX={true}
              logY={false}
              showGrid={true}
            />
          </div>
        </div>
      </div>

      {/* Quick Actions & Activity Feed */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Quick Actions */}
        <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border lg:col-span-1">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold text-quanteon-text-primary">
                Quick Actions
              </h3>
              <p className="text-xs text-quanteon-text-secondary">
                Common workflows and shortcuts
              </p>
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <QuickActionCard
              icon={Zap}
              title="Run Simulation"
              description="Execute Monte Carlo"
              color="primary"
              size="sm"
              badge="Hot"
              onClick={runSimulation}
              disabled={!model.variables.length}
              className="h-full"
            />
            <QuickActionCard
              icon={Search}
              title="Find Models"
              description="Browse experiment library"
              color="secondary"
              size="sm"
              onClick={() => setActiveView("history")}
              className="h-full"
            />
            <QuickActionCard
              icon={Layers3}
              title="Probability Lab"
              description="Configure distributions"
              color="highlight"
              size="sm"
              onClick={() => setActiveView("lab")}
              className="h-full"
            />
            <QuickActionCard
              icon={Database}
              title="View History"
              description="Past experiments & results"
              color="warning"
              size="sm"
              onClick={() => setActiveView("history")}
              className="h-full"
            />
          </div>
        </div>

        {/* Activity Feed */}
        <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border lg:col-span-2">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold text-quanteon-text-primary">
                Recent Activity
              </h3>
              <p className="text-xs text-quanteon-text-secondary">
                Latest simulations and model changes
              </p>
            </div>
            <button
              type="button"
              onClick={() => setActiveView("history")}
              className="text-xs text-quanteon-primary hover:underline flex items-center gap-1"
            >
              <span>View all</span>
              <ArrowUpRight className="h-3 w-3" />
            </button>
          </div>

          <ActivityFeed
            items={activityItems}
            maxItems={5}
            showTimestamp={true}
            compact={false}
          />
        </div>
      </div>

      {/* C. Recent Experiments Table */}
      <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold text-quanteon-text-primary">
              Recent Experiment Library
            </h3>
            <p className="text-xs text-quanteon-text-secondary">
              Quickly load, configure, or execute standard probabilistic models
            </p>
          </div>
          <button
            type="button"
            onClick={() => setActiveView("history")}
            className="text-xs text-quanteon-primary hover:underline flex items-center gap-1"
          >
            <span>View all in History</span>
            <ArrowUpRight className="h-3 w-3" />
          </button>
        </div>

        <ExperimentTable
          data={experimentTableData}
          onRowClick={(row) => {
            const exp = savedExperiments.find((e) => e.id === row.id);
            if (exp) {
              loadExperiment(exp);
              setActiveView("studio");
            }
          }}
          onAction={(action, row) => {
            const exp = savedExperiments.find((e) => e.id === row.id);
            if (!exp) return;
            switch (action) {
              case "view":
                loadExperiment(exp);
                setActiveView("studio");
                break;
              case "duplicate":
                // Could implement duplication logic
                break;
              case "export":
                // Could implement export logic
                break;
              case "delete":
                // Could implement delete logic
                break;
            }
          }}
          searchable={true}
          sortable={true}
          selectable={false}
          pageSize={5}
        />
      </div>
    </div>
  );
};

/**
 * Sensitivity Analysis Module
 *
 * Implements:
 * - One-At-A-Time (OAT) parameter perturbation
 * - Tornado charts
 * - Pearson correlation and Spearman rank correlation
 * - Parameter importance ranking & variance contributions
 */

import React, { useState, useEffect } from 'react';
import { useSimulation } from '../store/SimulationContext';
import {
  GitCompare,
  TrendingUp,
  Sliders,
  Play,
  RotateCcw,
  Sparkles,
  Info,
  BarChart2,
} from 'lucide-react';
import {
  ResponsiveContainer,
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ReferenceLine,
} from 'recharts';
import { runSensitivityAnalysis } from '../sensitivity';
import type { SensitivityResult, TornadoPoint } from '../types';
import { QUANTEON_COLORS } from '../components/charts/chartUtils';

export const SensitivityAnalysisPage: React.FC = () => {
  const { model } = useSimulation();

  const [perturbation, setPerturbation] = useState<number>(0.20); // 20%
  const [targetOutput, setTargetOutput] = useState<string>(
    model.outputVariables[0]?.symbol || model.expressions[0]?.symbol || 'out'
  );
  const [results, setResults] = useState<SensitivityResult[]>([]);
  const [isLoading, setIsLoading] = useState<boolean>(false);

  const executeAnalysis = async () => {
    setIsLoading(true);
    try {
      const res = await runSensitivityAnalysis(model, targetOutput, perturbation);
      setResults(res);
    } catch (err) {
      console.error('Sensitivity analysis error:', err);
    } finally {
      setIsLoading(false);
    }
  };

  useEffect(() => {
    executeAnalysis();
  }, [model, targetOutput, perturbation]);

  // Format tornado chart data
  const tornadoData = results[0]?.tornadoData || [];

  return (
    <div className="flex flex-col gap-6 p-6 max-w-7xl mx-auto">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4 border-b border-quanteon-border pb-4">
        <div>
          <div className="flex items-center gap-2">
            <GitCompare className="h-5 w-5 text-quanteon-primary" />
            <h1 className="text-xl font-bold text-quanteon-text-primary">
              Global & One-At-A-Time Sensitivity Analysis
            </h1>
          </div>
          <p className="text-xs text-quanteon-text-secondary mt-1">
            Quantify which model parameters and stochastic inputs exert the greatest variance impact on simulation outputs.
          </p>
        </div>

        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2 bg-quanteon-bg-elevated px-3 py-1.5 rounded-lg border border-quanteon-border text-xs">
            <span className="text-quanteon-text-secondary">Perturbation:</span>
            <select
              value={perturbation}
              onChange={(e) => setPerturbation(parseFloat(e.target.value))}
              className="bg-quanteon-bg text-quanteon-text-primary px-2 py-0.5 rounded border border-quanteon-border font-mono"
            >
              <option value={0.10}>±10%</option>
              <option value={0.20}>±20%</option>
              <option value={0.30}>±30%</option>
            </select>
          </div>

          <button
            type="button"
            onClick={executeAnalysis}
            disabled={isLoading}
            className="flex items-center gap-1.5 rounded-xl bg-quanteon-primary px-4 py-2 text-xs font-semibold text-quanteon-bg hover:bg-quanteon-primary/90 transition-all shadow-md active:scale-95 disabled:opacity-50"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            <span>{isLoading ? 'Computing...' : 'Recalculate'}</span>
          </button>
        </div>
      </div>

      {/* Tornado Impact Chart */}
      <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border">
        <div>
          <h3 className="text-sm font-semibold text-quanteon-text-primary">
            Tornado Chart (Parameter Perturbation Impact)
          </h3>
          <p className="text-xs text-quanteon-text-secondary">
            Swing in target output expectation when perturbing each input parameter by ±{(perturbation * 100).toFixed(0)}%
          </p>
        </div>

        <div className="h-72 w-full">
          <ResponsiveContainer width="100%" height="100%">
            <BarChart
              data={tornadoData}
              layout="vertical"
              margin={{ top: 10, right: 30, left: 40, bottom: 20 }}
            >
              <CartesianGrid strokeDasharray="3 3" stroke="#253247" opacity={0.6} />
              <XAxis type="number" stroke="#91A0B5" tick={{ fill: '#91A0B5', fontSize: 11 }} />
              <YAxis
                dataKey="parameter"
                type="category"
                stroke="#91A0B5"
                tick={{ fill: '#91A0B5', fontSize: 11, fontWeight: 'bold' }}
              />
              <Tooltip
                contentStyle={{ backgroundColor: '#141C2A', borderColor: '#253247', borderRadius: '8px', color: '#EDF2FA', fontSize: '12px' }}
                formatter={(val: any) => [Number(val).toFixed(3), 'Output Impact']}
              />
              <Bar dataKey="impact" fill={QUANTEON_COLORS.primary} radius={[0, 4, 4, 0]} />
            </BarChart>
          </ResponsiveContainer>
        </div>
      </div>

      {/* Sensitivity & Correlation Ranking Table */}
      <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border">
        <div>
          <h3 className="text-sm font-semibold text-quanteon-text-primary">
            Parameter Importance & Correlation Matrix
          </h3>
          <p className="text-xs text-quanteon-text-secondary">
            Pearson linear correlation (r), Spearman monotonic rank correlation (ρ), and estimated variance contribution
          </p>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs text-quanteon-text-secondary">
            <thead className="border-b border-quanteon-border bg-quanteon-bg/60 text-quanteon-text-primary font-medium">
              <tr>
                <th className="py-2.5 px-3">Rank</th>
                <th className="py-2.5 px-3">Parameter / Input</th>
                <th className="py-2.5 px-3">Pearson Correlation (r)</th>
                <th className="py-2.5 px-3">Spearman Rank (ρ)</th>
                <th className="py-2.5 px-3">Variance Contribution</th>
                <th className="py-2.5 px-3">Sensitivity Category</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-quanteon-border/60">
              {results.map((item, idx) => {
                const isHigh = item.varianceContribution > 25;
                const isMed = item.varianceContribution >= 10 && item.varianceContribution <= 25;

                return (
                  <tr key={item.variableId} className="hover:bg-quanteon-bg/40 transition-colors">
                    <td className="py-3 px-3 font-mono font-bold text-quanteon-primary">
                      #{idx + 1}
                    </td>
                    <td className="py-3 px-3 font-semibold text-quanteon-text-primary">
                      {item.variableName}
                    </td>
                    <td className="py-3 px-3 font-mono">
                      {item.correlation > 0 ? `+${item.correlation.toFixed(3)}` : item.correlation.toFixed(3)}
                    </td>
                    <td className="py-3 px-3 font-mono">
                      {item.rankCorrelation > 0 ? `+${item.rankCorrelation.toFixed(3)}` : item.rankCorrelation.toFixed(3)}
                    </td>
                    <td className="py-3 px-3 font-mono font-bold text-quanteon-secondary">
                      {item.varianceContribution}%
                    </td>
                    <td className="py-3 px-3">
                      <span
                        className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                          isHigh
                            ? 'bg-quanteon-error/15 text-quanteon-error border border-quanteon-error/30'
                            : isMed
                            ? 'bg-quanteon-warning/15 text-quanteon-warning border border-quanteon-warning/30'
                            : 'bg-quanteon-bg text-quanteon-text-secondary border border-quanteon-border'
                        }`}
                      >
                        {isHigh ? 'Dominant Factor' : isMed ? 'Moderate Factor' : 'Secondary Factor'}
                      </span>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>

      {/* Methodological Context Note */}
      <div className="flex items-start gap-3 rounded-xl bg-quanteon-bg-elevated/40 p-4 border border-quanteon-border text-xs text-quanteon-text-secondary">
        <Info className="h-4 w-4 text-quanteon-primary shrink-0 mt-0.5" />
        <p>
          <strong>Scientific Interpretation:</strong> Pearson correlation measures linear dependence; Spearman rank correlation measures monotonic relationships. When non-linear interactions are present, variance contribution indices (Sobol / ANOVA decomposition) provide a more faithful reflection of global sensitivity than local derivatives.
        </p>
      </div>
    </div>
  );
};

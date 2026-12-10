/**
 * Tornado Chart Data Generation
 */

import type { OATResult } from './oat';

export interface TornadoPoint {
  parameter: string;
  lowValue: number;
  highValue: number;
  baseValue: number;
  impact: number;
}

export interface TornadoChartData {
  baseValue: number;
  points: TornadoPoint[];
}

/**
 * Calculates tornado chart data from OAT results
 * Sorts by impact magnitude (descending)
 */
export function calculateTornadoData(oatResults: OATResult[]): TornadoChartData {
  if (oatResults.length === 0) {
    return { baseValue: 0, points: [] };
  }

  const baseValue = oatResults[0].baseOutput;

  const points: TornadoPoint[] = oatResults.map((r) => ({
    parameter: r.parameter,
    lowValue: r.lowOutput,
    highValue: r.highOutput,
    baseValue: r.baseOutput,
    impact: r.swing,
  }));

  // Sort by impact magnitude descending
  points.sort((a, b) => Math.abs(b.impact) - Math.abs(a.impact));

  return { baseValue, points };
}
/**
 * Backtest Adapter - Quanteon Visualization Library
 *
 * Adapts BacktestResult to time series chart data formats.
 * Following dataviz methodology: data transforms are explicit, validated.
 */

import {
  BacktestResult,
  EquityCurveData,
  DrawdownData,
  RollingMetricsData,
  RegimeData,
  TradeDistributionData,
  MonthlyReturnsData,
  TimeSeriesPoint,
  DrawdownPeriod,
  Trade
} from '../types/chart';

export class BacktestAdapter {
  /**
   * Convert backtest result to equity curve data
   */
  toEquityCurve(backtest: BacktestResult): EquityCurveData {
    const equity = backtest.equityCurve.map(point => ({
      timestamp: point.timestamp,
      value: point.value,
      label: point.label
    }));

    let benchmark: TimeSeriesPoint[] | undefined;
    // If benchmark data available in metadata, include it
    // This would come from a separate benchmark backtest

    return {
      equity,
      benchmark,
      initialCapital: backtest.metadata.initialCapital,
      currency: backtest.metadata.currency
    };
  }

  /**
   * Convert backtest result to drawdown underwater chart data
   */
  toDrawdownUnderwater(backtest: BacktestResult): DrawdownData {
    const equity = backtest.equityCurve;
    const n = equity.length;

    // Calculate running peak and drawdown
    const drawdowns: { timestamp: number; drawdown: number; peak: number }[] = [];
    let peak = equity[0].value;

    for (let i = 0; i < n; i++) {
      const value = equity[i].value;
      if (value > peak) peak = value;
      const dd = peak > 0 ? (value - peak) / peak : 0;
      const ts = equity[i].timestamp;
      drawdowns.push({
        timestamp: ts instanceof Date ? ts.getTime() : ts,
        drawdown: dd,
        peak
      });
    }

    // Identify drawdown periods
    const periods = this.identifyDrawdownPeriods(drawdowns);
    const worstDrawdowns = this.findWorstDrawdowns(periods, 5);

    return {
      drawdowns,
      periods,
      worstDrawdowns,
      maxDrawdown: backtest.metrics.maxDrawdown,
      maxDrawdownDuration: backtest.metrics.maxDrawdownDuration
    };
  }

  /**
   * Convert backtest result to rolling metrics data
   */
  toRollingMetrics(backtest: BacktestResult, window: number = 60, minPeriods: number = 20): RollingMetricsData {
    const equity = backtest.equityCurve;
    const n = equity.length;

    if (n < minPeriods) {
      return {
        timestamps: [],
        sharpe: [],
        volatility: [],
        window,
        minPeriods
      };
    }

    // Calculate returns
    const returns: number[] = [];
    const timestamps: number[] = [];
    for (let i = 1; i < n; i++) {
      const ret = (equity[i].value - equity[i - 1].value) / equity[i - 1].value;
      returns.push(ret);
      const ts = equity[i].timestamp;
      timestamps.push(ts instanceof Date ? ts.getTime() : ts);
    }

    const rollingSharpe: number[] = [];
    const rollingSortino: number[] = [];
    const rollingVolatility: number[] = [];
    const rollingBeta: number[] = [];
    const rollingAlpha: number[] = [];
    const rollingCorrelation: number[] = [];

    for (let i = window - 1; i < returns.length; i++) {
      const windowReturns = returns.slice(i - window + 1, i + 1);
      const mean = windowReturns.reduce((a, b) => a + b, 0) / windowReturns.length;
      const variance = windowReturns.reduce((sum, r) => sum + Math.pow(r - mean, 2), 0) / (windowReturns.length - 1);
      const std = Math.sqrt(Math.max(0, variance));

      // Annualize (assuming daily data)
      const annFactor = Math.sqrt(252);
      const annMean = mean * 252;
      const annStd = std * annFactor;

      rollingVolatility.push(annStd);
      rollingSharpe.push(annStd > 0 ? annMean / annStd : 0);

      // Sortino (downside deviation)
      const downsideReturns = windowReturns.filter(r => r < 0);
      const downsideVar = downsideReturns.length > 1
        ? downsideReturns.reduce((sum, r) => sum + r * r, 0) / downsideReturns.length
        : 0;
      const downsideStd = Math.sqrt(downsideVar) * annFactor;
      rollingSortino.push(downsideStd > 0 ? annMean / downsideStd : 0);

      // Beta/Alpha would need benchmark - placeholder
      rollingBeta.push(1);
      rollingAlpha.push(0);
      rollingCorrelation.push(1);
    }

    return {
      timestamps: timestamps.slice(window - 1),
      sharpe: rollingSharpe,
      sortino: rollingSortino,
      volatility: rollingVolatility,
      beta: rollingBeta,
      alpha: rollingAlpha,
      correlation: rollingCorrelation,
      window,
      minPeriods
    };
  }

  /**
   * Convert backtest result to regime shading data
   */
  toRegimeShading(backtest: BacktestResult, regimes?: Array<{ start: number; end: number; label: string; color?: string }>): RegimeData {
    const regimeData = regimes || backtest.regimes || [];

    return {
      regimes: regimeData.map(r => ({
        start: r.start,
        end: r.end,
        label: r.label,
        color: r.color || this.getRegimeColor(r.label)
      })),
      equityCurve: backtest.equityCurve.map(p => ({ timestamp: p.timestamp, value: p.value }))
    };
  }

  /**
   * Convert backtest result to trade distribution data
   */
  toTradeDistribution(backtest: BacktestResult): TradeDistributionData {
    const trades = backtest.trades;
    const n = trades.length;

    if (n === 0) {
      return {
        returns: [],
        pnls: [],
        durations: [],
        winRate: 0,
        profitFactor: 0,
        expectancy: 0
      };
    }

    const returns = trades.map(t => t.return);
    const pnls = trades.map(t => t.pnl);
    const durations = trades.map(t => t.exitTime - t.entryTime);

    const wins = trades.filter(t => t.pnl > 0);
    const losses = trades.filter(t => t.pnl <= 0);

    const winRate = wins.length / n;
    const avgWin = wins.length > 0 ? wins.reduce((sum, t) => sum + t.pnl, 0) / wins.length : 0;
    const avgLoss = losses.length > 0 ? Math.abs(losses.reduce((sum, t) => sum + t.pnl, 0) / losses.length) : 0;
    const profitFactor = avgLoss > 0 ? (avgWin * wins.length) / (avgLoss * losses.length) : 0;
    const expectancy = (winRate * avgWin) - ((1 - winRate) * avgLoss);

    return {
      returns,
      pnls,
      durations,
      winRate,
      profitFactor,
      expectancy,
      totalTrades: n,
      winningTrades: wins.length,
      losingTrades: losses.length,
      avgWin,
      avgLoss
    };
  }

  /**
   * Convert backtest result to monthly returns heatmap data
   */
  toMonthlyReturns(backtest: BacktestResult): MonthlyReturnsData {
    const monthlyReturns = backtest.monthlyReturns.flat();

    if (!monthlyReturns || monthlyReturns.length === 0) {
      return { years: [], months: [], returns: [] };
    }

    // Determine year range
    const equity = backtest.equityCurve;
    const startYear = new Date(equity[0].timestamp).getFullYear();
    const endYear = new Date(equity[equity.length - 1].timestamp).getFullYear();

    const years: number[] = [];
    const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
    const returns: number[][] = [];

    for (let year = startYear; year <= endYear; year++) {
      years.push(year);
      const yearReturns: number[] = [];

      for (let month = 0; month < 12; month++) {
        const idx = (year - startYear) * 12 + month;
        if (idx < monthlyReturns.length) {
          yearReturns.push(monthlyReturns[idx]);
        } else {
          yearReturns.push(NaN);
        }
      }
      returns.push(yearReturns);
    }

    // Calculate annual returns
    const annualReturns = returns.map(yearRet => {
      const valid = yearRet.filter(r => !isNaN(r));
      if (valid.length === 0) return NaN;
      let cumulative = 1;
      for (const r of valid) cumulative *= (1 + r);
      return cumulative - 1;
    });

    return {
      years,
      months,
      returns,
      annualReturns
    };
  }

  // Private helper methods

  private identifyDrawdownPeriods(drawdowns: Array<{ timestamp: number; drawdown: number; peak: number }>): DrawdownPeriod[] {
    const periods: DrawdownPeriod[] = [];
    let inDrawdown = false;
    let startIdx = 0;
    let peakValue = 0;
    let troughValue = Infinity;
    let troughIdx = 0;

    for (let i = 0; i < drawdowns.length; i++) {
      const dd = drawdowns[i];

      if (!inDrawdown && dd.drawdown < 0) {
        // Start of drawdown
        inDrawdown = true;
        startIdx = i;
        peakValue = dd.peak;
        troughValue = dd.peak * (1 + dd.drawdown);
        troughIdx = i;
      } else if (inDrawdown) {
        if (dd.drawdown < 0) {
          // Continue drawdown
          const currentValue = dd.peak * (1 + dd.drawdown);
          if (currentValue < troughValue) {
            troughValue = currentValue;
            troughIdx = i;
          }
        } else {
          // End of drawdown (recovery)
          inDrawdown = false;
          const endIdx = i - 1;
          const duration = drawdowns[endIdx].timestamp - drawdowns[startIdx].timestamp;
          const depth = (troughValue - peakValue) / peakValue;

          periods.push({
            start: drawdowns[startIdx].timestamp,
            end: drawdowns[endIdx].timestamp,
            peak: peakValue,
            trough: troughValue,
            depth: depth,
            duration,
            recovery: drawdowns[i].timestamp - drawdowns[troughIdx].timestamp
          });
        }
      }
    }

    // Handle case where drawdown extends to end
    if (inDrawdown) {
      const endIdx = drawdowns.length - 1;
      const duration = drawdowns[endIdx].timestamp - drawdowns[startIdx].timestamp;
      const depth = (troughValue - peakValue) / peakValue;

      periods.push({
        start: drawdowns[startIdx].timestamp,
        end: drawdowns[endIdx].timestamp,
        peak: peakValue,
        trough: troughValue,
        depth,
        duration,
        recovery: undefined
      });
    }

    return periods;
  }

  private findWorstDrawdowns(periods: DrawdownPeriod[], n: number): DrawdownPeriod[] {
    return [...periods]
      .sort((a, b) => a.depth - b.depth) // Most negative first
      .slice(0, n);
  }

  private getRegimeColor(label: string): string {
    const colors: Record<string, string> = {
      'bull': '#0ca30c',
      'bear': '#d03b3b',
      'sideways': '#fab219',
      'high_vol': '#ec835a',
      'low_vol': '#3987e5',
      'crisis': '#6250d6'
    };
    return colors[label.toLowerCase()] || '#6C8CFF';
  }
}
/**
 * @quanteon/data - 3.2 Microstructure Cleaning
 *
 * Implements:
 * - Brownlees-Gallo (2006) rolling trimmed-mean / MAD outlier filter for ticks
 * - Crossed / zero-spread / stale quote filtering
 * - Lee-Ready (1991) trade direction classification (quote rule + tick rule)
 * - Missing bar forward-filling on regular grids
 * - Corporate action (split & dividend) historical price adjustment
 */

import {
  CleaningReport,
  CorporateActionRecord,
  MarketBar,
  MarketQuote,
  MarketTick,
} from "./types";

export interface TickCleaningConfig {
  /** Half-window size k for Brownlees-Gallo neighborhood (2k+1) */
  windowHalfSize: number;
  /** Trimming fraction alpha (e.g. 0.1 trims 10% from each tail) */
  trimFraction: number;
  /** Sensitivity parameter gamma in Brownlees-Gallo */
  gamma: number;
  /** Threshold multiplier k_sigma */
  thresholdMultiplier: number;
  /** Deduplicate identical timestamp + price + size ticks */
  deduplicate: boolean;
  /** Use causal backward-only window (no future tick lookahead). Default: true. */
  causal?: boolean;
}

export const DEFAULT_TICK_CLEANING_CONFIG: TickCleaningConfig = {
  windowHalfSize: 10,
  trimFraction: 0.1,
  gamma: 0.0005,
  thresholdMultiplier: 5.0,
  deduplicate: true,
};

export interface QuoteCleaningConfig {
  /** Remove crossed or locked quotes (bid >= ask) */
  removeCrossedOrLocked: boolean;
  /** Maximum relative spread (ask - bid) / mid before flagging as bad quote */
  maxRelativeSpread: number;
  /** Remove consecutive identical quotes older than maxStaleMs */
  maxStaleMs?: number;
}

export const DEFAULT_QUOTE_CLEANING_CONFIG: QuoteCleaningConfig = {
  removeCrossedOrLocked: true,
  maxRelativeSpread: 0.1,
};

export class MicrostructureCleaner {
  /**
   * Brownlees-Gallo (2006) tick outlier filter:
   * Removes tick i if |p_i - mean_trimmed(N_i)| >= k * s_trimmed(N_i) + gamma
   */
  cleanTicks(
    ticks: MarketTick[],
    config: Partial<TickCleaningConfig> = {},
  ): { ticks: MarketTick[]; report: CleaningReport } {
    const cfg = { ...DEFAULT_TICK_CLEANING_CONFIG, ...config };
    const report: CleaningReport = {
      inputCount: ticks.length,
      outputCount: 0,
      removedOutliers: 0,
      removedCrossedQuotes: 0,
      removedStaleQuotes: 0,
      removedDuplicates: 0,
      filledMissingBars: 0,
    };

    if (ticks.length === 0) return { ticks: [], report };

    const sorted = [...ticks].sort(
      (a, b) => a.timestamp.getTime() - b.timestamp.getTime(),
    );

    // Optional deduplication
    let deduped: MarketTick[] = [];
    if (cfg.deduplicate) {
      let prevKey = "";
      for (const t of sorted) {
        if (t.price <= 0 || t.size <= 0 || !Number.isFinite(t.price)) {
          report.removedOutliers++;
          continue;
        }
        const key = `${t.timestamp.getTime()}|${t.price}|${t.size}`;
        if (key === prevKey) {
          report.removedDuplicates++;
          continue;
        }
        prevKey = key;
        deduped.push(t);
      }
    } else {
      deduped = sorted.filter((t) => t.price > 0 && t.size > 0 && Number.isFinite(t.price));
      report.removedOutliers += sorted.length - deduped.length;
    }

    if (deduped.length < 3) {
      report.outputCount = deduped.length;
      return { ticks: deduped, report };
    }

    const cleaned: MarketTick[] = [];
    const k = cfg.windowHalfSize;

    for (let i = 0; i < deduped.length; i++) {
      // Causal backward-only window by default to avoid future-tick lookahead bias (D31).
      const isCausal = cfg.causal !== false;
      const start = isCausal ? Math.max(0, i - 2 * k) : Math.max(0, i - k);
      const end = isCausal ? i - 1 : Math.min(deduped.length - 1, i + k);
      if (isCausal && end < start) {
        cleaned.push(deduped[i]!);
        continue;
      }
      const neighbors: number[] = [];
      for (let j = start; j <= end; j++) {
        if (j !== i) neighbors.push(deduped[j]!.price);
      }
      neighbors.sort((a, b) => a - b);

      const trim = Math.floor(neighbors.length * cfg.trimFraction);
      const trimmed = neighbors.slice(trim, neighbors.length - trim);
      const sample = trimmed.length > 0 ? trimmed : neighbors;

      const mean = sample.reduce((s, v) => s + v, 0) / sample.length;
      const variance =
        sample.reduce((s, v) => s + (v - mean) ** 2, 0) / Math.max(1, sample.length - 1);
      const std = Math.sqrt(variance);

      const price = deduped[i]!.price;
      const threshold = cfg.thresholdMultiplier * std + cfg.gamma * mean;

      if (Math.abs(price - mean) > threshold) {
        report.removedOutliers++;
      } else {
        cleaned.push(deduped[i]!);
      }
    }

    report.outputCount = cleaned.length;
    return { ticks: cleaned, report };
  }

  /**
   * Filter crossed/locked quotes, extreme spreads, and stale quotes.
   */
  cleanQuotes(
    quotes: MarketQuote[],
    config: Partial<QuoteCleaningConfig> = {},
  ): { quotes: MarketQuote[]; report: CleaningReport } {
    const cfg = { ...DEFAULT_QUOTE_CLEANING_CONFIG, ...config };
    const report: CleaningReport = {
      inputCount: quotes.length,
      outputCount: 0,
      removedOutliers: 0,
      removedCrossedQuotes: 0,
      removedStaleQuotes: 0,
      removedDuplicates: 0,
      filledMissingBars: 0,
    };

    const sorted = [...quotes].sort(
      (a, b) => a.timestamp.getTime() - b.timestamp.getTime(),
    );
    const cleaned: MarketQuote[] = [];
    let lastQuote: MarketQuote | null = null;

    for (const q of sorted) {
      if (q.bid <= 0 || q.ask <= 0 || q.bidSize <= 0 || q.askSize <= 0) {
        report.removedOutliers++;
        continue;
      }
      if (cfg.removeCrossedOrLocked && q.bid >= q.ask) {
        report.removedCrossedQuotes++;
        continue;
      }
      const mid = (q.bid + q.ask) / 2;
      if ((q.ask - q.bid) / mid > cfg.maxRelativeSpread) {
        report.removedOutliers++;
        continue;
      }
      if (
        cfg.maxStaleMs !== undefined &&
        lastQuote &&
        lastQuote.bid === q.bid &&
        lastQuote.ask === q.ask &&
        q.timestamp.getTime() - lastQuote.timestamp.getTime() > cfg.maxStaleMs
      ) {
        report.removedStaleQuotes++;
        continue;
      }
      cleaned.push(q);
      lastQuote = q;
    }

    report.outputCount = cleaned.length;
    return { quotes: cleaned, report };
  }

  /**
   * Lee-Ready (1991) trade direction classification:
   * 1. Quote rule: price > mid => Buy, price < mid => Sell
   * 2. Tick rule (when price === mid or no quote): compare to previous trade price
   */
  classifyTradesLeeReady(
    ticks: MarketTick[],
    quotes: MarketQuote[],
  ): MarketTick[] {
    const sortedTicks = [...ticks].sort(
      (a, b) => a.timestamp.getTime() - b.timestamp.getTime(),
    );
    const sortedQuotes = [...quotes].sort(
      (a, b) => a.timestamp.getTime() - b.timestamp.getTime(),
    );

    let qIdx = 0;
    let lastPrice: number | null = null;
    let lastSide: "Buy" | "Sell" = "Buy";

    return sortedTicks.map((tick) => {
      const tMs = tick.timestamp.getTime();
      while (
        qIdx + 1 < sortedQuotes.length &&
        sortedQuotes[qIdx + 1]!.timestamp.getTime() <= tMs
      ) {
        qIdx++;
      }

      const quote =
        sortedQuotes.length > 0 && sortedQuotes[qIdx]!.timestamp.getTime() <= tMs
          ? sortedQuotes[qIdx]!
          : null;

      let side: "Buy" | "Sell" = lastSide;
      if (quote) {
        const mid = (quote.bid + quote.ask) / 2;
        if (tick.price > mid + 1e-12) {
          side = "Buy";
        } else if (tick.price < mid - 1e-12) {
          side = "Sell";
        } else if (lastPrice !== null) {
          if (tick.price > lastPrice) side = "Buy";
          else if (tick.price < lastPrice) side = "Sell";
        }
      } else if (lastPrice !== null) {
        if (tick.price > lastPrice) side = "Buy";
        else if (tick.price < lastPrice) side = "Sell";
      }

      lastPrice = tick.price;
      lastSide = side;
      return { ...tick, side };
    });
  }

  /**
   * Forward-fill missing bars on a regular interval grid.
   */
  fillMissingBars(
    bars: MarketBar[],
    intervalMs: number,
  ): { bars: MarketBar[]; filledCount: number } {
    if (bars.length <= 1 || intervalMs <= 0) {
      return { bars: [...bars], filledCount: 0 };
    }

    const sorted = [...bars].sort(
      (a, b) => a.timestamp.getTime() - b.timestamp.getTime(),
    );
    const result: MarketBar[] = [sorted[0]!];
    let filledCount = 0;

    for (let i = 1; i < sorted.length; i++) {
      const prev = result[result.length - 1]!;
      const curr = sorted[i]!;
      let nextTs = prev.timestamp.getTime() + intervalMs;
      const currTs = curr.timestamp.getTime();

      while (nextTs < currTs - intervalMs * 0.1) {
        result.push({
          symbol: prev.symbol,
          timestamp: new Date(nextTs),
          open: prev.close,
          high: prev.close,
          low: prev.close,
          close: prev.close,
          volume: 0,
          source: "forward-fill",
        });
        filledCount++;
        nextTs += intervalMs;
      }
      result.push(curr);
    }

    return { bars: result, filledCount };
  }

  /**
   * Backward-adjust historical bars for splits and cash dividends.
   */
  adjustForCorporateActions(
    bars: MarketBar[],
    actions: CorporateActionRecord[],
  ): MarketBar[] {
    if (bars.length === 0 || actions.length === 0) return [...bars];

    const sortedBars = [...bars].sort(
      (a, b) => a.timestamp.getTime() - b.timestamp.getTime(),
    );
    const sortedActions = [...actions].sort(
      (a, b) => a.effectiveDate.getTime() - b.effectiveDate.getTime(),
    );

    return sortedBars.map((bar) => {
      let factor = 1.0;
      for (const action of sortedActions) {
        if (bar.timestamp < action.effectiveDate) {
          if (action.type === "Split" && action.value > 0) {
            factor /= action.value;
          } else if (action.type === "Dividend" && bar.close > 0) {
            factor *= Math.max(0, 1 - action.value / bar.close);
          }
        }
      }
      if (Math.abs(factor - 1.0) < 1e-12) return bar;
      return {
        ...bar,
        open: bar.open * factor,
        high: bar.high * factor,
        low: bar.low * factor,
        close: bar.close * factor,
        vwap: bar.vwap !== undefined ? bar.vwap * factor : undefined,
        volume: bar.volume / factor,
      };
    });
  }
}

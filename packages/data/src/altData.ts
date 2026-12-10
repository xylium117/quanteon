/**
 * @quanteon/data - 3.3 Alternative Data Fusion
 *
 * Provides point-in-time (PIT) bitemporal ingestion, time-decayed signal aggregation,
 * cross-sectional z-score / rank normalization, and look-ahead-free as-of joins
 * with market bars.
 */

import { AltDataRecord, MarketBar } from "./types";

export interface FusedBar extends MarketBar {
  altSignals: Record<string, number>;
}

export interface FusionConfig {
  /** Exponential decay half-life in milliseconds for aggregating recent alt signals */
  halfLifeMs: number;
  /** Maximum lookback window in milliseconds for as-of join */
  maxLookbackMs: number;
}

export const DEFAULT_FUSION_CONFIG: FusionConfig = {
  halfLifeMs: 24 * 60 * 60 * 1000, // 1 day
  maxLookbackMs: 7 * 24 * 60 * 60 * 1000, // 7 days
};

export class AlternativeDataFusion {
  private records: AltDataRecord[] = [];

  ingest(records: AltDataRecord[]): void {
    this.records.push(...records);
    this.records.sort((a, b) => a.asOfTime.getTime() - b.asOfTime.getTime());
  }

  getRecords(): AltDataRecord[] {
    return [...this.records];
  }

  /**
   * Point-in-time query: returns only records whose asOfTime <= asOf
   * (strictly preventing look-ahead bias).
   */
  queryAsOf(
    symbol: string,
    asOf: Date,
    category?: AltDataRecord["category"],
    lookbackMs?: number,
  ): AltDataRecord[] {
    const asOfMs = asOf.getTime();
    const minMs = lookbackMs !== undefined ? asOfMs - lookbackMs : -Infinity;

    return this.records.filter(
      (r) =>
        r.symbol === symbol &&
        r.asOfTime.getTime() <= asOfMs &&
        r.asOfTime.getTime() >= minMs &&
        (category === undefined || r.category === category),
    );
  }

  /**
   * Exponentially time-decayed weighted average of alternative signals as of timestamp.
   */
  aggregateDecayedSignal(
    symbol: string,
    category: AltDataRecord["category"],
    asOf: Date,
    config: Partial<FusionConfig> = {},
  ): number | null {
    const cfg = { ...DEFAULT_FUSION_CONFIG, ...config };
    const relevant = this.queryAsOf(symbol, asOf, category, cfg.maxLookbackMs);
    if (relevant.length === 0) return null;

    const lambda = Math.LN2 / Math.max(1, cfg.halfLifeMs);
    const asOfMs = asOf.getTime();
    let weightedSum = 0;
    let totalWeight = 0;

    for (const r of relevant) {
      const ageMs = Math.max(0, asOfMs - r.asOfTime.getTime());
      const decay = Math.exp(-lambda * ageMs);
      const conf = r.confidence ?? 1.0;
      const w = decay * conf;
      weightedSum += r.value * w;
      totalWeight += w;
    }

    return totalWeight > 0 ? weightedSum / totalWeight : null;
  }

  /**
   * Cross-sectional z-score normalization across symbols at a point in time.
   */
  computeCrossSectionalZScores(
    symbols: string[],
    category: AltDataRecord["category"],
    asOf: Date,
    config: Partial<FusionConfig> = {},
  ): Map<string, number> {
    const raw = new Map<string, number>();
    for (const sym of symbols) {
      const val = this.aggregateDecayedSignal(sym, category, asOf, config);
      if (val !== null) raw.set(sym, val);
    }

    const values = Array.from(raw.values());
    const result = new Map<string, number>();
    if (values.length === 0) return result;

    const mean = values.reduce((a, b) => a + b, 0) / values.length;
    const variance =
      values.reduce((a, b) => a + (b - mean) ** 2, 0) / Math.max(1, values.length - 1);
    const std = Math.sqrt(variance);

    for (const [sym, val] of raw) {
      result.set(sym, std > 1e-12 ? (val - mean) / std : 0);
    }
    return result;
  }

  /**
   * Perform a point-in-time as-of join attaching decayed alternative signals
   * for each requested category onto MarketBar records.
   */
  fuseWithBars(
    bars: MarketBar[],
    categories: AltDataRecord["category"][],
    config: Partial<FusionConfig> = {},
  ): FusedBar[] {
    return bars.map((bar) => {
      const altSignals: Record<string, number> = {};
      for (const cat of categories) {
        const val = this.aggregateDecayedSignal(bar.symbol, cat, bar.timestamp, config);
        if (val !== null) {
          altSignals[cat] = val;
        }
      }
      return { ...bar, altSignals };
    });
  }
}

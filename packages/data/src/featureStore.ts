/**
 * @quanteon/data - 3.5 Point-in-Time Feature Store
 *
 * Manages feature definitions, batch & incremental computation from market bars/ticks,
 * point-in-time (PIT) retrieval without look-ahead bias, and JSON snapshot persistence.
 */

import { MarketBar } from "./types";

export interface FeatureDefinition {
  name: string;
  version: string;
  description: string;
  window: number;
  compute: (bars: MarketBar[], index: number) => number | null;
}

export interface FeatureRecord {
  symbol: string;
  /** Event/bar timestamp (t_e) */
  timestamp: Date;
  /** As-of / ingestion timestamp (t_a) for true bitemporal point-in-time queries (D31) */
  asOfTime: Date;
  featureName: string;
  version: string;
  value: number;
}

/** Built-in quantitative microstructure & technical feature definitions */
export const BuiltinFeatures = {
  logReturn(window = 1): FeatureDefinition {
    return {
      name: `log_return_${window}`,
      version: "1.0.0",
      description: `${window}-period log return`,
      window,
      compute: (bars, idx) => {
        if (idx < window) return null;
        const prev = bars[idx - window]!.close;
        const curr = bars[idx]!.close;
        return prev > 0 && curr > 0 ? Math.log(curr / prev) : null;
      },
    };
  },

  realizedVolatility(window = 20): FeatureDefinition {
    return {
      name: `realized_vol_${window}`,
      version: "1.0.0",
      description: `${window}-period rolling realized volatility of log returns`,
      window,
      compute: (bars, idx) => {
        if (idx < window) return null;
        const rets: number[] = [];
        for (let i = idx - window + 1; i <= idx; i++) {
          const prev = bars[i - 1]!.close;
          const curr = bars[i]!.close;
          if (prev > 0 && curr > 0) rets.push(Math.log(curr / prev));
        }
        if (rets.length < 2) return null;
        const mean = rets.reduce((a, b) => a + b, 0) / rets.length;
        const variance =
          rets.reduce((a, b) => a + (b - mean) ** 2, 0) / (rets.length - 1);
        return Math.sqrt(variance);
      },
    };
  },

  rollingVWAP(window = 20): FeatureDefinition {
    return {
      name: `vwap_${window}`,
      version: "1.0.0",
      description: `${window}-period rolling VWAP`,
      window,
      compute: (bars, idx) => {
        const start = Math.max(0, idx - window + 1);
        let pv = 0;
        let vol = 0;
        for (let i = start; i <= idx; i++) {
          const b = bars[i]!;
          const typical = (b.high + b.low + b.close) / 3;
          pv += typical * b.volume;
          vol += b.volume;
        }
        return vol > 0 ? pv / vol : null;
      },
    };
  },

  rollingZScore(window = 20): FeatureDefinition {
    return {
      name: `price_zscore_${window}`,
      version: "1.0.0",
      description: `${window}-period rolling close price z-score`,
      window,
      compute: (bars, idx) => {
        if (idx < window - 1) return null;
        const slice = bars.slice(idx - window + 1, idx + 1).map((b) => b.close);
        const mean = slice.reduce((a, b) => a + b, 0) / slice.length;
        const variance =
          slice.reduce((a, b) => a + (b - mean) ** 2, 0) / Math.max(1, slice.length - 1);
        const std = Math.sqrt(variance);
        return std > 1e-12 ? (bars[idx]!.close - mean) / std : 0;
      },
    };
  },

  rsi(window = 14): FeatureDefinition {
    return {
      name: `rsi_${window}`,
      version: "1.0.0",
      description: `${window}-period Relative Strength Index`,
      window,
      compute: (bars, idx) => {
        if (idx < window) return null;
        let gains = 0;
        let losses = 0;
        for (let i = idx - window + 1; i <= idx; i++) {
          const diff = bars[i]!.close - bars[i - 1]!.close;
          if (diff > 0) gains += diff;
          else losses -= diff;
        }
        const avgGain = gains / window;
        const avgLoss = losses / window;
        if (avgLoss === 0) return avgGain === 0 ? 50 : 100;
        const rs = avgGain / avgLoss;
        return 100 - 100 / (1 + rs);
      },
    };
  },
};

/**
 * Point-in-Time Feature Store
 */
export class FeatureStore {
  private definitions: Map<string, FeatureDefinition> = new Map();
  // symbol -> featureName -> sorted FeatureRecord[]
  private store: Map<string, Map<string, FeatureRecord[]>> = new Map();

  registerFeature(def: FeatureDefinition): void {
    this.definitions.set(def.name, def);
  }

  getRegisteredFeatures(): FeatureDefinition[] {
    return Array.from(this.definitions.values());
  }

  /**
   * Compute all registered features on a chronological bar series for a symbol
   * and materialize them in the store.
   */
  computeAndStore(bars: MarketBar[], asOfTime?: Date): number {
    if (bars.length === 0) return 0;
    const sorted = [...bars].sort(
      (a, b) => a.timestamp.getTime() - b.timestamp.getTime(),
    );
    const symbol = sorted[0]!.symbol;
    let symbolMap = this.store.get(symbol);
    if (!symbolMap) {
      symbolMap = new Map();
      this.store.set(symbol, symbolMap);
    }

    let storedCount = 0;
    for (const def of this.definitions.values()) {
      const records: FeatureRecord[] = [];
      for (let i = 0; i < sorted.length; i++) {
        const val = def.compute(sorted, i);
        if (val !== null && Number.isFinite(val)) {
          const ts = sorted[i]!.timestamp;
          records.push({
            symbol,
            timestamp: ts,
            asOfTime: asOfTime ?? ts,
            featureName: def.name,
            version: def.version,
            value: val,
          });
          storedCount++;
        }
      }
      // Append-only bitemporal history: preserve prior versions on restatements (D31).
      const existing = symbolMap.get(def.name) ?? [];
      existing.push(...records);
      existing.sort((a, b) => {
        const dt = a.timestamp.getTime() - b.timestamp.getTime();
        if (dt !== 0) return dt;
        return a.asOfTime.getTime() - b.asOfTime.getTime();
      });
      symbolMap.set(def.name, existing);
    }

    return storedCount;
  }

  /**
   * True bitemporal point-in-time feature vector lookup (D31):
   * returns the latest value of each feature for `symbol` with
   * `timestamp <= asOf` AND `asOfTime <= asOf` (restatements known after
   * `asOf` never overwrite historical lookups).
   */
  getFeaturesAsOf(
    symbol: string,
    asOf: Date,
    featureNames?: string[],
  ): Record<string, number> {
    const symbolMap = this.store.get(symbol);
    if (!symbolMap) return {};

    const asOfMs = asOf.getTime();
    const names = featureNames ?? Array.from(symbolMap.keys());
    const result: Record<string, number> = {};

    for (const name of names) {
      const series = symbolMap.get(name);
      if (!series || series.length === 0) continue;

      let bestIdx = -1;
      let bestTs = -Infinity;
      let bestAsOf = -Infinity;
      for (let i = 0; i < series.length; i++) {
        const r = series[i]!;
        const tsMs = r.timestamp.getTime();
        if (tsMs > asOfMs) break; // series is sorted by timestamp
        const rAsOfMs = r.asOfTime.getTime();
        if (rAsOfMs <= asOfMs) {
          if (tsMs > bestTs || (tsMs === bestTs && rAsOfMs >= bestAsOf)) {
            bestTs = tsMs;
            bestAsOf = rAsOfMs;
            bestIdx = i;
          }
        }
      }
      if (bestIdx >= 0) {
        result[name] = series[bestIdx]!.value;
      }
    }

    return result;
  }

  /** Export materialized feature records as JSON string */
  toJSON(): string {
    const out: FeatureRecord[] = [];
    for (const symbolMap of this.store.values()) {
      for (const records of symbolMap.values()) {
        out.push(...records);
      }
    }
    return JSON.stringify(out);
  }
}

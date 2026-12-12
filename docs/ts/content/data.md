# `@quanteon/data` — Market Data Ingestion & Fabric

`@quanteon/data` (`packages/data/src/`) provides a complete, zero-native-dependency market data fabric: 7 data providers with automatic `.env` key loading and rate limiting, multi-source unification, microstructure cleaning, bitemporal alternative data fusion, synthetic stochastic generators, a point-in-time feature store, and 3 storage backends (Memory, Parquet, DuckDB OLAP).

## Data Fabric Pipeline

```mermaid
flowchart LR
    subgraph Providers["Providers (providers.ts)"]
        P1[Yahoo / Binance / Coinbase]
        P2[AlphaVantage / Polygon / TwelveData]
        P3[MockProvider]
    end

    Providers --> U["MarketDataUnifier (unification.ts)"]
    U --> CL["MicrostructureCleaner (cleaning.ts)"]
    CL --> FS["FeatureStore (featureStore.ts)"]
    ALT["AlternativeDataFusion (altData.ts)"] --> FS
    SYN["SyntheticDataGenerator (synthetic.ts)"] --> FS
    CL --> ST["Storage: Memory / Parquet / DuckDB (storage.ts)"]
```

---

## Module & File Reference

| File | Key Exports & Capabilities |
| --- | --- |
| `types.ts` | Canonical `MarketBar`, `MarketTick`, `MarketQuote`, `CorporateActionRecord`, `AltDataRecord`, `CleaningReport` |
| `providers.ts` | `ProviderFactory.create(type, config)` for `"yahoo"`, `"binance"`, `"coinbase"`, `"alpha_vantage"`, `"polygon"`, `"twelve_data"`, `"mock"`; sliding-window `RateLimiter`; automatic `.env` resolution (`ALPHA_VANTAGE_KEY`, `POLYGON_KEY`, `TWELVE_DATA_KEY`) via `loadDotEnv` / `resolveProviderApiKey` |
| `unification.ts` | `MarketDataUnifier`, `RawNormalizers` (Polygon, Binance, CSV, raw ticks), `InMemoryDataSource`, cross-provider symbol mapping, priority deduplication, and failover |
| `cleaning.ts` | `MicrostructureCleaner`: Brownlees-Gallo outlier filter, crossed/locked/stale quote removal, Lee-Ready trade classification, missing-bar forward-filling, corporate-action backward adjustment |
| `altData.ts` | `AlternativeDataFusion`: bitemporal `eventTime` vs `asOfTime` point-in-time filtering, exponential time-decayed signal aggregation, cross-sectional z-scores, bar fusion (`fuseWithBars`) |
| `synthetic.ts` | `SeededPRNG`, `SyntheticDataGenerator`: exact GBM, Heston stochastic volatility, Merton jump-diffusion, Hawkes self-exciting tick arrivals (Ogata thinning), circular block bootstrap |
| `featureStore.ts` | `FeatureStore` & `BuiltinFeatures` (`logReturn`, `realizedVolatility`, `rollingVWAP`, `rollingZScore`, `rsi`) with binary-search point-in-time retrieval (`getFeaturesAsOf`) |
| `storage.ts` | `StorageFactory.create(type, config)` for `"memory"` (`MemoryStorage`), `"parquet"` (`ParquetStorage` date-partitioned `PAR1`-framed columnar files), and `"duckdb"` (`DuckDBStorage` with `querySQL` OLAP engine) |

---

## Key Mathematical Formulations

### 1. Brownlees-Gallo (2006) Tick Outlier Filter (`cleaning.ts`)
A tick $p_i$ is removed if it deviates from the trimmed neighborhood mean $\bar{p}_i(\delta)$ over window $[i-k, i+k] \setminus \{i\}$:

$$|p_i - \bar{p}_i(\delta)| > c \cdot s_i(\delta) + \gamma \bar{p}_i(\delta)$$

### 2. Bitemporal Exponential Signal Decay (`altData.ts`)
Only records satisfying $t_{\text{asOf}} \le t$ are eligible (strictly eliminating look-ahead bias). Signals are aggregated with half-life $h$:

$$\hat{s}(t) = \frac{\sum_{i: t_i \le t} w_i s_i}{\sum_{i: t_i \le t} w_i}, \qquad w_i = c_i \exp\!\left(-\frac{\ln 2}{h}(t - t_i)\right)$$

### 3. Hawkes Self-Exciting Order Flow (`synthetic.ts`)
Tick arrivals follow intensity $\lambda(t)$ simulated via Ogata's thinning algorithm:

$$\lambda(t) = \mu + \sum_{t_k < t} \alpha e^{-\beta (t - t_k)}, \qquad \beta > \alpha > 0$$

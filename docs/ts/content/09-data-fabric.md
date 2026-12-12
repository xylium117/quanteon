# Chapter 9 — Market Data Fabric, Cleaning, Bitemporal Fusion & Storage

`@quanteon/data` (`packages/data/src/`) provides a complete, zero-native-dependency market data engineering fabric: 7 external and synthetic market data providers with sliding-window rate limiting and automatic `.env` credential resolution, cross-provider unification, microstructure data cleaning, bitemporal alternative-data fusion, stochastic generators, a binary-search point-in-time feature store, and three storage backends.

```mermaid
flowchart LR
    subgraph Providers["1. Data Providers (providers.ts)"]
        P1["Free / Public\nYahoo, Binance, Coinbase"]
        P2["API-Key Gated (.env)\nAlpha Vantage, Polygon, Twelve Data"]
        P3["Deterministic Mock\nMockProvider"]
    end

    Providers --> U["2. MarketDataUnifier (unification.ts)\nSchema Mapping & Priority Failover"]
    U --> CL["3. MicrostructureCleaner (cleaning.ts)\nBrownlees-Gallo, Lee-Ready, Corp Actions"]
    CL --> FS["4. FeatureStore (featureStore.ts)\nBinary-Search PIT Retrieval"]
    ALT["5. AlternativeDataFusion (altData.ts)\nBitemporal eventTime <= asOfTime"] --> FS
    SYN["6. SyntheticDataGenerator (synthetic.ts)\nGBM, Heston, Merton, Hawkes, Block Bootstrap"] --> FS
    CL --> ST["7. Storage Backends (storage.ts)\nMemory / PAR1 Parquet / DuckDB SQL"]
```

---

## 1. Provider Fabric & Rate Limiting (`providers.ts`)

`ProviderFactory.create(type, config)` constructs standardized connectors without prefixes (`"yahoo"`, `"binance"`, `"coinbase"`, `"alpha_vantage"`, `"polygon"`, `"twelve_data"`, `"mock"`):

| Provider Key | Protocol / Authentication | Free Tier Rate Limit | `.env` Auto-Resolution (`resolveProviderApiKey`) |
| :--- | :--- | :--- | :--- |
| `"yahoo"` | Yahoo Finance REST | No key required | — |
| `"binance"` | Binance Public REST (`api.binance.com`, browser CORS friendly) | No key required | — |
| `"coinbase"` | Coinbase Exchange Public REST | No key required | — |
| `"alpha_vantage"` | Alpha Vantage REST | $5\text{ req/min}$ | `ALPHA_VANTAGE_KEY` |
| `"polygon"` | Polygon.io REST | $5\text{ req/min}$ | `POLYGON_KEY` |
| `"twelve_data"` | Twelve Data REST | $800\text{ req/min}$ | `TWELVE_DATA_KEY` |
| `"mock"` | Deterministic local generator | Unlimited | — |

Key resolution checks explicit `config.apiKey`, `process.env`, and `.env` parsing via `loadDotEnv`. Requests pass through a sliding-window timestamp `RateLimiter` queuing calls strictly within vendor quotas.

---

## 2. Multi-Source Schema Unification (`unification.ts`)

`RawNormalizers` maps heterogeneous vendor payloads (Polygon aggregate arrays, Binance klines, raw tick streams, CSV records) into canonical `MarketBar`, `MarketTick`, and `MarketQuote` records. `MarketDataUnifier` performs:

- Cross-provider symbol translation (e.g., `BTCUSDT` $\leftrightarrow$ `BTC-USD`).
- Priority-ordered source arbitration and duplicate timestamp reconciliation.
- Automatic failover across configured sources when an upstream endpoint fails or times out.

---

## 3. High-Frequency Microstructure Cleaning (`cleaning.ts`)

Raw tick and quote feeds suffer from decimal-shift fat fingers, stale quotes, locked/crossed books, and split discontinuities. `MicrostructureCleaner` implements institutional cleaning pipelines:

### 3.1 Brownlees–Gallo Trimmed Neighborhood Outlier Filter

Following Brownlees and Gallo (2006), let $\{p_i\}_{i=1}^T$ be chronologically ordered trade prices. For tick $i$, let $\mathcal{N}_k(i) = \{j \ne i : |j - i| \le k\}$ be its symmetric local window of $2k$ neighbors, and compute the $\delta$-trimmed mean $\bar{p}_i(\delta)$ and trimmed standard deviation $s_i(\delta)$ after discarding the top and bottom $\delta$ fraction of neighbors (protecting the estimator against adjacent clusters of outliers). Tick $p_i$ is rejected as an outlier if:

$$\left| p_i - \bar{p}_i(\delta) \right| > c \cdot s_i(\delta) + \gamma\, \bar{p}_i(\delta)$$

where $c > 0$ bounds local volatility multiples and $\gamma > 0$ is a minimum tick-granularity tolerance when neighborhood variance collapses to zero ($s_i(\delta) = 0$).

### 3.2 Lee–Ready Trade Direction Classification

Because trade prints omit initiator aggressor flags on many consolidated tapes, Lee and Ready (1991) classify each trade at price $p_t$ against prevailing quote midpoint $m_t = \frac{1}{2}(p_t^{\text{bid}} + p_t^{\text{ask}})$ into buyer-initiated ($+1$) or seller-initiated ($-1$) using a **two-stage rule**:

$$d_t = \begin{cases} \operatorname{sgn}(p_t - m_t), & p_t \ne m_t \quad \text{(Quote Test)} \\ \operatorname{sgn}(p_t - p_{t_{\text{prev}}}), & p_t = m_t \;\text{and}\; p_t \ne p_{t_{\text{prev}}} \quad \text{(Tick Test)} \\ d_{t_{\text{prev}}}, & \text{otherwise (Zero-Tick Continuity)} \end{cases}$$

### 3.3 Quote Hygiene & Corporate Action Backward Adjustment

- **Crossed & Locked Quote Filtering**: Removes malformed quotes where $p^{\text{bid}} \ge p^{\text{ask}}$ or negative/zero spreads, and stale quotes exceeding maximum age thresholds.
- **Splits & Dividends**: Backward-adjusts pre-ex-date OHLC prices by split ratio $q / p$ and scales volumes by $p / q$, leaving total dollar notional value invariant.

---

## 4. Bitemporal Alternative Data Fusion (`altData.ts`)

Alternative datasets (news sentiment, satellite counts, credit-card panels) suffer severe revision and publication-lag leakage if aligned only by nominal event timestamp. `AlternativeDataFusion` enforces strict **bitemporal indexing**: every `AltDataRecord` carries both `eventTime` ($t_{\text{event}}$, when the underlying economic activity occurred) and `asOfTime` ($t_{\text{asOf}}$, when the signal actually became observable to the market).

At query timestamp $t$, records violating causality ($t_{\text{asOf}} > t$) are strictly excluded. Eligible signals are aggregated using an **exponential decay kernel** of configurable half-life $h > 0$ with quality confidence weight $c_i$:

$$\hat{s}(t) = \frac{\sum_{i:\, t_i \le t} w_i(t)\, s_i}{\sum_{i:\, t_i \le t} w_i(t)}, \qquad w_i(t) = c_i \exp\!\left(-\frac{\ln 2}{h}(t - t_i)\right)$$

Cross-sectional standardization (`z-score` across asset panels) and alignment (`fuseWithBars`) attach causal alternative signals directly onto `MarketBar` streams.

---

## 5. Stochastic Market Generators & Point-in-Time FeatureStore (`synthetic.ts`, `featureStore.ts`)

### 5.1 Ogata's Thinning Algorithm for Hawkes Self-Exciting Order Flow

Order arrivals cluster temporally: each market trade excites subsequent liquidity and momentum trades. A univariate linear **Hawkes process** (Hawkes, 1971) has conditional arrival intensity:

$$\lambda(t) = \mu + \sum_{t_k < t} \alpha\, e^{-\beta (t - t_k)}, \qquad \mu > 0,\; 0 < \alpha < \beta$$

where branching ratio $n^* = \alpha / \beta < 1$ guarantees stationarity with expected rate $\mathbb{E}[\lambda] = \mu / (1 - \alpha/\beta)$.

Because $\lambda(t)$ jumps upward at each event and decays monotonically between events, $\bar{\lambda} = \lambda(s^+) \ge \lambda(u)$ upper-bounds the intensity until the next jump. **Ogata's (1981) thinning algorithm** generates exact arrival times without time discretization:
1. Draw candidate inter-arrival time $E \sim \operatorname{Exp}(\bar{\lambda})$, setting $t \leftarrow s + E$.
2. Evaluate decaying intensity $\lambda(t)$ and draw $U \sim \mathcal{U}(0, 1)$.
3. Accept $t$ if $U \le \lambda(t) / \bar{\lambda}$ (adding jump $+\alpha$ to intensity); otherwise reject (thin out) and update $\bar{\lambda} = \lambda(t)$.

Alongside Hawkes ticks, `SyntheticDataGenerator` implements exact GBM, Heston stochastic volatility, Merton jump-diffusion, and Politis–Romano **circular block bootstrap** (preserving temporal autocorrelation structure via random contiguous overlapping blocks wrapped modulo $T$).

### 5.2 Binary-Search Point-in-Time `FeatureStore` (`featureStore.ts`)

Caches trailing technical indicators (`logReturn`, `realizedVolatility`, `rollingVWAP`, `rollingZScore`, `rsi`) indexed by sorted observation timestamps. `getFeaturesAsOf(symbol, asOfTimestamp)` executes $\mathcal{O}(\log T)$ binary search returning strictly the latest feature vector computed at $t \le t_{\text{asOf}}$.

---

## 6. Zero-Native-Dependency Time-Series Storage (`storage.ts`)

`StorageFactory.create(type, config)` instantiates three storage backends sharing a unified async `TimeSeriesStorage` interface—completely free of C++ native bindings (`node-gyp`) or OSQP/Arrow native shared libraries:

| Backend Key | Class | Persistence & Internal Format |
| :--- | :--- | :--- |
| `"memory"` | `MemoryStorage` | Nested `Map<symbol, Map<timestampMs, MarketBar>>` with $\mathcal{O}(1)$ keyed bar upsert; zero disk overhead |
| `"parquet"` | `ParquetStorage` | Date-partitioned (`symbol/YYYY-MM-DD.parquet`) columnar files framed with authentic `"PAR1"` magic headers/footers and binary metadata serialization |
| `"duckdb"` | `DuckDBStorage` | Embedded pure-TS analytical storage with SQL parser/evaluator (`querySQL`) supporting `SELECT`, `WHERE`, `GROUP BY`, `ORDER BY`, and `LIMIT` projections over bars, ticks, and quotes |

---

## References (APA 7th Edition)

- Brownlees, C. T., & Gallo, G. M. (2006). Financial econometric analysis at ultra-high frequency: Data handling concerns. *Computational Statistics & Data Analysis*, *51*(4), 2232–2245. https://doi.org/10.1016/j.csda.2006.09.030
- Hawkes, A. G. (1971). Spectra of some self-exciting and mutually exciting point processes. *Biometrika*, *58*(1), 83–90. https://doi.org/10.1093/biomet/58.1.83
- Lee, C. M. C., & Ready, M. J. (1991). Inferring trade direction from intraday data. *The Journal of Finance*, *46*(2), 733–746. https://doi.org/10.1111/j.1540-6261.1991.tb02683.x
- Ogata, Y. (1981). On Lewis' simulation method for point processes. *IEEE Transactions on Information Theory*, *27*(1), 23–31. https://doi.org/10.1109/TIT.1981.1056305
- Politis, D. N., & Romano, J. P. (1992). A circular block-resampling procedure for stationary data. In R. LePage & L. Billard (Eds.), *Exploring the limits of bootstrap* (pp. 263–270). John Wiley & Sons.

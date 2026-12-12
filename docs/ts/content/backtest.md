# `@quanteon/backtest` — Event-Driven Backtesting Engine

`@quanteon/backtest` (`packages/backtest/src/`) is a deterministic, event-driven simulation framework supporting L2 order book reconstruction, realistic queue-position/latency fill modeling, Almgren-Chriss and transient market impact costs, per-venue OLS cost calibration, multi-asset/multi-venue Smart Order Routing (SOR), portfolio-level risk enforcement, and Walk-Forward / Purged K-Fold / Combinatorial Purged Cross-Validation (CPCV).

## Event-Driven Simulation Architecture

```mermaid
flowchart LR
    MD[Historical MarketEvents: Bar / Tick / Quote / CorporateAction] --> EQ["EventEngine (O(log N) Binary Min-Heap)"]
    EQ --> MS[MarketSimulator & L2 OrderBook]
    MS --> FM[FillModel: Queue Position, Latency, Partial Fills]
    EQ --> ST[Strategy: onData / onFill]
    ST -->|placeOrder| RC[PortfolioManager Risk Constraints]
    RC -->|Allowed| SOR[MultiVenueRouter / MarketSimulator]
    SOR --> TC[TransactionCostModel & VenueCostCalibrator]
    TC --> PM[PortfolioManager: Cash, Positions, Corporate Actions]
    PM --> RES[BacktestResult & Validation: WF / Purged K-Fold / CPCV]
```

---

## Module & File Reference

| File | Core Classes & Algorithms |
| --- | --- |
| `types.ts` | `BacktestId`, `Order`, `Fill`, `Position`, `PortfolioState`, `MarketEvent`, `MarketSnapshot`, `BacktestConfig`, `BacktestResult`, `BacktestMetrics`, `Strategy`, `TradeRecord` |
| `eventEngine.ts` | `EventEngine` backed by an $O(\log N)$ **binary min-heap** ordered deterministically by `(scheduledMs, priority, sequence)`, supporting `scheduleEvent`, `peek`, `nextEvent`, and `dispatch` |
| `orderBook.ts` | `OrderBook` & `OrderBookManager`: L2 order book with strict **price-time (FIFO) priority** matching, resting order updates, spread/mid-price/depth snapshots |
| `fillModel.ts` | `FillModel`, `AdvancedFillModel`, `QueuePositionCalculator`: latency + jitter simulation, partial fill probability, adverse selection alpha, queue position tracking |
| `marketSimulator.ts` | `MarketSimulator` & `MarketSimulatorBuilder`: market-hours enforcement, immediate market-order execution with L2 book + snapshot fill-model fallback, deterministic seeded RNG |
| `transactionCosts.ts` | `TransactionCostCalculator`, `AlmgrenChrissModel`, `SquareRootModel`, `TransientImpactModel`, `CompositeTransactionCostModel` |
| `calibration.ts` | `VenueCostCalibrator`: log-log OLS per-venue calibration of $\alpha, \beta$ (Square-Root), $\gamma, \eta$ (Almgren-Chriss), and decay $\tau$ (Transient Impact) with $R^2$ and RMSE diagnostics |
| `multiVenue.ts` | `MultiVenueRouter`: multi-asset specs (Equity, Futures, FX, Crypto, Options, FixedIncome), FX base-currency conversion, consolidated NBBO (`getConsolidatedQuote`), and Smart Order Routing (`best-price`, `lowest-cost`, `fastest`, `split-liquidity`, `venue-pinned`) |
| `backtestEngine.ts` | `BacktestEngine`, `BacktestEngineBuilder`, `PortfolioManager`, `runBacktest`: custom `marketData` replay, corporate actions (splits & cash dividends), risk limits (shorting, single-position concentration, gross leverage, sector limits) |
| `validation.ts` | `WalkForwardValidator` (rolling & expanding), `PurgedKFoldValidator` (purge gap + embargo), and `CombinatorialPurgedCV` (CPCV) |

---

## Mathematical Models

### 1. Almgren-Chriss Optimal Execution (`transactionCosts.ts`)
Minimizes expected execution shortfall plus risk-aversion-weighted variance $\mathbb{E}[C] + \lambda \operatorname{Var}(C)$ over horizon $T$:

$$\kappa = \sqrt{\frac{\lambda \sigma^2}{\eta}}, \qquad n(t) \propto \frac{\kappa X \cosh(\kappa(T - t))}{\sinh(\kappa T)}$$

### 2. Square-Root & Per-Venue Calibration (`calibration.ts`)
Excess market impact beyond half-spread is modeled as:

$$\Delta p_{\text{impact}} = \frac{1}{2} s + \alpha \sigma \left(\frac{Q}{V}\right)^\beta$$

`VenueCostCalibrator` estimates $(\hat{\alpha}, \hat{\beta})$ per venue via ordinary least squares in log-log space:

$$\ln\!\left(\frac{\Delta p_i - \tfrac{1}{2}s_i}{\sigma_i}\right) = \ln \alpha + \beta \ln\!\left(\frac{Q_i}{V_i}\right)$$

### 3. Combinatorial Purged Cross-Validation (`validation.ts`)
Following López de Prado (*Advances in Financial Machine Learning*), `CombinatorialPurgedCV` partitions $N$ chronological folds into $\binom{N}{k}$ train/test splits, purging overlapping observations within `purgeGap` before test start and applying an `embargoPeriods` buffer after test end to eliminate serial-correlation leakage.

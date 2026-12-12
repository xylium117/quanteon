# Chapter 8 — Event-Driven Backtesting, Market Microstructure & Validation

`@quanteon/backtest` (`packages/backtest/src/`) provides a deterministic, causal discrete-event trading simulator incorporating Level-2 order book matching, latency and queue-position fill modeling, Almgren–Chriss and transient market impact costs, per-venue OLS cost calibration, multi-venue Smart Order Routing (SOR), portfolio risk constraints, corporate actions, and leakage-free time-series cross-validation.

---

## 1. Discrete-Event Architecture & Causal Ordering (`eventEngine.ts`)

```mermaid
flowchart LR
    MD["Historical / Synthetic MarketEvents\nBar, Tick, Quote, CorporateAction"] --> EQ["EventEngine\nO(log N) Binary Min-Heap\nKey: (scheduledMs, priority, sequence)"]
    EQ --> MS["MarketSimulator & L2 OrderBook"]
    MS --> FM["FillModel / QueuePositionCalculator"]
    EQ --> ST["Strategy.onData / onFill"]
    ST -->|"placeOrder"| RC["PortfolioManager Risk Limits\nShorting, Concentration, Leverage"]
    RC -->|"Approved"| SOR["MultiVenueRouter (SOR)\n5 Policies & Consolidated NBBO"]
    SOR --> TC["TransactionCostModel & VenueCostCalibrator"]
    TC --> PM["PortfolioManager\nCash, Positions, Splits, Dividends"]
    PM --> RES["BacktestResult & Validation\nWalkForward, PurgedKFold, CPCV"]
```

To guarantee strict causality and zero look-ahead bias, all market bars, quotes, fills, corporate actions, and strategy timers pass through `EventEngine` backed by a **binary min-heap** maintaining exact heap-order invariant over lexicographic tuple keys:

$$(t_{\text{scheduled}},\, p_{\text{priority}},\, \text{seq}_{\text{insertion}})$$

1. Insertion (`scheduleEvent`) and extraction (`nextEvent`) run in $\mathcal{O}(\log N)$ worst-case time (`< 400 ms` per $100{,}000$ events).
2. Monotonic tie-breaking sequence `seq` ensures **deterministic FIFO reproducibility** whenever market events and fills coincide on the same millisecond timestamp.

---

## 2. Order Book Microstructure & Execution Fills (`orderBook.ts`, `fillModel.ts`)

### 2.1 Price-Time Priority Limit Order Book (`OrderBook`)

Maintains sorted Bid (descending price) and Ask (ascending price) levels. Resting orders at price $p$ sit in a strict FIFO time queue:

- **Aggressive Limit/Market Matching**: Sweeps opposite-side price levels while limit price permits, emitting partial fills at exact resting prices and deducting level depth.
- **L2 Book Metrics**: Computes mid-price $m_t = \frac{1}{2}(p_a^{(1)} + p_b^{(1)})$, bid–ask spread $s_t = p_a^{(1)} - p_b^{(1)}$, volume-weighted imbalance $I_t = \frac{V_b - V_a}{V_b + V_a}$, and cumulative depth up to $L$ levels.

### 2.2 Latency, Queue Position & Adverse Selection (`fillModel.ts`)

Real passive limit orders do not fill instantaneously upon touch. `AdvancedFillModel` and `QueuePositionCalculator` model:

- **Arrival Latency & Jitter**: Deterministic seeded delay $\delta_t = \mu_{\text{lat}} + \epsilon_{\text{lat}}$ shifts effective book arrival.
- **Queue Position Decay**: Given resting quantity $Q_{\text{ahead}}$ ahead in the FIFO queue and traded volume $V_{\Delta t}$ at the touch price, expected fill fraction scales with $\max(0, \min(Q_{\text{order}}, V_{\Delta t} - Q_{\text{ahead}}))$.
- **Adverse Selection Alpha**: Conditional on filling a passive limit order, immediate mid-price drift tends to move against the liquidity provider (`adverseSelectionBps`), reflecting informed toxic order flow (Glosten & Milgrom, 1985).

---

## 3. Market Impact & Per-Venue Cost Calibration (`transactionCosts.ts`, `calibration.ts`)

### 3.1 Almgren–Chriss Optimal Execution Trajectory

Consider liquidating $X$ shares over trading horizon $[0, T]$ discretized into intervals of length $\tau$ at trading rate $v_k = n_k / \tau$, under arithmetic Brownian price $S_k = S_{k-1} + \sigma \tau^{1/2} \xi_k - \tau g(v_k)$ with permanent impact $g(v) = \gamma v$ and temporary impact $h(v) = \varepsilon \operatorname{sgn}(v) + \eta v$ (Almgren & Chriss, 2001).

Minimizing the mean–variance Implementation Shortfall (IS) objective $\min_{\{n_k\}} \mathbb{E}[\text{IS}] + \lambda \operatorname{Var}(\text{IS})$ via discrete Euler–Lagrange equations yields the closed-form optimal inventory trajectory and trading schedule parameterized by urgency $\kappa$:

$$\kappa = \sqrt{\frac{\lambda \sigma^2}{\eta}}, \qquad x(t_j) = \frac{\sinh\!\big(\kappa(T - t_j)\big)}{\sinh(\kappa T)} X, \qquad \sum_{j=1}^{N} n_j = X$$

- **Risk-Neutral Limit ($\lambda \to 0$)**: $\kappa \to 0$, converging to uniform Volume-Weighted / Time-Weighted slicing ($n_j = X/N$, TWAP).
- **High Risk Aversion ($\lambda \gg 0$)**: Larger $\kappa$ front-loads sales exponentially to minimize exposure to mid-horizon volatility risk.

### 3.2 Square-Root Market Impact & Per-Venue OLS Calibration (`calibration.ts`)

Across institutional metaorders, empirical temporary impact follows the concave **square-root law** (Tóth et al., 2011) beyond half-spread $\frac{1}{2} s_i$:

$$\Delta p_{\text{impact}, i} = \frac{1}{2} s_i + \alpha \sigma_i \left(\frac{Q_i}{V_i}\right)^\beta$$

Given observed venue execution records $\{(Q_i, V_i, \sigma_i, s_i, \Delta p_i)\}$, `VenueCostCalibrator` linearizes excess impact in log–log space and fits $(\hat{\alpha}, \hat{\beta})$ via Ordinary Least Squares:

$$\ln\!\left(\frac{\Delta p_i - \frac{1}{2} s_i}{\sigma_i}\right) = \ln \alpha + \beta \ln\!\left(\frac{Q_i}{V_i}\right)$$

returning calibrated parameters for Square-Root ($\alpha, \beta$), Almgren–Chriss ($\gamma, \eta$), and Transient exponential-decay ($\tau$) impact kernels alongside in-sample $R^2$ and RMSE diagnostics.

---

## 4. Multi-Venue Routing, Corporate Actions & Risk Limits (`multiVenue.ts`, `backtestEngine.ts`)

- **Consolidated NBBO & Smart Order Routing (`MultiVenueRouter`)**: Aggregates L1/L2 quotes across Equities, Futures, FX, Crypto, Options, and Fixed Income converted via FX rates into portfolio base currency. Supports five routing policies: `"best-price"`, `"lowest-cost"` (price plus venue fee + calibrated impact), `"fastest"`, `"split-liquidity"` (greedy sweep across venues ordered by effective execution price up to resting liquidity caps), and `"venue-pinned"`.
- **Corporate Actions (`BacktestEngine`)**: Splits $(p : q)$ multiply open share counts by $p/q$ and divide average cost basis by $p/q$ (preserving total equity invariant at the ex-split timestamp); cash dividends credit `shares * amount` to cash.
- **Portfolio Risk Limits (`PortfolioManager`)**: Enforces `allowShorting`, `maxPositionWeight`, `maxGrossLeverage`, and `sectorLimits` prior to order admission.

---

## 5. Leakage-Free Time-Series Cross-Validation (`validation.ts`)

Standard random $K$-fold cross-validation leaks serial correlation across overlapping financial labels (e.g., triple-barrier horizons sharing future returns). Following Bailey, Borwein, López de Prado, and Zhu (2017) and López de Prado (2018):

1. **Walk-Forward Validation (`WalkForwardValidator`)**: Trains strictly on rolling or expanding historical windows $[t_0, t_k]$ and evaluates strictly out-of-sample on $[t_k, t_k + \Delta]$.
2. **Purged $K$-Fold (`PurgedKFoldValidator`)**: Divides chronological observations into $N$ sequential groups; removes (`purges`) training observations within `purgeGap` prior to each test fold boundary and inserts an `embargoPeriods` quarantine immediately after test folds.
3. **Combinatorial Purged Cross-Validation (`CombinatorialPurgedCV`)**: Given $N$ chronological groups with $k$ test groups per split, evaluates all $\binom{N}{k}$ purged/embargoed train–test combinations, generating:
   $$\varphi(N, k) = \frac{k}{N} \binom{N}{k}$$
   complete backtest out-of-sample paths for robust estimation of **Probability of Backtest Overfitting (PBO)** and Deflated Sharpe Ratios.

---

## References (APA 7th Edition)

- Almgren, R., & Chriss, N. (2001). Optimal execution of portfolio transactions. *Journal of Risk*, *3*(2), 5–39. https://doi.org/10.21314/JOR.2001.041
- Bailey, D. H., Borwein, J. M., López de Prado, M., & Zhu, Q. J. (2017). The probability of backtest overfitting. *Journal of Computational Finance*, *20*(4), 39–69. https://doi.org/10.21314/JCF.2016.322
- Glosten, L. R., & Milgrom, P. R. (1985). Bid, ask and transaction prices in a specialist market with heterogeneously informed traders. *Journal of Financial Economics*, *14*(1), 71–100. https://doi.org/10.1016/0304-405X(85)90044-3
- López de Prado, M. (2018). *Advances in financial machine learning*. John Wiley & Sons.
- Tóth, B., Lempérière, Y., Deremble, C., de Lataillade, J., Kockelkoren, J., & Bouchaud, J.-P. (2011). Anomalous price impact and the critical nature of liquidity in financial markets. *Physical Review X*, *1*(2), Article 021006. https://doi.org/10.1103/PhysRevX.1.021006

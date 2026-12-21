# 13. Defect Register (`v1.0.0` → `v1.1.0`)

This chapter records all 36 numerical, statistical, algorithmic, causality, and systems defects tracked between Quanteon **`v1.0.0`** and **`v1.1.0`**. Every item listed below is resolved and verified in **`v1.1.0`**.

| ID | Runtime | Subsystem / Location | `v1.0.0` Behaviour | `v1.1.0` Resolution & Verified Metric |
| :--- | :--- | :--- | :--- | :--- |
| **D1** | TS | `statistics/accumulator.ts` | Missing `(n - 1)` factor in excess kurtosis $G_2$ forced $\hat G_2 \to -3$ | Exact Joanes–Gill $G_2$; Gaussian kurtosis `-0.00194` (exact `0`) |
| **D2** | RS | `compute/utils.rs` | Online skewness/kurtosis normalisation forced $\hat G_1, \hat G_2 \to 0$ | Exact Joanes–Gill $G_1, G_2$; matches batch kurtosis (`-0.00670`) |
| **D3** | TS | `statistics/accumulator.ts` | `Math.random` reservoir + post-batch count `n` in `pushBatch` | Seeded Mulberry32 + per-element running count `prevCount + i + 1` |
| **D4** | TS | `sampling/quasiMonteCarlo.ts` | Signed right-shift `>>` on negative 32-bit direction numbers kept RMSE flat (`~0.10`) | Unsigned `>>>` and `>>> 0` masking; 4D smooth err `9.18e-5` at `N = 32,768` |
| **D5** | TS | `sampling/quasiMonteCarlo.ts` | Non-prime Faure base / generator matrix | Smallest prime base $b \ge d$ + Pascal matrix; slopes `-0.95` / `-0.81` |
| **D6** | TS | `sampling/quasiMonteCarlo.ts` | No-op Owen scrambling | Lazy depth-32 hash-tree Owen scrambling (`4096/4096` points scrambled) |
| **D7** | RS | `monte_carlo/sampling.rs` | Placeholder QMC sequences (`L2* = 0.0035`) | Genuine Sobol, Halton, Niederreiter/Faure (`L2* <= 0.000371`) |
| **D8** | TS | `sampling/strategies.ts` | Importance sampling returned unweighted $x = \sqrt{U}$ (`mean = 0.661`) | Weighted importance draws; uniform mean `0.4980` (`0.50`) |
| **D9** | TS | `engine/executor.ts` | Non-IID sampling plans bypassed distribution quantile map | Routes uniform matrix through `dist.quantile(uClamped, params)` |
| **D10** | TS | `engine/executor.ts` | Degenerate Box–Muller under LHS/Sobol/Halton | Standard normal s.d. `0.99–1.00` across LHS, Sobol, and Halton |
| **D11** | TS | `engine/exactSampling.ts` | Integer loop for `ncp === 0` gave mean $c\lceil d\rceil$ (`0.1989` vs `0.0157`) | Marsaglia–Tsang `2 * sampleGamma(0.5 * df)`; `v0 = 0` mean `0.01562` |
| **D12** | TS | `exactSampling.ts`, `broadieKaya.ts` | Missing $-\frac{1}{2}I$ in Heston log-spot drift | Corrected drift to $\mu T - \frac{1}{2}I$ |
| **D13** | TS | `broadieKaya.ts`, `exactSampling.ts` | Deterministic 1-step integrated variance gave `-12.3%` / `-18.6%` error | Overflow-safe `logBesselI` + Broadie–Kaya Laplace cumulant Gamma match; 1-step OK `10.479` (mart. `100.06`), viol. `8.544` (mart. `100.02`) |
| **D14** | TS | `engine/exactSampling.ts` | Stateful Box–Muller cache broke determinism across calls | Stateless `boxMuller`; identical outputs for identical seeds |
| **D15** | RS | `quantcore/src/advanced.rs` | Rough Bergomi kernel normalised weights to 1 | Removed spurious normalisation; `E[v_T] = 0.0408` (exact `0.04`) |
| **D16** | RS | `quantcore/src/advanced.rs` | Rough Bergomi lookahead variance biased spot (`93.1` vs `100`) | Exact discrete `var_y_t` + left-endpoint `v_prev`; `E[S_T] = 99.96` |
| **D17** | TS | `engine/adjointAD.ts` | Non-topological reverse sweep + missing $\Phi(-x)$ reflection (`OTM -26.97`) | Topological DFS + reflection; 14-digit ATM match, OTM `1.3308` |
| **D18** | TS | `engine/differentiableMC.ts` | Inverted pathwise vega & wrong LRM weights | PW vega `38.01`, LRM Delta/Gamma/Vega/Rho all match closed form |
| **D19** | RS | `qallocation/src/greeks.rs` | Spurious $1/\sigma$ factor in LRM vega (`373.54`) | Removed $1/\sigma$; LR vega `37.84` (closed form `37.90`) |
| **D20** | RS | `quantcore/src/rng/pcg.rs` | `0xA3` multiplier ($\equiv 3 \pmod 8$) halved period to $2^{127}$ | Canonical O'Neill `0x2360ED051FC65DA44385DF649FCCF645` ($\equiv 5 \pmod 8$); full $2^{128}$ period |
| **D21** | RS | `quantcore/src/rng/philox.rs` | Missing Weyl key schedule & swapped lo/hi words | Canonical Random123 round; exact KAT `6627e8d5 e169c58d bc57ac4c 9b00dbd8` |
| **D22** | TS | `risk/var.ts`, `cvar.ts` | Zero/sign-flipped parametric VaR/CVaR | Lower-tail loss convention; VaR `1.6449`, CVaR `2.0627`, CF `1.6591` |
| **D23** | TS | `risk/tail.ts` | Missing $\xi$ factor in GPD MLE $\beta$-score (`xi = 1.189`) | Fixed `(1 + xi)` score + monotone log-likelihood backtracking; `xi = 0.2747, beta = 1.7144` |
| **D24** | TS | `objectives/riskParity.ts` | Undamped ERC update entered a 2-cycle on diagonal $\Sigma$ | Square-root damped update; converges to `(0.6000, 0.4000)` |
| **D25** | TS | `portfolio/graph/hrp.ts`, `hierarchicalClustering.ts` | Double-indexed `reorderedCov` + index-dependent tie-breaking | Original `cov` + permutation-invariant variance signature & tie-breaking; `200/200` exact (`worstDiff = 0.00e+0`) |
| **D26** | TS | `utils/optimizationSolvers.ts` | Simplified active-set `solveQP` suboptimal (`46/200`, median gap `4.24%`) | OSQP-style over-relaxed ADMM; `200/200` feasible & optimal `<1e-6` (median gap `6.18e-12`) |
| **D27** | TS | `distributed/workerPool.ts` | Merged mean/$M_2$ only, omitted $M_3, M_4$ | Exact Pébay $M_2, M_3, M_4$ merge + Joanes–Gill $G_1, G_2$ |
| **D28** | TS | `backtest/src/transactionCosts.ts` | Almgren–Chriss multiplied remaining instead of initial holdings (`+35.6%`) | Initial holdings $X_0$; `+1.58%` vs discrete optimum |
| **D29** | TS | `backtest/src/validation.ts`, `backtestEngine.ts` | Training range spanned across held-out test folds | `excludedIntervals` skips purged/embargoed interval; `0` leaks and `100%` non-purged bars retained |
| **D30** | TS | `distributions/validation.ts` | Silent fallback on unknown parameter keys | `assertKnownParams` rejects unknown keys explicitly |
| **D31** | TS | `data/src/featureStore.ts`, `cleaning.ts` | Centered tick cleaning + single-timestamp feature restatements | Causal trailing Brownlees–Gallo + dual-clock `asOfTime`; restatements leave history strictly immutable |
| **D32** | TS | `data/src/storage.ts` | JSON wrapped in `PAR1` Parquet magic bytes | Standardised `.col.json` (`quanteon-columnar-v1`) columnar JSON format |
| **D33** | TS | `gpu/src/gpuExecutor.ts`, `webgpu.ts` | Missing `"main_terminal"` entry point + shared mismatched bind-group layout | `layout: "auto"` + `pipeline.getBindGroupLayout(0)` + Full-Truncation WGSL Heston |
| **D34** | RS | `qallocation/src/solvers.rs` | `InteriorPointSolver` wrapped ADMM | Genuine primal-dual log-barrier Newton interior-point solver |
| **D35** | Both | `experimental/hbpi.rs`, `index.ts` | Anticipating midpoint `v_eff` Stratonovich drift (`-31%` to `-59%`) and barrier floor | Shadow-HBPI (latent signed `v_raw` + $\gamma(\Delta t)^2$ `hypot` projection); OK `10.290`/`10.372`, viol. `8.534`/`8.684`, `minV > 0` |
| **D36** | Both | `experimental/gem_cn.rs`, `index.ts` | Upwind ALE advection bias (`+3.4%`, `6.29979`) | Fritsch–Carlson monotone cubic (PCHIP) grid remapping; `6.07642` both runtimes (`6.090` ref.) |

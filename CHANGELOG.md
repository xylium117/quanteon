# Changelog — Quanteon

All notable changes to **Quanteon** are documented in this file.

## [1.1.0] - 2026-12-21

### Added
- **Baseline & Experimental Separation (`quantcore`, `qallocation`, `@quanteon/core`):** Quarantined reference textbook methods under `baselines/` (`thomas`, `heston_ft`, `crank_nicolson`, Duchi simplex projection, Markowitz, Ledoit–Wolf, HRP) and added `experimental/` implementations across both Rust and TypeScript: `hbpi`, `sclhr`, `gem_cn`, `msoe_mlmc` (`msoeMlmc.ts`), `sig_sde` (`sigSde.ts`), `wasserstein_dro` (`wassersteinDro.ts`), `cheb_tt_pde` (`chebTtPde.ts`), and `aad_vibrato` (`aadVibrato.ts`). See `docs/EXPERIMENTAL_ALGORITHMS.md`.
- **Adaptive GPU/CPU Selection (`@quanteon/gpu`):** Added `selectOptimalBackend()` and `AdaptiveBackendSelector` in `packages/gpu/src/gpuExecutor.ts` to route small or readback-bound workloads to CPU automatically.
- **Research Lab (`@quanteon/app`):** Added an `experimental` tab running live HBPI, GEM-CN, mSOE-MLMC, Chebyshev-Lobatto defect correction, and AAD–Vibrato calculations.
- **Distribution Parameter Validation (`@quanteon/core`):** Added `assertKnownParams()` and wrapped all registered distributions in `DISTRIBUTION_MAP` to reject unknown parameter names.
- **WebAssembly Crate (`quanteon-wasm` & `@quanteon/wasm`):** Added full `wasm-bindgen` bindings for `quantcore` baselines, experimental algorithms, AAD/Vibrato Greeks, signature calibration, and zero-dependency portfolio kernels (`sclhr`, `wasserstein_dro`, `project_simplex_duchi`), with lazy frontend loading and transparent TS fallback.
- **Render Deployment & Cargo Config:** Added `render.yaml` for `quanteon-api` and `.cargo/config.toml` (`CARGO_INCREMENTAL = "0"`) to avoid incremental cache hard-link warnings.
- **Benchmark Portal & Generators:** Added `scripts/build-paper-metrics.mjs`, wired it into `docs.yml`, added interactive ECharts convergence/stability/WebGPU crossover panels to `docs/benchmarks/index.html`, and removed the duplicate `docs/benchmarks/data/data/` directory.
- **Criterion Head-to-Head Benchmarks (`quantcore`, `qallocation`, CI):** Added `quantcore/benches/experimental_bench.rs` comparing HBPI vs. Heston Full-Truncation, GEM-CN vs. uniform/`sinh` Crank-Nicolson, mSOE-MLMC, 3D Chebyshev-TT defect correction, and AAD–Vibrato, and `qallocation/benches/experimental_bench.rs` (`sclhr_optimize` and `wasserstein_dro_solve` at `n=50, 200`), wired into `.github/workflows/ci.yml` and `.github/workflows/docs.yml`.
- **Benchmark Parity & Portal Upgrade (`scripts/`, `docs/benchmarks/`):** Expanded `scripts/run-ts-benchmarks.mjs` with `--suite` support covering `rng`, `distributions` (all 21 scalar distributions + Normal PDF/CDF/quantile), `stats` (Welford, Pearson, Spearman, Kendall $\tau$), `compute` (Sobol & Halton 4D), `advanced` (path signatures, QUBO-SQA, SM-rBergomi), `experimental`, and `risk`. Expanded `collect-benchmarks.mjs` to 29 matched Rust ↔ TS `compareKey` pairs, `schema_version: 2` telemetry (`domain`, speedup 95% CIs, `baseline_vs_experimental`, `distribution_matrix`), and upgraded `docs/benchmarks/index.html` with domain-filtered speedups, head-to-head baseline-vs-experimental charts/table, 21-distribution throughput parity, tail-latency scatter (`p99/p50`), and a reproducibility footer. Added `bench` / `bench:quick` npm scripts.
- **WASM Runtime & App Wiring (`@quanteon/wasm`, `@quanteon/app`, `wasm.yml`):** Added lazy WASM-with-TS-fallback wrappers in `packages/wasm/src/runtime.ts`, added `quanteon-wasm` build and artifact upload steps to `.github/workflows/wasm.yml`, wired them into `ResearchLab.tsx`, and displayed the `selectOptimalBackend` routing decision in `ComputeAccelerator.tsx`.
- **Documentation Alignment:** Integrated `docs/ts/content/11-experimental-algorithms.md` (moving bibliography to `12-references.md`), removed unused `publish-pypi.yml` and its references in `release.yml`, and corrected TypeScript test counts in `README.md` (`153` tests) and `ARCHITECTURE.md` (`128` in `@quanteon/core`).

### Fixed
- **TypeScript CI & Research Lab UI:** Added optional `quantile?` to `DistributionDefinition`, guarded optional `pdf`/`cdf` wrappers, removed unused `PARQUET_MAGIC` and `boxMullerCache` variables, and wired the missing `experimental` tab panel in `ResearchLab.tsx`.
- **Parquet/Columnar Partition Listing (`@quanteon/data`, `D32`):** Updated `listPartitionFiles()` in `packages/data/src/storage.ts` to match `.col.json` sidecar partitions (in addition to `.parquet`) and strip either extension when filtering date ranges; updated `typescript.yml` test matrix to Node `22`/`24` because Vitest 5's reporter uses `Map.groupBy`.
- **Rust Formatting & Clippy (`quantcore`, `qallocation`, `quanteon-wasm`):** Ran `cargo fmt --all` and resolved clippy warnings across `quantcore`, `qallocation`, and `quanteon-wasm`, including fixing `InteriorPointSolver` field/error types in `qallocation/src/solvers.rs` and `manual_range_contains` in `wasserstein_dro.rs`.
- **Numerical & Statistical Correctness (`D1–D34`):**
  - Fixed excess kurtosis and skewness formulas in `quantcore::compute::utils::OnlineMoments` and `packages/core/src/statistics/accumulator.ts` (`D1`, `D2`).
  - Fixed Sobol 32-bit shift scaling, prime-base Faure generator matrix, and hash-based Owen scrambling in `packages/core/src/sampling/quasiMonteCarlo.ts` (`D4–D6`).
  - Replaced `QmcGenerator` placeholder with Sobol, Halton, and Niederreiter sequences with digital-shift scrambling (`D7`).
  - Fixed unweighted importance sampling bias, Gaussian mixture Cholesky vector draw, and `executor.ts` inverse-CDF routing for non-IID strategies (`D8–D10`).
  - Fixed non-integer chi-square sampling (Marsaglia–Tsang gamma), Heston drift `(mu * T - 0.5 * intV)`, and OU-bridge integrated variance in `exactSampling.ts` and `broadieKaya.ts` (`D11–D13`).
  - Fixed rough Bergomi quadrature Jacobian, exact discrete variance compensator, and left-endpoint variance to remove lookahead bias in both Rust and TypeScript (`D15`, `D16`).
  - Fixed reverse-topological traversal and negative-argument normal CDF in `adjointAD.ts`, pathwise/LR Greeks in `differentiableMC.ts`, and LR vega in `qallocation/src/greeks.rs` (`D17–D19`).
  - Fixed `Pcg64` odd-increment enforcement and XSL-RR output permutation (`D20`), and canonical Philox4x32-10 / Philox4x64-10 key scheduling (`D21`).
  - Fixed VaR/CVaR sign convention, GPD MLE Fisher scoring, risk-parity square-root damping, HRP double-permutation, equality-constrained box projection, and Almgren–Chriss initial-holdings rate (`D22–D26`, `D28`).
  - Made reservoir sampling and Box-Muller stateless/deterministic, prevented CV train ranges from spanning test folds, and made feature restatements append-only and tick cleaning causal by default (`D3`, `D14`, `D29`, `D31`).
  - Implemented `workerPool.ts` parallel moment merging (`D27`), honest `.col.json` columnar output in `data/src/storage.ts` (`D32`), valid pure-`u32` / workgroup-memory WGSL shaders across both `packages/gpu/src/` and `quantcore/src/compute/shaders/` (`D33`), and a pure-Rust primal-dual log-barrier `InteriorPointSolver` (`D34`).
- **Second-Wave Differential Audit Remediations (`D35`, `D36`, `D4`, `D11`, `D20`, `D21`, `D23`, `D25–D27`, `D31`, `D33`):**
  - **HBPI anticipating Stratonovich drift (`D35`, Rust & TS):** Replaced midpoint `v_eff = 0.5 * (v + v_next)` with the $\mathcal{F}_{t_n}$-adapted left-endpoint variance `v` in `hbpi_heston_call_mc` (`quantcore/src/experimental/hbpi.rs`) and `hbpiHestonCallMc` (`packages/core/src/experimental/index.ts`). Feller-satisfied ATM Heston call now matches Fourier (`10.312` RS / `10.397` TS vs. `10.394`, previously `7.114`/`7.194`). (Note: under strong Feller violation $\xi=1.0$, the hyperbolic barrier floor still overprices relative to `baselines/heston_ft`.)
  - **GEM-CN moving-mesh bias (`D36`, Rust & TS):** Replaced upwind ALE advection with Fritsch–Carlson monotone cubic (PCHIP) grid remapping in `gem_cn.rs` and `packages/core/src/experimental/index.ts`, tightening the Rust test tolerance from `0.25` to `0.025`. 1D American put ($160\times 160$) now returns `6.07642` in both runtimes (ref `6.090`, static `sinh` `6.08714`, previously `6.29979`).
  - **TypeScript Sobol (`D4`):** Fixed signed right-shift (`>>` → `>>>`) and unsigned 32-bit masking (`>>> 0`) in `packages/core/src/sampling/quasiMonteCarlo.ts` (4D smooth product integrand error at $N=4096$ dropped from `~0.10` to `0.001711`).
  - **TypeScript CIR zero-start (`D11`):** Routed `ncp <= 0` through exact Marsaglia–Tsang `2 * sampleGamma(0.5 * df)` in `packages/core/src/engine/exactSampling.ts` (`v0=0, d=0.08` mean `0.01562` vs. exact `0.01574`, previously `0.1989`).
  - **Rust RNGs (`D20`, `D21`):** Updated `Pcg64::MULTIPLIER` in `quantcore/src/rng/pcg.rs` to Melissa O'Neill's canonical multiplier (`0x2360ED051FC65DA44385DF649FCCF645`, $\equiv 5 \pmod 8$, restoring full $2^{128}$ period). Fixed swapped lo/hi words in `philox4x32_round` (`quantcore/src/rng/philox.rs`), matching the Random123 zero-key/zero-counter KAT bit-for-bit (`6627e8d5 e169c58d bc57ac4c 9b00dbd8`).
  - **TypeScript GPD MLE (`D23`):** Fixed missing $\xi$ factor in the $\beta$-score (`(1 + xi)` instead of `(1 + 1 / xi)`) and added monotone log-likelihood backtracking in `packages/core/src/risk/tail.ts`.
  - **TypeScript HRP (`D25`):** Passed original `cov` (instead of `reorderedCov`) into `recursiveBisection` and `recursiveBisectionWithMean` in `packages/core/src/portfolio/graph/hrp.ts`.
  - **TypeScript `solveQP` (`D26`):** Replaced simplified active-set routine with OSQP-style over-relaxed ADMM with adaptive $\rho$ and primal/dual residual termination in `packages/core/src/utils/optimizationSolvers.ts` (matching SciPy SLSQP to 8 decimal places on the 5-asset test).
  - **Distributed moments & reservoir (`D27`, `D3`):** Upgraded `WorkerPool.mergeResults` in `packages/core/src/distributed/workerPool.ts` to Pébay's exact $M_2, M_3, M_4$ merge with Joanes–Gill $G_1, G_2$, and fixed `StatisticalAccumulator.pushBatch` in `packages/core/src/statistics/accumulator.ts` to use per-element running count `prevCount + i + 1`.
  - **True bitemporal `FeatureStore` (`D31`):** Added `asOfTime` to `FeatureRecord`, optional `asOfTime` parameter to `computeAndStore`, and dual-clock (`timestamp <= asOf && asOfTime <= asOf`) filtering in `getFeaturesAsOf` (`packages/data/src/featureStore.ts`).
  - **Shadow-HBPI (`D35`, Rust & TS):** Introduced latent signed variance `v_raw` (Full-Truncation drift/diffusion) paired with the cancellation-free HBPI `hypot` projection (`gamma * dt^2`) to strictly positive `v_pos > 0` in `quantcore/src/experimental/hbpi.rs` and `packages/core/src/experimental/index.ts`. Both regimes match Full-Truncation Euler and Fourier references: Feller-OK `10.290` RS / `10.372` TS (Fourier `10.394`), Feller-violated `8.534` RS / `8.684` TS (FT `8.532`, Fourier `8.325`), with `minV > 0` strictly.
  - **1-step Broadie–Kaya Heston (`D13`, TS):** Replaced the deterministic OU-bridge trapezoid in `packages/core/src/engine/broadieKaya.ts` with overflow-safe `logBesselI`, exact `sampleNonCentralChiSquared`, and Broadie–Kaya Laplace cumulant Gamma moment-matching (`10.479 ± 0.055` OK, `8.544 ± 0.035` viol., martingales `100.06` / `100.02`).
  - **HRP strict permutation equivariance (`D25`, TS):** Added permutation-invariant cluster variance signature ordering and floating-point distance tie-breaking in `packages/core/src/portfolio/graph/hierarchicalClustering.ts` (`200/200` random 6-asset SPD matrices exact, `worstDiff = 0.00e+0`).
  - **Purged K-fold / CPCV disjoint intervals (`D29`, TS):** Added `excludedIntervals` to `BacktestConfig` and event filtering in `BacktestEngine.runEventLoop` so interior folds retain 100% of non-purged training bars with zero test-date leakage.
  - **WebGPU pipelines (`D33`, TS):** Removed missing `"main_terminal"` pipeline request, enabled `layout: "auto"` in `createComputePipeline` (`packages/gpu/src/webgpu.ts`), switched all `createBindGroup` calls in `packages/gpu/src/gpuExecutor.ts` to `pipeline.getBindGroupLayout(0)`, and switched the WGSL Heston step to Full-Truncation Euler.
  - **Vitest, Docs & CI Oracle:** Excluded `**/dist/**` in `vitest.config.ts` to stop double-collecting compiled core tests; updated stale `Xoshiro256**`, `React 18`, `PAR1`, and `proptest` references in `ARCHITECTURE.md` and `README.md`; added shared JSON reference vectors (`tests/oracle/vectors.json`) and `.github/workflows/cross-runtime-oracle.yml`.

## [1.0.0] - 2026-12-13

### Release Highlights
- **Unified v1.0.0 Release**: Bumped all Rust workspace crates (`quantcore`, `qdata`, `qallocation`, `qexec`, `qalibrate`, `qvizz`, `qvizz-*`, `qnt`, `quanteon-api`) and TypeScript packages (`@quanteon/core`, `@quanteon/data`, `@quanteon/portfolio`, `@quanteon/backtest`, `@quanteon/gpu`, `@quanteon/wasm`, `@quanteon/app`) to `1.0.0`.
- **Statistical & Algorithmic Upgrades**:
  - Upgraded `kendall_tau` and `_kendall_tau_a` in `quantcore` from $O(n^2)$ to Knight's (1966) **$O(n \log n)$** merge-sort inversion counting with exact $\tau_b$ tie handling (`4d1147df`, `ed2ead78`).
  - Parallelized `correlation_matrix` upper-triangular pair computation with `rayon` (`ed2ead78`).
  - Added `Cauchy`, `Laplace`, `Pareto`, `Hypergeometric` distributions and multi-node `ClusterCoordinator` across both Rust and TypeScript (`39b9ba3a`).
- **Graphical Benchmarks & Documentation Portal**:
  - Added interactive ECharts **Benchmarks & Statistical Analysis** dashboard (`docs/benchmarks/index.html`) with Tukey boxplots, mild/severe outlier scatter, 95% CIs, log–log scaling curves, geometric-mean Rust-vs-TS speedups, and commit-over-commit regression trends (`978ebe51`, `8c996cb3`, `773ff307`).
  - Added `ACCESSIBILITY.md` and updated GitHub Issue Templates (`eeb0b1c0`).
- **CI/CD & Packaging Fixes**:
  - Removed unused `openblas-src`, `lapack-src`, and Windows `build.rs` (`f552001f`).
  - Parallelized Criterion benchmarks across crates/targets in `ci.yml` and `docs.yml` (`946a21b3`, `8f9ca731`).
  - Fixed `publish-crates.yml` (`CARGO_REGISTRY_TOKEN`, `--dry-run`, topological order), `publish-pypi.yml` (`maturin` flags & Windows shell), `wasm.yml` (`taiki-e/install-action@wasm-pack`), and `container.yml` (detached health check) (`a297ef1c`, `d8212fbf`, `e157a3c7`).

### Features

- feat(app): floating rounded glass sidebar & topbar, inline KaTeX math paragraphs in PageGuideModal (`1cc7c41c`)
- feat(app): expand theoretical foundations and add Wikipedia source citations across all 13 pages in PageGuideModal (`177677ab`)
- feat(app): add Framer Motion UI choreography, deep sampling/math theory in PageGuideModal, simplify Settings & Theme cards (`48161325`)
- feat(app,gpu): simplify Market Data & Quant names, fix kernel terminal distribution & dropdown scrollbars, redirect docs, add per-page LaTeX/flow Guide modal (`4698e3ab`)
- feat(app): add custom glassmorphic neon GlassNumberInput and GlassCheckbox components (`4ea360bb`)
- feat(app,core): sync simulate progress, add LaTeX model builder, fix pi preset, auto CPU/WebGPU dispatch (`eed74cab`)
- feat(app): GPU-accelerated probability/simulation, custom glass selects/sliders, smooth top-bar progress, live providers, and rounded mobile drawer (`3fd91aa4`)
- feat(app): rebuild glassmorphic neon frontend from scratch with full backend workbenches (`0bbb2a4a`)
- feat(core): implement Phase 5 advanced computational methods and align workspace checks (`0b140fdc`)
- feat(portfolio): add robust optimization, graph allocation, deep learning, MPC, risk premia (`3477476c`)
- feat: add event-driven backtesting engine (Phase 2) (`b7d6604a`)
- feat: add distributed execution, JIT compilation, profiling & auto-tuning (`fb5caa80`)
- feat: SIMD/WASM SIMD Acceleration for Monte Carlo Engine (`ad3e21b3`)
- feat: Phase 1 complete - GPU/WebGPU, Exact Simulation, Differentiable MC + workspace restructuring (`8cb99813`)
- feat: isolate Rust backend (`589c898b`)
- feat: green/orange neon design system - fixed slider thumb centering, scientific notation, drag, NumberInput arrows (`58ef1e7a`)
- feat: glassmorphic neon futuristic design system (`55437359`)
- feat: add LaTeX rendering, NumberInput component, fix QuickActionCard grid layout, improve sidebar responsive collapse (`241743c3`)
- feat: add Vercel Analytics and Speed Insights (`84c11c4e`)
- feat: major UI and visualization updates across charts, experiments, sensitivity, risk, portfolio, and layout components (`96c741d1`)

### Bug Fixes

- fix(core): remove unused utils/cn.ts importing tailwind-merge (`164779ec`)
- fix(app): format signed Low/High deltas cleanly for inverse-sensitivity variables (`5a7aa507`)
- fix(core): use Common Random Numbers Monte Carlo expectation for OAT sensitivity on non-smooth models (`898b66da`)
- fix(core): bin discrete/binary outputs at exact values instead of continuous midpoints in histogram (`edf925e2`)
- fix(app): center Monty Hall simulated bars directly over theoretical bars using dual XAxis (`a6590af5`)
- fix(core,app): fix PRNG 64-bit overflow causing biased pi estimate and overlay Monty Hall theoretical bars (`aca4cf92`)
- fix(core,app): compute true output correlations, OAT deltas, and normalized variance shares in sensitivity analysis (`d6813360`)
- fix(quantcore): seed ks_test RNG and gate serde import behind feature (`d0962cea`)
- fix(ci): remove redundant junit.xml check in test.yml (`e9883b03`)
- fix(ci): remove unsupported --junit-file flag from cargo nextest (`18ed8f45`)
- fix(backtest): allow partial-fill totalReturn > 0 (`3b72e33a`)
- fix(wasm): skip build:wasm when crates/simd is absent (`8988ed96`)
- fix(ci): guard navigator in webgpu.ts and make backtest fill assertion deterministic (`6a5f28a1`)
- fix(app): add vite-env.d.ts and ui alias paths for production build (`774a4962`)
- fix(backtest): make MultiVenueRouter split-liquidity assertion deterministic (`c43a81f8`)
- fix(gpu): guard navigator.gpu for Node 20 (`35d88942`)
- fix(ci): emit core declarations before workspace typecheck (`ddd3b714`)
- fix: resolve workspace typecheck, lint, and test suites (`bcd53506`)
- fix(ts): resolve workspace typecheck errors and stale cross-package imports (`05963c6b`)
- fix: suppress unused crate dependencies in parity_tests (`1dda12f4`)
- fix: clippy redundant import and CI dependencies (`863a8f3b`)
- fix: quanteon-api compilation on Windows (`519e5437`)
- fix: Modal improvements - no glow, larger size, stronger blur (`06714d1a`)
- fix: Critical UI fixes - slider drag lag, NumberInput inline buttons, glassmorphic modal (`4a62adb9`)
- fix: Slider thumb drag lag and step precision (`dd598a67`)
- fix: test workflow - MSRV 1.89, windows-2022, VS env, no-fail-fast, failure reporting (`4d0a650c`)
- fix: Eliminate thumb drag lag with live percentage ref (`f3c34245`)
- fix: Slider fixed min/max bounds - remove dynamic calculation (`6ec9c2dc`)
- fix: Windows CI - use call operator with explicit args for cmd.exe (`4140f6bc`)
- fix: Slider thumb snapping at midpoint - hard clamp displayValue and percentage (`dab81e71`)
- fix: Slider thumb snapping to middle at max - clamp percentage and value (`31c3177c`)
- fix: Slider drag clamping, precision, live value updates (`e225223d`)
- fix: Slider precision, thumb centering, drag snapping; remove NumberInput from distribution params (`7897ca29`)
- fix: Slider component - resolve TypeScript errors, fix thumb centering, drag, and scientific notation (`ef3ff024`)
- fix: Windows CI - properly quote vcvarsall path for cmd.exe (`8c4c0817`)
- fix: Windows CI - run vcvarsall through cmd.exe for && operator (`431a06ba`)
- fix: Slider live thumb positioning, drag clamping via refs, use dragValue for live positioning during drag (`af8a8044`)
- fix: Slider thumb positioning, drag clamping, NumberInput for deterministic constants (`d540c6de`)
- fix: Overview buttons, Slider design, NumberInput arrows, Studio text truncation (`7566e3ea`)
- fix(clippy): replace useless vec! with arrays (`afb810c9`)
- fix(example): suppress unused crate deps in test_empirical (`a65eb785`)
- fix(ci): fix YAML indentation in labeler workflow (`b033696a`)
- fix(ci): smoke-test runtime container health endpoint instead of cargo test (`2fd03799`)
- fix(labeler): add missing closing quotes to glob patterns (`0b9f17d4`)
- fix(windows): link lapack-src and remove unused deps in Cargo.toml (`49eb7472`)
- fix(qvizz-core): resolve clippy::manual_range_contains in layout/mod.rs (`13738430`)
- fix(quantcore): allow unknown_lints for clippy::chunks_exact_to_as_chunks on Rust 1.89 (`f1eb147d`)
- fix(quantcore): resolve clippy::needless_range_loop in chacha.rs (`a2e4b230`)
- fix: resolve cargo-deny unused advisories, qalibrate bench flag, and parquet advisory (`ca0f2451`)
- fix: Pin home=0.5.11 for Rust 1.75 MSRV compatibility (0.5.12 requires edition2024) (`41a5dcb1`)
- fix: Pin transitive deps for Rust 1.75 MSRV; patch ar_archive_writer to edition 2021 (`b3b8c9f2`)
- fix: Pin transitive deps for MSRV (Rust 1.75); fix Windows shell for cargo-nextest (`0c47463d`)
- fix: Remove invalid tower::dispatch re-exports; pin arrow/parquet to 58.0 for MSRV; fix Windows vcpkg setup in test.yml (`51452f97`)
- fix: Pin home=0.5.11 for Rust 1.82 MSRV; ensure VCPKG_ROOT passed to Windows build step (`7681ad42`)
- fix: Pin openblas-src to 0.10.16 (0.10.0 is yanked) (`b9028ed1`)
- fix: Improve Windows vcpkg installation for OpenBLAS (`33caa0f4`)
- fix: Pin openblas-src and lapack-src to exact versions for Windows compatibility (`d15a9f86`)
- fix: Pin validator 0.19 for Rust 1.82; fix ci.yml shell for Linux/macOS; re-export JobContext (`6d198dad`)
- fix: Pin clap 4.5.x and clap_lex 0.7 for Rust 1.82 compatibility; add new advisory ignores for bincode and chrono (`6b65c10d`)
- fix: Add MPL-2.0 and CDLA-Permissive-2.0 to allowed licenses in cargo-deny (`4a8cc136`)
- fix: Use explicit --ignore flags in CI security audit (config file not being picked up) (`669abb48`)
- fix: Remove trailing comma in cargo-audit.toml for valid TOML (`10b9e165`)
- fix: Pin clap_lex, clap_derive, clap_builder for Rust 1.75 MSRV compatibility (`c73363e3`)
- fix: Add new security audit advisories to cargo-audit.toml ignore list (`37a64c68`)
- fix: Remove --config flag from cargo audit (auto-detects cargo-audit.toml) (`c1ceea18`)
- fix: CI workflow fixes - security audit config, Windows BLAS/LAPACK linking, docs deadlinks version, cross-platform configure features (`4f5ea331`)
- fix: Pin clap to 4.5 for Rust 1.82 compatibility (`9c1346c6`)
- fix: Update cargo-deadlinks to 0.8.1 for Rust compatibility (`1e96c4e6`)
- fix: Remove /EHsc flags from Linux/macOS dependency installation (`cbd862c5`)
- fix: Use correct openblas-src version 0.10 (`9d62abfc`)
- fix: Use openblas-src with system feature for cross-platform BLAS/LAPACK (`74952479`)
- fix: Install gfortran on macOS for netlib BLAS/LAPACK build (`1c07289a`)
- fix: Use netlib (pure Rust) for BLAS/LAPACK to fix Windows CI builds (`f0672a08`)
- fix: CI workflow fixes - vcpkg OpenBLAS, icu_provider pin, cargo-audit config, deadlinks version (`7637fc59`)
- fix: Add cargo-audit.toml, pin rand_core, add BLAS/LAPACK for Windows, pin cargo-deadlinks (`a0fac385`)
- fix: Use from_column_iter for upper triangular P matrix in OSQP (`2a07d464`)
- fix: Remove unused licenses from deny.toml allow list (`14797639`)
- fix: Fix test workflow issues (`8a07d2f6`)
- fix: Remove --workspace flag from cargo deadlinks (`737b72c4`)
- fix: Fix clippy errors in qallocation/solvers.rs (`5e0ecf7f`)
- fix: Add allow(dead_code) to build_constraint_matrices in qallocation (`ad9d1b8a`)
- fix: Fix test workflow --test-threads argument for cargo-nextest (`57b4cf05`)
- fix: Fix osqp-sys build.rs chaining to avoid temporary value drop (`98c73e16`)
- fix: Remove unused mut from osqp-sys build.rs (`7930b5fa`)
- fix: Fix osqp-sys build.rs borrow error; add Unicode-3.0 to allowed licenses (`fa5a26f3`)
- fix: Security workflow - remove duplicate --no-update flag; update deny.toml for cargo-deny 0.14+ (`5fe269ac`)
- fix: Add patches directory to Dockerfile COPY for osqp-sys patch (`df73a28e`)
- fix: Remove unused TimeZone import after chrono 0.4 API fix; fix deny.toml unsound field (`96443956`)
- fix: Security workflow and chrono 0.4 API compatibility (`2b5555ac`)
- fix: Fix OSQP 1.0.1 API - lifetime and borrow issues for documentation build (`d932b46c`)
- fix: Fix OSQP 1.0.1 API for documentation build (`907c9fe6`)
- fix: Add /std:c++17 flag for libduckdb-sys compilation on Windows (`e69aed51`)
- fix: Download OpenBLAS from GitHub releases on Windows (`77cb5389`)
- fix: Add heapless advisories to cargo-audit ignore list (`39e190ad`)
- fix: OSQP 1.0.1 API compatibility for documentation build (`76bda9bb`)
- fix: Add cargo-deny and cargo-audit configuration (`a25b620e`)
- fix: OSQP API compatibility and Windows CI environment variables (`6222be87`)
- fix: CI workflow fixes for Windows builds (`5ab933c8`)
- fix: use PowerShell for cross-platform shell steps in CI workflow (`27927673`)
- fix: Windows OpenBLAS fallback package name (`36aeadd1`)
- fix: WASM wasm-bindgen-test, WS Axum routes, cargo-audit ignore list (`ad7c45b1`)
- fix: multiple CI fixes - ADMMSolver from_rows, Axum routes, WASM wasm-opt, cargo-audit ignore, Windows OpenBLAS (`d6a95f32`)
- fix: update OSQPSolver for osqp 1.0.1 API; fix Windows CI cmake generator (`430d8dff`)
- fix: update OSQPSolver for osqp 1.0.1 API (`60c677e6`)
- fix: resolve osqp CscMatrix API for full feature builds (`0da28689`)
- fix: resolve osqp feature compilation errors in ADMMSolver and OSQPSolver (`125caf3a`)
- fix: resolve type mismatch in ADMMSolver build_standard_constraints for osqp feature (`18b975e9`)
- fix: resolve duplicate method definitions in ADMMSolver for osqp feature (`67ef17d8`)
- fix: minimal deny.toml to isolate cargo-deny panic (`c89f251e`)
- fix: fix deny.toml with correct cargo-deny config keys (`08ccf9ad`)
- fix: fix deny.toml configuration for cargo-deny (`6b9c9c8b`)
- fix: resolve cargo fmt issues and fix deny.toml configuration (`fa2644df`)
- fix: resolve clippy bind_instead_of_map in twelve_data.rs and field_reassign_with_default in duckdb.rs (`1a87452e`)
- fix: add TimeZone import for chrono timestamp_nanos in parquet.rs and polygon.rs (`5eb186a4`)
- fix: resolve clippy errors and workflow issues (`ba910ea5`)
- fix: update container build to use Rust 1.89 to support latest transitive dependencies (`b8570a36`)
- fix: update container build to use Rust 1.86 to support edition2024 transitive dependencies (`9e4b04e2`)
- fix: pin time to 0.3.54 to avoid edition2024 requirement in container build (`13e64781`)
- fix: pin chacha20 to 0.9 to avoid edition2024 requirement in container build (`d958fbb3`)
- fix: remove duplicate --fail flag from TruffleHog extra_args (`f94019b4`)
- fix: pin home to 0.5.11 to avoid edition2024 requirement in container build (`25c80845`)
- fix: remove unused serde_json optional dependency from quantcore (`2d4d7d86`)
- fix: address CI workflow failures (`8ffe7389`)
- fix: pin zeroize to 1.8 to avoid edition2024 requirement in container build (`7c48211d`)
- fix: export RNG State types for serialization bench; remove unused imports; fix cargo deny --workspace flag (`4242cb48`)
- fix: add TimeZone import for chrono 0.4 timestamp_nanos API; add tempfile dev-dep for integration tests (`3a2dd5a2`)
- fix: use chrono 0.4 Utc::timestamp_nanos API (`9c588bcd`)
- fix: qdata chrono 0.4 DateTime API compatibility (`e206d304`)
- fix: polygon.rs unwrap_or -> unwrap_or_else for DateTime::from_timestamp_nanos (`8fa49e79`)
- fix: clippy fixes for qdata providers and parquet storage (`f4a5f5be`)
- fix: resolve CI errors for full build on Rust 1.82 (`94322863`)
- fix: resolve remaining CI build failures in qdata crate (`4facd24f`)
- fix: pin clap_lex to 0.7 for Rust 1.80 compatibility (`c0bfd250`)
- fix: resolve remaining CI issues in qdata crate (`ba25a7af`)
- fix: resolve CI failures in qdata crate (`a4c288ec`)
- fix: downgrade clap to 4.4 to avoid edition2024 requirement in clap_lex (`4d7d780a`)
- fix: use 1mo for month timeframe to avoid conflict with 1m minute (`6b5af791`)
- fix: move dev-dependency imports to test-only cfg in quantcore (`1bd7bf1a`)
- fix: convert let chains to nested ifs for Rust 2021 compatibility (`e30db351`)
- fix: change qdata edition to 2021 for Rust 1.80 compatibility (`dbce7d16`)
- fix: change quantcore edition to 2021 for Rust 1.80 compatibility (`f478c151`)
- fix: restore WASM build job for qvizz-wasm crate (`3a9a78c0`)
- fix: remove WASM build job (no qvizz-wasm crate in workspace) (`f72ae77e`)
- fix: remove Cargo.lock from Dockerfile COPY (not in repo) (`a30b43c1`)
- fix: all CI issues - clippy, fmt, dependencies, security, workflows (`8bac7ef8`)
- fix: resolve axum 0.8 lifetime bounds for extractor traits (`5d4a8799`)
- fix: formatting after clippy fixes (`19bc3583`)
- fix: all CI issues (`9dcc52c6`)
- fix: syntax error in parquet.rs cfg attributes and formatting (`d2c9c244`)

### Documentation

- docs: rewrite ARCHITECTURE.md for dual-stack Rust and TypeScript workspace (`c20ecd45`)
- docs: rewrite root README.md and upgrade Quanteon Wiki (`39d07d3e`)
- docs: restructure TypeScript docs as 12-chapter mathematical textbook (`08ffa0ce`)
- docs: publish to docs/quantcore and expand crate-level documentation (`add209c7`)
- docs: use proper Mermaid treemap syntax for workspace structure (`781a46ed`)
- docs: replace architecture diagrams with crate dependency graph and workspace treemap (`91b57872`)
- docs: update README.md with Mermaid diagrams and MSRV 1.89 (`79a34ab5`)
- docs: rewrite README.md with comprehensive project documentation (`39b05369`)
- docs: Add re-exports for Context and Dispatcher to fix broken intra-doc links (`5a2b7a25`)

### Refactoring & Chores

- chore(github): update .github docs and templates for solo MIT project (`494faca7`)
- chore(workspace): remove unused @quanteon/ui package and move SimulationContext into @quanteon/app (`eaf8f03e`)
- chore(app): name quant engines Portfolio Optimizer, Backtesting, and Market Stream (Market Data Fabric) (`d4a916e5`)
- refactor(app): focus PageGuideModal purely on algorithms, math, and quantitative interpretation (`3a096b35`)
- ci: enable nextest ci profile junit reports (`209623c5`)
- chore(vercel): add vercel.json for @quanteon/app monorepo build (`4b5f11ee`)
- ci(ts): chain typecheck -> lint -> test -> build and exclude wasm-build (`c5cf9da8`)
- ci: pass market data API keys to test job (`0c521ec9`)
- ci: migrate TypeScript CI to npm + fix workflows (`71a01b1a`)
- ci: add pnpm-lock.yaml for TypeScript CI caching - Remove @tailwindcss/postcss from root devDependencies (`ea1e2024`)
- ci: fix nextest JUnit output - Use NEXTEST_JUNIT_FILE env var instead of invalid CLI flag (`67e06773`)
- ci: add TypeScript CI workflow with typecheck, lint, test, build, wasm-build jobs - Add oxlint to all packages, vitest config, oxlint config (`6894b910`)
- ci: fix nextest JUnit flag - Use --junit-file instead of invalid --junit-path (`fe0d82a4`)
- ci: fix YAML syntax in size.yml - Replace template literal with array join to avoid YAML parsing issues (`ba672806`)
- ci: add OpenBLAS deps to all Linux test jobs - Install libopenblas-dev, liblapack-dev for doctests, integration-tests, property-tests, and coverage jobs, Set LIBRARY_PATH, LD_LIBRARY_PATH, RUSTFLAGS for linking (`d2f1543d`)
- ci: add OpenBLAS deps to MSRV tests - Install libopenblas-dev, liblapack-dev on Linux for MSRV job, Set LIBRARY_PATH, LD_LIBRARY_PATH, RUSTFLAGS for linking (`45ba4044`)
- ci: fix nextest JUnit XML generation, remove workflow comments (`30753d8c`)
- refactor(portfolio): remove OSQP dependency, use pure-Rust solvers (`fe874dd5`)
- chore: reorganize tests into __tests__ directories (`14e7c126`)
- chore: add dist and build to gitignore (`72841077`)
- ci: fix Windows build env for osqp (setup vcvarsall) (`c0d3dd76`)
- ci: exclude Windows full features build (requires osqp + VS+CMake) (`6d83358e`)
- chore: update Cargo.lock (`4e5cc698`)
- ci: update workflows for windows-2022 and openblas/lapack dependencies (`09d86457`)
- ci: let cmake auto-detect Visual Studio generator on windows-latest (`b66dc307`)
- chore: ignore transitive RUSTSEC-2026-0344 and remove unused advisories in deny.toml (`3c97f089`)
- ci: bump MSRV to 1.89 for uuid 1.29.3 and link lapack/openblas on Windows (`400d8c5a`)
- chore: remove unused advisories from deny.toml (`8fb54569`)
- ci: bump MSRV to 1.88, allow deadlinks warnings, and skip arm64 QEMU build in CI (`eceb65f5`)
- ci: bump MSRV to 1.85 for getrandom 0.4.3 and ignore transitive ruzstd/thrift advisories (`033fb067`)
- ci: add cmake install for Windows; exclude qvizz-cli on Windows builds (`3b21e6c0`)
- ci: update MSRV to 1.82 to support edition2024 transitive deps (`910ba63e`)

### Other

- qallocation: remove OSQP dependency, use pure-Rust solvers (`caa2038b`)
- fmt: format alpha_vantage.rs (`d0c83222`)
- fmt: apply cargo fmt (`90cac448`)
- fmt: apply cargo fmt to provider files (`a5c62c18`)
- fmt: apply cargo fmt (`20be8c0a`)

## [v0.5.0] - 2026-12-03

### Features

- feat(api): add GraphQL schema, gRPC protobuf, and SDK definitions (`7a3ddf7c`)
- feat(api): finalize REST/gRPC/GraphQL/WebSocket API layer (`3af218f8`)
- feat(qnt): rewrite README; add viz and calibration CLI commands (`76c24a21`)
- feat(qexec): rewrite README; fix unused imports; simplify Cargo.toml (`df8909a8`)
- feat(qallocation): rewrite README; fix solver warnings; edition 2021 (`8589425b`)
- feat(qdata): rewrite README in unified format; simplify Cargo.toml (`6b0cc3f8`)
- feat(quantcore): rewrite README in unified format; fix test compilation; edition 2021 (`bb94b6a3`)
- feat: add qalibrate model calibration crate (`fcdf98b9`)
- feat: add qvizz visualization crate (`7c157a64`)

### Refactoring & Chores

- chore(release): v0.5.0 — publish all crates to crates.io (`b3d56c1c`)
- chore: remove deprecated crates and design docs; update scripts (`66c2d52f`)
- ci: update GitHub workflows for qvizz and qalibrate (`cda34b7b`)
- chore: update root workspace config and license (`2c93f55b`)

## [v0.4.2] - 2026-12-02

### Refactoring & Chores

- chore(release): v0.4.2 - rename qsim to qexec and pin crate versions (`805bd8c5`)

## [v0.4.1] - 2026-12-02

### Documentation

- docs: update READMEs for qsim, qnt, qallocation (`cc2fdd45`)

## [v0.4.0] - 2026-12-02

### Bug Fixes

- fix: update categories for crates.io (`b9b7f1df`)

### Refactoring & Chores

- chore(release): v0.4.0 — add qnt CLI & qsim backtester, fix quantcore tests, bump versions (`c1dd99cb`)

## [v0.3.0] - 2026-12-01

### Features

- feat: add qallocation crate v0.1.0 (`a0777139`)

## [v0.2.1] - 2026-11-30

### Bug Fixes

- fix: quantcore 0.2.3 - fix compilation errors in rng/seed.rs (`4cdb1b11`)

### Refactoring & Chores

- chore: release v0.2.1 (`7061019b`)
- ci: update MSRV to 1.80 for edition2024 support (`7e9aafb8`)
- chore(qdata): release v0.1.1 with quantcore 0.2.3 (`470c9032`)
- chore: remove qdata_old, update quantcore LICENSE (`23a948e5`)

## [v0.2.0] - 2026-11-30

### Bug Fixes

- fix(release): standardize reusable workflow paths (`8d31f055`)
- fix(release): fix reusable workflow paths (`edb7f3fe`)
- fix(release): fix dry_run check for tag push trigger (`d26ea5f7`)
- fix(publish-docker): fix secrets in if conditions and job-level if (`beda6b0d`)
- fix(publish-crates): simplify step name (`815f7d53`)
- fix(publish-crates): remove env block for secret (`97f8286e`)
- fix(publish-crates): move dry_run check to step level (`1e726555`)
- fix(release.yml): fix secrets context in if condition (`324fd6d4`)
- fix(release.yml): fix invalid ${{ ...#v }} syntax in expressions (`23d35523`)
- fix: reduce keywords to 5 for crates.io (`5add0938`)

### Documentation

- docs: add README, LICENSE, CHANGELOG for quantcore v0.2.0 (`f8b7290a`)

### Refactoring & Chores

- test: add minimal workflow (`0d7236e4`)
- chore(publish-crates): force re-parse (`df5a36f2`)
- chore: add .claude and node_modules to .gitignore (`f7c22783`)
- chore: remove quanteon-data after rename to qdata (`a15fdf62`)
- refactor: rename quanteon-data to qdata (`40aa7864`)
- ci: add smart crate publishing - only publish changed/version-bumped crates (`17e0e231`)
- chore: release v0.2.2 - remove CI badge from README (`f2b3e2be`)
- chore: release v0.2.1 - add README, LICENSE, CHANGELOG (`49650e4a`)
- chore: add .gitignore for env files and build artifacts (`e7d95f3d`)

### Other

- qdata v0.1.0: Initial release of market data ingestion layer (`aafe4726`)
- qdata: rebuild from scratch with quantcore from crates.io (`40f84586`)

## [v0.1.1] - 2026-11-29

### Features

- feat(quantcore): finalize v0.2.0 with benchmarks, docs, and warning fixes (`3e23a823`)

### Bug Fixes

- fix: use edition 2024 (2026 not yet available) (`346bb0d6`)

## [v0.1.0] - 2026-11-29

### Features

- feat: rename quanteon-core to quantcore and restructure test suite (`0176698f`)
- feat(distributions): add exponential distribution support (`bd6f67a0`)
- feat(backtest): add event-driven backtest engine (`f6ef34f4`)
- feat(viz): add distribution plot component (`1c3a1aae`)
- feat(cli): add portfolio optimize command (`ed57240a`)
- feat(api): add REST endpoints for portfolio optimization (`aa155e30`)
- feat(calibration): add MLE estimation for Heston model (`525c3715`)
- feat(portfolio): implement HRP optimization (`23eada03`)
- feat(data): add Yahoo Finance provider (`29cb5d71`)
- feat(stats): add statistical test functions (`d9b452a9`)
- feat(distributions): add normal distribution support (`75720c76`)

### Bug Fixes

- fix(rng): fix random number generator seed issue (`97e02e68`)

### Performance

- perf(compute): optimize Monte Carlo simulation kernel (`983cb340`)

### Refactoring & Chores

- chore: add .claude to gitignore and remove from tracking (`d6b4a2e4`)
- chore: initial commit (`e01766bd`)

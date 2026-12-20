#!/usr/bin/env node
/**
 * TypeScript Benchmark Runner for @quanteon/core
 * Captures raw per-sample nanosecond timings for Tukey boxplot, outlier,
 * CI, scaling, and Rust-vs-TypeScript speedup analysis.
 *
 * Usage:
 *   node scripts/run-ts-benchmarks.mjs [--quick] [--suite <name>] [--out <path>]
 * Suites: all, rng, distributions, stats, compute, advanced, experimental, risk
 */

import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { register } from "node:module";
import { pathToFileURL } from "node:url";

// Resolve extensionless relative & directory imports in tsc-compiled dist/ ESM output
const resolverSrc = `
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
export async function resolve(specifier, context, nextResolve) {
  if ((specifier.startsWith("./") || specifier.startsWith("../")) && context.parentURL?.startsWith("file:")) {
    const parentDir = path.dirname(fileURLToPath(context.parentURL));
    const target = path.resolve(parentDir, specifier);
    if (fs.existsSync(target + ".js")) {
      return nextResolve(pathToFileURL(target + ".js").href, context);
    }
    if (fs.existsSync(target) && fs.statSync(target).isDirectory() && fs.existsSync(path.join(target, "index.js"))) {
      return nextResolve(pathToFileURL(path.join(target, "index.js")).href, context);
    }
  }
  return nextResolve(specifier, context);
}
`;
register("data:text/javascript," + encodeURIComponent(resolverSrc));

const args = process.argv.slice(2);
const outIdx = args.indexOf("--out");
const outPath =
  outIdx >= 0 && args[outIdx + 1]
    ? path.resolve(args[outIdx + 1])
    : path.resolve("target/ts-benchmarks.json");

const suiteIdx = args.indexOf("--suite");
const suiteArg = suiteIdx >= 0 && args[suiteIdx + 1] ? args[suiteIdx + 1].toLowerCase() : "all";
const shouldRun = (name) => suiteArg === "all" || suiteArg === name;

const quick = args.includes("--quick");
const SAMPLES = quick ? 25 : 80;
const WARMUP = quick ? 4 : 12;

const coreDistPath = path.resolve("packages/core/dist/src/index.js");
if (!fs.existsSync(coreDistPath)) {
  console.error(`Error: ${coreDistPath} not found. Run "npm run build -w @quanteon/core" first.`);
  process.exit(1);
}

const core = await import(pathToFileURL(coreDistPath).href);

/**
 * Measure a benchmark function across `samples` independent runs,
 * returning raw per-sample duration in nanoseconds.
 */
function measure(meta, fn, samplesOverride, warmupOverride) {
  const sCount = samplesOverride ?? SAMPLES;
  const wCount = warmupOverride ?? WARMUP;
  for (let i = 0; i < wCount; i++) fn();

  const samplesNs = [];
  for (let i = 0; i < sCount; i++) {
    const t0 = process.hrtime.bigint();
    const res = fn();
    const t1 = process.hrtime.bigint();
    if (res === Number.NEGATIVE_INFINITY) process.stdout.write("");
    samplesNs.push(Number(t1 - t0));
  }

  return {
    stack: "typescript",
    crate: meta.crate ?? "@quanteon/core",
    group: meta.group,
    name: meta.name,
    parameter: meta.parameter ?? null,
    id: meta.parameter != null ? `${meta.group}/${meta.name}/${meta.parameter}` : `${meta.group}/${meta.name}`,
    elements: meta.elements ?? null,
    compareKey: meta.compareKey ?? null,
    samples_ns: samplesNs,
  };
}

const results = [];

// 1. PRNG Scaling (rng_bench.rs parity)
if (shouldRun("rng")) {
  const createRng = core.createRNG;
  if (typeof createRng === "function") {
    for (const n of [100, 1000, 10000, 100000, 1000000]) {
      results.push(
        measure(
          {
            group: "ts_rng",
            name: "xoshiro128ss_next",
            parameter: String(n),
            elements: n,
            compareKey: n === 10000 ? "prng_10k" : null,
          },
          () => {
            const rng = createRng(42);
            let acc = 0;
            for (let i = 0; i < n; i++) acc += rng();
            return acc;
          },
          n >= 1000000 ? (quick ? 8 : 25) : undefined,
        ),
      );
    }
    for (const size of [1024, 8192, 65536]) {
      results.push(
        measure(
          { group: "ts_rng", name: "fill_f64_buffer", parameter: String(size), elements: size },
          () => {
            const rng = createRng(42);
            const buf = new Float64Array(size);
            for (let i = 0; i < size; i++) buf[i] = rng();
            return buf[0];
          },
        ),
      );
    }
  }
  if (typeof core.SeededRng === "function") {
    for (const n of [1000, 10000, 100000]) {
      results.push(
        measure(
          { group: "ts_rng", name: "splitmix64_next_uniform", parameter: String(n), elements: n },
          () => {
            const rng = new core.SeededRng(42);
            let acc = 0;
            for (let i = 0; i < n; i++) acc += rng.nextUniform();
            return acc;
          },
        ),
      );
      results.push(
        measure(
          { group: "ts_rng", name: "splitmix64_normal_pair", parameter: String(n), elements: n },
          () => {
            const rng = new core.SeededRng(42);
            let acc = 0;
            for (let i = 0; i < n / 2; i++) {
              const [a, b] = rng.nextNormalPair();
              acc += a + b;
            }
            return acc;
          },
        ),
      );
    }
  }
}

// 2. Probability Distributions (distribution_bench.rs parity — all 21 scalar distributions)
if (shouldRun("distributions")) {
  const getDist = core.getDistribution;
  const createRng = core.createRNG;
  const distSpecs = [
    { key: "normal", params: { mean: 0, stdDev: 1 }, compareKey: "dist_normal_10k" },
    { key: "uniform", params: null, compareKey: "dist_uniform_10k" },
    { key: "gamma", params: { shape: 2.5, scale: 1.5 }, compareKey: "dist_gamma_10k" },
    { key: "beta", params: { alpha: 2, beta: 5 }, compareKey: "dist_beta_10k" },
    { key: "exponential", params: { rate: 1.5 }, compareKey: "dist_exponential_10k" },
    { key: "weibull", params: null, compareKey: null },
    { key: "lognormal", params: { mean: 0, stdDev: 0.5 }, compareKey: null },
    { key: "triangular", params: null, compareKey: null },
    { key: "chi-square", params: null, compareKey: null },
    { key: "student-t", params: null, compareKey: null },
    { key: "f-distribution", params: null, compareKey: null },
    { key: "cauchy", params: { location: 0, scale: 1 }, compareKey: null },
    { key: "laplace", params: { location: 0, scale: 1 }, compareKey: null },
    { key: "pareto", params: { scale: 1, shape: 3 }, compareKey: null },
    { key: "bernoulli", params: null, compareKey: null },
    { key: "binomial", params: null, compareKey: "dist_binomial_10k" },
    { key: "poisson", params: { lambda: 12 }, compareKey: "dist_poisson_10k" },
    { key: "geometric", params: null, compareKey: null },
    { key: "negative-binomial", params: null, compareKey: null },
    { key: "discrete-uniform", params: null, compareKey: null },
    { key: "hypergeometric", params: { population: 100, successes: 30, draws: 15 }, compareKey: null },
  ];

  const distSizes = [100, 1000, 10000, 100000];
  if (typeof getDist === "function" && typeof createRng === "function") {
    for (const spec of distSpecs) {
      const def = getDist(spec.key);
      if (!def || typeof def.sample !== "function") continue;
      const params =
        spec.params ??
        Object.fromEntries((def.parameters ?? []).map((p) => [p.name, p.defaultValue]));
      for (const N of distSizes) {
        results.push(
          measure(
            {
              group: "ts_distributions",
              name: spec.key,
              parameter: String(N),
              elements: N,
              compareKey: N === 10000 ? spec.compareKey : null,
            },
            () => {
              const rng = createRng(1337);
              let sum = 0;
              for (let i = 0; i < N; i++) sum += def.sample(params, rng);
              return sum;
            },
            N >= 100000 ? (quick ? 10 : 30) : undefined,
          ),
        );
      }

      // PDF / CDF / Quantile evaluations for every distribution that implements them
      const evalN = 1000;
      if (typeof def.pdf === "function") {
        results.push(
          measure(
            { group: "ts_distributions", name: `${spec.key}_pdf`, parameter: String(evalN), elements: evalN },
            () => {
              let s = 0;
              for (let i = 1; i < evalN; i++) s += def.pdf(0.01 + (2.0 * i) / evalN, params);
              return s;
            },
          ),
        );
      }
      if (typeof def.cdf === "function") {
        results.push(
          measure(
            { group: "ts_distributions", name: `${spec.key}_cdf`, parameter: String(evalN), elements: evalN },
            () => {
              let s = 0;
              for (let i = 1; i < evalN; i++) s += def.cdf(0.01 + (2.0 * i) / evalN, params);
              return s;
            },
          ),
        );
      }
      if (typeof def.quantile === "function") {
        results.push(
          measure(
            { group: "ts_distributions", name: `${spec.key}_quantile`, parameter: String(evalN), elements: evalN },
            () => {
              let s = 0;
              for (let i = 1; i < evalN; i++) s += def.quantile(i / evalN, params);
              return s;
            },
          ),
        );
      }
    }
  }
}

// 3. Online Statistics & Correlation (stats_bench.rs parity)
if (shouldRun("stats")) {
  const Accumulator = core.StatisticalAccumulator || core.OnlineAccumulator || core.WelfordAccumulator;
  if (typeof Accumulator === "function") {
    for (const n of [1000, 10000, 100000]) {
      const data = new Float64Array(n);
      for (let i = 0; i < n; i++) data[i] = Math.sin(i * 0.13) * 10 + 50;
      results.push(
        measure(
          {
            group: "ts_statistics",
            name: "online_accumulator",
            parameter: String(n),
            elements: n,
            compareKey: n === 10000 ? "stats_welford_10k" : null,
          },
          () => {
            const acc = new Accumulator();
            const fn = acc.push || acc.update || acc.add;
            for (let i = 0; i < n; i++) fn.call(acc, data[i]);
            return acc.mean ?? acc.getMean?.() ?? 0;
          },
        ),
      );
    }
  }

  const corrN = 1000;
  const cx = Array.from({ length: corrN }, (_, i) => Math.sin(i * 0.11));
  const cy = Array.from({ length: corrN }, (_, i) => Math.cos(i * 0.17) + 0.5 * cx[i]);
  if (typeof core.pearsonCorrelation === "function") {
    results.push(
      measure(
        { group: "ts_statistics", name: "pearson_correlation", parameter: String(corrN), elements: corrN },
        () => core.pearsonCorrelation(cx, cy),
      ),
    );
  }
  if (typeof core.spearmanCorrelation === "function") {
    results.push(
      measure(
        { group: "ts_statistics", name: "spearman_correlation", parameter: String(corrN), elements: corrN },
        () => core.spearmanCorrelation(cx, cy),
      ),
    );
  }
  if (typeof core.kendallTau === "function") {
    results.push(
      measure(
        {
          group: "ts_statistics",
          name: "kendall_tau",
          parameter: String(corrN),
          elements: corrN,
          compareKey: "stats_kendall_1k",
        },
        () => core.kendallTau(cx, cy),
        quick ? 15 : 40,
        2,
      ),
    );
  }
}

// 4. QMC & Compute (compute_bench.rs parity)
if (shouldRun("compute")) {
  if (typeof core.sobolGenerate === "function") {
    for (const n of [1000, 10000]) {
      results.push(
        measure(
          {
            group: "ts_qmc",
            name: "sobol_4d",
            parameter: String(n),
            elements: n,
            compareKey: n === 10000 ? "qmc_sobol_10k" : null,
          },
          () => {
            const pts = core.sobolGenerate(n, 4);
            return pts[0] ?? 0;
          },
        ),
      );
    }
  }
  if (typeof core.haltonGenerate === "function") {
    for (const n of [1000, 10000]) {
      results.push(
        measure(
          { group: "ts_qmc", name: "halton_4d", parameter: String(n), elements: n },
          () => {
            const pts = core.haltonGenerate(n, 4);
            return pts[0] ?? 0;
          },
        ),
      );
    }
  }
}

// 5. Risk Metrics (VaR / CVaR)
if (shouldRun("risk")) {
  if (typeof core.analyzeRisk === "function") {
    const N = 10000;
    const arr = Array.from({ length: N }, (_, i) => Math.sin(i * 0.37) * 0.03 - 0.001);
    results.push(
      measure(
        {
          group: "ts_risk",
          name: "var_cvar",
          parameter: String(N),
          elements: N,
          compareKey: "risk_var_10k",
        },
        () => {
          const m = core.analyzeRisk(arr);
          return m?.var95 ?? 0;
        },
      ),
    );
  }
}

// 6. Advanced Methods (advanced_bench.rs parity)
if (shouldRun("advanced")) {
  const sSamples = quick ? 10 : 30;
  const sWarmup = 2;

  if (typeof core.computePathSignature === "function") {
    const path100 = Array.from({ length: 100 }, (_, t) => {
      const x = t * 0.01;
      return [x, Math.sin(x), Math.cos(x), x * x];
    });
    results.push(
      measure(
        {
          group: "ts_advanced",
          name: "path_signature_level2_100x4",
          elements: 100,
          compareKey: "adv_path_sig_l2",
        },
        () => {
          const sig = core.computePathSignature(path100, 2);
          return sig?.signature?.[1] ?? 0;
        },
        sSamples,
        sWarmup,
      ),
    );
  }

  if (typeof core.solveQUBOSimulatedQuantumAnnealing === "function") {
    const n = 8;
    const Q = Array.from({ length: n }, () => new Array(n).fill(0));
    const c = new Array(n).fill(0);
    for (let i = 0; i < n; i++) {
      Q[i][i] = -1.5;
      if (i + 1 < n) {
        Q[i][i + 1] = 2.0;
        Q[i + 1][i] = 2.0;
      }
    }
    const problem = { Q, c };
    results.push(
      measure(
        {
          group: "ts_advanced",
          name: "qubo_sqa_8vars",
          elements: n,
          compareKey: "adv_sqa_qubo",
        },
        () => {
          const res = core.solveQUBOSimulatedQuantumAnnealing(problem, {
            trotterSlices: 4,
            sweeps: 30,
            seed: 11,
          });
          return res?.bestEnergy ?? 0;
        },
        sSamples,
        sWarmup,
      ),
    );
  }

  if (typeof core.SpectralRoughVolatilityEngine === "function") {
    const engine = new core.SpectralRoughVolatilityEngine({
      s0: 100,
      v0: 0.04,
      hurst: 0.1,
      eta: 1.5,
      rho: -0.7,
      rate: 0.05,
      maturity: 1.0,
      steps: 100,
      numFactors: 8,
      seed: 99,
    });
    if (typeof engine.simulatePath === "function") {
      results.push(
        measure(
          {
            group: "ts_advanced",
            name: "rough_bergomi_100steps_8factors",
            elements: 100,
            compareKey: "adv_rough_bergomi",
          },
          () => {
            const p = engine.simulatePath(1);
            return p?.prices?.[100] ?? 0;
          },
          sSamples,
          sWarmup,
        ),
      );
    }
  }
}

// 7. Experimental Algorithms vs. Baselines (experimental_bench.rs parity)
if (shouldRun("experimental")) {
  const eSamples = quick ? 8 : 25;
  const eWarmup = 2;

  const hestonParams = {
    s0: 100,
    v0: 0.04,
    kappa: 0.5,
    theta: 0.04,
    xi: 1.0,
    rate: 0.05,
    rho: -0.7,
    maturity: 1.0,
  };
  if (typeof core.hbpiHestonCallMc === "function") {
    for (const steps of [32, 128]) {
      results.push(
        measure(
          {
            group: "ts_experimental",
            name: "hbpi_heston_call",
            parameter: String(steps),
            elements: 2000 * steps,
            compareKey: `exp_hbpi_${steps}`,
          },
          () => core.hbpiHestonCallMc(hestonParams, 100, steps, 2000, 42).price,
          eSamples,
          eWarmup,
        ),
      );
    }
  }
  if (typeof core.hestonFullTruncationCallMc === "function") {
    for (const steps of [32, 128]) {
      results.push(
        measure(
          {
            group: "ts_experimental",
            name: "heston_ft_call",
            parameter: String(steps),
            elements: 2000 * steps,
            compareKey: `exp_heston_ft_${steps}`,
          },
          () => core.hestonFullTruncationCallMc(hestonParams, 100, steps, 2000, 42).price,
          eSamples,
          eWarmup,
        ),
      );
    }
  }

  for (const n of [64, 128]) {
    const baseCfg = {
      s0: 100,
      strike: 100,
      rate: 0.05,
      vol: 0.2,
      maturity: 1.0,
      spaceSteps: n,
      timeSteps: n,
      sMax: 400,
    };
    if (typeof core.cnAmericanPutUniform === "function") {
      results.push(
        measure(
          {
            group: "ts_experimental",
            name: "cn_american_put_uniform",
            parameter: String(n),
            elements: n * n,
            compareKey: `exp_cn_uniform_${n}`,
          },
          () => core.cnAmericanPutUniform(baseCfg).price,
          eSamples,
          eWarmup,
        ),
      );
    }
    if (typeof core.cnAmericanPutSinh === "function") {
      results.push(
        measure(
          {
            group: "ts_experimental",
            name: "cn_american_put_sinh",
            parameter: String(n),
            elements: n * n,
            compareKey: `exp_cn_sinh_${n}`,
          },
          () => core.cnAmericanPutSinh({ ...baseCfg, sinhDensity: 25 }).price,
          eSamples,
          eWarmup,
        ),
      );
    }
    if (typeof core.gemCnAmericanPut === "function") {
      results.push(
        measure(
          {
            group: "ts_experimental",
            name: "gem_cn_american_put",
            parameter: String(n),
            elements: n * n,
            compareKey: `exp_gem_cn_${n}`,
          },
          () => core.gemCnAmericanPut({ ...baseCfg, eta: 1e-4, smoothPasses: 2, relax: 0.2 }).price,
          eSamples,
          eWarmup,
        ),
      );
    }
  }

  if (typeof core.runMsoeMlmc === "function") {
    results.push(
      measure(
        { group: "ts_experimental", name: "msoe_mlmc_h0.1", compareKey: "exp_msoe_mlmc" },
        () =>
          core.runMsoeMlmc(
            {
              s0: 100,
              strike: 100,
              xi0: 0.04,
              hurst: 0.1,
              eta: 1.5,
              rho: -0.7,
              maturity: 0.5,
              baseSteps: 8,
              refineFactor: 2,
              maxLevels: 3,
              baseRank: 3,
              targetRmse: 0.1,
              seed: 42,
            },
            64,
          ).price,
        eSamples,
        eWarmup,
      ),
    );
  }

  if (typeof core.solveChebTtDefectCorrection3d === "function") {
    results.push(
      measure(
        { group: "ts_experimental", name: "cheb_tt_pde_3d_9", compareKey: "exp_cheb_tt_3d" },
        () =>
          core.solveChebTtDefectCorrection3d({
            nodesPerDim: 9,
            sMax: 200,
            strike: 100,
            rate: 0.05,
            vols: [0.2, 0.25, 0.2],
            dt: 0.02,
            correctionSweeps: 4,
            damping: 0.7,
          }).centerPrice,
        eSamples,
        eWarmup,
      ),
    );
  }

  if (typeof core.digitalCallAadVibrato === "function") {
    results.push(
      measure(
        { group: "ts_experimental", name: "aad_vibrato_digital", compareKey: "exp_aad_vibrato" },
        () =>
          core.digitalCallAadVibrato(
            { s0: 100, strike: 100, rate: 0.05, vol: 0.2, maturity: 1.0, steps: 8 },
            2000,
            42,
          ).delta,
        eSamples,
        eWarmup,
      ),
    );
  }

  // Portfolio optimizers (SCLHR & Wasserstein DRO at n=50, 200)
  for (const n of [50, 200]) {
    const tLen = 60;
    const ret = new Float64Array(tLen * n);
    let s = 12345;
    for (let i = 0; i < ret.length; i++) {
      s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
      ret[i] = (s / 0xffffffff - 0.5) * 0.06;
    }
    const mu = Float64Array.from({ length: n }, (_, i) => 0.0005 * ((i % 7) - 3));

    if (typeof core.sclhrOptimize === "function") {
      results.push(
        measure(
          {
            group: "ts_experimental",
            name: "sclhr_optimize",
            parameter: `n${n}`,
            elements: tLen * n,
            compareKey: `exp_sclhr_n${n}`,
          },
          () =>
            core.sclhrOptimize(ret, tLen, n, mu, {
              alpha: 4.0,
              beta: 1.0,
              lambda: 0.1,
              maxIters: 400,
              tol: 1e-7,
            }).objective,
          quick ? 6 : 20,
          1,
        ),
      );
    }
    if (typeof core.wassersteinDroSolve === "function") {
      results.push(
        measure(
          {
            group: "ts_experimental",
            name: "wasserstein_dro_solve",
            parameter: `n${n}`,
            elements: tLen * n,
            compareKey: `exp_wdro_n${n}`,
          },
          () =>
            core.wassersteinDroSolve(ret, tLen, n, {
              upperBound: Math.max(0.05, 2 / n),
              l2Reg: 0.5,
              adaptiveScale: 1.0,
              maxIters: 400,
              gapTol: 1e-5,
            }).primalObj,
          quick ? 6 : 20,
          1,
        ),
      );
    }
  }
}

// 8. Workspace Package Suites (@quanteon/data, @quanteon/backtest, @quanteon/gpu, @quanteon/wasm)
if (shouldRun("packages")) {
  // @quanteon/data
  const dataDistPath = path.resolve("packages/data/dist/src/index.js");
  const dataDistAlt = path.resolve("packages/data/dist/index.js");
  const dataEntry = fs.existsSync(dataDistPath) ? dataDistPath : fs.existsSync(dataDistAlt) ? dataDistAlt : null;
  if (dataEntry) {
    try {
      const dataPkg = await import(pathToFileURL(dataEntry).href);
      if (typeof dataPkg.SyntheticDataGenerator?.generateGBM === "function") {
        const startDate = new Date("2025-01-01T00:00:00Z");
        results.push(
          measure(
            { crate: "@quanteon/data", group: "ts_data", name: "synthetic_gbm_bars", parameter: "1000", elements: 1000 },
            () =>
              dataPkg.SyntheticDataGenerator.generateGBM({
                symbol: "SPY",
                startDate,
                steps: 1000,
                intervalMs: 86_400_000,
                initialPrice: 100,
                mu: 0.08,
                sigma: 0.2,
                seed: 42,
              }).length,
            quick ? 10 : 30,
            2,
          ),
        );
        if (typeof dataPkg.FeatureStore === "function" && dataPkg.BuiltinFeatures) {
          const bars = dataPkg.SyntheticDataGenerator.generateGBM({
            symbol: "SPY",
            startDate,
            steps: 500,
            intervalMs: 86_400_000,
            initialPrice: 100,
            mu: 0.08,
            sigma: 0.2,
            seed: 42,
          });
          results.push(
            measure(
              { crate: "@quanteon/data", group: "ts_data", name: "feature_store_compute", parameter: "500", elements: 500 },
              () => {
                const store = new dataPkg.FeatureStore();
                store.registerFeature(dataPkg.BuiltinFeatures.logReturn(1));
                store.registerFeature(dataPkg.BuiltinFeatures.realizedVolatility(10));
                store.registerFeature(dataPkg.BuiltinFeatures.rsi(14));
                return store.computeAndStore(bars);
              },
              quick ? 10 : 30,
              2,
            ),
          );
        }
      }
    } catch {
      // Skip if @quanteon/data dist is unavailable or has unbuilt optional deps
    }
  }

  // @quanteon/backtest
  const btDistPath = path.resolve("packages/backtest/dist/src/index.js");
  const btDistAlt = path.resolve("packages/backtest/dist/index.js");
  const btEntry = fs.existsSync(btDistPath) ? btDistPath : fs.existsSync(btDistAlt) ? btDistAlt : null;
  if (btEntry) {
    try {
      const btPkg = await import(pathToFileURL(btEntry).href);
      if (typeof btPkg.OrderBook === "function") {
        results.push(
          measure(
            { crate: "@quanteon/backtest", group: "ts_backtest", name: "order_book_updates", parameter: "1000", elements: 1000 },
            () => {
              const ob = new btPkg.OrderBook("SPY");
              for (let i = 0; i < 1000; i++) {
                const bid = 100 - (i % 50) * 0.01;
                ob.updateLevel?.("bid", bid, 100 + i);
              }
              return ob.getBestBid?.() ?? 0;
            },
            quick ? 10 : 30,
            2,
          ),
        );
      }
    } catch {
      // Skip if @quanteon/backtest dist is unavailable
    }
  }

  // @quanteon/gpu
  const gpuDistPath = path.resolve("packages/gpu/dist/src/index.js");
  const gpuDistAlt = path.resolve("packages/gpu/dist/index.js");
  const gpuEntry = fs.existsSync(gpuDistPath) ? gpuDistPath : fs.existsSync(gpuDistAlt) ? gpuDistAlt : null;
  if (gpuEntry) {
    try {
      const gpuPkg = await import(pathToFileURL(gpuEntry).href);
      if (typeof gpuPkg.selectOptimalBackend === "function" && typeof gpuPkg.calculateDispatch === "function") {
        results.push(
          measure(
            { crate: "@quanteon/gpu", group: "ts_gpu", name: "adaptive_dispatch_routing", parameter: "10000", elements: 10000 },
            () => {
              let gpuCount = 0;
              for (let i = 1; i <= 10000; i++) {
                const b = gpuPkg.selectOptimalBackend(i * 16, true, true);
                if (b === "webgpu") gpuCount++;
              }
              return gpuCount + gpuPkg.calculateDispatch(10000, 64)[0];
            },
            quick ? 15 : 40,
            3,
          ),
        );
      }
    } catch {
      // Skip if @quanteon/gpu dist is unavailable
    }
  }

  // @quanteon/wasm (when built via wasm-pack into packages/wasm/pkg)
  const wasmPkgPath = path.resolve("packages/wasm/pkg/quanteon_wasm.js");
  if (fs.existsSync(wasmPkgPath)) {
    try {
      const wasmMod = await import(pathToFileURL(wasmPkgPath).href);
      if (typeof wasmMod.default === "function") {
        const wasmBytes = fs.readFileSync(path.resolve("packages/wasm/pkg/quanteon_wasm_bg.wasm"));
        await wasmMod.default(wasmBytes);
      }
      if (typeof wasmMod.hbpi_heston_call_mc === "function") {
        results.push(
          measure(
            { crate: "@quanteon/wasm", group: "wasm_experimental", name: "hbpi_heston_call", parameter: "32", elements: 64000 },
            () => wasmMod.hbpi_heston_call_mc(100, 0.04, 0.5, 0.04, 1.0, 0.05, -0.7, 1.0, 100, 32, 2000, 42n).price,
            quick ? 8 : 25,
            2,
          ),
        );
      }
      if (typeof wasmMod.gem_cn_american_put === "function") {
        results.push(
          measure(
            { crate: "@quanteon/wasm", group: "wasm_experimental", name: "gem_cn_american_put", parameter: "128", elements: 16384 },
            () => wasmMod.gem_cn_american_put(100, 100, 0.05, 0.2, 1.0, 128, 128, 400, 1e-4, 2, 0.2).price,
            quick ? 8 : 25,
            2,
          ),
        );
      }
    } catch {
      // Skip if WASM module fails to load in Node environment
    }
  }
}

const payload = {
  generated_at: new Date().toISOString(),
  node_version: process.version,
  platform: `${os.platform()} ${os.arch()}`,
  cpu: os.cpus()?.[0]?.model ?? "unknown",
  cpu_cores: os.cpus()?.length ?? 1,
  quick,
  suite: suiteArg,
  benchmarks: results,
};

fs.mkdirSync(path.dirname(outPath), { recursive: true });
fs.writeFileSync(outPath, JSON.stringify(payload, null, 2));
console.log(`Wrote ${results.length} TypeScript benchmarks (suite=${suiteArg}, samples<=${SAMPLES}) to ${outPath}`);

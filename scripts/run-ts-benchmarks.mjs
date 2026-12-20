#!/usr/bin/env node
/**
 * TypeScript Benchmark Runner for @quanteon/core
 * Captures raw per-sample nanosecond timings for Tukey boxplot, outlier,
 * CI, scaling, and Rust-vs-TypeScript speedup analysis.
 */

import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { register } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";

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
const outPath = outIdx >= 0 && args[outIdx + 1]
  ? path.resolve(args[outIdx + 1])
  : path.resolve("target/ts-benchmarks.json");

const quick = args.includes("--quick");
const SAMPLES = quick ? 35 : 80;
const WARMUP = quick ? 5 : 12;

const coreDistPath = path.resolve("packages/core/dist/src/index.js");
if (!fs.existsSync(coreDistPath)) {
  console.error(`Error: ${coreDistPath} not found. Run "npm run build -w @quanteon/core" first.`);
  process.exit(1);
}

const core = await import(pathToFileURL(coreDistPath).href);

/**
 * Measure a benchmark function across SAMPLES independent runs,
 * returning raw per-sample duration in nanoseconds.
 */
function measure(meta, fn) {
  for (let i = 0; i < WARMUP; i++) fn();

  const samplesNs = [];
  for (let i = 0; i < SAMPLES; i++) {
    const t0 = process.hrtime.bigint();
    const res = fn();
    const t1 = process.hrtime.bigint();
    if (res === Number.NEGATIVE_INFINITY) process.stdout.write("");
    samplesNs.push(Number(t1 - t0));
  }

  return {
    stack: "typescript",
    crate: "@quanteon/core",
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

// 1. PRNG Scaling (Xoshiro128**)
const createRng = core.createRNG;
if (typeof createRng === "function") {
  for (const n of [1000, 10000, 100000]) {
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
        }
      )
    );
  }
}

// 2. Probability Distributions (10k draws each)
const getDist = core.getDistribution;
const distSpecs = [
  { key: "normal", params: { mean: 0, stdDev: 1 }, compareKey: "dist_normal_10k" },
  { key: "uniform", params: null, compareKey: null },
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
  { key: "binomial", params: null, compareKey: null },
  { key: "poisson", params: { lambda: 12 }, compareKey: "dist_poisson_10k" },
  { key: "geometric", params: null, compareKey: null },
  { key: "negative-binomial", params: null, compareKey: null },
  { key: "discrete-uniform", params: null, compareKey: null },
  { key: "hypergeometric", params: { population: 100, successes: 30, draws: 15 }, compareKey: null },
];

if (typeof getDist === "function" && typeof createRng === "function") {
  for (const spec of distSpecs) {
    const def = getDist(spec.key);
    if (!def || typeof def.sample !== "function") continue;
    const params =
      spec.params ??
      Object.fromEntries(
        (def.parameters ?? []).map((p) => [p.name, p.defaultValue])
      );
    const N = 10000;
    results.push(
      measure(
        {
          group: "ts_distributions",
          name: spec.key,
          parameter: String(N),
          elements: N,
          compareKey: spec.compareKey,
        },
        () => {
          const rng = createRng(1337);
          let sum = 0;
          for (let i = 0; i < N; i++) {
            sum += def.sample(params, rng);
          }
          return sum;
        }
      )
    );
  }
}

// 3. Online Statistics Accumulator Scaling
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
        }
      )
    );
  }
}

// 4. Quasi-Monte Carlo (Sobol Sequence)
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
        }
      )
    );
  }
}

// 5. Risk Metrics (VaR / CVaR)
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
      }
    )
  );
}

const payload = {
  generated_at: new Date().toISOString(),
  node_version: process.version,
  platform: `${os.platform()} ${os.arch()}`,
  cpu: os.cpus()?.[0]?.model ?? "unknown",
  cpu_cores: os.cpus()?.length ?? 1,
  quick,
  benchmarks: results,
};

fs.mkdirSync(path.dirname(outPath), { recursive: true });
fs.writeFileSync(outPath, JSON.stringify(payload, null, 2));
console.log(`Wrote ${results.length} TypeScript benchmarks (${SAMPLES} samples each) to ${outPath}`);

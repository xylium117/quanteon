#!/usr/bin/env node
/**
 * Quanteon Benchmark Collector & Statistical Analyzer
 *
 * Parses:
 *  - Rust Criterion outputs (target/criterion/<group>/<bench>/new/{benchmark,estimates,sample,tukey}.json)
 *  - TypeScript benchmark outputs (target/ts-benchmarks.json)
 *
 * Computes for EVERY benchmark:
 *  - Exact Tukey boxplot 5-number summary (lowerWhisker, q1, median, q3, upperWhisker)
 *  - Mild outliers (1.5*IQR) and Severe outliers (3.0*IQR) with counts & percentages
 *  - 95% confidence intervals, mean, std dev, throughput (ops/sec)
 *  - Raw sample array (for iteration scatter & distribution histogram)
 *  - Links to Criterion native HTML & SVG reports (violin, pdf, regression)
 *  - Rust vs. TypeScript cross-stack speedup comparisons
 *  - Commit-over-commit history.json (merged with previously deployed history)
 */

import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { execSync } from "node:child_process";

const args = process.argv.slice(2);
function getArg(name, fallback) {
  const idx = args.indexOf(name);
  return idx >= 0 && args[idx + 1] ? args[idx + 1] : fallback;
}

const criterionDir = path.resolve(getArg("--criterion-dir", "target/criterion"));
const tsFile = path.resolve(getArg("--ts-file", "target/ts-benchmarks.json"));
const outDir = path.resolve(getArg("--out-dir", "docs/benchmarks/data"));
const historyUrl = getArg(
  "--history-url",
  "https://xylium117.github.io/quanteon/benchmarks/data/history.json"
);
const maxHistory = Number(getArg("--max-history", "100"));

function safeCmd(cmd, fallback = "unknown") {
  try {
    return execSync(cmd, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
  } catch {
    return fallback;
  }
}

function percentile(sorted, p) {
  if (!sorted.length) return 0;
  const idx = (sorted.length - 1) * p;
  const lo = Math.floor(idx);
  const hi = Math.ceil(idx);
  if (lo === hi) return sorted[lo];
  return sorted[lo] + (sorted[hi] - sorted[lo]) * (idx - lo);
}

/**
 * Compute full Tukey boxplot, mild/severe outliers, and descriptive statistics
 * from raw per-sample nanosecond timings.
 */
function computeSampleStats(samplesNs, criterionTukey = null) {
  const clean = samplesNs.filter((x) => Number.isFinite(x) && x >= 0);
  if (!clean.length) {
    return {
      sample_count: 0,
      boxplot: [0, 0, 0, 0, 0],
      iqr_ns: 0,
      fences: { low_severe: 0, low_mild: 0, high_mild: 0, high_severe: 0 },
      mild_outliers: [],
      severe_outliers: [],
      outlier_rate_pct: 0,
      p50_ns: 0,
      p95_ns: 0,
      p99_ns: 0,
      mean_ns: 0,
      std_dev_ns: 0,
      ci_low_ns: 0,
      ci_high_ns: 0,
      samples_ns: [],
    };
  }

  const sorted = [...clean].sort((a, b) => a - b);
  const n = sorted.length;
  const q1 = percentile(sorted, 0.25);
  const median = percentile(sorted, 0.5);
  const q3 = percentile(sorted, 0.75);
  const iqr = q3 - q1;

  // Use Criterion's exact tukey.json fences if available, else standard Tukey (1.5x / 3.0x IQR)
  const fences =
    Array.isArray(criterionTukey) && criterionTukey.length === 4
      ? {
          low_severe: criterionTukey[0],
          low_mild: criterionTukey[1],
          high_mild: criterionTukey[2],
          high_severe: criterionTukey[3],
        }
      : {
          low_severe: q1 - 3.0 * iqr,
          low_mild: q1 - 1.5 * iqr,
          high_mild: q3 + 1.5 * iqr,
          high_severe: q3 + 3.0 * iqr,
        };

  const inliers = [];
  const mildOutliers = [];
  const severeOutliers = [];

  for (let i = 0; i < clean.length; i++) {
    const v = clean[i];
    if (v < fences.low_severe || v > fences.high_severe) {
      severeOutliers.push(Number(v.toFixed(2)));
    } else if (v < fences.low_mild || v > fences.high_mild) {
      mildOutliers.push(Number(v.toFixed(2)));
    } else {
      inliers.push(v);
    }
  }

  const lowerWhisker = inliers.length ? Math.min(...inliers) : sorted[0];
  const upperWhisker = inliers.length ? Math.max(...inliers) : sorted[n - 1];

  const mean = clean.reduce((a, b) => a + b, 0) / n;
  const variance =
    n > 1 ? clean.reduce((a, b) => a + (b - mean) ** 2, 0) / (n - 1) : 0;
  const stdDev = Math.sqrt(variance);
  const se = stdDev / Math.sqrt(n);

  // Downsample raw array only if > 200 samples to keep JSON compact
  const maxStored = 200;
  let storedSamples = clean;
  if (clean.length > maxStored) {
    const step = clean.length / maxStored;
    storedSamples = Array.from({ length: maxStored }, (_, i) => clean[Math.floor(i * step)]);
  }

  return {
    sample_count: n,
    boxplot: [
      Number(lowerWhisker.toFixed(2)),
      Number(q1.toFixed(2)),
      Number(median.toFixed(2)),
      Number(q3.toFixed(2)),
      Number(upperWhisker.toFixed(2)),
    ],
    iqr_ns: Number(iqr.toFixed(2)),
    fences: {
      low_severe: Number(fences.low_severe.toFixed(2)),
      low_mild: Number(fences.low_mild.toFixed(2)),
      high_mild: Number(fences.high_mild.toFixed(2)),
      high_severe: Number(fences.high_severe.toFixed(2)),
    },
    mild_outliers: mildOutliers,
    severe_outliers: severeOutliers,
    outlier_rate_pct: Number((((mildOutliers.length + severeOutliers.length) / n) * 100).toFixed(2)),
    p50_ns: Number(median.toFixed(2)),
    p95_ns: Number(percentile(sorted, 0.95).toFixed(2)),
    p99_ns: Number(percentile(sorted, 0.99).toFixed(2)),
    mean_ns: Number(mean.toFixed(2)),
    std_dev_ns: Number(stdDev.toFixed(2)),
    ci_low_ns: Number(Math.max(0, mean - 1.96 * se).toFixed(2)),
    ci_high_ns: Number((mean + 1.96 * se).toFixed(2)),
    samples_ns: storedSamples.map((v) => Number(v.toFixed(2))),
  };
}

function inferRustCrate(group, fullId) {
  const s = `${group} ${fullId}`.toLowerCase();
  if (s.includes("microstructure") || s.includes("orderbook") || s.includes("l2_") || s.includes("almgren") || s.includes("backtest")) {
    return "qexec";
  }
  if (s.includes("calibrat") || s.includes("mle") || s.includes("bayesian") || s.includes("heston_fit") || s.includes("garch")) {
    return "qalibrate";
  }
  if (s.includes("qvizz") || s.includes("svg") || s.includes("plotly") || s.includes("chart") || s.includes("render")) {
    return "qvizz";
  }
  return "quantcore";
}

function inferCompareKey(group, name, parameter) {
  const s = `${group}/${name}/${parameter ?? ""}`.toLowerCase();
  if ((s.includes("xoshiro") || s.includes("rng")) && s.includes("10000")) return "prng_10k";
  if (s.includes("normal") && s.includes("10000")) return "dist_normal_10k";
  if (s.includes("gamma") && s.includes("10000")) return "dist_gamma_10k";
  if (s.includes("beta") && s.includes("10000")) return "dist_beta_10k";
  if (s.includes("exponential") && s.includes("10000")) return "dist_exponential_10k";
  if (s.includes("poisson") && s.includes("10000")) return "dist_poisson_10k";
  if ((s.includes("welford") || s.includes("stats") || s.includes("accumulator")) && s.includes("10000")) return "stats_welford_10k";
  if (s.includes("sobol") && s.includes("10000")) return "qmc_sobol_10k";
  if ((s.includes("var") || s.includes("cvar") || s.includes("risk")) && s.includes("10000")) return "risk_var_10k";
  return null;
}

function walkCriterion(dir, found = []) {
  if (!fs.existsSync(dir)) return found;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name === "new" && fs.existsSync(path.join(full, "estimates.json"))) {
        found.push(path.dirname(full));
      } else if (entry.name !== "report" && entry.name !== "base" && entry.name !== "change") {
        walkCriterion(full, found);
      }
    }
  }
  return found;
}

function collectRustCriterion() {
  const benchDirs = walkCriterion(criterionDir);
  const benchmarks = [];

  for (const bDir of benchDirs) {
    const newDir = path.join(bDir, "new");
    const estimatesPath = path.join(newDir, "estimates.json");
    const benchJsonPath = path.join(newDir, "benchmark.json");
    const samplePath = path.join(newDir, "sample.json");
    const tukeyPath = path.join(newDir, "tukey.json");

    if (!fs.existsSync(estimatesPath)) continue;

    const estimates = JSON.parse(fs.readFileSync(estimatesPath, "utf8"));
    const meta = fs.existsSync(benchJsonPath)
      ? JSON.parse(fs.readFileSync(benchJsonPath, "utf8"))
      : {};
    const sampleData = fs.existsSync(samplePath)
      ? JSON.parse(fs.readFileSync(samplePath, "utf8"))
      : null;
    const tukey = fs.existsSync(tukeyPath)
      ? JSON.parse(fs.readFileSync(tukeyPath, "utf8"))
      : null;

    const relFromCriterion = path.relative(criterionDir, bDir).replace(/\\/g, "/");
    const group = meta.group_id || relFromCriterion.split("/")[0] || "criterion";
    const funcName = meta.function_id || relFromCriterion.split("/")[1] || relFromCriterion;
    const parameter = meta.value_str ?? null;
    const fullId = meta.full_id || relFromCriterion;
    const crate = inferRustCrate(group, fullId);

    // Per-iteration timings in nanoseconds from sample.json
    let perIterSamples = [];
    if (sampleData?.iters && sampleData?.times) {
      const len = Math.min(sampleData.iters.length, sampleData.times.length);
      for (let i = 0; i < len; i++) {
        if (sampleData.iters[i] > 0) {
          perIterSamples.push(sampleData.times[i] / sampleData.iters[i]);
        }
      }
    }

    const stats = computeSampleStats(perIterSamples, tukey);

    const medianNs = estimates.median?.point_estimate ?? stats.p50_ns;
    const meanNs = estimates.mean?.point_estimate ?? stats.mean_ns;
    const stdDevNs = estimates.std_dev?.point_estimate ?? stats.std_dev_ns;
    const ciLowNs = estimates.median?.confidence_interval?.lower_bound ?? stats.ci_low_ns;
    const ciHighNs = estimates.median?.confidence_interval?.upper_bound ?? stats.ci_high_ns;

    const reportDir = path.join(bDir, "report");
    const relReport = `criterion/${relFromCriterion}/report`;
    const reports = {};
    if (fs.existsSync(path.join(reportDir, "index.html"))) reports.html = `${relReport}/index.html`;
    if (fs.existsSync(path.join(reportDir, "violin.svg"))) reports.violin = `${relReport}/violin.svg`;
    if (fs.existsSync(path.join(reportDir, "pdf.svg"))) reports.pdf = `${relReport}/pdf.svg`;
    if (fs.existsSync(path.join(reportDir, "regression.svg"))) reports.regression = `${relReport}/regression.svg`;

    let elements = null;
    if (meta.throughput?.Elements) elements = meta.throughput.Elements;
    else if (parameter && /^\d+$/.test(parameter)) elements = Number(parameter);

    benchmarks.push({
      id: fullId,
      stack: "rust",
      crate,
      group,
      name: funcName,
      parameter,
      elements,
      compareKey: inferCompareKey(group, funcName, parameter),
      median_ns: Number(medianNs.toFixed(2)),
      mean_ns: Number(meanNs.toFixed(2)),
      std_dev_ns: Number(stdDevNs.toFixed(2)),
      ci_low_ns: Number(ciLowNs.toFixed(2)),
      ci_high_ns: Number(ciHighNs.toFixed(2)),
      throughput_ops_sec: medianNs > 0 ? Number((1e9 / medianNs).toFixed(2)) : 0,
      sample_count: stats.sample_count,
      boxplot: stats.boxplot,
      iqr_ns: stats.iqr_ns,
      fences: stats.fences,
      mild_outliers: stats.mild_outliers,
      severe_outliers: stats.severe_outliers,
      outlier_rate_pct: stats.outlier_rate_pct,
      p50_ns: stats.p50_ns,
      p95_ns: stats.p95_ns,
      p99_ns: stats.p99_ns,
      samples_ns: stats.samples_ns,
      reports,
    });
  }

  return benchmarks;
}

function collectTypeScriptBenchmarks() {
  if (!fs.existsSync(tsFile)) return [];
  const raw = JSON.parse(fs.readFileSync(tsFile, "utf8"));
  return (raw.benchmarks || []).map((b) => {
    const stats = computeSampleStats(b.samples_ns || []);
    return {
      id: b.id,
      stack: "typescript",
      crate: b.crate || "@quanteon/core",
      group: b.group,
      name: b.name,
      parameter: b.parameter ?? null,
      elements: b.elements ?? null,
      compareKey: b.compareKey ?? null,
      median_ns: stats.p50_ns,
      mean_ns: stats.mean_ns,
      std_dev_ns: stats.std_dev_ns,
      ci_low_ns: stats.ci_low_ns,
      ci_high_ns: stats.ci_high_ns,
      throughput_ops_sec: stats.p50_ns > 0 ? Number((1e9 / stats.p50_ns).toFixed(2)) : 0,
      sample_count: stats.sample_count,
      boxplot: stats.boxplot,
      iqr_ns: stats.iqr_ns,
      fences: stats.fences,
      mild_outliers: stats.mild_outliers,
      severe_outliers: stats.severe_outliers,
      outlier_rate_pct: stats.outlier_rate_pct,
      p50_ns: stats.p50_ns,
      p95_ns: stats.p95_ns,
      p99_ns: stats.p99_ns,
      samples_ns: stats.samples_ns,
      reports: {},
    };
  });
}

function computeSpeedups(benchmarks) {
  const byKey = new Map();
  for (const b of benchmarks) {
    if (!b.compareKey) continue;
    if (!byKey.has(b.compareKey)) byKey.set(b.compareKey, {});
    const slot = byKey.get(b.compareKey);
    if (b.stack === "rust" && (!slot.rust || b.median_ns < slot.rust.median_ns)) {
      slot.rust = b;
    }
    if (b.stack === "typescript" && (!slot.typescript || b.median_ns < slot.typescript.median_ns)) {
      slot.typescript = b;
    }
  }

  const speedups = [];
  for (const [key, pair] of byKey.entries()) {
    if (pair.rust && pair.typescript && pair.rust.median_ns > 0) {
      speedups.push({
        key,
        label: key.replace(/_/g, " ").toUpperCase(),
        rust_id: pair.rust.id,
        ts_id: pair.typescript.id,
        rust_median_ns: pair.rust.median_ns,
        ts_median_ns: pair.typescript.median_ns,
        speedup_x: Number((pair.typescript.median_ns / pair.rust.median_ns).toFixed(2)),
      });
    }
  }
  return speedups;
}

async function fetchExistingHistory(url) {
  const localHistory = path.join(outDir, "history.json");
  if (url === "local") {
    return fs.existsSync(localHistory) ? JSON.parse(fs.readFileSync(localHistory, "utf8")) : [];
  }
  try {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 10000);
    const res = await fetch(url, { signal: controller.signal });
    clearTimeout(timer);
    if (res.ok) {
      const parsed = await res.json();
      if (Array.isArray(parsed)) return parsed;
    }
  } catch {
    // Graceful fallback on first deploy or offline run
  }
  if (fs.existsSync(localHistory)) {
    try {
      const parsed = JSON.parse(fs.readFileSync(localHistory, "utf8"));
      if (Array.isArray(parsed)) return parsed;
    } catch {
      // ignore
    }
  }
  return [];
}

const rustBenchmarks = collectRustCriterion();
const tsBenchmarks = collectTypeScriptBenchmarks();
const allBenchmarks = [...rustBenchmarks, ...tsBenchmarks].sort((a, b) =>
  `${a.stack}:${a.crate}:${a.group}:${a.id}`.localeCompare(`${b.stack}:${b.crate}:${b.group}:${b.id}`)
);

const commitSha = process.env.GITHUB_SHA || safeCmd("git rev-parse HEAD", "local");
const shortSha = commitSha.slice(0, 8);
const branch = process.env.GITHUB_REF_NAME || safeCmd("git rev-parse --abbrev-ref HEAD", "main");
const timestamp = new Date().toISOString();

const totalSamples = allBenchmarks.reduce((acc, b) => acc + (b.sample_count || 0), 0);
const totalOutliers = allBenchmarks.reduce(
  (acc, b) => acc + (b.mild_outliers?.length || 0) + (b.severe_outliers?.length || 0),
  0
);

const latestPayload = {
  schema_version: 1,
  generated_at: timestamp,
  commit: {
    sha: commitSha,
    short: shortSha,
    branch,
  },
  environment: {
    os: `${os.platform()} ${os.release()} (${os.arch()})`,
    cpu: os.cpus()?.[0]?.model ?? "unknown",
    cpu_cores: os.cpus()?.length ?? 1,
    rustc: safeCmd("rustc --version"),
    node: process.version,
  },
  summary: {
    total_benchmarks: allBenchmarks.length,
    rust_benchmarks: rustBenchmarks.length,
    typescript_benchmarks: tsBenchmarks.length,
    total_samples: totalSamples,
    total_outliers: totalOutliers,
    overall_outlier_rate_pct: totalSamples > 0 ? Number(((totalOutliers / totalSamples) * 100).toFixed(2)) : 0,
  },
  speedups: computeSpeedups(allBenchmarks),
  benchmarks: allBenchmarks,
};

const existingHistory = await fetchExistingHistory(historyUrl);
const compactEntry = {
  sha: shortSha,
  date: timestamp,
  branch,
  medians_ns: Object.fromEntries(allBenchmarks.map((b) => [b.id, b.median_ns])),
};

const filteredHistory = existingHistory.filter((entry) => entry.sha !== shortSha);
filteredHistory.push(compactEntry);
const trimmedHistory = filteredHistory.slice(-maxHistory);

fs.mkdirSync(outDir, { recursive: true });
fs.writeFileSync(path.join(outDir, "latest.json"), JSON.stringify(latestPayload, null, 2));
fs.writeFileSync(path.join(outDir, "history.json"), JSON.stringify(trimmedHistory, null, 2));

console.log(
  `Collected ${allBenchmarks.length} benchmarks (${rustBenchmarks.length} Rust, ${tsBenchmarks.length} TS; ${totalSamples} samples, ${totalOutliers} outliers) -> ${outDir}`
);

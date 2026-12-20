#!/usr/bin/env node
/**
 * Builds `docs/benchmarks/data/paper_metrics.json` reproducibly from a local
 * directory of raw benchmark outputs (`qmc.json`, `refqmc.json`, `analysis.json`,
 * `webgpu.json`, `telemetry.txt`).
 *
 * Also computes actual repository language byte shares dynamically from
 * source files (`rs`, `ts`/`tsx`, `wgsl`, other).
 *
 * Usage:
 *   node scripts/build-paper-metrics.mjs --raw-dir <path-to-raw-outputs>
 */

import fs from "node:fs";
import path from "node:path";

const args = process.argv.slice(2);
function getArg(name, fallback) {
  const idx = args.indexOf(name);
  return idx >= 0 && args[idx + 1] ? args[idx + 1] : fallback;
}

const rawDirArg = getArg("--raw-dir", "");
if (!rawDirArg) {
  console.error("Usage: node scripts/build-paper-metrics.mjs --raw-dir <path-to-raw-outputs> [--out <file>]");
  process.exit(1);
}
const rawDir = path.resolve(rawDirArg);
const outFile = path.resolve(
  getArg("--out", "docs/benchmarks/data/paper_metrics.json"),
);

function readJson(filePath) {
  const raw = fs.readFileSync(filePath, "utf8");
  // Normalize Python-emitted bare NaN / Infinity tokens so strict JSON.parse succeeds.
  const sanitized = raw.replace(/(?<=[:,\[\s])-?Infinity\b|(?<=[:,\[\s])NaN\b/g, "null");
  return JSON.parse(sanitized);
}

function computeLangMix(rootDir) {
  const roots = [
    "quantcore/src",
    "qallocation/src",
    "qexec/src",
    "qdata/src",
    "qalibrate/src",
    "quanteon-wasm/src",
    "src",
    "packages/core/src",
    "packages/data/src",
    "packages/backtest/src",
    "packages/gpu/src",
    "packages/wasm/src",
    "packages/app/src",
  ];
  const counts = { Rust: 0, TypeScript: 0, WGSL: 0, Other: 0 };

  const walk = (dir) => {
    if (!fs.existsSync(dir)) return;
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        walk(full);
      } else if (entry.isFile()) {
        const size = fs.statSync(full).size;
        const ext = path.extname(entry.name).toLowerCase();
        if (ext === ".rs") counts.Rust += size;
        else if (ext === ".ts" || ext === ".tsx") counts.TypeScript += size;
        else if (ext === ".wgsl") counts.WGSL += size;
        else counts.Other += size;
      }
    }
  };

  for (const r of roots) walk(path.join(rootDir, r));
  const total = Object.values(counts).reduce((a, b) => a + b, 0) || 1;
  return Object.entries(counts).map(([lang, bytes]) => [
    lang,
    Number(((bytes / total) * 100).toFixed(1)),
  ]);
}

const qmc = readJson(path.join(rawDir, "qmc.json")).rows || [];
const refqmc = readJson(path.join(rawDir, "refqmc.json")).rows || [];
const analysis = readJson(path.join(rawDir, "analysis.json"));
const webgpu = readJson(path.join(rawDir, "webgpu.json"));
const telemetryText = fs.readFileSync(path.join(rawDir, "telemetry.txt"), "utf8");
const telemetry = telemetryText
  .trim()
  .split(/\r?\n/)
  .filter(Boolean)
  .map((line) => line.split("|"));

const bundle = {
  qmc_rows: [...qmc, ...refqmc],
  mom: analysis.mom || [],
  webgpu,
  telemetry,
  lang_mix: computeLangMix(process.cwd()),
};

fs.mkdirSync(path.dirname(outFile), { recursive: true });
fs.writeFileSync(outFile, JSON.stringify(bundle), "utf8");
console.log(`Wrote ${outFile} (${fs.statSync(outFile).size} bytes)`);

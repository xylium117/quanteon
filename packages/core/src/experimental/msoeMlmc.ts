/**
 * Adaptive mSOE + Dual-Hierarchy Multilevel Monte Carlo (MLMC) for Rough Volatility.
 */

import { SeededRng } from "../baselines";

function gammaApprox(z: number): number {
  const p = [
    676.5203681218851, -1259.1392167224028, 771.32342877765313,
    -176.61502916214059, 12.507343278686905, -0.13857109526572012,
    9.9843695780195716e-6, 1.5056327351493116e-7,
  ];
  if (z < 0.5) return Math.PI / (Math.sin(Math.PI * z) * gammaApprox(1 - z));
  const zm = z - 1;
  let x = 0.99999999999980993;
  for (let i = 0; i < p.length; i++) x += p[i]! / (zm + i + 1);
  const t = zm + p.length - 0.5;
  return Math.sqrt(2 * Math.PI) * Math.pow(t, zm + 0.5) * Math.exp(-t) * x;
}

export class MsoeKernel {
  readonly nodes: Float64Array;
  readonly weights: Float64Array;
  readonly hurst: number;

  constructor(nodes: Float64Array, weights: Float64Array, hurst: number) {
    this.nodes = nodes;
    this.weights = weights;
    this.hurst = hurst;
  }

  static build(hurst: number, maturity: number, dtMin: number, rank: number): MsoeKernel {
    const h = Math.min(Math.max(hurst, 0.02), 0.48);
    const alpha = 0.5 - h;
    const m = Math.max(rank, 2);
    const rMin = Math.max(0.1 / Math.max(maturity, 1e-3), 1e-3);
    const rMax = Math.max(4.0 / Math.max(dtMin, 1e-4), rMin * 10);
    const ratio = Math.pow(rMax / rMin, 1 / (m - 1));
    const logRatio = Math.log(ratio);
    const invGamma = 1 / gammaApprox(alpha);

    const nodes = new Float64Array(m);
    const weights = new Float64Array(m);
    for (let k = 0; k < m; k++) {
      const xk = rMin * Math.pow(ratio, k);
      const trap = k === 0 || k === m - 1 ? 0.5 : 1.0;
      nodes[k] = xk;
      weights[k] = trap * Math.pow(xk, alpha) * logRatio * invGamma;
    }
    return new MsoeKernel(nodes, weights, h);
  }

  eval(t: number): number {
    let sum = 0;
    for (let k = 0; k < this.nodes.length; k++) {
      sum += this.weights[k]! * Math.exp(-this.nodes[k]! * t);
    }
    return sum;
  }
}

export interface MsoeMlmcConfig {
  s0: number;
  strike: number;
  xi0: number;
  hurst: number;
  eta: number;
  rho: number;
  maturity: number;
  baseSteps: number;
  refineFactor?: number;
  maxLevels: number;
  baseRank: number;
  targetRmse: number;
  seed?: number;
}

export interface MlmcLevelStat {
  level: number;
  steps: number;
  rank: number;
  paths: number;
  meanDiff: number;
  varDiff: number;
}

export interface MsoeMlmcResult {
  price: number;
  stdError: number;
  totalWork: number;
  levels: MlmcLevelStat[];
}

function simulateMsoePayoff(
  cfg: MsoeMlmcConfig,
  kernel: MsoeKernel,
  steps: number,
  dw1: Float64Array,
  dw2: Float64Array,
  factors: Float64Array,
  decays: Float64Array,
): number {
  const dt = cfg.maturity / steps;
  const rhoBar = Math.sqrt(Math.max(0, 1 - cfg.rho * cfg.rho));
  const m = kernel.nodes.length;
  factors.fill(0);
  const decPow = new Float64Array(m).fill(1);
  let varYT = 0;
  let logS = Math.log(cfg.s0);
  let vPrev = cfg.xi0;
  const halfEta2 = 0.5 * cfg.eta * cfg.eta;

  for (let i = 0; i < steps; i++) {
    const dWv = dw1[i]!;
    const dWs = cfg.rho * dw1[i]! + rhoBar * dw2[i]!;
    logS += -0.5 * vPrev * dt + Math.sqrt(vPrev) * dWs;

    let lag = 0;
    let yT = 0;
    for (let k = 0; k < m; k++) {
      lag += kernel.weights[k]! * decPow[k]!;
      decPow[k] = decPow[k]! * decays[k]!;
      factors[k] = decays[k]! * factors[k]! + dWv;
      yT += kernel.weights[k]! * factors[k]!;
    }
    varYT += lag * lag * dt;
    vPrev = Math.min(Math.max(cfg.xi0 * Math.exp(cfg.eta * yT - halfEta2 * varYT), 1e-8), 25.0);
  }
  return Math.max(Math.exp(logS) - cfg.strike, 0);
}

export function runMsoeMlmc(cfg: MsoeMlmcConfig, pilotPaths = 128): MsoeMlmcResult {
  const r = Math.max(cfg.refineFactor ?? 2, 2);
  const rng = new SeededRng(cfg.seed ?? 42);
  const L = cfg.maxLevels;
  const sumDiff = new Float64Array(L);
  const sumDiffSq = new Float64Array(L);
  const counts = new Int32Array(L);
  const stepsArr = new Int32Array(L);
  const ranksArr = new Int32Array(L);
  let totalWork = 0;

  for (let l = 0; l < L; l++) {
    const sf = cfg.baseSteps * Math.pow(r, l);
    const rf = Math.min(cfg.baseRank + l * 2, 24);
    stepsArr[l] = sf;
    ranksArr[l] = rf;
    const dtF = cfg.maturity / sf;
    const sqrtDtF = Math.sqrt(dtF);
    const kF = MsoeKernel.build(cfg.hurst, cfg.maturity, dtF, rf);
    const decF = Float64Array.from(kF.nodes, (x) => Math.exp(-x * dtF));
    const facF = new Float64Array(rf);
    const dw1F = new Float64Array(sf);
    const dw2F = new Float64Array(sf);

    const sc = l > 0 ? stepsArr[l - 1]! : 0;
    const rc = l > 0 ? ranksArr[l - 1]! : 0;
    const dtC = l > 0 ? cfg.maturity / sc : 0;
    const kC = l > 0 ? MsoeKernel.build(cfg.hurst, cfg.maturity, dtC, rc) : null;
    const decC = kC ? Float64Array.from(kC.nodes, (x) => Math.exp(-x * dtC)) : null;
    const facC = new Float64Array(rc);
    const dw1C = new Float64Array(sc);
    const dw2C = new Float64Array(sc);

    for (let p = 0; p < pilotPaths; p++) {
      for (let i = 0; i < sf; i++) {
        const [z1, z2] = rng.nextNormalPair();
        dw1F[i] = sqrtDtF * z1;
        dw2F[i] = sqrtDtF * z2;
      }
      const pf = simulateMsoePayoff(cfg, kF, sf, dw1F, dw2F, facF, decF);
      let diff = pf;
      if (l > 0 && kC && decC) {
        for (let j = 0; j < sc; j++) {
          let s1 = 0;
          let s2 = 0;
          for (let q = 0; q < r; q++) {
            s1 += dw1F[j * r + q]!;
            s2 += dw2F[j * r + q]!;
          }
          dw1C[j] = s1;
          dw2C[j] = s2;
        }
        diff = pf - simulateMsoePayoff(cfg, kC, sc, dw1C, dw2C, facC, decC);
      }
      sumDiff[l] += diff;
      sumDiffSq[l] += diff * diff;
      counts[l]++;
    }
    totalWork += pilotPaths * (sf * rf + sc * rc);
  }

  let price = 0;
  let totalVar = 0;
  const levels: MlmcLevelStat[] = [];
  for (let l = 0; l < L; l++) {
    const n = counts[l]!;
    const mean = sumDiff[l]! / n;
    const variance = Math.max(0, sumDiffSq[l]! / n - mean * mean);
    price += mean;
    totalVar += variance / n;
    levels.push({
      level: l,
      steps: stepsArr[l]!,
      rank: ranksArr[l]!,
      paths: n,
      meanDiff: mean,
      varDiff: variance,
    });
  }
  return { price, stdError: Math.sqrt(totalVar), totalWork, levels };
}

/**
 * Certified high-dimensional order-1 Wasserstein DRO portfolio optimizer
 * using warm-started Chambolle–Pock PDHG with primal–dual gap certificate.
 */

export interface WassersteinDroConfig {
  upperBound?: number;
  l2Reg?: number;
  fixedDelta?: number;
  adaptiveScale?: number;
  maxIters?: number;
  gapTol?: number;
}

export interface WassersteinDroResult {
  weights: Float64Array;
  deltaUsed: number;
  primalObj: number;
  dualObj: number;
  primalDualGap: number;
  iterations: number;
}

export function projectCappedSimplex(v: Float64Array, ub: number, out: Float64Array): void {
  const n = v.length;
  const cap = Math.max(ub, 1 / n);
  let lo = Infinity;
  let hi = -Infinity;
  for (let i = 0; i < n; i++) {
    if (v[i]! - cap < lo) lo = v[i]! - cap;
    if (v[i]! > hi) hi = v[i]!;
  }
  for (let iter = 0; iter < 80; iter++) {
    const mid = 0.5 * (lo + hi);
    let s = 0;
    for (let i = 0; i < n; i++) s += Math.min(Math.max(v[i]! - mid, 0), cap);
    if (s > 1) lo = mid;
    else hi = mid;
    if (Math.abs(hi - lo) < 1e-13) break;
  }
  const lam = 0.5 * (lo + hi);
  for (let i = 0; i < n; i++) out[i] = Math.min(Math.max(v[i]! - lam, 0), cap);
}

export function estimateAdaptiveDelta(
  returnsRowMajor: Float64Array,
  tLen: number,
  n: number,
  scale = 1.0,
): number {
  const total = tLen * n;
  let sum = 0;
  for (let i = 0; i < total; i++) sum += returnsRowMajor[i]!;
  const mean = sum / total;
  let v = 0;
  for (let i = 0; i < total; i++) {
    const d = returnsRowMajor[i]! - mean;
    v += d * d;
  }
  return Math.max(scale, 0) * Math.sqrt(v / total) / Math.sqrt(tLen);
}

export function wassersteinDroSolve(
  returnsRowMajor: Float64Array,
  tLen: number,
  n: number,
  cfg: WassersteinDroConfig = {},
  warmStart?: Float64Array,
): WassersteinDroResult {
  const gamma = Math.max(cfg.l2Reg ?? 0.5, 1e-8);
  const delta =
    cfg.fixedDelta ?? estimateAdaptiveDelta(returnsRowMajor, tLen, n, cfg.adaptiveScale ?? 1.0);
  const cap = Math.max(cfg.upperBound ?? 0.1, 1 / n);
  const maxIters = cfg.maxIters ?? 1500;
  const gapTol = cfg.gapTol ?? 1e-6;

  const c = new Float64Array(n);
  const invT = 1 / tLen;
  for (let t = 0; t < tLen; t++) {
    for (let j = 0; j < n; j++) c[j] -= returnsRowMajor[t * n + j]! * invT;
  }

  const w = new Float64Array(n).fill(1 / n);
  if (warmStart) projectCappedSimplex(warmStart, cap, w);
  const wBar = Float64Array.from(w);
  const wNext = new Float64Array(n);
  const y = new Float64Array(n);
  const cand = new Float64Array(n);
  const wDual = new Float64Array(n);

  const tau = 0.5 / Math.max(gamma, 1.0);
  const sigma = 0.9 / tau;
  const invDenom = 1 / (1 + tau * gamma);

  let primalObj = 0;
  let dualObj = -Infinity;
  let gap = Infinity;
  let iters = 0;

  for (let k = 0; k < maxIters; k++) {
    iters = k + 1;
    let yNormSq = 0;
    for (let j = 0; j < n; j++) {
      y[j] += sigma * wBar[j]!;
      yNormSq += y[j]! * y[j]!;
    }
    const yNorm = Math.sqrt(yNormSq);
    if (yNorm > delta && yNorm > 0) {
      const s = delta / yNorm;
      for (let j = 0; j < n; j++) y[j] *= s;
    }

    for (let j = 0; j < n; j++) cand[j] = (w[j]! - tau * (c[j]! + y[j]!)) * invDenom;
    projectCappedSimplex(cand, cap, wNext);

    for (let j = 0; j < n; j++) {
      wBar[j] = 2 * wNext[j]! - w[j]!;
      w[j] = wNext[j]!;
    }

    if ((k + 1) % 25 === 0 || k + 1 === maxIters) {
      let cw = 0;
      let wNormSq = 0;
      for (let j = 0; j < n; j++) {
        cw += c[j]! * w[j]!;
        wNormSq += w[j]! * w[j]!;
        cand[j] = -(c[j]! + y[j]!) / gamma;
      }
      primalObj = cw + delta * Math.sqrt(wNormSq) + 0.5 * gamma * wNormSq;
      projectCappedSimplex(cand, cap, wDual);
      let dVal = 0;
      for (let j = 0; j < n; j++) {
        dVal += (c[j]! + y[j]!) * wDual[j]! + 0.5 * gamma * wDual[j]! * wDual[j]!;
      }
      if (dVal > dualObj) dualObj = dVal;
      gap = Math.max(0, primalObj - dualObj);
      if (gap <= gapTol) break;
    }
  }

  return { weights: w, deltaUsed: delta, primalObj, dualObj, primalDualGap: gap, iterations: iters };
}

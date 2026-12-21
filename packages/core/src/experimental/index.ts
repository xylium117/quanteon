/**
 * Experimental Algorithms — TypeScript parity with Rust `quantcore::experimental`
 * and `qallocation::experimental`.
 *
 * Includes HBPI, SCLHR, GEM-CN, mSOE-MLMC, Sig-SDEs, Wasserstein DRO,
 * Chebyshev-Lobatto defect correction, and hybrid AAD–Vibrato Greeks.
 */

import {
  SeededRng,
  bsOperatorCoeffs,
  computeMeshRatio,
  interpGamma,
  interpLinear,
  projectSimplexDuchi,
  secondDerivNonuniform,
  thomasSolveInPlace,
  uniformGrid,
} from "../baselines";

export * from "./msoeMlmc";
export * from "./sigSde";
export * from "./wassersteinDro";
export * from "./chebTtPde";
export * from "./aadVibrato";

// ---------------------------------------------------------------------------
// 1. Hyperbolic-Barrier Positive Integrator (HBPI)
// ---------------------------------------------------------------------------

export interface HbpiParams {
  s0: number;
  v0: number;
  kappa: number;
  theta: number;
  xi: number;
  rate: number;
  rho: number;
  maturity: number;
  gamma?: number;
}

export interface HbpiResult {
  price: number;
  stdError: number;
  minVariance: number;
}

/** Overflow-safe, cancellation-free HBPI map given increment `dm`. */
export function hbpiFromDm(vN: number, dm: number, gamma: number, dt: number): number {
  const v = Math.max(vN, Number.MIN_VALUE);
  // Scale barrier by dt^2 (D35) to preserve strict positivity and eliminate the Jensen
  // variance floor under strong Feller violation.
  const gDt = gamma * dt * dt;
  const b = v + dm - gDt;
  const twoSqrtA = 2 * Math.sqrt(gDt * v);
  const d = Math.hypot(b, twoSqrtA);
  const vNext = b >= 0 ? 0.5 * (b + d) : (2 * gDt * v) / (d - b);
  return Math.max(vNext, Number.MIN_VALUE);
}

/** Single HBPI variance step (zero exp/log calls). */
export function hbpiVarianceStep(
  vN: number,
  kappa: number,
  theta: number,
  xi: number,
  gamma: number,
  dt: number,
  sqrtDt: number,
  z: number,
): number {
  const v = Math.max(vN, Number.MIN_VALUE);
  const dm = kappa * (theta - v) * dt + xi * Math.sqrt(v) * sqrtDt * z;
  return hbpiFromDm(v, dm, gamma, dt);
}

/** Deterministic seeded Heston European call MC using HBPI. */
export function hbpiHestonCallMc(
  params: HbpiParams,
  strike: number,
  steps: number,
  paths: number,
  seed: number | bigint = 42,
): HbpiResult {
  const gamma = params.gamma ?? Math.max(0.25 * params.xi * params.xi, 1e-12);
  const rng = new SeededRng(seed);
  const dt = params.maturity / steps;
  const sqrtDt = Math.sqrt(dt);
  const oneMinusRho2 = Math.sqrt(Math.max(0, 1 - params.rho * params.rho));
  const disc = Math.exp(-params.rate * params.maturity);
  const logS0 = Math.log(params.s0);

  let sum = 0;
  let sumSq = 0;
  let minV = params.v0;

  const gDt2 = gamma * dt * dt;
  for (let p = 0; p < paths; p++) {
    let logS = logS0;
    let vRaw = params.v0;
    let vPos = params.v0;
    for (let s = 0; s < steps; s++) {
      const [z1, z2] = rng.nextNormalPair();
      const zv = z1;
      const zs = params.rho * z1 + oneMinusRho2 * z2;

      // 1. F_{t_n}-adapted spot step using strictly positive `vPos` (no Stratonovich drift, D35).
      logS += (params.rate - 0.5 * vPos) * dt + Math.sqrt(vPos) * sqrtDt * zs;

      // 2. Latent signed variance update (Full-Truncation drift/diffusion avoids absorption
      //    upward bias under strong Feller violation).
      const vp = Math.max(vRaw, 0);
      const dm = params.kappa * (params.theta - vp) * dt + params.xi * Math.sqrt(vp) * sqrtDt * zv;
      vRaw += dm;

      // 3. Cancellation-free HBPI map projects `vRaw` smoothly to strictly positive `vPos > 0`.
      const vBase = Math.max(vp, Number.MIN_VALUE);
      const b = vRaw - gDt2;
      const twoSqrtA = 2 * Math.sqrt(gDt2 * vBase);
      const d = Math.hypot(b, twoSqrtA);
      vPos = Math.max(
        b >= 0 ? 0.5 * (b + d) : (2 * gDt2 * vBase) / (d - b),
        Number.MIN_VALUE,
      );
      if (vPos < minV) minV = vPos;
    }
    const payoff = disc * Math.max(Math.exp(logS) - strike, 0);
    sum += payoff;
    sumSq += payoff * payoff;
  }

  const mean = sum / paths;
  const variance = Math.max(0, sumSq / paths - mean * mean);
  return {
    price: mean,
    stdError: Math.sqrt(variance / paths),
    minVariance: minV,
  };
}

// ---------------------------------------------------------------------------
// 2. Skew-Convex Log-Hyperbolic Risk (SCLHR)
// ---------------------------------------------------------------------------

export interface SclhrConfig {
  alpha: number;
  beta: number;
  lambda: number;
  maxIters?: number;
  tol?: number;
}

export interface SclhrResult {
  weights: Float64Array;
  objective: number;
  iterations: number;
  restarts: number;
  lipschitzBound: number;
}

export function sclhrCurvatureBound(alpha: number, beta: number): number {
  const s = alpha + beta;
  return (s * s) / (4 * alpha * beta);
}

export function rhoSclhr(loss: number, alpha: number, beta: number): number {
  const aL = alpha * loss;
  const nbL = -beta * loss;
  const m = Math.max(aL, nbL);
  const u = Math.exp(aL - m);
  const v = Math.exp(nbL - m);
  return (m + Math.log(beta * u + alpha * v) - Math.log(alpha + beta)) / (alpha * beta);
}

export function rhoSclhrDeriv(loss: number, alpha: number, beta: number): number {
  const aL = alpha * loss;
  const nbL = -beta * loss;
  const m = Math.max(aL, nbL);
  const u = Math.exp(aL - m);
  const v = Math.exp(nbL - m);
  return (u - v) / (beta * u + alpha * v);
}

export function rhoSclhrSecondDeriv(loss: number, alpha: number, beta: number): number {
  const aL = alpha * loss;
  const nbL = -beta * loss;
  const m = Math.max(aL, nbL);
  const u = Math.exp(aL - m);
  const v = Math.exp(nbL - m);
  const p = (beta * u) / (beta * u + alpha * v);
  const s = alpha + beta;
  return ((s * s) / (alpha * beta)) * p * (1 - p);
}

function evalSclhrObjGrad(
  returnsRowMajor: Float64Array,
  tLen: number,
  n: number,
  mu: Float64Array,
  y: Float64Array,
  alpha: number,
  beta: number,
  lambda: number,
  gradOut: Float64Array,
): number {
  const invT = 1 / tLen;
  let riskSum = 0;
  gradOut.fill(0);

  for (let t = 0; t < tLen; t++) {
    const off = t * n;
    let portRet = 0;
    for (let j = 0; j < n; j++) portRet += returnsRowMajor[off + j] * y[j];
    const loss = -portRet;
    riskSum += rhoSclhr(loss, alpha, beta);
    const dRho = rhoSclhrDeriv(loss, alpha, beta) * invT;
    for (let j = 0; j < n; j++) gradOut[j] -= dRho * returnsRowMajor[off + j];
  }

  let retTerm = 0;
  for (let j = 0; j < n; j++) {
    retTerm += y[j] * mu[j];
    gradOut[j] -= lambda * mu[j];
  }
  return riskSum * invT - lambda * retTerm;
}

/** FISTA with O'Donoghue–Candès adaptive restart and exact Duchi simplex projection. */
export function sclhrOptimize(
  returnsRowMajor: Float64Array,
  tLen: number,
  n: number,
  mu: Float64Array,
  cfg: SclhrConfig,
  init?: Float64Array,
): SclhrResult {
  const { alpha, beta, lambda } = cfg;
  const maxIters = cfg.maxIters ?? 2000;
  const tol = cfg.tol ?? 1e-9;

  let sumNormSq = 0;
  for (let i = 0; i < returnsRowMajor.length; i++) {
    sumNormSq += returnsRowMajor[i] * returnsRowMajor[i];
  }
  const lipschitz = Math.max((sclhrCurvatureBound(alpha, beta) * sumNormSq) / tLen, 1e-12);
  const step = 1 / lipschitz;

  const w = new Float64Array(n);
  if (init) {
    projectSimplexDuchi(init, w);
  } else {
    w.fill(1 / n);
  }
  const y = Float64Array.from(w);
  const wNext = new Float64Array(n);
  const cand = new Float64Array(n);
  const grad = new Float64Array(n);

  let tMom = 1;
  let restarts = 0;
  let iters = 0;

  for (let k = 0; k < maxIters; k++) {
    iters = k + 1;
    evalSclhrObjGrad(returnsRowMajor, tLen, n, mu, y, alpha, beta, lambda, grad);
    for (let j = 0; j < n; j++) cand[j] = y[j] - step * grad[j];
    projectSimplexDuchi(cand, wNext);

    let maxDelta = 0;
    let restartDot = 0;
    for (let j = 0; j < n; j++) {
      const d = wNext[j] - w[j];
      const ad = Math.abs(d);
      if (ad > maxDelta) maxDelta = ad;
      restartDot += (y[j] - wNext[j]) * d;
    }

    if (restartDot > 0) {
      tMom = 1;
      restarts++;
      y.set(wNext);
    } else {
      const tNext = 0.5 * (1 + Math.sqrt(1 + 4 * tMom * tMom));
      const betaMom = (tMom - 1) / tNext;
      for (let j = 0; j < n; j++) y[j] = wNext[j] + betaMom * (wNext[j] - w[j]);
      tMom = tNext;
    }
    w.set(wNext);
    if (maxDelta < tol) break;
  }

  const objective = evalSclhrObjGrad(returnsRowMajor, tLen, n, mu, w, alpha, beta, lambda, grad);
  return { weights: w, objective, iterations: iters, restarts, lipschitzBound: lipschitz };
}

// ---------------------------------------------------------------------------
// 3. Gamma-Equidistributed Moving-Mesh Crank-Nicolson (GEM-CN)
// ---------------------------------------------------------------------------

export interface GemCnConfig {
  s0: number;
  strike: number;
  rate: number;
  vol: number;
  maturity: number;
  spaceSteps: number;
  timeSteps: number;
  sMax: number;
  eta?: number;
  smoothPasses?: number;
  relax?: number;
}

export interface GemCnResult {
  price: number;
  gamma: number;
  grid: Float64Array;
  values: Float64Array;
  meshRatio: number;
  minNodeGap: number;
}

function equidistributeMesh(
  sCurr: Float64Array,
  vCurr: Float64Array,
  eta: number,
  smoothPasses: number,
  relax: number,
  monitor: Float64Array,
  monitorTmp: Float64Array,
  sub: Float64Array,
  diag: Float64Array,
  sup: Float64Array,
  rhs: Float64Array,
  cPrime: Float64Array,
  dPrime: Float64Array,
  sNext: Float64Array,
): void {
  const n = sCurr.length - 1;
  monitor[0] = 1;
  monitor[n] = 1;
  for (let i = 1; i < n; i++) {
    const g = secondDerivNonuniform(sCurr, vCurr, i);
    const dg = sCurr[i] * sCurr[i] * g;
    monitor[i] = Math.sqrt(1 + eta * Math.min(dg * dg, 1e12));
  }

  for (let p = 0; p < smoothPasses; p++) {
    monitorTmp[0] = monitor[0];
    monitorTmp[n] = monitor[n];
    for (let i = 1; i < n; i++) {
      monitorTmp[i] = 0.25 * monitor[i - 1] + 0.5 * monitor[i] + 0.25 * monitor[i + 1];
    }
    monitor.set(monitorTmp);
  }

  sub[0] = 0;
  diag[0] = 1;
  sup[0] = 0;
  rhs[0] = sCurr[0];
  for (let i = 1; i < n; i++) {
    const mMinus = 0.5 * (monitor[i - 1] + monitor[i]);
    const mPlus = 0.5 * (monitor[i] + monitor[i + 1]);
    sub[i] = -mMinus;
    diag[i] = mMinus + mPlus;
    sup[i] = -mPlus;
    rhs[i] = 0;
  }
  sub[n] = 0;
  diag[n] = 1;
  sup[n] = 0;
  rhs[n] = sCurr[n];

  thomasSolveInPlace(sub, diag, sup, rhs, cPrime, dPrime, sNext);
  const omega = Math.min(Math.max(relax, 0.05), 1.0);
  if (omega < 1) {
    for (let i = 1; i < n; i++) {
      sNext[i] = (1 - omega) * sCurr[i] + omega * sNext[i];
    }
  }
}

/** Fritsch–Carlson monotone cubic Hermite (PCHIP) interpolation onto `xNew` (D36). */
function interpPchip(
  x: Float64Array,
  y: Float64Array,
  xNew: Float64Array,
  out: Float64Array,
): void {
  const n = x.length;
  const h = new Float64Array(n - 1);
  const d = new Float64Array(n - 1);
  for (let i = 0; i < n - 1; i++) {
    h[i] = x[i + 1] - x[i];
    d[i] = (y[i + 1] - y[i]) / h[i];
  }
  const m = new Float64Array(n);
  if (n === 2) {
    m[0] = d[0];
    m[1] = d[0];
  } else {
    for (let i = 1; i < n - 1; i++) {
      if (d[i - 1] * d[i] > 0) {
        const w1 = 2 * h[i] + h[i - 1];
        const w2 = h[i] + 2 * h[i - 1];
        m[i] = (w1 + w2) / (w1 / d[i - 1] + w2 / d[i]);
      } else {
        m[i] = 0;
      }
    }
    const m0 = ((2 * h[0] + h[1]) * d[0] - h[0] * d[1]) / (h[0] + h[1]);
    m[0] = m0 * d[0] <= 0 ? 0 : Math.abs(m0) > 3 * Math.abs(d[0]) ? 3 * d[0] : m0;
    const mn =
      ((2 * h[n - 2] + h[n - 3]) * d[n - 2] - h[n - 2] * d[n - 3]) / (h[n - 2] + h[n - 3]);
    m[n - 1] =
      mn * d[n - 2] <= 0 ? 0 : Math.abs(mn) > 3 * Math.abs(d[n - 2]) ? 3 * d[n - 2] : mn;
  }

  let idx = 0;
  for (let k = 0; k < xNew.length; k++) {
    const xq = xNew[k];
    if (xq <= x[0]) {
      out[k] = y[0];
      continue;
    }
    if (xq >= x[n - 1]) {
      out[k] = y[n - 1];
      continue;
    }
    while (idx + 1 < n - 1 && x[idx + 1] < xq) idx++;
    const hi = h[idx];
    const t = (xq - x[idx]) / hi;
    const t2 = t * t;
    const t3 = t2 * t;
    out[k] =
      (2 * t3 - 3 * t2 + 1) * y[idx] +
      (t3 - 2 * t2 + t) * hi * m[idx] +
      (-2 * t3 + 3 * t2) * y[idx + 1] +
      (t3 - t2) * hi * m[idx + 1];
  }
}

/** American put priced via GEM-CN with monotone cubic (PCHIP) grid remapping (D36). */
export function gemCnAmericanPut(cfg: GemCnConfig): GemCnResult {
  const n = cfg.spaceSteps;
  const m = cfg.timeSteps;
  const dt = cfg.maturity / m;
  const eta = cfg.eta ?? 1e-4;
  const smoothPasses = cfg.smoothPasses ?? 2;
  const relax = cfg.relax ?? 0.2;

  let grid: Float64Array = uniformGrid(cfg.sMax, n);
  let gridNext: Float64Array = new Float64Array(grid);
  let v = new Float64Array(n + 1);
  for (let i = 0; i <= n; i++) v[i] = Math.max(cfg.strike - grid[i], 0);
  let vNext = new Float64Array(n + 1);

  const monitor = new Float64Array(n + 1).fill(1);
  const monitorTmp = new Float64Array(n + 1).fill(1);
  const sub = new Float64Array(n + 1);
  const diag = new Float64Array(n + 1);
  const sup = new Float64Array(n + 1);
  const rhs = new Float64Array(n + 1);
  const cPrime = new Float64Array(n + 1);
  const dPrime = new Float64Array(n + 1);
  const vRemap = new Float64Array(n + 1);
  let minNodeGap = Infinity;

  for (let step = 0; step < m; step++) {
    const theta = step < 2 ? 1.0 : 0.5;
    if (step >= 2 && eta > 0) {
      equidistributeMesh(
        grid,
        v,
        eta,
        smoothPasses,
        relax,
        monitor,
        monitorTmp,
        sub,
        diag,
        sup,
        rhs,
        cPrime,
        dPrime,
        gridNext,
      );
      interpPchip(grid, v, gridNext, vRemap);
    } else {
      gridNext.set(grid);
      vRemap.set(v);
    }

    for (let i = 1; i <= n; i++) {
      const gap = gridNext[i] - gridNext[i - 1];
      if (gap < minNodeGap) minNodeGap = gap;
    }

    sub[0] = 0;
    diag[0] = 1;
    sup[0] = 0;
    rhs[0] = cfg.strike;

    for (let i = 1; i < n; i++) {
      const hm = gridNext[i] - gridNext[i - 1];
      const hp = gridNext[i + 1] - gridNext[i];
      const [aNext, bNext, gNext] = bsOperatorCoeffs(gridNext[i], hm, hp, cfg.rate, cfg.vol, 0);

      sub[i] = -theta * dt * aNext;
      diag[i] = 1 - theta * dt * bNext;
      sup[i] = -theta * dt * gNext;

      if (theta < 1) {
        rhs[i] =
          vRemap[i] +
          (1 - theta) * dt * (aNext * vRemap[i - 1] + bNext * vRemap[i] + gNext * vRemap[i + 1]);
      } else {
        rhs[i] = vRemap[i];
      }
    }

    sub[n] = 0;
    diag[n] = 1;
    sup[n] = 0;
    rhs[n] = 0;
    thomasSolveInPlace(sub, diag, sup, rhs, cPrime, dPrime, vNext);

    for (let i = 0; i <= n; i++) {
      const intrinsic = Math.max(cfg.strike - gridNext[i], 0);
      if (vNext[i] < intrinsic) vNext[i] = intrinsic;
    }

    const tg = grid;
    grid = gridNext;
    gridNext = tg;
    const tv = v;
    v = vNext;
    vNext = tv;
  }

  return {
    price: interpLinear(grid, v, cfg.s0),
    gamma: interpGamma(grid, v, cfg.s0),
    grid,
    values: v,
    meshRatio: computeMeshRatio(grid),
    minNodeGap,
  };
}

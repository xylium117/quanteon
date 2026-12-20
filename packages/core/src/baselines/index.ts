/**
 * Reference baseline implementations for @quanteon/core.
 *
 * Classical textbook algorithms quarantined here for reproducible comparison
 * against `experimental/` algorithms.
 */

/** Deterministic Mulberry32/SplitMix64-style PRNG returning floats in (0, 1). */
export class SeededRng {
  private state: bigint;

  constructor(seed: number | bigint) {
    this.state = BigInt(seed) & 0xffffffffffffffffn;
  }

  nextUniform(): number {
    this.state = (this.state + 0x9e3779b97f4a7c15n) & 0xffffffffffffffffn;
    let z = this.state;
    z = ((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n) & 0xffffffffffffffffn;
    z = ((z ^ (z >> 27n)) * 0x94d049bb133111ebn) & 0xffffffffffffffffn;
    z = z ^ (z >> 31n);
    const bits = Number(z >> 11n);
    return (bits + 0.5) / 9007199254740992; // 2^53
  }

  nextNormalPair(): [number, number] {
    const u1 = this.nextUniform();
    const u2 = this.nextUniform();
    const r = Math.sqrt(-2 * Math.log(u1));
    const theta = 2 * Math.PI * u2;
    return [r * Math.cos(theta), r * Math.sin(theta)];
  }
}

/** O(N) Thomas algorithm (TDMA) in-place solver for tridiagonal linear systems. */
export function thomasSolveInPlace(
  sub: Float64Array,
  diag: Float64Array,
  sup: Float64Array,
  rhs: Float64Array,
  cPrime: Float64Array,
  dPrime: Float64Array,
  out: Float64Array,
): void {
  const n = diag.length;
  if (n === 0) return;

  let pivot = diag[0];
  if (!Number.isFinite(pivot) || Math.abs(pivot) < 1e-30) {
    throw new Error("thomasSolveInPlace: zero or non-finite initial pivot");
  }
  cPrime[0] = sup[0] / pivot;
  dPrime[0] = rhs[0] / pivot;

  for (let i = 1; i < n; i++) {
    pivot = diag[i] - sub[i] * cPrime[i - 1];
    if (!Number.isFinite(pivot) || Math.abs(pivot) < 1e-30) {
      throw new Error("thomasSolveInPlace: zero or non-finite pivot");
    }
    const inv = 1 / pivot;
    cPrime[i] = i + 1 < n ? sup[i] * inv : 0;
    dPrime[i] = (rhs[i] - sub[i] * dPrime[i - 1]) * inv;
  }

  out[n - 1] = dPrime[n - 1];
  for (let i = n - 2; i >= 0; i--) {
    out[i] = dPrime[i] - cPrime[i] * out[i + 1];
  }
}

/** Exact O(n log n) Duchi et al. (2008) Euclidean projection onto the probability simplex. */
export function projectSimplexDuchi(v: Float64Array, out: Float64Array): void {
  const n = v.length;
  if (n === 0) return;
  const u = Float64Array.from(v);
  u.sort((a, b) => b - a);

  let cssv = 0;
  let rho = 0;
  for (let j = 0; j < n; j++) {
    cssv += u[j];
    const t = (cssv - 1) / (j + 1);
    if (u[j] > t) {
      rho = j;
    }
  }
  let sumTop = 0;
  for (let j = 0; j <= rho; j++) {
    sumTop += u[j];
  }
  const theta = (sumTop - 1) / (rho + 1);
  for (let i = 0; i < n; i++) {
    const val = v[i] - theta;
    out[i] = val > 0 ? val : 0;
  }
}

export interface HestonFtParams {
  s0: number;
  v0: number;
  kappa: number;
  theta: number;
  xi: number;
  rate: number;
  rho: number;
  maturity: number;
}

export interface HestonFtResult {
  price: number;
  stdError: number;
  truncationRate: number;
}

/** Lord–Koekkoek–Van Dijk (2010) Full-Truncation Euler Monte Carlo baseline. */
export function hestonFullTruncationCallMc(
  params: HestonFtParams,
  strike: number,
  steps: number,
  paths: number,
  seed: number | bigint = 42,
): HestonFtResult {
  const rng = new SeededRng(seed);
  const dt = params.maturity / steps;
  const sqrtDt = Math.sqrt(dt);
  const oneMinusRho2 = Math.sqrt(Math.max(0, 1 - params.rho * params.rho));
  const disc = Math.exp(-params.rate * params.maturity);
  const logS0 = Math.log(params.s0);

  let sum = 0;
  let sumSq = 0;
  let truncHits = 0;

  for (let p = 0; p < paths; p++) {
    let logS = logS0;
    let v = params.v0;
    for (let s = 0; s < steps; s++) {
      const [z1, z2] = rng.nextNormalPair();
      const zv = z1;
      const zs = params.rho * z1 + oneMinusRho2 * z2;

      const vPos = v > 0 ? v : 0;
      if (vPos <= 0) truncHits++;
      logS += (params.rate - 0.5 * vPos) * dt + Math.sqrt(vPos) * sqrtDt * zs;
      v = v + params.kappa * (params.theta - vPos) * dt + params.xi * Math.sqrt(vPos) * sqrtDt * zv;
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
    truncationRate: truncHits / (paths * steps),
  };
}

export interface CnConfig {
  s0: number;
  strike: number;
  rate: number;
  vol: number;
  maturity: number;
  spaceSteps: number;
  timeSteps: number;
  sMax: number;
  sinhDensity?: number;
}

export interface CnResult {
  price: number;
  gamma: number;
  grid: Float64Array;
  values: Float64Array;
  meshRatio: number;
}

export function uniformGrid(sMax: number, n: number): Float64Array {
  const g = new Float64Array(n + 1);
  for (let i = 0; i <= n; i++) g[i] = (sMax * i) / n;
  return g;
}

export function sinhGrid(sMax: number, center: number, density: number, n: number): Float64Array {
  const c = Math.max(density, 1e-3);
  const xiMin = Math.asinh(-center / c);
  const xiMax = Math.asinh((sMax - center) / c);
  const g = new Float64Array(n + 1);
  for (let i = 0; i <= n; i++) {
    const xi = xiMin + (i / n) * (xiMax - xiMin);
    g[i] = Math.min(Math.max(center + c * Math.sinh(xi), 0), sMax);
  }
  g[0] = 0;
  g[n] = sMax;
  return g;
}

export function computeMeshRatio(grid: Float64Array): number {
  let hMin = Infinity;
  let hMax = 0;
  for (let i = 1; i < grid.length; i++) {
    const h = grid[i] - grid[i - 1];
    if (h < hMin) hMin = h;
    if (h > hMax) hMax = h;
  }
  return hMin > 0 ? hMax / hMin : Infinity;
}

export function secondDerivNonuniform(grid: Float64Array, v: Float64Array, i: number): number {
  const hm = grid[i] - grid[i - 1];
  const hp = grid[i + 1] - grid[i];
  return (
    2 *
    (v[i + 1] / (hp * (hm + hp)) - v[i] / (hm * hp) + v[i - 1] / (hm * (hm + hp)))
  );
}

export function interpLinear(grid: Float64Array, values: Float64Array, s0: number): number {
  const n = grid.length;
  if (s0 <= grid[0]) return values[0];
  if (s0 >= grid[n - 1]) return values[n - 1];
  let lo = 0;
  let hi = n - 1;
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    if (grid[mid] <= s0) lo = mid;
    else hi = mid;
  }
  const w = (s0 - grid[lo]) / (grid[hi] - grid[lo]);
  return values[lo] * (1 - w) + values[hi] * w;
}

export function interpGamma(grid: Float64Array, values: Float64Array, s0: number): number {
  const n = grid.length;
  if (n < 3) return 0;
  let lo = 0;
  let hi = n - 1;
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    if (grid[mid] <= s0) lo = mid;
    else hi = mid;
  }
  const idx = Math.min(Math.max(hi, 2), n - 2);
  const gL = secondDerivNonuniform(grid, values, idx - 1);
  const gR = secondDerivNonuniform(grid, values, idx);
  const w = Math.min(Math.max((s0 - grid[idx - 1]) / (grid[idx] - grid[idx - 1]), 0), 1);
  return gL * (1 - w) + gR * w;
}

export function bsOperatorCoeffs(
  s: number,
  hm: number,
  hp: number,
  r: number,
  sigma: number,
  sDot: number,
): [number, number, number] {
  const diff = 0.5 * sigma * sigma * s * s;
  const sumH = hm + hp;
  let alpha = (2 * diff) / (hm * sumH);
  let beta = (-2 * diff) / (hm * hp) - r;
  let gamma = (2 * diff) / (hp * sumH);

  const drift = r * s + sDot;
  const peclet = (Math.abs(drift) * 0.5 * sumH) / Math.max(diff, 1e-18);
  if (peclet <= 1) {
    alpha += drift * (-hp / (hm * sumH));
    beta += drift * ((hp - hm) / (hm * hp));
    gamma += drift * (hm / (hp * sumH));
  } else if (drift >= 0) {
    beta -= drift / hp;
    gamma += drift / hp;
  } else {
    alpha -= drift / hm;
    beta += drift / hm;
  }
  return [alpha, beta, gamma];
}

function solveCnAmericanPut(cfg: CnConfig, grid: Float64Array): CnResult {
  const n = cfg.spaceSteps;
  const m = cfg.timeSteps;
  const dt = cfg.maturity / m;
  let v = new Float64Array(n + 1);
  for (let i = 0; i <= n; i++) v[i] = Math.max(cfg.strike - grid[i], 0);
  let vNext = new Float64Array(n + 1);
  const mid = new Float64Array(n + 1);

  const sub = new Float64Array(n + 1);
  const diag = new Float64Array(n + 1);
  const sup = new Float64Array(n + 1);
  const rhs = new Float64Array(n + 1);
  const cPrime = new Float64Array(n + 1);
  const dPrime = new Float64Array(n + 1);

  const takeStep = (dtStep: number, theta: number, curr: Float64Array, out: Float64Array) => {
    sub[0] = 0;
    diag[0] = 1;
    sup[0] = 0;
    rhs[0] = cfg.strike;
    for (let i = 1; i < n; i++) {
      const hm = grid[i] - grid[i - 1];
      const hp = grid[i + 1] - grid[i];
      const [a, b, g] = bsOperatorCoeffs(grid[i], hm, hp, cfg.rate, cfg.vol, 0);
      sub[i] = -theta * dtStep * a;
      diag[i] = 1 - theta * dtStep * b;
      sup[i] = -theta * dtStep * g;
      const expL = a * curr[i - 1] + b * curr[i] + g * curr[i + 1];
      rhs[i] = curr[i] + (1 - theta) * dtStep * expL;
    }
    sub[n] = 0;
    diag[n] = 1;
    sup[n] = 0;
    rhs[n] = 0;
    thomasSolveInPlace(sub, diag, sup, rhs, cPrime, dPrime, out);
    for (let i = 0; i <= n; i++) {
      const intrinsic = Math.max(cfg.strike - grid[i], 0);
      if (out[i] < intrinsic) out[i] = intrinsic;
    }
  };

  for (let step = 0; step < m; step++) {
    if (step < 2) {
      takeStep(0.5 * dt, 1.0, v, mid);
      takeStep(0.5 * dt, 1.0, mid, vNext);
    } else {
      takeStep(dt, 0.5, v, vNext);
    }
    const tmp = v;
    v = vNext;
    vNext = tmp;
  }

  return {
    price: interpLinear(grid, v, cfg.s0),
    gamma: interpGamma(grid, v, cfg.s0),
    grid,
    values: v,
    meshRatio: computeMeshRatio(grid),
  };
}

export function cnAmericanPutUniform(cfg: CnConfig): CnResult {
  return solveCnAmericanPut(cfg, uniformGrid(cfg.sMax, cfg.spaceSteps));
}

export function cnAmericanPutSinh(cfg: CnConfig): CnResult {
  return solveCnAmericanPut(cfg, sinhGrid(cfg.sMax, cfg.strike, cfg.sinhDensity ?? 25, cfg.spaceSteps));
}

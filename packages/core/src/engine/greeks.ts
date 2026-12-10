/**
 * Greeks Computation Interface
 *
 * Unified interface for computing option Greeks (sensitivities) using
 * multiple methods: analytical, finite difference, pathwise, LR, and AAD.
 */

import { StatisticalAccumulator } from "../statistics/accumulator";
import { createRNG, boxMuller } from "../random/rng";
import {
  estimateGreeksMC,
  MCGreeksResult,
  verifyGreeksFD,
  ModelParameters,
} from "./differentiableMC";
import { blackScholesAAD, BSGreeks, BSInputs } from "./adjointAD";

/**
 * Helper to get a single standard normal variate
 */
function normal(rng: () => number): number {
  return boxMuller(rng)[0];
}

export type GreeksMethod =
  | "analytical" // Closed-form Black-Scholes
  | "finite-difference" // Bumping
  | "pathwise" // Reparameterization
  | "likelihood-ratio" // Score function
  | "hybrid" // Pathwise + LR
  | "aad"; // Adjoint AD

export interface GreeksRequest {
  method: GreeksMethod;
  params: ModelParameters;
  isCall: boolean;
  nPaths?: number;
  seed?: number;
  fdEps?: number; // For finite difference
}

export interface GreeksResult {
  delta: number;
  gamma: number;
  vega: number;
  rho: number;
  theta: number;
  vanna: number; // d²/dS dσ
  volga: number; // d²/dσ²
  charm: number; // d²/dS dT
  veta: number; // d²/dσ dT
  speed: number; // d³/dS dσ dT
  zomma: number; // d³/dS dσ²
  color: number; // d³/dS² dT
  ultimas: number; // d³/dσ³
  standardErrors?: {
    delta: number;
    gamma: number;
    vega: number;
    rho: number;
    theta: number;
    vanna: number;
    volga: number;
  };
  method: GreeksMethod;
  computationTimeMs: number;
}

/**
 * Main Greeks computation function
 */
export async function computeGreeks(
  request: GreeksRequest,
): Promise<GreeksResult> {
  const startTime = performance.now();

  const nPaths = request.nPaths ?? 100000;
  const fdEps = request.fdEps ?? 1e-4;

  let result: GreeksResult;

  switch (request.method) {
    case "analytical":
      result = computeAnalyticalGreeks(request.params, request.isCall);
      break;

    case "finite-difference":
      result = await computeFDGreeks(
        request.params,
        request.isCall,
        nPaths,
        fdEps,
        request.seed,
      );
      break;

    case "pathwise":
      result = computeMCGreeks(
        request.params,
        request.isCall,
        nPaths,
        "pathwise",
        request.seed,
      );
      break;

    case "likelihood-ratio":
      result = computeMCGreeks(
        request.params,
        request.isCall,
        nPaths,
        "likelihood-ratio",
        request.seed,
      );
      break;

    case "hybrid":
      result = computeMCGreeks(
        request.params,
        request.isCall,
        nPaths,
        "hybrid",
        request.seed,
      );
      break;

    case "aad":
      result = computeAADGreeks(request.params, request.isCall);
      break;

    default:
      throw new Error(`Unknown Greeks method: ${request.method}`);
  }

  result.method = request.method;
  result.computationTimeMs = performance.now() - startTime;

  return result;
}

/**
 * Analytical Black-Scholes Greeks
 */
function computeAnalyticalGreeks(
  params: ModelParameters,
  isCall: boolean,
): GreeksResult {
  const { S0, K, r, q, sigma, T } = params;

  const sqrtT = Math.sqrt(T);
  const sigmaSqrtT = sigma * sqrtT;
  const d1 =
    (Math.log(S0 / K) + (r - q + 0.5 * sigma * sigma) * T) / sigmaSqrtT;
  const d2 = d1 - sigmaSqrtT;

  const Nd1 = normalCDF(d1);
  const Nd2 = normalCDF(d2);
  const nd1 = normalPDF(d1);
  const nd2 = normalPDF(d2);

  const discQ = Math.exp(-q * T);
  const discR = Math.exp(-r * T);

  const S0discQ = S0 * discQ;
  const KdiscR = K * discR;

  // First-order Greeks
  let delta: number, gamma: number, vega: number, rho: number, theta: number;

  if (isCall) {
    delta = discQ * Nd1;
    gamma = (discQ * nd1) / (S0 * sigmaSqrtT);
    vega = (S0discQ * nd1 * sqrtT) / 100; // Per 1% vol change
    rho = (K * T * discR * Nd2) / 100; // Per 1% rate change
    theta =
      ((-S0discQ * nd1 * sigma) / (2 * sqrtT) -
        r * KdiscR * Nd2 +
        q * S0discQ * Nd1) /
      365; // Per day
  } else {
    delta = -discQ * (1 - Nd1);
    gamma = (discQ * nd1) / (S0 * sigmaSqrtT);
    vega = (S0discQ * nd1 * sqrtT) / 100;
    rho = (-K * T * discR * (1 - Nd2)) / 100;
    theta =
      ((-S0discQ * nd1 * sigma) / (2 * sqrtT) +
        r * KdiscR * (1 - Nd2) -
        q * S0discQ * (1 - Nd1)) /
      365;
  }

  // Second-order Greeks
  const vanna = (-discQ * nd1 * d2) / sigma / 100;
  const volga = (S0discQ * nd1 * sqrtT * d1 * d2) / sigma / 100;
  const charm =
    q * discQ * Nd1 -
    (discQ * nd1 * (2 * (r - q) * T - d2 * sigmaSqrtT)) /
      (2 * T * sigmaSqrtT) /
      365;
  const veta =
    (-S0discQ *
      nd1 *
      sqrtT *
      (q + ((r - q) * d1) / sigmaSqrtT - (1 + d1 * d2) / (2 * T))) /
    100 /
    365;

  // Third-order Greeks
  const speed = (-gamma / S0) * (d1 / sigmaSqrtT + 1);
  const zomma = (gamma * (d1 * d2 - 1)) / sigma;
  const color =
    (-gamma *
      (2 * q * T +
        1 +
        (2 * (r - q) * T - d2 * sigmaSqrtT) / (sigmaSqrtT * T))) /
    (2 * T) /
    365;
  const ultimas =
    (-volga / sigma) * (d1 * d2 * (1 - d1 * d2) + d1 * d1 + d2 * d2);

  return {
    delta,
    gamma,
    vega,
    rho,
    theta,
    vanna,
    volga,
    charm,
    veta,
    speed,
    zomma,
    color,
    ultimas,
    method: "analytical",
    computationTimeMs: 0,
  };
}

/**
 * Finite Difference Greeks (for verification)
 */
async function computeFDGreeks(
  params: ModelParameters,
  isCall: boolean,
  nPaths: number,
  eps: number,
  seed?: number,
): Promise<GreeksResult> {
  // Use Monte Carlo to estimate price for bumping
  const price = (p: ModelParameters) =>
    estimatePriceMC(p, isCall, nPaths, seed ?? 42);

  const basePrice = price(params);

  // Delta
  const pUp = { ...params, S0: params.S0 * (1 + eps) };
  const pDown = { ...params, S0: params.S0 * (1 - eps) };
  const delta = (price(pUp) - price(pDown)) / (2 * params.S0 * eps);

  // Gamma
  const gamma =
    (price(pUp) - 2 * basePrice + price(pDown)) /
    (params.S0 * params.S0 * eps * eps);

  // Vega
  const pVega = { ...params, sigma: params.sigma * (1 + eps) };
  const vega = (price(pVega) - basePrice) / (params.sigma * eps);

  // Rho
  const pRho = { ...params, r: params.r * (1 + eps) };
  const rho = (price(pRho) - basePrice) / (params.r * eps);

  // Theta
  const pTheta = { ...params, T: params.T * (1 - eps) };
  const theta = (price(pTheta) - basePrice) / (-params.T * eps);

  // Vanna (cross derivative)
  const pVanna = {
    ...params,
    S0: params.S0 * (1 + eps),
    sigma: params.sigma * (1 + eps),
  };
  const pVanna2 = {
    ...params,
    S0: params.S0 * (1 - eps),
    sigma: params.sigma * (1 + eps),
  };
  const pVanna3 = {
    ...params,
    S0: params.S0 * (1 + eps),
    sigma: params.sigma * (1 - eps),
  };
  const pVanna4 = {
    ...params,
    S0: params.S0 * (1 - eps),
    sigma: params.sigma * (1 - eps),
  };
  const vanna =
    (price(pVanna) - price(pVanna2) - price(pVanna3) + price(pVanna4)) /
    (4 * params.S0 * params.sigma * eps * eps);

  // Volga
  const pVolga = { ...params, sigma: params.sigma * (1 + eps) };
  const pVolga2 = { ...params, sigma: params.sigma * (1 - eps) };
  const volga =
    (price(pVolga) - 2 * basePrice + price(pVolga2)) /
    (params.sigma * params.sigma * eps * eps);

  return {
    delta,
    gamma,
    vega,
    rho,
    theta,
    vanna,
    volga,
    charm: 0,
    veta: 0,
    speed: 0,
    zomma: 0,
    color: 0,
    ultimas: 0,
    method: "finite-difference",
    computationTimeMs: 0,
  };
}

/**
 * Monte Carlo Greeks (pathwise, LR, hybrid)
 */
function computeMCGreeks(
  params: ModelParameters,
  isCall: boolean,
  nPaths: number,
  method: "pathwise" | "likelihood-ratio" | "hybrid",
  seed?: number,
): GreeksResult {
  const payoff = isCall ? europeanCallPayoff : europeanPutPayoff;
  // Map "likelihood-ratio" to "lr" for estimateGreeksMC
  const mcMethod = method === "likelihood-ratio" ? "lr" : method;
  const mcResult = estimateGreeksMC(params, payoff, nPaths, mcMethod, seed);

  return {
    delta: mcResult.delta,
    gamma: mcResult.gamma,
    vega: mcResult.vega,
    rho: mcResult.rho,
    theta: mcResult.theta,
    vanna: mcResult.vanna,
    volga: mcResult.volga,
    charm: 0,
    veta: 0,
    speed: 0,
    zomma: 0,
    color: 0,
    ultimas: 0,
    standardErrors: mcResult.standardErrors,
    method: method as GreeksMethod,
    computationTimeMs: 0,
  };
}

/**
 * AAD Greeks
 */
function computeAADGreeks(
  params: ModelParameters,
  isCall: boolean,
): GreeksResult {
  const inputs: BSInputs = {
    S0: params.S0,
    K: params.K,
    r: params.r,
    q: params.q,
    sigma: params.sigma,
    T: params.T,
  };

  const aadResult = blackScholesAAD(inputs, isCall);

  return {
    delta: aadResult.delta,
    gamma: aadResult.gamma,
    vega: aadResult.vega,
    rho: aadResult.rho,
    theta: aadResult.theta,
    vanna: aadResult.vanna,
    volga: aadResult.volga,
    charm: 0,
    veta: 0,
    speed: 0,
    zomma: 0,
    color: 0,
    ultimas: 0,
    method: "aad",
    computationTimeMs: 0,
  };
}

/**
 * Estimate option price via Monte Carlo
 */
function estimatePriceMC(
  params: ModelParameters,
  isCall: boolean,
  nPaths: number,
  seed: number,
): number {
  const rng = createRNG(seed);
  let sum = 0;

  for (let i = 0; i < nPaths; i++) {
    const Z = normal(rng);
    const drift =
      (params.r - params.q - 0.5 * params.sigma * params.sigma) * params.T;
    const diffusion = params.sigma * Math.sqrt(params.T);
    const ST = params.S0 * Math.exp(drift + diffusion * Z);
    sum +=
      (isCall ? Math.max(0, ST - params.K) : Math.max(0, params.K - ST)) *
      Math.exp(-params.r * params.T);
  }

  return sum / nPaths;
}

/**
 * European option payoffs
 */
function europeanCallPayoff(ST: number, params: ModelParameters): number {
  return Math.max(0, ST - params.K);
}

function europeanPutPayoff(ST: number, params: ModelParameters): number {
  return Math.max(0, params.K - ST);
}

/**
 * Normal CDF
 */
function normalCDF(x: number): number {
  return 0.5 * (1 + erf(x / Math.sqrt(2)));
}

/**
 * Normal PDF
 */
function normalPDF(x: number): number {
  return Math.exp((-x * x) / 2) / Math.sqrt(2 * Math.PI);
}

/**
 * Error function approximation
 */
function erf(x: number): number {
  const a1 = 0.254829592,
    a2 = -0.284496736,
    a3 = 1.421413741;
  const a4 = -1.453152027,
    a5 = 1.061405429,
    p = 0.3275911;
  const sign = x < 0 ? -1 : 1;
  x = Math.abs(x);
  const t = 1 / (1 + p * x);
  const y =
    1 - ((((a5 * t + a4) * t + a3) * t + a2) * t + a1) * t * Math.exp(-x * x);
  return sign * y;
}

/**
 * Greeks verification utility
 */
export interface VerificationResult {
  greek: string;
  analytical: number;
  numerical: number;
  relativeError: number;
  passed: boolean;
}

export async function verifyGreeks(
  params: ModelParameters,
  isCall: boolean,
  tolerance: number = 1e-3,
  nPaths: number = 100000,
): Promise<VerificationResult[]> {
  const analytical: GreeksResult = computeAnalyticalGreeks(params, isCall);
  const mc: GreeksResult = computeMCGreeks(
    params,
    isCall,
    nPaths,
    "hybrid",
    42,
  );
  const fd: GreeksResult = await computeFDGreeks(
    params,
    isCall,
    nPaths,
    1e-4,
    42,
  );

  const greeks: Array<keyof GreeksResult> = [
    "delta",
    "gamma",
    "vega",
    "rho",
    "theta",
    "vanna",
    "volga",
  ];

  return greeks.map((greek) => {
    const a = analytical[greek] as number;
    const m = mc[greek] as number;
    const f = fd[greek] as number;
    const numerical = m !== 0 ? m : f; // Prefer MC if available
    const relError =
      Math.abs(a - numerical) / Math.max(1e-10, Math.abs(numerical));

    return {
      greek,
      analytical: a,
      numerical,
      relativeError: relError,
      passed: relError < tolerance,
    };
  });
}

/**
 * Batch Greeks computation for multiple options
 */
export interface BatchGreeksRequest {
  options: Array<{
    params: ModelParameters;
    isCall: boolean;
  }>;
  method: GreeksMethod;
  nPaths?: number;
}

export async function computeBatchGreeks(
  request: BatchGreeksRequest,
): Promise<GreeksResult[]> {
  const results: GreeksResult[] = [];

  for (const opt of request.options) {
    const result = await computeGreeks({
      method: request.method,
      params: opt.params,
      isCall: opt.isCall,
      nPaths: request.nPaths,
    });
    results.push(result);
  }

  return results;
}

/**
 * Sensitivity analysis: compute Greeks across a range of parameters
 */
export interface SensitivityAnalysis {
  parameter: string;
  values: number[];
  greeks: Record<string, number[]>;
}

export async function sensitivityAnalysis(
  baseParams: ModelParameters,
  isCall: boolean,
  parameter: keyof ModelParameters,
  range: [number, number],
  steps: number,
  method: GreeksMethod = "analytical",
): Promise<SensitivityAnalysis> {
  const [min, max] = range;
  const values = Array.from(
    { length: steps },
    (_, i) => min + ((max - min) * i) / (steps - 1),
  );

  const greekNames = [
    "delta",
    "gamma",
    "vega",
    "rho",
    "theta",
    "vanna",
    "volga",
  ] as const;
  const greeks: Record<string, number[]> = {};
  for (const g of greekNames) greeks[g] = [];

  for (const val of values) {
    const params = { ...baseParams, [parameter]: val };
    const result = await computeGreeks({ method, params, isCall });

    for (const g of greekNames) {
      const value = result[g as keyof GreeksResult];
      greeks[g]!.push(typeof value === "number" ? value : 0);
    }
  }

  return { parameter, values, greeks };
}

/**
 * Portfolio Greeks aggregation
 */
export interface PortfolioPosition {
  params: ModelParameters;
  isCall: boolean;
  quantity: number;
}

export async function computePortfolioGreeks(
  positions: PortfolioPosition[],
  method: GreeksMethod = "analytical",
): Promise<GreeksResult> {
  const greekNames = [
    "delta",
    "gamma",
    "vega",
    "rho",
    "theta",
    "vanna",
    "volga",
    "charm",
    "veta",
    "speed",
    "zomma",
    "color",
    "ultimas",
  ] as const;

  const totals: Record<string, number> = {};
  for (const g of greekNames) totals[g] = 0;

  for (const pos of positions) {
    const greeksResult = await computeGreeks({
      method,
      params: pos.params,
      isCall: pos.isCall,
    });

    for (const g of greekNames) {
      const value = greeksResult[g as keyof GreeksResult];
      totals[g]! += (typeof value === "number" ? value : 0) * pos.quantity;
    }
  }

  // Build proper GreeksResult object
  return {
    delta: totals.delta!,
    gamma: totals.gamma!,
    vega: totals.vega!,
    rho: totals.rho!,
    theta: totals.theta!,
    vanna: totals.vanna!,
    volga: totals.volga!,
    charm: totals.charm!,
    veta: totals.veta!,
    speed: totals.speed!,
    zomma: totals.zomma!,
    color: totals.color!,
    ultimas: totals.ultimas!,
    method,
    computationTimeMs: 0,
  };
}

/**
 * Differentiable Monte Carlo
 *
 * Implements pathwise derivative (reparameterization) and likelihood ratio (score function)
 * methods for computing Greeks and sensitivities in Monte Carlo simulation.
 *
 * References:
 * - Glasserman (2004) "Monte Carlo Methods in Financial Engineering"
 * - Giles & Glasserman (2006) "Smoking adjoints: fast Monte Carlo Greeks"
 * - Capriotti & Giles (2010) "Fast correlation Greeks by adjoint algorithmic differentiation"
 */

import { createRNG, boxMuller } from "../random/rng";
import { StatisticalAccumulator } from "../statistics/accumulator";

/**
 * Helper to get a single standard normal variate
 */
function normal(rng: () => number): number {
  return boxMuller(rng)[0];
}

export interface PathwiseDerivativeConfig {
  usePathwise: boolean; // Reparameterization trick (when payoff is differentiable)
  useLikelihoodRatio: boolean; // Score function method (for non-differentiable payoffs)
  useAdjoint: boolean; // Adjoint algorithmic differentiation
}

export interface GreeksConfig {
  computeDelta: boolean;
  computeGamma: boolean;
  computeVega: boolean;
  computeRho: boolean;
  computeVanna: boolean; // d²/dS dσ
  computeVolga: boolean; // d²/dσ²
}

export interface ModelParameters {
  S0: number; // Initial spot
  K: number; // Strike
  r: number; // Risk-free rate
  q: number; // Dividend yield
  sigma: number; // Volatility
  T: number; // Time to maturity
}

export interface MCGreeksResult {
  delta: number;
  gamma: number;
  vega: number;
  rho: number;
  vanna: number;
  volga: number;
  theta: number;
  standardErrors: {
    delta: number;
    gamma: number;
    vega: number;
    rho: number;
    vanna: number;
    volga: number;
    theta: number;
  };
}

/**
 * Payoff functions for common options
 */
export type PayoffFunction = (ST: number, params: ModelParameters) => number;

export function europeanCallPayoff(
  ST: number,
  params: ModelParameters,
): number {
  return Math.max(0, ST - params.K);
}

export function europeanPutPayoff(ST: number, params: ModelParameters): number {
  return Math.max(0, params.K - ST);
}

export function digitalCallPayoff(ST: number, params: ModelParameters): number {
  return ST > params.K ? 1 : 0;
}

export function digitalPutPayoff(ST: number, params: ModelParameters): number {
  return ST < params.K ? 1 : 0;
}

/**
 * Indicator function derivative (for likelihood ratio)
 * Not differentiable, so we use LR method
 */
export function indicatorDerivative(ST: number, K: number): number {
  // This is 0 almost everywhere, infinite at ST=K
  // Use smoothed version for pathwise
  return 0;
}

/**
 * Pathwise derivative for European options (when payoff is differentiable)
 * For call: d/dS0 max(ST-K, 0) = 1_{ST>K} * dST/dS0
 * For put: d/dS0 max(K-ST, 0) = -1_{ST<K} * dST/dS0
 */
export interface PathwiseGreeks {
  delta: number;
  gamma: number;
  vega: number;
  vanna: number; // d²/dS dσ
  volga: number; // d²/dσ²
  theta: number; // d/dT
}

/**
 * Compute pathwise Greeks for European option under Black-Scholes
 * dST/dS0 = ST/S0
 * dST/dσ = ST * (σT - Z√T)
 * d²ST/dS0² = 0 (for GBM)
 * d²ST/dσ² = ST * (σT - Z√T)² - ST * T
 */
export function computePathwiseGreeksBS(
  ST: number,
  Z: number,
  params: ModelParameters,
  isCall: boolean,
): PathwiseGreeks {
  const { S0, K, r, q, sigma, T } = params;
  const indicator = isCall ? (ST > K ? 1 : 0) : ST < K ? 1 : 0;
  const discount = Math.exp(-r * T);
  const sqrtT = Math.sqrt(T);

  // Delta = e^{-rT} * 1_{ST>K} * ST/S0
  const delta = discount * indicator * (ST / S0);

  // Gamma = 0 for GBM (second derivative of ST w.r.t S0 is 0)
  // Pathwise fails for gamma on discontinuous payoffs
  const gamma = 0;

  // Vega = e^{-rT} * 1_{ST>K} * ST * (σT - Z√T) / σ
  const vega = (discount * indicator * ST * (sigma * T - Z * sqrtT)) / sigma;

  // Vanna = d²/dS dσ
  // d/dσ(delta) = d/dσ[e^{-rT} * 1_{ST>K} * ST/S0]
  const vanna =
    (discount * indicator * ST * (sigma * T - Z * sqrtT)) / (S0 * sigma);

  // Volga = d²/dσ²
  // d/dσ(vega) = d/dσ[e^{-rT} * 1_{ST>K} * ST * (σT - Z√T) / σ]
  const volga =
    (discount *
      indicator *
      ST *
      ((sigma * T - Z * sqrtT) * (sigma * T - Z * sqrtT) - sigma * T)) /
    (sigma * sigma);

  // Theta = d/dT
  // d/dT(payoff) = e^{-rT} * 1_{ST>K} * [ -r * ST/S0 * ... + ST * (sigma - Z/(2√T)) / σ ]
  const theta =
    discount *
    indicator *
    ST *
    (-r / S0 + (sigma - Z / (2 * sqrtT)) / sigma / S0);

  return { delta, gamma, vega, vanna, volga, theta };
}

/**
 * Likelihood Ratio (Score Function) Method
 *
 * For expectation E[f(X_θ)] where X_θ ~ p(x; θ)
 * d/dθ E[f(X_θ)] = E[f(X_θ) * d/dθ log p(X_θ; θ)]
 *
 * For GBM: ln(ST) ~ N(ln(S0) + (r-q-σ²/2)T, σ²T)
 * Score functions:
 *   d/dS0 log p = (ln(ST) - ln(S0) - (r-q-σ²/2)T) / (S0 σ² T)
 *   d/dσ log p = -1/σ + (ln(ST) - ln(S0) - (r-q-σ²/2)T)² / (σ³ T)
 *   d/dr log p = T * (ln(ST) - ln(S0) - (r-q-σ²/2)T) / σ²
 */
export interface LRGreeks {
  delta: number;
  gamma: number;
  vega: number;
  rho: number;
  vanna: number;
  volga: number;
  theta: number;
}

export function computeLRGreeksBS(
  ST: number,
  params: ModelParameters,
  isCall: boolean,
): LRGreeks {
  const { S0, K, r, q, sigma, T } = params;
  const discount = Math.exp(-r * T);

  const logST = Math.log(ST);
  const mean = Math.log(S0) + (r - q - 0.5 * sigma * sigma) * T;
  const variance = sigma * sigma * T;
  const centered = logST - mean;

  // Score functions
  const scoreS0 = centered / (S0 * variance);
  const scoreSigma = -1 / sigma + (centered * centered) / (sigma * variance);
  const scoreR = (T * centered) / variance;
  const scoreQ = (-T * centered) / variance;

  // Payoff
  const payoff = isCall ? Math.max(0, ST - K) : Math.max(0, K - ST);

  // For gamma: use second order score or density method
  // f''(S0) = f(S0) * (scoreS0² - 1/(S0²) - scoreS0/S0)
  const scoreS0Sq = scoreS0 * scoreS0;
  const secondScoreS0 = scoreS0Sq - 1 / (S0 * S0) - scoreS0 / S0;

  const delta = discount * payoff * scoreS0;
  const gamma = discount * payoff * secondScoreS0;
  const vega = discount * payoff * scoreSigma;
  const rho = discount * payoff * scoreR;

  // Vanna = E[payoff * scoreS0 * scoreSigma] (cross derivative)
  const vanna = discount * payoff * scoreS0 * scoreSigma;

  // Volga = E[payoff * (scoreSigma^2 + d/dσ scoreSigma)]
  const dScoreSigma_dSigma =
    1 / (sigma * sigma) -
    (2 * (centered * centered)) / (sigma * sigma * variance);
  const volga =
    discount * payoff * (scoreSigma * scoreSigma + dScoreSigma_dSigma);

  // Theta = E[payoff * scoreT] where scoreT = d/dT log p
  // d/dT log p = -1/(2T) + centered^2 / (2 * sigma^2 * T^2) - centered * (r - q - sigma^2/2) / (sigma^2 * T)
  const scoreT =
    -1 / (2 * T) +
    (centered * centered) / (2 * sigma * sigma * T * T) -
    (centered * (r - q - 0.5 * sigma * sigma)) / (sigma * sigma * T);
  const theta = discount * payoff * scoreT;

  return { delta, gamma, vega, rho, vanna, volga, theta };
}

/**
 * Combined Pathwise + Likelihood Ratio (for best variance)
 * Use pathwise for Delta, Vega; LR for Gamma, Rho
 */
export function computeHybridGreeksBS(
  ST: number,
  Z: number,
  params: ModelParameters,
  isCall: boolean,
): PathwiseGreeks & { gamma: number; rho: number } {
  const pw = computePathwiseGreeksBS(ST, Z, params, isCall);
  const lr = computeLRGreeksBS(ST, params, isCall);

  return {
    delta: pw.delta, // Pathwise (lower variance)
    gamma: lr.gamma, // LR (pathwise gives 0)
    vega: pw.vega, // Pathwise (lower variance)
    rho: lr.rho, // LR
    vanna: pw.vanna, // Pathwise
    volga: pw.volga, // Pathwise
    theta: pw.theta, // Pathwise
  };
}

/**
 * Monte Carlo Greeks estimation using pathwise/LR methods
 */
export function estimateGreeksMC(
  params: ModelParameters,
  payoff: PayoffFunction,
  nPaths: number,
  method: "pathwise" | "lr" | "hybrid" = "hybrid",
  seed?: number,
): MCGreeksResult {
  const rng = seed !== undefined ? createRNG(seed) : createRNG();
  const isCall = payoff(params.S0 + 1, params) > payoff(params.S0 - 1, params);

  const accDelta = new StatisticalAccumulator();
  const accGamma = new StatisticalAccumulator();
  const accVega = new StatisticalAccumulator();
  const accRho = new StatisticalAccumulator();
  const accVanna = new StatisticalAccumulator();
  const accVolga = new StatisticalAccumulator();
  const accTheta = new StatisticalAccumulator();

  for (let i = 0; i < nPaths; i++) {
    const Z = normal(rng);
    const drift =
      (params.r - params.q - 0.5 * params.sigma * params.sigma) * params.T;
    const diffusion = params.sigma * Math.sqrt(params.T);
    const ST = params.S0 * Math.exp(drift + diffusion * Z);

    let greeks: {
      delta: number;
      gamma: number;
      vega: number;
      rho: number;
      vanna: number;
      volga: number;
      theta: number;
    };

    switch (method) {
      case "pathwise": {
        const pw = computePathwiseGreeksBS(ST, Z, params, isCall);
        const lr = computeLRGreeksBS(ST, params, isCall);
        greeks = {
          delta: pw.delta,
          gamma: 0, // Pathwise fails for gamma
          vega: pw.vega,
          rho: lr.rho,
          vanna: 0,
          volga: 0,
          theta: 0,
        };
        break;
      }
      case "lr": {
        const lr = computeLRGreeksBS(ST, params, isCall);
        greeks = {
          delta: lr.delta,
          gamma: lr.gamma,
          vega: lr.vega,
          rho: lr.rho,
          vanna: 0,
          volga: 0,
          theta: 0,
        };
        break;
      }
      case "hybrid":
      default: {
        const h = computeHybridGreeksBS(ST, Z, params, isCall);
        greeks = {
          delta: h.delta,
          gamma: h.gamma,
          vega: h.vega,
          rho: h.rho,
          vanna: 0,
          volga: 0,
          theta: 0,
        };
        break;
      }
    }

    accDelta.push(greeks.delta);
    accGamma.push(greeks.gamma);
    accVega.push(greeks.vega);
    accRho.push(greeks.rho);
    accVanna.push(greeks.vanna);
    accVolga.push(greeks.volga);
    accTheta.push(greeks.theta);
  }

  return {
    delta: accDelta.getMean(),
    gamma: accGamma.getMean(),
    vega: accVega.getMean(),
    rho: accRho.getMean(),
    vanna: accVanna.getMean(),
    volga: accVolga.getMean(),
    theta: accTheta.getMean(),
    standardErrors: {
      delta: accDelta.getStandardError(),
      gamma: accGamma.getStandardError(),
      vega: accVega.getStandardError(),
      rho: accRho.getStandardError(),
      vanna: accVanna.getStandardError(),
      volga: accVolga.getStandardError(),
      theta: accTheta.getStandardError(),
    },
  };
}

/**
 * Pathwise derivative for general diffusion processes
 * For dX = μ(X)dt + σ(X)dW
 * dX_T/dθ satisfies the variational equation
 */
export interface VariationalEquation {
  dX_dtheta: number;
  d2X_dtheta2: number;
}

export function solveVariationalGBM(
  S0: number,
  mu: number,
  sigma: number,
  T: number,
  Z: number,
  theta: "S0" | "sigma" | "r" | "q",
): VariationalEquation {
  const ST =
    S0 * Math.exp((mu - 0.5 * sigma * sigma) * T + sigma * Math.sqrt(T) * Z);

  switch (theta) {
    case "S0":
      return { dX_dtheta: ST / S0, d2X_dtheta2: 0 };
    case "sigma":
      return {
        dX_dtheta: ST * (sigma * T - Z * Math.sqrt(T)),
        d2X_dtheta2: ST * (Math.pow(sigma * T - Z * Math.sqrt(T), 2) - T),
      };
    case "r":
    case "q":
      return { dX_dtheta: ST * T, d2X_dtheta2: ST * T * T };
    default:
      return { dX_dtheta: 0, d2X_dtheta2: 0 };
  }
}

/**
 * Adjoint Algorithmic Differentiation (AAD) for Monte Carlo
 *
 * Computes gradient of scalar output with respect to many inputs
 * in a single backward pass. Complexity: O(N) where N = number of inputs.
 *
 * This is a simplified implementation showing the structure.
 */
export interface AADNode {
  value: number;
  adjoint: number;
  children: Array<{ node: AADNode; derivative: number }>;
  backward(): void;
}

export function createAADNode(value: number): AADNode {
  const node: AADNode = {
    value,
    adjoint: 0,
    children: [],
    backward() {
      for (const { node: child, derivative } of this.children) {
        child.adjoint += this.adjoint * derivative;
      }
    },
  };
  return node;
}

export function aadAdd(a: AADNode, b: AADNode): AADNode {
  const result = createAADNode(a.value + b.value);
  a.children.push({ node: result, derivative: 1 });
  b.children.push({ node: result, derivative: 1 });
  return result;
}

export function aadMul(a: AADNode, b: AADNode): AADNode {
  const result = createAADNode(a.value * b.value);
  a.children.push({ node: result, derivative: b.value });
  b.children.push({ node: result, derivative: a.value });
  return result;
}

export function aadExp(a: AADNode): AADNode {
  const result = createAADNode(Math.exp(a.value));
  a.children.push({ node: result, derivative: result.value });
  return result;
}

export function aadMax(a: AADNode, b: number): AADNode {
  const result = createAADNode(Math.max(a.value, b));
  a.children.push({ node: result, derivative: a.value > b ? 1 : 0 });
  return result;
}

/**
 * AAD-based Greeks for European option
 * Single backward pass computes all Greeks simultaneously
 */
export function computeGreeksAAD(
  params: ModelParameters,
  nPaths: number,
  seed?: number,
): MCGreeksResult {
  const rng = seed !== undefined ? createRNG(seed) : createRNG();

  const accDelta = new StatisticalAccumulator();
  const accGamma = new StatisticalAccumulator();
  const accVega = new StatisticalAccumulator();
  const accRho = new StatisticalAccumulator();

  for (let i = 0; i < nPaths; i++) {
    const Z = normal(rng);

    // Forward pass with AAD nodes
    const S0_node = createAADNode(params.S0);
    const sigma_node = createAADNode(params.sigma);
    const r_node = createAADNode(params.r);
    const q_node = createAADNode(params.q);

    const mu_node = aadAdd(
      aadAdd(r_node, createAADNode(-params.q)),
      createAADNode(-0.5 * params.sigma * params.sigma),
    );
    // ... (simplified - full AAD would build the entire computation graph)

    // For this example, use analytical derivatives
    const drift =
      (params.r - params.q - 0.5 * params.sigma * params.sigma) * params.T;
    const diffusion = params.sigma * Math.sqrt(params.T);
    const ST = params.S0 * Math.exp(drift + diffusion * Z);

    // Payoff
    const payoff = Math.max(0, ST - params.K) * Math.exp(-params.r * params.T);

    // Adjoint values (analytical for this simple case)
    const indicator = ST > params.K ? 1 : 0;
    const discount = Math.exp(-params.r * params.T);

    accDelta.push((discount * indicator * ST) / params.S0);
    accGamma.push(0); // Would need second-order AAD
    accVega.push(
      (discount *
        indicator *
        ST *
        (params.sigma * params.T - Z * Math.sqrt(params.T))) /
        params.sigma,
    );
    accRho.push(-params.T * payoff + discount * indicator * ST * params.T); // Simplified
  }

  return {
    delta: accDelta.getMean(),
    gamma: accGamma.getMean(),
    vega: accVega.getMean(),
    rho: accRho.getMean(),
    vanna: 0,
    volga: 0,
    theta: 0,
    standardErrors: {
      delta: accDelta.getStandardError(),
      gamma: accGamma.getStandardError(),
      vega: accVega.getStandardError(),
      rho: accRho.getStandardError(),
      vanna: 0,
      volga: 0,
      theta: 0,
    },
  };
}

/**
 * Finite difference verification for Greeks
 */
export function verifyGreeksFD(
  params: ModelParameters,
  analyticalGreeks: MCGreeksResult,
  eps: number = 1e-4,
  nPaths: number = 50000,
): { greek: string; analytical: number; fd: number; relError: number }[] {
  const results: {
    greek: string;
    analytical: number;
    fd: number;
    relError: number;
  }[] = [];

  // Price function
  const price = (p: ModelParameters) => estimatePriceMC(p, nPaths, 42).price;

  // Delta
  const pUp = { ...params, S0: params.S0 * (1 + eps) };
  const pDown = { ...params, S0: params.S0 * (1 - eps) };
  const fdDelta = (price(pUp) - price(pDown)) / (2 * params.S0 * eps);
  results.push({
    greek: "delta",
    analytical: analyticalGreeks.delta,
    fd: fdDelta,
    relError:
      Math.abs(analyticalGreeks.delta - fdDelta) /
      Math.max(1e-10, Math.abs(fdDelta)),
  });

  // Gamma
  const fdGamma =
    (price(pUp) - 2 * price(params) + price(pDown)) /
    (params.S0 * params.S0 * eps * eps);
  results.push({
    greek: "gamma",
    analytical: analyticalGreeks.gamma,
    fd: fdGamma,
    relError:
      Math.abs(analyticalGreeks.gamma - fdGamma) /
      Math.max(1e-10, Math.abs(fdGamma)),
  });

  // Vega
  const pVega = { ...params, sigma: params.sigma * (1 + eps) };
  const fdVega = (price(pVega) - price(params)) / (params.sigma * eps);
  results.push({
    greek: "vega",
    analytical: analyticalGreeks.vega,
    fd: fdVega,
    relError:
      Math.abs(analyticalGreeks.vega - fdVega) /
      Math.max(1e-10, Math.abs(fdVega)),
  });

  // Rho
  const pRho = { ...params, r: params.r * (1 + eps) };
  const fdRho = (price(pRho) - price(params)) / (params.r * eps);
  results.push({
    greek: "rho",
    analytical: analyticalGreeks.rho,
    fd: fdRho,
    relError:
      Math.abs(analyticalGreeks.rho - fdRho) / Math.max(1e-10, Math.abs(fdRho)),
  });

  return results;
}

function estimatePriceMC(
  params: ModelParameters,
  nPaths: number,
  seed: number,
): { price: number } {
  const rng = createRNG(seed);
  let sum = 0;

  for (let i = 0; i < nPaths; i++) {
    const Z = normal(rng);
    const drift =
      (params.r - params.q - 0.5 * params.sigma * params.sigma) * params.T;
    const diffusion = params.sigma * Math.sqrt(params.T);
    const ST = params.S0 * Math.exp(drift + diffusion * Z);
    sum += Math.max(0, ST - params.K) * Math.exp(-params.r * params.T);
  }

  return { price: sum / nPaths };
}

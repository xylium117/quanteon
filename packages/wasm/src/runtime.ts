/**
 * Unified WASM-with-TS-fallback runtime wrappers for `@quanteon/app`.
 *
 * Calls `quanteon-wasm` when loaded in the browser and transparently falls back
 * to the matching `@quanteon/core` TypeScript implementations otherwise.
 */

import { getQuanteonWasm, initQuanteonWasm } from "./index";

export type ComputeBackendTag = "wasm" | "ts";

export interface BackendRunResult<T> {
  result: T;
  backend: ComputeBackendTag;
  elapsedMs: number;
}

export { initQuanteonWasm, getQuanteonWasm };

/**
 * Ensures the WASM runtime has been attempted once before dispatching.
 */
export async function ensureWasmReady(): Promise<boolean> {
  const existing = getQuanteonWasm();
  if (existing) return true;
  const loaded = await initQuanteonWasm();
  return loaded !== null;
}

/**
 * Runs HBPI Heston call MC via WASM if loaded, otherwise invokes `fallback`.
 */
export function runHbpiWithFallback(
  params: {
    s0: number;
    v0: number;
    kappa: number;
    theta: number;
    xi: number;
    rate: number;
    rho: number;
    maturity: number;
    strike: number;
    steps: number;
    paths: number;
    seed: number;
  },
  fallback: () => { price: number; stdError: number; minVariance: number },
): BackendRunResult<{ price: number; stdError: number; minVariance: number }> {
  const t0 = typeof performance !== "undefined" ? performance.now() : Date.now();
  const wasm = getQuanteonWasm();
  if (wasm) {
    const r = wasm.hbpi_heston_call_mc(
      params.s0,
      params.v0,
      params.kappa,
      params.theta,
      params.xi,
      params.rate,
      params.rho,
      params.maturity,
      params.strike,
      params.steps,
      params.paths,
      BigInt(params.seed),
    );
    const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
    return {
      result: { price: r.price, stdError: r.std_error, minVariance: r.extra },
      backend: "wasm",
      elapsedMs: t1 - t0,
    };
  }
  const result = fallback();
  const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
  return { result, backend: "ts", elapsedMs: t1 - t0 };
}

/**
 * Runs GEM-CN American put via WASM if loaded, otherwise invokes `fallback`.
 */
export function runGemCnWithFallback(
  params: {
    s0: number;
    strike: number;
    rate: number;
    vol: number;
    maturity: number;
    spaceSteps: number;
    timeSteps: number;
    sMax: number;
    eta: number;
    smoothPasses: number;
    relax: number;
  },
  fallback: () => { price: number; gamma: number; meshRatio: number; minNodeGap: number },
): BackendRunResult<{ price: number; gamma: number; meshRatio: number; minNodeGap: number }> {
  const t0 = typeof performance !== "undefined" ? performance.now() : Date.now();
  const wasm = getQuanteonWasm();
  if (wasm) {
    const r = wasm.gem_cn_american_put(
      params.s0,
      params.strike,
      params.rate,
      params.vol,
      params.maturity,
      params.spaceSteps,
      params.timeSteps,
      params.sMax,
      params.eta,
      params.smoothPasses,
      params.relax,
    );
    const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
    return {
      result: {
        price: r.price,
        gamma: r.gamma,
        meshRatio: r.mesh_ratio,
        minNodeGap: r.min_node_gap,
      },
      backend: "wasm",
      elapsedMs: t1 - t0,
    };
  }
  const result = fallback();
  const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
  return { result, backend: "ts", elapsedMs: t1 - t0 };
}

/**
 * Runs mSOE-MLMC rough Bergomi via WASM if loaded, otherwise invokes `fallback`.
 */
export function runMsoEMlmcWithFallback(
  params: {
    s0: number;
    strike: number;
    xi0: number;
    hurst: number;
    eta: number;
    rho: number;
    maturity: number;
    baseSteps: number;
    maxLevels: number;
    baseRank: number;
    targetRmse: number;
    pilotPaths: number;
    seed: number;
  },
  fallback: () => { price: number; stdError: number; totalWork: number },
): BackendRunResult<{ price: number; stdError: number; totalWork: number }> {
  const t0 = typeof performance !== "undefined" ? performance.now() : Date.now();
  const wasm = getQuanteonWasm();
  if (wasm) {
    const r = wasm.run_msoe_mlmc(
      params.s0,
      params.strike,
      params.xi0,
      params.hurst,
      params.eta,
      params.rho,
      params.maturity,
      params.baseSteps,
      params.maxLevels,
      params.baseRank,
      params.targetRmse,
      params.pilotPaths,
      BigInt(params.seed),
    );
    const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
    return {
      result: { price: r.price, stdError: r.std_error, totalWork: r.total_work },
      backend: "wasm",
      elapsedMs: t1 - t0,
    };
  }
  const result = fallback();
  const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
  return { result, backend: "ts", elapsedMs: t1 - t0 };
}

/**
 * Runs 3D Chebyshev Tensor-Train + defect-correction PDE solver via WASM if loaded.
 */
export function runChebTtWithFallback(
  params: {
    nodesPerDim: number;
    sMax: number;
    strike: number;
    rate: number;
    vol0: number;
    vol1: number;
    vol2: number;
    dt: number;
    correctionSweeps: number;
    damping: number;
  },
  fallback: () => {
    centerPrice: number;
    initialResidualLinf: number;
    finalResidualLinf: number;
  },
): BackendRunResult<{
  centerPrice: number;
  initialResidualLinf: number;
  finalResidualLinf: number;
}> {
  const t0 = typeof performance !== "undefined" ? performance.now() : Date.now();
  const wasm = getQuanteonWasm();
  if (wasm) {
    const r = wasm.solve_cheb_tt_defect_correction_3d(
      params.nodesPerDim,
      params.sMax,
      params.strike,
      params.rate,
      params.vol0,
      params.vol1,
      params.vol2,
      params.dt,
      params.correctionSweeps,
      params.damping,
    );
    const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
    return {
      result: {
        centerPrice: r.center_price,
        initialResidualLinf: r.initial_residual_linf,
        finalResidualLinf: r.final_residual_linf,
      },
      backend: "wasm",
      elapsedMs: t1 - t0,
    };
  }
  const result = fallback();
  const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
  return { result, backend: "ts", elapsedMs: t1 - t0 };
}

/**
 * Runs hybrid AAD–Vibrato digital call Greeks via WASM if loaded, otherwise invokes `fallback`.
 */
export function runAadVibratoWithFallback(
  params: {
    s0: number;
    strike: number;
    rate: number;
    vol: number;
    maturity: number;
    steps: number;
    paths: number;
    seed: number;
  },
  fallback: () => { price: number; delta: number; vega: number; deltaStdError: number },
): BackendRunResult<{ price: number; delta: number; vega: number; deltaStdError: number }> {
  const t0 = typeof performance !== "undefined" ? performance.now() : Date.now();
  const wasm = getQuanteonWasm();
  if (wasm) {
    const r = wasm.digital_call_aad_vibrato(
      params.s0,
      params.strike,
      params.rate,
      params.vol,
      params.maturity,
      params.steps,
      params.paths,
      BigInt(params.seed),
    );
    const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
    return {
      result: {
        price: r.price,
        delta: r.delta,
        vega: r.vega,
        deltaStdError: r.delta_std_error,
      },
      backend: "wasm",
      elapsedMs: t1 - t0,
    };
  }
  const result = fallback();
  const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
  return { result, backend: "ts", elapsedMs: t1 - t0 };
}

/**
 * Runs SCLHR portfolio optimizer via WASM if loaded, otherwise invokes `fallback`.
 */
export function runSclhrWithFallback(
  params: {
    returnsRowMajor: Float64Array;
    tLen: number;
    n: number;
    mu: Float64Array;
    alpha: number;
    beta: number;
    lambda: number;
    maxIters: number;
    tol: number;
  },
  fallback: () => {
    weights: number[];
    objective: number;
    iterations: number;
    restarts: number;
    lipschitzBound: number;
  },
): BackendRunResult<{
  weights: number[];
  objective: number;
  iterations: number;
  restarts: number;
  lipschitzBound: number;
}> {
  const t0 = typeof performance !== "undefined" ? performance.now() : Date.now();
  const wasm = getQuanteonWasm();
  if (wasm) {
    const r = wasm.sclhr_optimize_wasm(
      params.returnsRowMajor,
      params.tLen,
      params.n,
      params.mu,
      params.alpha,
      params.beta,
      params.lambda,
      params.maxIters,
      params.tol,
    );
    const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
    return {
      result: {
        weights: r.weights,
        objective: r.objective,
        iterations: r.iterations,
        restarts: r.restarts,
        lipschitzBound: r.lipschitz_bound,
      },
      backend: "wasm",
      elapsedMs: t1 - t0,
    };
  }
  const result = fallback();
  const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
  return { result, backend: "ts", elapsedMs: t1 - t0 };
}

/**
 * Runs Wasserstein DRO portfolio optimizer via WASM if loaded, otherwise invokes `fallback`.
 */
export function runWassersteinDroWithFallback(
  params: {
    returnsRowMajor: Float64Array;
    tLen: number;
    n: number;
    upperBound: number;
    l2Reg: number;
    adaptiveScale: number;
    maxIters: number;
    gapTol: number;
  },
  fallback: () => {
    weights: number[];
    deltaUsed: number;
    primalObj: number;
    dualObj: number;
    primalDualGap: number;
    iterations: number;
  },
): BackendRunResult<{
  weights: number[];
  deltaUsed: number;
  primalObj: number;
  dualObj: number;
  primalDualGap: number;
  iterations: number;
}> {
  const t0 = typeof performance !== "undefined" ? performance.now() : Date.now();
  const wasm = getQuanteonWasm();
  if (wasm) {
    const r = wasm.wasserstein_dro_solve_wasm(
      params.returnsRowMajor,
      params.tLen,
      params.n,
      params.upperBound,
      params.l2Reg,
      params.adaptiveScale,
      params.maxIters,
      params.gapTol,
    );
    const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
    return {
      result: {
        weights: r.weights,
        deltaUsed: r.delta_used,
        primalObj: r.primal_obj,
        dualObj: r.dual_obj,
        primalDualGap: r.primal_dual_gap,
        iterations: r.iterations,
      },
      backend: "wasm",
      elapsedMs: t1 - t0,
    };
  }
  const result = fallback();
  const t1 = typeof performance !== "undefined" ? performance.now() : Date.now();
  return { result, backend: "ts", elapsedMs: t1 - t0 };
}

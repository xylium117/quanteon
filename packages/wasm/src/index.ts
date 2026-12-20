/**
 * @quanteon/wasm - WebAssembly bindings for Quanteon numerical kernels.
 *
 * Lazily loads `quanteon-wasm` (built via `wasm-pack build quanteon-wasm --target web
 * --out-dir ../packages/wasm/pkg`) and exposes typed wrappers for baselines,
 * experimental algorithms, Greeks, signatures, and portfolio optimization.
 */

export * from "./simd-loader";
export type { WasmSimdModule } from "./simd-loader";
export * from "./runtime";

export interface QuanteonWasmBindings {
  hbpi_heston_call_mc(
    s0: number,
    v0: number,
    kappa: number,
    theta: number,
    xi: number,
    rate: number,
    rho: number,
    maturity: number,
    strike: number,
    steps: number,
    paths: number,
    seed: bigint,
  ): { price: number; std_error: number; extra: number };
  heston_ft_call_mc(
    s0: number,
    v0: number,
    kappa: number,
    theta: number,
    xi: number,
    rate: number,
    rho: number,
    maturity: number,
    strike: number,
    steps: number,
    paths: number,
    seed: bigint,
  ): { price: number; std_error: number; extra: number };
  gem_cn_american_put(
    s0: number,
    strike: number,
    rate: number,
    vol: number,
    maturity: number,
    spaceSteps: number,
    timeSteps: number,
    sMax: number,
    eta: number,
    smoothPasses: number,
    relax: number,
  ): { price: number; gamma: number; mesh_ratio: number; min_node_gap: number };
  run_msoe_mlmc(
    s0: number,
    strike: number,
    xi0: number,
    hurst: number,
    eta: number,
    rho: number,
    maturity: number,
    baseSteps: number,
    maxLevels: number,
    baseRank: number,
    targetRmse: number,
    pilotPaths: number,
    seed: bigint,
  ): { price: number; std_error: number; total_work: number };
  solve_cheb_tt_defect_correction_3d(
    nodesPerDim: number,
    sMax: number,
    strike: number,
    rate: number,
    vol0: number,
    vol1: number,
    vol2: number,
    dt: number,
    correctionSweeps: number,
    damping: number,
  ): { center_price: number; initial_residual_linf: number; final_residual_linf: number };
  black_scholes_call_aad(
    spot: number,
    strike: number,
    rate: number,
    vol: number,
    maturity: number,
  ): { price: number; delta: number; vega: number; rho: number; theta: number };
  digital_call_aad_vibrato(
    s0: number,
    strike: number,
    rate: number,
    vol: number,
    maturity: number,
    steps: number,
    paths: number,
    seed: bigint,
  ): { price: number; delta: number; vega: number; delta_std_error: number };
  offline_sig_calibrate(
    phiRowMajor: Float64Array,
    nInstruments: number,
    nActive: number,
    targets: Float64Array,
    ridge: number,
  ): Float64Array;
  project_simplex_duchi_wasm(values: Float64Array): Float64Array;
  sclhr_optimize_wasm(
    returnsRowMajor: Float64Array,
    tLen: number,
    n: number,
    mu: Float64Array,
    alpha: number,
    beta: number,
    lambda: number,
    maxIters: number,
    tol: number,
  ): { weights: number[]; objective: number; iterations: number; restarts: number; lipschitz_bound: number };
  wasserstein_dro_solve_wasm(
    returnsRowMajor: Float64Array,
    tLen: number,
    n: number,
    upperBound: number,
    l2Reg: number,
    adaptiveScale: number,
    maxIters: number,
    gapTol: number,
  ): { weights: number[]; delta_used: number; primal_obj: number; dual_obj: number; primal_dual_gap: number; iterations: number };
}

let cachedWasm: QuanteonWasmBindings | null = null;
let loadAttempted = false;

/**
 * Lazily initializes the compiled `quanteon-wasm` module if present at `../pkg/quanteon_wasm.js`.
 * Returns `null` when unavailable so callers can transparently fall back to `@quanteon/core`.
 */
export async function initQuanteonWasm(
  moduleUrl = "../pkg/quanteon_wasm.js",
): Promise<QuanteonWasmBindings | null> {
  if (cachedWasm) return cachedWasm;
  if (loadAttempted) return null;
  loadAttempted = true;
  try {
    const mod = (await import(/* @vite-ignore */ moduleUrl)) as {
      default?: () => Promise<void>;
    } & QuanteonWasmBindings;
    if (typeof mod.default === "function") {
      await mod.default();
    }
    cachedWasm = mod;
    return cachedWasm;
  } catch {
    return null;
  }
}

export function getQuanteonWasm(): QuanteonWasmBindings | null {
  return cachedWasm;
}

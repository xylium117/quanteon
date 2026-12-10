/**
 * SIMD / WASM SIMD Acceleration Module
 *
 * Provides vectorized operations for high-performance Monte Carlo simulation.
 * Auto-detects best available backend (WASM SIMD > scalar JS).
 */

export * from "./simd";

// Re-export key functions for convenience
export {
  initializeSimd,
  getSimdBackend,
  setSimdBackend,
  isSimdSupported,
  getSimdInfo,
  simdUniformBatch,
  simdNormalBatch,
  simdSum,
  simdMin,
  simdMax,
  simdWelfordUpdate,
  simdWelfordBatch,
  simdAdd,
  simdMul,
  simdSqrt,
  simdLog,
  simdExp,
  simdCos,
  simdSin,
  simdFma,
  simdDot,
  simdMatVecMul,
  simdCovMatVecMul,
  simdQuadraticForm,
} from "./simd";

export type { SimdBackend } from "./simd";

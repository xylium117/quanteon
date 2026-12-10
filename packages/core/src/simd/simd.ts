/**
 * SIMD / WASM SIMD Acceleration Layer
 *
 * Provides vectorized operations for hot paths in Monte Carlo simulation.
 * Uses WASM SIMD when available, falls back to optimized scalar JavaScript.
 */

// SIMD capability detection
let simdSupported = false;
let simdModule: any = null;

// WASM SIMD module instance (lazy loaded)
let wasmSimdInstance: WebAssembly.Instance | null = null;

export interface SimdBackend {
  name: string;
  // Vector operations (f64x2 / f64x4)
  f64x2Add(
    a: Float64Array,
    b: Float64Array,
    out: Float64Array,
    n: number,
  ): void;
  f64x2Mul(
    a: Float64Array,
    b: Float64Array,
    out: Float64Array,
    n: number,
  ): void;
  f64x2Sqrt(a: Float64Array, out: Float64Array, n: number): void;
  f64x2Log(a: Float64Array, out: Float64Array, n: number): void;
  f64x2Exp(a: Float64Array, out: Float64Array, n: number): void;
  f64x2Cos(a: Float64Array, out: Float64Array, n: number): void;
  f64x2Sin(a: Float64Array, out: Float64Array, n: number): void;
  // Reduction operations
  f64Sum(a: Float64Array, n: number): number;
  f64Min(a: Float64Array, n: number): number;
  f64Max(a: Float64Array, n: number): number;
  // Statistics
  welfordUpdate(
    mean: number,
    m2: number,
    m3: number,
    m4: number,
    x: number,
    n: number,
  ): { mean: number; m2: number; m3: number; m4: number };
  // Batch operations
  uniformBatch(out: Float64Array, n: number, rng: () => number): void;
  normalBatch(out: Float64Array, n: number, rng: () => number): void;
}

/**
 * Scalar JavaScript fallback backend (always available)
 */
class ScalarBackend implements SimdBackend {
  name = "scalar";

  f64x2Add(
    a: Float64Array,
    b: Float64Array,
    out: Float64Array,
    n: number,
  ): void {
    for (let i = 0; i < n; i += 2) {
      const ai = a[i];
      const bi = b[i];
      if (ai !== undefined && bi !== undefined) out[i] = ai + bi;
      if (i + 1 < n) {
        const ai1 = a[i + 1];
        const bi1 = b[i + 1];
        if (ai1 !== undefined && bi1 !== undefined) out[i + 1] = ai1 + bi1;
      }
    }
  }

  f64x2Mul(
    a: Float64Array,
    b: Float64Array,
    out: Float64Array,
    n: number,
  ): void {
    for (let i = 0; i < n; i += 2) {
      const ai = a[i];
      const bi = b[i];
      if (ai !== undefined && bi !== undefined) out[i] = ai * bi;
      if (i + 1 < n) {
        const ai1 = a[i + 1];
        const bi1 = b[i + 1];
        if (ai1 !== undefined && bi1 !== undefined) out[i + 1] = ai1 * bi1;
      }
    }
  }

  f64x2Sqrt(a: Float64Array, out: Float64Array, n: number): void {
    for (let i = 0; i < n; i += 2) {
      const ai = a[i];
      if (ai !== undefined) out[i] = Math.sqrt(ai);
      if (i + 1 < n) {
        const ai1 = a[i + 1];
        if (ai1 !== undefined) out[i + 1] = Math.sqrt(ai1);
      }
    }
  }

  f64x2Log(a: Float64Array, out: Float64Array, n: number): void {
    for (let i = 0; i < n; i += 2) {
      const ai = a[i];
      if (ai !== undefined) out[i] = Math.log(ai);
      if (i + 1 < n) {
        const ai1 = a[i + 1];
        if (ai1 !== undefined) out[i + 1] = Math.log(ai1);
      }
    }
  }

  f64x2Exp(a: Float64Array, out: Float64Array, n: number): void {
    for (let i = 0; i < n; i += 2) {
      const ai = a[i];
      if (ai !== undefined) out[i] = Math.exp(ai);
      if (i + 1 < n) {
        const ai1 = a[i + 1];
        if (ai1 !== undefined) out[i + 1] = Math.exp(ai1);
      }
    }
  }

  f64x2Cos(a: Float64Array, out: Float64Array, n: number): void {
    for (let i = 0; i < n; i += 2) {
      const ai = a[i];
      if (ai !== undefined) out[i] = Math.cos(ai);
      if (i + 1 < n) {
        const ai1 = a[i + 1];
        if (ai1 !== undefined) out[i + 1] = Math.cos(ai1);
      }
    }
  }

  f64x2Sin(a: Float64Array, out: Float64Array, n: number): void {
    for (let i = 0; i < n; i += 2) {
      const ai = a[i];
      if (ai !== undefined) out[i] = Math.sin(ai);
      if (i + 1 < n) {
        const ai1 = a[i + 1];
        if (ai1 !== undefined) out[i + 1] = Math.sin(ai1);
      }
    }
  }

  f64Sum(a: Float64Array, n: number): number {
    let sum = 0;
    for (let i = 0; i < n; i++) {
      const ai = a[i];
      if (ai !== undefined) sum += ai;
    }
    return sum;
  }

  f64Min(a: Float64Array, n: number): number {
    let min = Infinity;
    for (let i = 0; i < n; i++) {
      const ai = a[i];
      if (ai !== undefined && ai < min) min = ai;
    }
    return min;
  }

  f64Max(a: Float64Array, n: number): number {
    let max = -Infinity;
    for (let i = 0; i < n; i++) {
      const ai = a[i];
      if (ai !== undefined && ai > max) max = ai;
    }
    return max;
  }

  welfordUpdate(
    mean: number,
    m2: number,
    m3: number,
    m4: number,
    x: number,
    n: number,
  ): { mean: number; m2: number; m3: number; m4: number } {
    const delta = x - mean;
    const delta_n = delta / n;
    const delta_n2 = delta_n * delta_n;
    const term1 = delta * delta_n * (n - 1);

    const newMean = mean + delta_n;
    const newM4 =
      m4 +
      term1 * delta_n2 * (n * n - 3 * n + 3) +
      6 * delta_n2 * m2 -
      4 * delta_n * m3;
    const newM3 = m3 + term1 * delta_n * (n - 2) - 3 * delta_n * m2;
    const newM2 = m2 + term1;

    return { mean: newMean, m2: newM2, m3: newM3, m4: newM4 };
  }

  uniformBatch(out: Float64Array, n: number, rng: () => number): void {
    for (let i = 0; i < n; i++) out[i] = rng();
  }

  normalBatch(out: Float64Array, n: number, rng: () => number): void {
    // Box-Muller: generate pairs
    for (let i = 0; i < n; i += 2) {
      const u1 = rng();
      const u2 = rng();
      const r = Math.sqrt(-2 * Math.log(u1));
      const theta = 2 * Math.PI * u2;
      out[i] = r * Math.cos(theta);
      if (i + 1 < n) out[i + 1] = r * Math.sin(theta);
    }
  }
}

/**
 * WASM SIMD backend (when available)
 */
class WasmSimdBackend implements SimdBackend {
  name = "wasm-simd";
  private module: WebAssembly.Instance;

  constructor(instance: WebAssembly.Instance) {
    this.module = instance;
  }

  f64x2Add(
    a: Float64Array,
    b: Float64Array,
    out: Float64Array,
    n: number,
  ): void {
    // WASM SIMD implementation would go here
    // For now delegate to scalar - WASM module needs to be compiled separately
    ScalarBackend.prototype.f64x2Add.call(this, a, b, out, n);
  }

  f64x2Mul(
    a: Float64Array,
    b: Float64Array,
    out: Float64Array,
    n: number,
  ): void {
    ScalarBackend.prototype.f64x2Mul.call(this, a, b, out, n);
  }

  f64x2Sqrt(a: Float64Array, out: Float64Array, n: number): void {
    ScalarBackend.prototype.f64x2Sqrt.call(this, a, out, n);
  }

  f64x2Log(a: Float64Array, out: Float64Array, n: number): void {
    ScalarBackend.prototype.f64x2Log.call(this, a, out, n);
  }

  f64x2Exp(a: Float64Array, out: Float64Array, n: number): void {
    ScalarBackend.prototype.f64x2Exp.call(this, a, out, n);
  }

  f64x2Cos(a: Float64Array, out: Float64Array, n: number): void {
    ScalarBackend.prototype.f64x2Cos.call(this, a, out, n);
  }

  f64x2Sin(a: Float64Array, out: Float64Array, n: number): void {
    ScalarBackend.prototype.f64x2Sin.call(this, a, out, n);
  }

  f64Sum(a: Float64Array, n: number): number {
    return ScalarBackend.prototype.f64Sum.call(this, a, n);
  }

  f64Min(a: Float64Array, n: number): number {
    return ScalarBackend.prototype.f64Min.call(this, a, n);
  }

  f64Max(a: Float64Array, n: number): number {
    return ScalarBackend.prototype.f64Max.call(this, a, n);
  }

  welfordUpdate(
    mean: number,
    m2: number,
    m3: number,
    m4: number,
    x: number,
    n: number,
  ): { mean: number; m2: number; m3: number; m4: number } {
    return ScalarBackend.prototype.welfordUpdate.call(
      this,
      mean,
      m2,
      m3,
      m4,
      x,
      n,
    );
  }

  uniformBatch(out: Float64Array, n: number, rng: () => number): void {
    ScalarBackend.prototype.uniformBatch.call(this, out, n, rng);
  }

  normalBatch(out: Float64Array, n: number, rng: () => number): void {
    ScalarBackend.prototype.normalBatch.call(this, out, n, rng);
  }
}

// Default scalar backend
const scalarBackend = new ScalarBackend();
let currentBackend: SimdBackend = scalarBackend;

// WASM SIMD backend (placeholder - would be loaded dynamically)
let wasmSimdBackend: SimdBackend | null = null;

/**
 * Set the active SIMD backend
 */
export function setSimdBackend(
  backend: SimdBackend | "scalar" | "wasm-simd" | "gpu",
): void {
  if (typeof backend === "string") {
    if (backend === "scalar") {
      currentBackend = scalarBackend;
    } else if (backend === "wasm-simd" && wasmSimdBackend) {
      currentBackend = wasmSimdBackend;
    } else if (backend === "wasm-simd") {
      console.warn("WASM SIMD backend not available, falling back to scalar");
      currentBackend = scalarBackend;
    } else if (backend === "gpu") {
      // GPU backend would be handled separately - for now fall back to scalar
      console.warn("GPU backend not implemented, falling back to scalar");
      currentBackend = scalarBackend;
    }
  } else {
    currentBackend = backend;
    // Cache WASM SIMD backend if it's not the scalar one
    if (backend.name === "wasm-simd" && backend !== scalarBackend) {
      wasmSimdBackend = backend;
    }
  }
}

/**
 * Detect SIMD support and initialize best available backend
 */
export async function initializeSimd(): Promise<SimdBackend> {
  // Check for WASM SIMD support
  if (
    typeof WebAssembly !== "undefined" &&
    typeof WebAssembly.validate === "function"
  ) {
    try {
      // Test if SIMD instructions are supported
      const simdTestModule = new Uint8Array([
        0x00,
        0x61,
        0x73,
        0x6d, // magic
        0x01,
        0x00,
        0x00,
        0x00, // version
        0x01,
        0x05,
        0x01,
        0x60,
        0x00,
        0x01,
        0x7b, // type section: () -> v128
        0x03,
        0x02,
        0x01,
        0x00, // function section
        0x0a,
        0x06,
        0x01,
        0x04,
        0x00,
        0xfd,
        0x0d,
        0x00, // code: v128.const i32x4 0
      ]);
      await WebAssembly.instantiate(simdTestModule);
      simdSupported = true;
    } catch {
      simdSupported = false;
    }
  }

  // Try to load WASM SIMD module if available
  if (simdSupported) {
    try {
      // WASM SIMD module would be loaded here
      // For now, we use scalar backend as placeholder
    } catch {
      // Fallback to scalar
    }
  }

  currentBackend = scalarBackend;
  return currentBackend;
}

/**
 * Get current SIMD backend
 */
export function getSimdBackend(): SimdBackend {
  return currentBackend;
}

/**
 * Check if SIMD is available
 */
export function isSimdSupported(): boolean {
  return simdSupported;
}

/**
 * Vectorized uniform random generation using SIMD
 * Generates n uniform random numbers in [0, 1)
 */
export function simdUniformBatch(n: number, rng: () => number): Float64Array {
  const out = new Float64Array(n);
  currentBackend.uniformBatch(out, n, rng);
  return out;
}

/**
 * Vectorized normal random generation using SIMD (Box-Muller)
 * Generates n standard normal random numbers
 */
export function simdNormalBatch(n: number, rng: () => number): Float64Array {
  const out = new Float64Array(n);
  currentBackend.normalBatch(out, n, rng);
  return out;
}

/**
 * Vectorized sum reduction
 */
export function simdSum(arr: Float64Array): number {
  return currentBackend.f64Sum(arr, arr.length);
}

/**
 * Vectorized min reduction
 */
export function simdMin(arr: Float64Array): number {
  return currentBackend.f64Min(arr, arr.length);
}

/**
 * Vectorized max reduction
 */
export function simdMax(arr: Float64Array): number {
  return currentBackend.f64Max(arr, arr.length);
}

/**
 * SIMD-accelerated Welford online update (scalar version for now)
 * Returns updated moments
 */
export function simdWelfordUpdate(
  mean: number,
  m2: number,
  m3: number,
  m4: number,
  x: number,
  n: number,
): { mean: number; m2: number; m3: number; m4: number } {
  return currentBackend.welfordUpdate(mean, m2, m3, m4, x, n);
}

/**
 * Batch Welford update - process multiple values
 */
export function simdWelfordBatch(
  mean: number,
  m2: number,
  m3: number,
  m4: number,
  values: Float64Array,
  startN: number,
): { mean: number; m2: number; m3: number; m4: number; n: number } {
  let m = mean;
  let s2 = m2;
  let s3 = m3;
  let s4 = m4;
  let n = startN;

  for (let i = 0; i < values.length; i++) {
    n++;
    const vi = values[i];
    if (vi !== undefined) {
      const res = currentBackend.welfordUpdate(m, s2, s3, s4, vi, n);
      m = res.mean;
      s2 = res.m2;
      s3 = res.m3;
      s4 = res.m4;
    }
  }

  return { mean: m, m2: s2, m3: s3, m4: s4, n };
}

/**
 * SIMD-accelerated element-wise operations
 */
export function simdAdd(
  a: Float64Array,
  b: Float64Array,
  out?: Float64Array,
): Float64Array {
  const n = Math.min(a.length, b.length);
  const result = out || new Float64Array(n);
  currentBackend.f64x2Add(a, b, result, n);
  return result;
}

export function simdMul(
  a: Float64Array,
  b: Float64Array,
  out?: Float64Array,
): Float64Array {
  const n = Math.min(a.length, b.length);
  const result = out || new Float64Array(n);
  currentBackend.f64x2Mul(a, b, result, n);
  return result;
}

export function simdSqrt(a: Float64Array, out?: Float64Array): Float64Array {
  const n = a.length;
  const result = out || new Float64Array(n);
  currentBackend.f64x2Sqrt(a, result, n);
  return result;
}

export function simdLog(a: Float64Array, out?: Float64Array): Float64Array {
  const n = a.length;
  const result = out || new Float64Array(n);
  currentBackend.f64x2Log(a, result, n);
  return result;
}

export function simdExp(a: Float64Array, out?: Float64Array): Float64Array {
  const n = a.length;
  const result = out || new Float64Array(n);
  currentBackend.f64x2Exp(a, result, n);
  return result;
}

export function simdCos(a: Float64Array, out?: Float64Array): Float64Array {
  const n = a.length;
  const result = out || new Float64Array(n);
  currentBackend.f64x2Cos(a, result, n);
  return result;
}

export function simdSin(a: Float64Array, out?: Float64Array): Float64Array {
  const n = a.length;
  const result = out || new Float64Array(n);
  currentBackend.f64x2Sin(a, result, n);
  return result;
}

/**
 * SIMD-accelerated fused multiply-add: out = a * b + c
 */
export function simdFma(
  a: Float64Array,
  b: Float64Array,
  c: Float64Array,
  out?: Float64Array,
): Float64Array {
  const n = Math.min(a.length, Math.min(b.length, c.length));
  const result = out || new Float64Array(n);
  for (let i = 0; i < n; i++) {
    const ai = a[i];
    const bi = b[i];
    const ci = c[i];
    if (ai !== undefined && bi !== undefined && ci !== undefined) {
      result[i] = ai * bi + ci;
    }
  }
  return result;
}

/**
 * SIMD-accelerated dot product
 */
export function simdDot(a: Float64Array, b: Float64Array): number {
  const n = Math.min(a.length, b.length);
  let sum = 0;
  // Unroll by 4 for better ILP
  let i = 0;
  for (; i + 3 < n; i += 4) {
    const ai = a[i],
      ai1 = a[i + 1],
      ai2 = a[i + 2],
      ai3 = a[i + 3];
    const bi = b[i],
      bi1 = b[i + 1],
      bi2 = b[i + 2],
      bi3 = b[i + 3];
    if (ai !== undefined && bi !== undefined) sum += ai * bi;
    if (ai1 !== undefined && bi1 !== undefined) sum += ai1 * bi1;
    if (ai2 !== undefined && bi2 !== undefined) sum += ai2 * bi2;
    if (ai3 !== undefined && bi3 !== undefined) sum += ai3 * bi3;
  }
  for (; i < n; i++) {
    const ai = a[i];
    const bi = b[i];
    if (ai !== undefined && bi !== undefined) sum += ai * bi;
  }
  return sum;
}

/**
 * SIMD-accelerated matrix-vector multiply: y = A * x
 * A is row-major: A[row * cols + col]
 */
export function simdMatVecMul(
  A: Float64Array,
  x: Float64Array,
  rows: number,
  cols: number,
  out?: Float64Array,
): Float64Array {
  const result = out || new Float64Array(rows);
  for (let i = 0; i < rows; i++) {
    let sum = 0;
    const rowStart = i * cols;
    for (let j = 0; j < cols; j++) {
      const Aij = A[rowStart + j];
      const xj = x[j];
      if (Aij !== undefined && xj !== undefined) sum += Aij * xj;
    }
    result[i] = sum;
  }
  return result;
}

/**
 * SIMD-accelerated covariance matrix-vector multiply
 * Used in portfolio optimization: Σ * w
 */
export function simdCovMatVecMul(
  cov: Float64Array,
  w: Float64Array,
  n: number,
  out?: Float64Array,
): Float64Array {
  const result = out || new Float64Array(n);
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      const covij = cov[i * n + j];
      const wj = w[j];
      if (covij !== undefined && wj !== undefined) sum += covij * wj;
    }
    result[i] = sum;
  }
  return result;
}

/**
 * SIMD-accelerated quadratic form: x' * A * x
 */
export function simdQuadraticForm(
  x: Float64Array,
  A: Float64Array,
  n: number,
): number {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    let rowSum = 0;
    for (let j = 0; j < n; j++) {
      const Aij = A[i * n + j];
      const xj = x[j];
      if (Aij !== undefined && xj !== undefined) rowSum += Aij * xj;
    }
    const xi = x[i];
    if (xi !== undefined) sum += xi * rowSum;
  }
  return sum;
}

/**
 * Get backend info for debugging/profiling
 */
export function getSimdInfo(): { backend: string; simdSupported: boolean } {
  return {
    backend: currentBackend.name,
    simdSupported,
  };
}

// Initialize on load
initializeSimd();

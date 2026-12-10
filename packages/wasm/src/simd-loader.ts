/**
 * WASM SIMD Loader
 *
 * Loads and initializes the WASM SIMD module for vectorized operations.
 * Provides a TypeScript interface to the WASM SIMD functions.
 */

export interface WasmSimdModule {
  memory: WebAssembly.Memory;
  f64x2_add(ptrA: number, ptrB: number, ptrOut: number, n: number): void;
  f64x2_mul(ptrA: number, ptrB: number, ptrOut: number, n: number): void;
  f64x2_sqrt(ptrA: number, ptrOut: number, n: number): void;
  f64x2_fma(
    ptrA: number,
    ptrB: number,
    ptrC: number,
    ptrOut: number,
    n: number,
  ): void;
  f64x2_hsum(ptrA: number, n: number): number;
  f64x2_min(ptrA: number, n: number): number;
  f64x2_max(ptrA: number, n: number): number;
  box_muller_batch(ptrOut: number, n: number, mu: number, sigma: number): void;
  welford_update(
    mean: number,
    m2: number,
    m3: number,
    m4: number,
    x: number,
    n: number,
  ): number;
  // Memory access helpers
  getFloat64Array(ptr: number, length: number): Float64Array;
  allocateFloat64Array(length: number): { ptr: number; array: Float64Array };
  free(ptr: number, length: number): void;
}

let wasmInstance: WasmSimdModule | null = null;
let loadPromise: Promise<WasmSimdModule> | null = null;

/**
 * Generate a uniform random number for the WASM module
 * This is called from WASM via import
 */
function createRandomUniform(): () => number {
  let seed = Math.floor(Math.random() * 0x100000000);
  return () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 0x100000000;
  };
}

const randomUniform = createRandomUniform();

/**
 * Load and initialize the WASM SIMD module
 */
export async function loadWasmSimd(): Promise<WasmSimdModule> {
  if (wasmInstance) return wasmInstance;
  if (loadPromise) return loadPromise;

  loadPromise = (async () => {
    try {
      // Try to fetch the compiled WASM module
      const response = await fetch(new URL("./simd.wasm", import.meta.url));
      if (!response.ok) {
        throw new Error(`Failed to fetch WASM: ${response.statusText}`);
      }
      const bytes = await response.arrayBuffer();

      // Create imports object
      const imports = {
        env: {
          memory: new WebAssembly.Memory({ initial: 10, maximum: 100 }), // 640KB - 6.4MB
          abort: (file: number, line: number, col: number, msg: number) => {
            throw new Error(`WASM abort at ${file}:${line}:${col}`);
          },
          random_uniform: randomUniform,
        },
      };

      const { instance } = await WebAssembly.instantiate(bytes, imports);

      // Create helper functions for memory access
      const memory = instance.exports.memory as WebAssembly.Memory;

      const getFloat64Array = (ptr: number, length: number): Float64Array => {
        return new Float64Array(memory.buffer, ptr, length);
      };

      const allocateFloat64Array = (
        length: number,
      ): { ptr: number; array: Float64Array } => {
        const byteLength = length * 8;
        const ptr = (instance.exports as any).malloc?.(byteLength) ?? 0;
        // If no malloc, use a simple bump allocator
        // For now, we'll use a fixed offset approach
        return { ptr, array: new Float64Array(memory.buffer, ptr, length) };
      };

      const free = (_ptr: number, _length: number): void => {
        // No-op for now; would need a proper allocator
      };

      wasmInstance = {
        memory,
        f64x2_add: instance.exports.f64x2_add as (
          a: number,
          b: number,
          out: number,
          n: number,
        ) => void,
        f64x2_mul: instance.exports.f64x2_mul as (
          a: number,
          b: number,
          out: number,
          n: number,
        ) => void,
        f64x2_sqrt: instance.exports.f64x2_sqrt as (
          a: number,
          out: number,
          n: number,
        ) => void,
        f64x2_fma: instance.exports.f64x2_fma as (
          a: number,
          b: number,
          c: number,
          out: number,
          n: number,
        ) => void,
        f64x2_hsum: instance.exports.f64x2_hsum as (
          a: number,
          n: number,
        ) => number,
        f64x2_min: instance.exports.f64x2_min as (
          a: number,
          n: number,
        ) => number,
        f64x2_max: instance.exports.f64x2_max as (
          a: number,
          n: number,
        ) => number,
        box_muller_batch: instance.exports.box_muller_batch as (
          out: number,
          n: number,
          mu: number,
          sigma: number,
        ) => void,
        welford_update: instance.exports.welford_update as (
          mean: number,
          m2: number,
          m3: number,
          m4: number,
          x: number,
          n: number,
        ) => number,
        getFloat64Array,
        allocateFloat64Array,
        free,
      };

      return wasmInstance;
    } catch (error) {
      console.warn(
        "WASM SIMD module not available, falling back to JS:",
        error,
      );
      loadPromise = null;
      throw error;
    }
  })();

  return loadPromise;
}

/**
 * Check if WASM SIMD is available
 */
export async function isWasmSimdAvailable(): Promise<boolean> {
  try {
    await loadWasmSimd();
    return true;
  } catch {
    return false;
  }
}

/**
 * Get the loaded WASM SIMD instance
 */
export function getWasmSimdInstance(): WasmSimdModule | null {
  return wasmInstance;
}

/**
 * Reset the WASM SIMD instance (for testing)
 */
export function resetWasmSimd(): void {
  wasmInstance = null;
  loadPromise = null;
}

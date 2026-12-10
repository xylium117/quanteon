/**
 * SIMD Module Tests
 */

import { describe, it, expect, beforeAll } from "vitest";
import {
  initializeSimd,
  getSimdBackend,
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
} from "../simd/simd";

describe("SIMD Module", () => {
  beforeAll(async () => {
    await initializeSimd();
  });

  it("should initialize with a backend", () => {
    const backend = getSimdBackend();
    expect(backend).toBeDefined();
    expect(backend.name).toBeDefined();
  });

  it("should report SIMD support status", () => {
    const supported = isSimdSupported();
    expect(typeof supported).toBe("boolean");
  });

  it("should return backend info", () => {
    const info = getSimdInfo();
    expect(info).toHaveProperty("backend");
    expect(info).toHaveProperty("simdSupported");
    expect(typeof info.backend).toBe("string");
    expect(typeof info.simdSupported).toBe("boolean");
  });

  describe("Uniform Batch Generation", () => {
    it("should generate uniform random numbers", () => {
      const rng = () => 0.5;
      const batch = simdUniformBatch(100, rng);
      expect(batch.length).toBe(100);
      for (const v of batch) {
        expect(v).toBe(0.5);
      }
    });

    it("should generate different values with real RNG", () => {
      let seed = 12345;
      const rng = () => {
        seed = (seed * 1664525 + 1013904223) >>> 0;
        return seed / 0x100000000;
      };
      const batch = simdUniformBatch(1000, rng);
      expect(batch.length).toBe(1000);
      // Check all values are in [0, 1)
      for (const v of batch) {
        expect(v).toBeGreaterThanOrEqual(0);
        expect(v).toBeLessThan(1);
      }
    });
  });

  describe("Normal Batch Generation", () => {
    it("should generate normal random numbers", () => {
      let seed = 12345;
      const rng = () => {
        seed = (seed * 1664525 + 1013904223) >>> 0;
        return seed / 0x100000000;
      };
      const batch = simdNormalBatch(1000, rng);
      expect(batch.length).toBe(1000);
      // Check all values are finite
      for (const v of batch) {
        expect(isFinite(v)).toBe(true);
      }
    });
  });

  describe("Reduction Operations", () => {
    it("should compute sum correctly", () => {
      const arr = new Float64Array([1, 2, 3, 4, 5]);
      const sum = simdSum(arr);
      expect(sum).toBe(15);
    });

    it("should compute min correctly", () => {
      const arr = new Float64Array([5, 3, 8, 1, 9]);
      const min = simdMin(arr);
      expect(min).toBe(1);
    });

    it("should compute max correctly", () => {
      const arr = new Float64Array([5, 3, 8, 1, 9]);
      const max = simdMax(arr);
      expect(max).toBe(9);
    });
  });

  describe("Welford Online Algorithm", () => {
    it("should update mean correctly for single value", () => {
      const res = simdWelfordUpdate(0, 0, 0, 0, 5, 1);
      expect(res.mean).toBe(5);
      expect(res.m2).toBe(0);
    });

    it("should update variance correctly for two values", () => {
      let res = simdWelfordUpdate(0, 0, 0, 0, 5, 1);
      res = simdWelfordUpdate(res.mean, res.m2, res.m3, res.m4, 7, 2);
      expect(res.mean).toBe(6);
      expect(res.m2).toBe(2); // (5-6)^2 + (7-6)^2 = 2
    });

    it("should compute batch Welford correctly", () => {
      const arr = new Float64Array([2, 4, 4, 4, 5, 5, 7, 9]);
      const res = simdWelfordBatch(0, 0, 0, 0, arr, 0);
      expect(res.mean).toBe(5);
      expect(res.n).toBe(8);
      // Sample variance = sum((x-mean)^2)/(n-1) = 32/7 ≈ 4.57
      const variance = res.m2 / (res.n - 1);
      expect(variance).toBeCloseTo(4.571, 2);
    });
  });

  describe("Element-wise Operations", () => {
    it("should add arrays", () => {
      const a = new Float64Array([1, 2, 3]);
      const b = new Float64Array([4, 5, 6]);
      const out = simdAdd(a, b);
      expect(Array.from(out)).toEqual([5, 7, 9]);
    });

    it("should multiply arrays", () => {
      const a = new Float64Array([1, 2, 3]);
      const b = new Float64Array([4, 5, 6]);
      const out = simdMul(a, b);
      expect(Array.from(out)).toEqual([4, 10, 18]);
    });

    it("should compute sqrt", () => {
      const a = new Float64Array([4, 9, 16]);
      const out = simdSqrt(a);
      expect(Array.from(out)).toEqual([2, 3, 4]);
    });

    it("should compute log", () => {
      const a = new Float64Array([1, Math.E, Math.E * Math.E]);
      const out = simdLog(a);
      expect(out[0]).toBeCloseTo(0, 5);
      expect(out[1]).toBeCloseTo(1, 5);
      expect(out[2]).toBeCloseTo(2, 5);
    });

    it("should compute exp", () => {
      const a = new Float64Array([0, 1, 2]);
      const out = simdExp(a);
      expect(out[0]).toBeCloseTo(1, 5);
      expect(out[1]).toBeCloseTo(Math.E, 5);
      expect(out[2]).toBeCloseTo(Math.E * Math.E, 5);
    });

    it("should compute cos", () => {
      const a = new Float64Array([0, Math.PI / 2, Math.PI]);
      const out = simdCos(a);
      expect(out[0]).toBeCloseTo(1, 5);
      expect(out[1]).toBeCloseTo(0, 5);
      expect(out[2]).toBeCloseTo(-1, 5);
    });

    it("should compute sin", () => {
      const a = new Float64Array([0, Math.PI / 2, Math.PI]);
      const out = simdSin(a);
      expect(out[0]).toBeCloseTo(0, 5);
      expect(out[1]).toBeCloseTo(1, 5);
      expect(out[2]).toBeCloseTo(0, 5);
    });

    it("should compute FMA: a * b + c", () => {
      const a = new Float64Array([1, 2, 3]);
      const b = new Float64Array([4, 5, 6]);
      const c = new Float64Array([7, 8, 9]);
      const out = simdFma(a, b, c);
      expect(Array.from(out)).toEqual([11, 18, 27]);
    });
  });

  describe("Dot Product", () => {
    it("should compute dot product correctly", () => {
      const a = new Float64Array([1, 2, 3]);
      const b = new Float64Array([4, 5, 6]);
      const dot = simdDot(a, b);
      expect(dot).toBe(32); // 1*4 + 2*5 + 3*6 = 4 + 10 + 18 = 32
    });
  });

  describe("Matrix-Vector Multiply", () => {
    it("should compute matrix-vector multiply", () => {
      const A = new Float64Array([1, 2, 3, 4, 5, 6, 7, 8, 9]);
      const x = new Float64Array([1, 2, 3]);
      const out = simdMatVecMul(A, x, 3, 3);
      expect(Array.from(out)).toEqual([14, 32, 50]);
    });
  });

  describe("Covariance Matrix-Vector Multiply", () => {
    it("should compute covariance matrix-vector multiply", () => {
      const cov = new Float64Array([4, 2, 1, 2, 3, 1, 1, 1, 2]);
      const w = new Float64Array([0.5, 0.3, 0.2]);
      const out = simdCovMatVecMul(cov, w, 3);
      expect(out[0]).toBeCloseTo(2.8, 5); // 4*0.5 + 2*0.3 + 1*0.2 = 2.8
      expect(out[1]).toBeCloseTo(2.1, 5); // 2*0.5 + 3*0.3 + 1*0.2 = 2.1
      expect(out[2]).toBeCloseTo(1.2, 5); // 1*0.5 + 1*0.3 + 2*0.2 = 1.2
    });
  });

  describe("Quadratic Form", () => {
    it("should compute quadratic form x' * A * x", () => {
      const x = new Float64Array([1, 2]);
      const A = new Float64Array([2, 1, 1, 2]);
      const qf = simdQuadraticForm(x, A, 2);
      // x' * A * x = [1, 2] * [[2, 1], [1, 2]] * [1, 2]'
      // = [1, 2] * [4, 5]' = 1*4 + 2*5 = 14
      expect(qf).toBe(14);
    });
  });
});

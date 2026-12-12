import { describe, it, expect } from "vitest";
import {
  checkWebGPUSupport,
  isGPUAccelerationAvailable,
  getGPUInfo,
  calculateDispatch,
  createGPUExecutor,
  runGPUSimulation,
  GPUTimer,
  DEFAULT_WEBGPU_CONFIG,
} from "../index";

describe("@quanteon/gpu", () => {
  it("reports WebGPU support status safely in Node.js", async () => {
    const support = await checkWebGPUSupport();
    expect(typeof support.supported).toBe("boolean");

    const available = await isGPUAccelerationAvailable();
    expect(typeof available).toBe("boolean");

    const info = await getGPUInfo();
    expect(info).not.toBeNull();
    expect(typeof info?.available).toBe("boolean");
  });

  it("exposes default WebGPU config and computes dispatch counts", () => {
    expect(DEFAULT_WEBGPU_CONFIG.powerPreference).toBe("high-performance");
    expect(Array.isArray(DEFAULT_WEBGPU_CONFIG.requiredFeatures)).toBe(true);

    const dispatch = calculateDispatch(1000, 64);
    expect(dispatch).toEqual([16, 1, 1]);
  });

  it("executes RNG and statistics reduction on CPU fallback", async () => {
    const executor = createGPUExecutor({ preferGPU: false });
    await executor.initialize();

    const rngBatch = await executor.generateRNG(256, 42);
    expect(rngBatch).toBeInstanceOf(Float32Array);
    expect(rngBatch.length).toBe(256);

    const sample = new Float32Array([1, 2, 3, 4, 5]);
    const stats = await executor.computeStatistics(sample);
    expect(stats.mean).toBeCloseTo(3, 5);
    expect(stats.variance).toBeCloseTo(2.5, 5);
    expect(stats.stdDev).toBeCloseTo(Math.sqrt(2.5), 5);
  });

  it("runs Monte Carlo simulation via runGPUSimulation", async () => {
    const result = await runGPUSimulation({
      nPaths: 500,
      nSteps: 10,
      dt: 1 / 252,
      initialValue: 100,
      drift: 0.05,
      volatility: 0.2,
      model: "gbm",
      seed: 12345,
    });

    expect(result.backend).toBe("cpu");
    expect(result.terminalValues).toBeInstanceOf(Float32Array);
    expect(result.terminalValues.length).toBe(500);
    expect(Number.isFinite(result.statistics.mean)).toBe(true);
    expect(result.executionTimeMs).toBeGreaterThanOrEqual(0);
  });

  it("handles GPUTimer lifecycle safely with mock device", () => {
    const mockDevice = {
      features: new Set<string>(),
    } as unknown as GPUDevice;
    const timer = new GPUTimer(mockDevice);
    expect(timer.getElapsedMs()).toBe(0);
    expect(() => timer.destroy()).not.toThrow();
  });
});

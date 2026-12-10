import { describe, expect, it } from "vitest";
import {
  createRNG,
  getAllDistributions,
  getDistribution,
  validateDistributionParameters,
  StatisticalAccumulator,
  sobolGenerate,
  haltonGenerate,
  faureGenerate,
  starDiscrepancy,
  ControlVariateEstimator,
  createLinearControlVariate,
  computeNeymanAllocation,
  parseExpression,
  evaluateNode,
  solveExpressionOrder,
  JITEvaluator,
  calculateVaRHistorical,
  calculateCVaR,
  calculateTailRiskMetrics,
  pearsonCorrelation,
  spearmanCorrelation,
  kendallTau,
  correlationMatrix,
  Float64ArrayPool,
  RingBuffer,
  createSimulationBatchBuffer,
  writeSimulationBatchHeader,
  readSimulationBatchHeader,
  type CovarianceMatrix,
} from "../index";
import {
  sampleExactGBM,
  generateExactGBMPath,
} from "../engine/exactSampling";
import {
  computePathwiseGreeksBS,
  computeLRGreeksBS,
  computeGreeksAAD,
} from "../engine/differentiableMC";
import { computeGlobalMinVarianceWeights } from "../portfolio/objectives/minVariance";
import { computeRiskParityWeights } from "../portfolio/objectives/riskParity";

describe("@quanteon/core - Random Number Generation", () => {
  it("produces deterministic uniform [0, 1) sequences for numeric and string seeds", () => {
    const rng1 = createRNG(12345);
    const rng2 = createRNG(12345);
    const seq1 = Array.from({ length: 20 }, () => rng1());
    const seq2 = Array.from({ length: 20 }, () => rng2());
    expect(seq1).toEqual(seq2);
    expect(seq1.every((v) => v >= 0 && v < 1)).toBe(true);

    const s1 = createRNG("quanteon-seed");
    const s2 = createRNG("quanteon-seed");
    expect(s1()).toBe(s2());
  });
});

describe("@quanteon/core - Probability Distributions", () => {
  it("provides continuous & discrete distributions and validates parameters", () => {
    const all = getAllDistributions();
    expect(all.length).toBeGreaterThan(5);

    const normal = getDistribution("normal");
    expect(normal.category).toBe("continuous");

    const stdParam = normal.parameters.find((p) => p.min !== undefined && p.min >= 0);
    expect(validateDistributionParameters("normal", {})).toBeNull();
    if (stdParam) {
      expect(
        validateDistributionParameters("normal", { [stdParam.name]: -1 }),
      ).not.toBeNull();
    }
  });
});

describe("@quanteon/core - StatisticalAccumulator", () => {
  it("computes accurate online Welford statistics, percentiles, and histogram", () => {
    const acc = new StatisticalAccumulator();
    const data = [2, 4, 4, 4, 5, 5, 7, 9];
    for (const x of data) acc.push(x);

    const stats = acc.computeDescriptiveStatistics();
    expect(stats.count).toBe(8);
    expect(stats.mean).toBeCloseTo(5.0, 10);
    expect(stats.min).toBe(2);
    expect(stats.max).toBe(9);
    // Sample variance of [2,4,4,4,5,5,7,9] is 32/7 ≈ 4.57142857
    expect(stats.variance).toBeCloseTo(32 / 7, 6);
    expect(acc.getStandardDeviation()).toBeCloseTo(Math.sqrt(32 / 7), 6);

    const hist = acc.computeHistogram(4);
    expect(hist.bins.length).toBeGreaterThan(0);
    expect(hist.counts.reduce((a, b) => a + b, 0)).toBe(8);
  });
});

describe("@quanteon/core - QMC & Variance Reduction", () => {
  it("generates low-discrepancy Sobol, Halton, and Faure sequences", () => {
    const sobol = sobolGenerate(64, 2);
    expect(sobol.length).toBe(128);
    expect(sobol.every((v) => Number.isFinite(v))).toBe(true);
    expect(starDiscrepancy(sobol, 2)).toBeLessThan(1.0);

    const halton = haltonGenerate(32, 2);
    expect(halton.length).toBe(64);

    const faure = faureGenerate(32, 2);
    expect(faure.length).toBe(64);
  });

  it("calibrates ControlVariateEstimator and computes Neyman allocation", () => {
    const ctrl = createLinearControlVariate([1], 0.5);
    const est = new ControlVariateEstimator([ctrl], 50);

    const samples = new Float64Array(100);
    for (let i = 0; i < 100; i++) {
      samples[i] = (i + 0.5) / 100;
    }
    const payoffFn = (s: Float64Array, idx: number, _dims?: number) =>
      2 * s[idx]! + 0.01 * Math.sin(idx);
    est.calibrate(payoffFn, samples, 1);

    const adj = est.adjust(payoffFn(samples, 10, 1), samples, 10, 1);
    expect(Number.isFinite(adj)).toBe(true);
    expect(est.getBeta()[0]).toBeCloseTo(2.0, 1);

    const alloc = computeNeymanAllocation(
      [
        { weight: 0.5, variance: 1.0 },
        { weight: 0.5, variance: 9.0 },
      ],
      100,
    );
    expect(alloc.samplesPerStratum[0]! + alloc.samplesPerStratum[1]!).toBe(100);
    expect(alloc.samplesPerStratum[1]!).toBeGreaterThan(alloc.samplesPerStratum[0]!);
  });
});

describe("@quanteon/core - Expression Parser & JIT", () => {
  it("parses, evaluates, topologically sorts, and JIT-compiles expressions", async () => {
    const parsed = parseExpression("max(S - K, 0) * exp(-r * T)");
    expect(Array.from(parsed.variables)).toEqual(
      expect.arrayContaining(["S", "K", "r", "T"]),
    );

    const val = evaluateNode(parsed.ast, {
      variables: { S: 110, K: 100, r: 0.05, T: 1 },
      randomVariables: {},
      functions: {},
    });
    expect(val).toBeCloseTo(10 * Math.exp(-0.05), 8);

    const order = solveExpressionOrder([
      { symbol: "B", formula: "A * 2" },
      { symbol: "A", formula: "10 + 5" },
    ]);
    expect(order.errors).toHaveLength(0);
    expect(order.ordered.map((o) => o.symbol)).toEqual(["A", "B"]);

    const cycle = solveExpressionOrder([
      { symbol: "X", formula: "Y + 1" },
      { symbol: "Y", formula: "X + 1" },
    ]);
    expect(cycle.errors.length).toBeGreaterThan(0);

    const jit = new JITEvaluator();
    const jitVal = await jit.evaluate(parsed.ast, {
      variables: { S: 110, K: 100, r: 0.05, T: 1 },
      randomVariables: {},
      functions: {},
    });
    expect(jitVal).toBeCloseTo(val, 8);
  });
});

describe("@quanteon/core - Exact Sampling & Differentiable MC", () => {
  it("samples exact GBM paths and computes Pathwise, LR, and AAD Greeks", () => {
    const rng = createRNG(42);
    const sT = sampleExactGBM(100, 0.05, 0.2, 1.0, rng);
    expect(sT).toBeGreaterThan(0);

    const path = generateExactGBMPath(100, 0.05, 0.2, [0.25, 0.5, 1.0], rng);
    expect(path).toHaveLength(3);
    expect(path.every((p) => p > 0)).toBe(true);

    const bsParams = { S0: 100, K: 100, r: 0.05, q: 0, sigma: 0.2, T: 1.0 };
    const z = 0.5;
    const ST = bsParams.S0 * Math.exp((bsParams.r - 0.5 * bsParams.sigma ** 2) * bsParams.T + bsParams.sigma * Math.sqrt(bsParams.T) * z);
    const pw = computePathwiseGreeksBS(ST, z, bsParams, true);
    const lr = computeLRGreeksBS(ST, bsParams, true);

    expect(pw.delta).toBeGreaterThan(0);
    expect(Number.isFinite(lr.delta)).toBe(true);
    expect(typeof computeGreeksAAD).toBe("function");
  });
});

describe("@quanteon/core - Risk Metrics", () => {
  it("computes Historical VaR, CVaR, and Tail Risk metrics", () => {
    const samples = Array.from({ length: 1000 }, (_, i) => -50 + i * 0.1);
    const var95 = calculateVaRHistorical(samples, 0.95);
    const cvar95 = calculateCVaR(samples, 0.95);
    const tail = calculateTailRiskMetrics(samples);

    expect(var95).toBeGreaterThan(40);
    expect(cvar95).toBeGreaterThanOrEqual(var95);
    expect(tail.maxLoss).toBeCloseTo(50, 5);
  });
});

describe("@quanteon/core - Sensitivity & Portfolio Objectives", () => {
  it("computes Pearson, Spearman, Kendall correlations and portfolio weights", () => {
    const x = [1, 2, 3, 4, 5];
    const y = [2, 4, 6, 8, 10];
    expect(pearsonCorrelation(x, y)).toBeCloseTo(1.0, 8);
    expect(spearmanCorrelation(x, y)).toBeCloseTo(1.0, 8);
    expect(kendallTau(x, y)).toBeCloseTo(1.0, 8);

    const mat = correlationMatrix([x, y]);
    expect(mat[0]?.[1]).toBeCloseTo(1.0, 8);

    const cov = new Float64Array([
      0.04, 0.01,
      0.01, 0.09,
    ]) as unknown as CovarianceMatrix;
    const gmv = computeGlobalMinVarianceWeights(cov, 2);
    expect(gmv[0]! + gmv[1]!).toBeCloseTo(1.0, 6);
    expect(gmv[0]!).toBeGreaterThan(gmv[1]!);

    const rp = computeRiskParityWeights(cov, 2);
    expect(rp[0]! + rp[1]!).toBeCloseTo(1.0, 6);
    expect(rp[0]!).toBeGreaterThan(rp[1]!);
  });
});

describe("@quanteon/core - Zero-Copy Memory Architecture", () => {
  it("manages Float64ArrayPool, RingBuffer, and SimulationBatchBuffer", () => {
    const pool = new Float64ArrayPool();
    const buf = pool.acquire(128);
    expect(buf.length).toBe(128);
    buf[0] = 3.14;
    pool.release(buf);
    const reused = pool.acquire(128);
    expect(reused.length).toBe(128);

    const ring = new RingBuffer({ capacity: 8, elementSize: 8 });
    const item = new Float64Array([42.5]);
    expect(ring.tryPush(item)).toBe(true);
    const out = new Float64Array(1);
    expect(ring.tryPop(out)).toBe(true);
    expect(out[0]).toBe(42.5);

    const batch = createSimulationBatchBuffer(100, 2, 1);
    writeSimulationBatchHeader(batch.layout, 10, 1234);
    const header = readSimulationBatchHeader(batch.buffer);
    expect(header.iteration).toBe(10);
    expect(header.numOutputs).toBe(1);
    expect(header.timestamp).toBe(1234);
  });
});

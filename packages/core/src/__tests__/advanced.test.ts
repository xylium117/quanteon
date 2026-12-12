import { describe, expect, it } from "vitest";
import {
  buildSpectralKernelLift,
  computePathSignature,
  contractMPSExpectation,
  dft1D,
  discoverCausalDAG,
  estimateCausalEffectDML,
  FourierNeuralOperator1D,
  idft1D,
  leadLagTransform,
  MartingaleNeuralSDE,
  quantumAmplitudeEstimate,
  runStructuralCounterfactual,
  signatureMMD,
  SignaturePayoffPricer,
  solveQUBOSimulatedQuantumAnnealing,
  SpectralRoughVolatilityEngine,
} from "../advanced";

describe("Spectral-Markovian Rough Volatility Engine", () => {
  it("approximates fractional Volterra kernel via exponential lift and prices options", () => {
    const lift = buildSpectralKernelLift(0.1, 1.0, 10);
    expect(lift.weights.length).toBe(10);
    expect(lift.maxRelativeError).toBeLessThan(0.15);

    const engine = new SpectralRoughVolatilityEngine({
      s0: 100,
      v0: 0.04,
      hurst: 0.12,
      eta: 1.2,
      rho: -0.7,
      rate: 0.03,
      maturity: 0.5,
      steps: 25,
      numFactors: 8,
      adaptiveHurst: {
        hMin: 0.05,
        hMax: 0.25,
        vThreshold: 0.06,
        steepness: 20,
      },
      seed: 42,
    });

    const path = engine.simulatePath(0);
    expect(path.prices.length).toBe(26);
    expect(path.prices[25]!).toBeGreaterThan(0);
    expect(path.effectiveHurst.every((h) => h >= 0.05 && h <= 0.25)).toBe(true);

    const pricing = engine.priceEuropeanOption(100, true, 200);
    expect(pricing.price).toBeGreaterThan(1.0);
    expect(pricing.atmSkewSlope).toBeLessThan(0); // negative leverage skew
  });
});

describe("Path Signature Methods & Signature-Kernel MMD", () => {
  it("computes truncated signatures, Lévy areas, Sig-MMD, and prices path-dependent payoffs", () => {
    const p1 = [100, 101, 103, 102, 105];
    const ll = leadLagTransform(p1);
    expect(ll.length).toBe(9);

    const sig = computePathSignature(ll, 3);
    // 1 + 2 + 4 + 8 = 15
    expect(sig.signature.length).toBe(15);
    expect(sig.signature[0]).toBe(1);
    // Log-signature has d=2 increments + 1 Lévy area = 3
    expect(sig.logSignature.length).toBe(3);

    // Identical ensembles have MMD = 0; shifted ensembles have MMD > 0
    const ensA = [ll, leadLagTransform([100, 102, 101, 104, 106])];
    const ensB = [
      leadLagTransform([100, 95, 90, 88, 82]),
      leadLagTransform([100, 96, 92, 87, 80]),
    ];
    expect(signatureMMD(ensA, ensA, 2)).toBeCloseTo(0, 8);
    expect(signatureMMD(ensA, ensB, 2)).toBeGreaterThan(1.0);

    // Linear-on-signature pricer for Asian average payoff
    const trainPaths: number[][] = [];
    const trainPayoffs: number[] = [];
    for (let i = 0; i < 40; i++) {
      const drift = -0.5 + i * 0.05;
      const path = [10, 10 + drift, 10 + 2 * drift, 10 + 3 * drift];
      const avg = path.reduce((a, b) => a + b, 0) / path.length;
      trainPaths.push(path);
      trainPayoffs.push(avg);
    }
    const pricer = new SignaturePayoffPricer(2, 1e-4);
    const { rSquared } = pricer.fit(trainPaths, trainPayoffs);
    expect(rSquared).toBeGreaterThan(0.95);
    expect(pricer.predict([10, 10.5, 11.0, 11.5])).toBeCloseTo(10.75, 1);
  });
});

describe("Spectral Fourier Neural Operator & Martingale Neural SDE", () => {
  it("performs resolution-invariant FNO super-resolution and exact martingale Neural SDE", () => {
    const signal = new Float64Array(16);
    for (let i = 0; i < 16; i++) {
      signal[i] = Math.sin((2 * Math.PI * i) / 16);
    }
    const spec = dft1D(signal, 6);
    const recon = idft1D(spec.real, spec.imag, 16);
    expect(recon[4]!).toBeCloseTo(signal[4]!, 6);

    const fno = new FourierNeuralOperator1D({ modes: 4, learningRate: 0.05, seed: 7 });
    const target = Float64Array.from(signal, (v) => 0.5 * v + 0.2);
    const { initialLoss, finalLoss } = fno.fit([signal], [target], 15);
    expect(finalLoss).toBeLessThan(initialLoss);

    // Zero-shot super-resolution from 16 -> 32 grid points
    const superRes = fno.forward(signal, 32);
    expect(superRes.length).toBe(32);

    const nsde = new MartingaleNeuralSDE({
      s0: 100,
      rate: 0.05,
      maturity: 1.0,
      steps: 20,
      enforceMartingale: true,
      seed: 123,
    });
    const ens = nsde.simulateEnsemble(300);
    expect(ens.martingaleError).toBeLessThan(1e-10);
    expect(ens.discountedMean).toBeCloseTo(100, 6);
  });
});

describe("Quantum-Inspired Algorithms (PIMC-SQA, QAE-Chebyshev, MPS)", () => {
  it("solves cardinality-constrained portfolio QUBO via Simulated Quantum Annealing", () => {
    // 4 assets; assets 0 and 2 have lowest cost/risk, select exactly K=2
    const problem = {
      Q: [
        [0.02, 0.01, 0.0, 0.01],
        [0.01, 0.08, 0.01, 0.02],
        [0.0, 0.01, 0.02, 0.01],
        [0.01, 0.02, 0.01, 0.09],
      ],
      c: [-0.25, -0.05, -0.25, -0.04],
      cardinality: 2,
      cardinalityPenalty: 5.0,
    };

    const res = solveQUBOSimulatedQuantumAnnealing(problem, {
      trotterSlices: 6,
      sweeps: 150,
      seed: 42,
    });
    expect(res.selectedIndices).toEqual([0, 2]);

    // Quantum-inspired amplitude estimation integrates x^2 on [0,1] -> 1/3
    const qae = quantumAmplitudeEstimate((u) => u * u, 32);
    expect(qae.estimate).toBeCloseTo(1 / 3, 6);

    // MPS contraction of rank-2 tensor train
    const mpsVal = contractMPSExpectation([
      [[1, 2]],
      [
        [3, 0],
        [0, 4],
      ],
      [[1], [1]],
    ]);
    // [1, 2] * diag(3, 4) * [1, 1]^T = 3 + 8 = 11
    expect(mpsVal).toBeCloseTo(11, 10);
  });
});

describe("Causal Inference for Finance (DML, NOTEARS DAG, Counterfactuals)", () => {
  it("recovers unbiased DML causal effect, discovers DAG, and propagates do-interventions", () => {
    // True structural equations:
    //   X ~ confounder
    //   T = 0.8 * X + noise_T
    //   Y = 2.0 * T + 1.5 * X + noise_Y  (true causal effect θ = 2.0)
    const confounders: number[][] = [];
    const treatment: number[] = [];
    const outcome: number[] = [];
    const dagData: number[][] = [];

    for (let i = 0; i < 200; i++) {
      const x = Math.sin(i * 0.17);
      const nT = 0.3 * Math.cos(i * 0.31);
      const nY = 0.1 * Math.sin(i * 0.73);
      const t = 0.8 * x + nT;
      const y = 2.0 * t + 1.5 * x + nY;
      confounders.push([x]);
      treatment.push(t);
      outcome.push(y);
      dagData.push([x, t, y]);
    }

    const dml = estimateCausalEffectDML(confounders, treatment, outcome, 5, 1e-3);
    expect(dml.ate).toBeCloseTo(2.0, 1);
    expect(Math.abs(dml.tStat)).toBeGreaterThan(5);

    const dag = discoverCausalDAG(dagData, ["Rates", "Credit", "Equities"], {
      l1Lambda: 0.02,
      threshold: 0.1,
      maxIters: 60,
    });
    expect(dag.edges.length).toBeGreaterThan(0);

    // Known structural DAG for exact Pearl do-calculus verification:
    // Rates -> Credit (0.5), Credit -> Equities (-1.5)
    const knownDag = {
      nodes: ["Rates", "Credit", "Equities"],
      adjacency: [
        [0, 0.5, 0],
        [0, 0, -1.5],
        [0, 0, 0],
      ],
      acyclicityPenalty: 0,
      edges: [
        { from: "Rates", to: "Credit", weight: 0.5 },
        { from: "Credit", to: "Equities", weight: -1.5 },
      ],
    };

    const cf = runStructuralCounterfactual(knownDag, [0.04, 0.02, 0.08], "Rates", 0.06);
    // +0.02 shock to Rates => +0.01 to Credit => -0.015 to Equities
    expect(cf.causalDeltas["Rates"]).toBeCloseTo(0.02, 8);
    expect(cf.causalDeltas["Credit"]).toBeCloseTo(0.01, 8);
    expect(cf.causalDeltas["Equities"]).toBeCloseTo(-0.015, 8);
  });
});

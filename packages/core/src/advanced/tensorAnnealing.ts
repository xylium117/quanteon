/**
 * Quantum-Inspired Algorithms for Quantitative Finance
 *
 * Innovative contributions:
 * 1. Path-Integral Simulated Quantum Annealing (PIMC-SQA) QUBO Solver:
 *    Solves NP-hard discrete cardinality-constrained portfolio selection
 *      min_{z ∈ {0,1}^n} z^T Q z + c^T z
 *    using Trotter-Suzuki replica slices coupled by a decaying transverse
 *    tunneling field Γ(t) that escapes narrow local minima.
 * 2. Quantum-Inspired Amplitude Estimation (QAE-Chebyshev) Integrator:
 *    Emulates quadratic O(1/ε) convergence via Chebyshev-Gauss-Lobatto
 *    spectral quadrature over stratified probability amplitudes.
 * 3. Matrix Product State (MPS / Tensor-Train) High-Dimensional Integrator:
 *    Computes separable/low-rank multi-asset expectations in O(d * r^2)
 *    instead of exponential O(n^d).
 */

export interface QUBOProblem {
  /** Symmetric Q matrix [n x n] */
  Q: number[][];
  /** Linear term c [n] */
  c: number[];
  /** Optional cardinality target: enforce sum(z) = cardinality via penalty */
  cardinality?: number;
  /** Penalty strength for cardinality constraint */
  cardinalityPenalty?: number;
}

export interface SQAConfig {
  /** Number of Trotter-Suzuki quantum replicas (default: 8) */
  trotterSlices?: number;
  /** Number of Monte Carlo sweeps */
  sweeps?: number;
  /** Initial transverse tunneling field Γ_0 */
  initialTransverseField?: number;
  /** Inverse temperature β */
  beta?: number;
  seed?: number;
}

export interface SQAResult {
  bestBitstring: number[];
  bestEnergy: number;
  selectedIndices: number[];
  trotterSlices: number;
  sweeps: number;
}

function createPRNG(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    let t = (s += 0x6d2b79f5);
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Evaluate QUBO objective E(z) = z^T Q z + c^T z + P * (sum(z) - K)^2 */
export function evaluateQUBO(z: number[], problem: QUBOProblem): number {
  const n = z.length;
  let energy = 0;
  let sumZ = 0;
  for (let i = 0; i < n; i++) {
    const zi = z[i]!;
    sumZ += zi;
    energy += (problem.c[i] ?? 0) * zi;
    if (zi !== 0) {
      for (let j = 0; j < n; j++) {
        if (z[j] !== 0) {
          energy += (problem.Q[i]?.[j] ?? 0) * zi * z[j]!;
        }
      }
    }
  }
  if (problem.cardinality !== undefined) {
    const pen = problem.cardinalityPenalty ?? 10.0;
    const diff = sumZ - problem.cardinality;
    energy += pen * diff * diff;
  }
  return energy;
}

/**
 * Path-Integral Simulated Quantum Annealing (PIMC-SQA) for Discrete Portfolio QUBO
 */
export function solveQUBOSimulatedQuantumAnnealing(
  problem: QUBOProblem,
  config: SQAConfig = {},
): SQAResult {
  const n = problem.c.length;
  const P = Math.max(2, config.trotterSlices ?? 8);
  const sweeps = Math.max(10, config.sweeps ?? 200);
  const gamma0 = config.initialTransverseField ?? 2.5;
  const beta = config.beta ?? 4.0;
  const rng = createPRNG(config.seed ?? 42);

  // Initialize P Trotter replicas
  const replicas: number[][] = Array.from({ length: P }, () =>
    Array.from({ length: n }, () => (rng() < 0.5 ? 1 : 0)),
  );

  let bestBitstring = [...replicas[0]!];
  let bestEnergy = evaluateQUBO(bestBitstring, problem);

  for (let sweep = 0; sweep < sweeps; sweep++) {
    const progress = sweep / Math.max(1, sweeps - 1);
    // Transverse field Γ(t) decays smoothly to near 0 (quantum -> classical)
    const gamma = Math.max(0.01, gamma0 * (1 - progress));
    // Inter-replica ferromagnetic coupling J_⊥ = -(1 / 2β) * ln(tanh(β Γ / P))
    const arg = Math.min(0.9999, Math.max(1e-6, Math.tanh((beta * gamma) / P)));
    const jPerp = -0.5 * Math.log(arg);

    for (let r = 0; r < P; r++) {
      const rep = replicas[r]!;
      const prevRep = replicas[(r - 1 + P) % P]!;
      const nextRep = replicas[(r + 1) % P]!;

      for (let i = 0; i < n; i++) {
        const oldE = evaluateQUBO(rep, problem);
        const oldBit = rep[i]!;
        const newBit = 1 - oldBit;
        rep[i] = newBit;
        const newE = evaluateQUBO(rep, problem);

        // Ising spin s ∈ {-1, +1} coupling across adjacent Trotter slices
        const sOld = 2 * oldBit - 1;
        const sNew = 2 * newBit - 1;
        const sNeighbors = (2 * prevRep[i]! - 1) + (2 * nextRep[i]! - 1);
        const deltaQuantum = -jPerp * (sNew - sOld) * sNeighbors;
        const deltaTotal = (newE - oldE) / P + deltaQuantum;

        if (deltaTotal <= 0 || rng() < Math.exp(-beta * deltaTotal)) {
          if (newE < bestEnergy) {
            bestEnergy = newE;
            bestBitstring = [...rep];
          }
        } else {
          rep[i] = oldBit;
        }
      }
    }
  }

  const selectedIndices: number[] = [];
  for (let i = 0; i < n; i++) {
    if (bestBitstring[i] === 1) selectedIndices.push(i);
  }

  return {
    bestBitstring,
    bestEnergy,
    selectedIndices,
    trotterSlices: P,
    sweeps,
  };
}

/**
 * Quantum-Inspired Amplitude Estimation (QAE-Chebyshev) Expectation Integrator
 * Evaluates E[f(U)] for U ~ Uniform(0, 1) using Clenshaw-Curtis / Chebyshev spectral nodes
 * achieving near-quadratic O(1/M^2) convergence for smooth payoffs.
 */
export function quantumAmplitudeEstimate(
  payoffOnUnitInterval: (u: number) => number,
  numNodes = 64,
): { estimate: number; queries: number } {
  const N = Math.max(4, numNodes);
  // Clenshaw-Curtis quadrature on [0, 1] via cosine transform (amplitude phase angles θ_k = kπ/N)
  const fx = new Float64Array(N + 1);
  for (let k = 0; k <= N; k++) {
    const theta = (Math.PI * k) / N;
    const u = 0.5 * (1 + Math.cos(theta));
    fx[k] = payoffOnUnitInterval(u);
  }

  let integral = 0;
  for (let j = 0; j <= N; j += 2) {
    // Chebyshev coefficient c_j
    let cj = 0;
    for (let k = 0; k <= N; k++) {
      const w = k === 0 || k === N ? 0.5 : 1.0;
      cj += w * fx[k]! * Math.cos((Math.PI * j * k) / N);
    }
    cj *= (j === 0 || j === N ? 1 : 2) / N;
    integral += cj / (1 - j * j);
  }

  return { estimate: integral, queries: N + 1 };
}

/**
 * Matrix Product State (MPS / Tensor-Train) rank-r contraction for d-dimensional
 * separable/coupled tensor expectations without O(n^d) curse of dimensionality.
 * Each core G_k has shape [r_{k-1} x r_k] after integrating over physical index x_k.
 */
export function contractMPSExpectation(integratedCores: number[][][]): number {
  if (integratedCores.length === 0) return 0;
  let state: number[] = [1.0];

  for (const core of integratedCores) {
    const rPrev = core.length;
    const rNext = core[0]?.length ?? 0;
    const next = new Array<number>(rNext).fill(0);
    for (let a = 0; a < Math.min(rPrev, state.length); a++) {
      for (let b = 0; b < rNext; b++) {
        next[b]! += state[a]! * (core[a]?.[b] ?? 0);
      }
    }
    state = next;
  }

  return state[0] ?? 0;
}

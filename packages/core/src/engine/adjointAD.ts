/**
 * Adjoint Algorithmic Differentiation (AAD)
 *
 * Implements reverse-mode automatic differentiation for computing gradients
 * of scalar-valued functions with many inputs efficiently.
 *
 * Complexity: O(N) for N inputs vs O(N²) for forward-mode
 *
 * References:
 * - Griewank & Walther (2008) "Evaluating Derivatives"
 * - Capriotti & Giles (2010) "Fast correlation Greeks by adjoint algorithmic differentiation"
 * - Homescu (2011) "Adjoints and automatic (algorithmic) differentiation in computational finance"
 */

// Type for adjoint variables
export interface AdjointVar {
  value: number;
  adjoint: number;
  backwardFn: () => void;
  parents?: AdjointVar[];
}

/**
 * Create a new adjoint variable
 */
export function adjVar(value: number): AdjointVar {
  return {
    value,
    adjoint: 0,
    backwardFn: () => {},
  };
}

/**
 * Create a constant adjoint variable (no gradient tracking)
 */
export function adjConst(value: number): AdjointVar {
  return {
    value,
    adjoint: 0,
    backwardFn: () => {},
  };
}

/**
 * Addition: c = a + b
 * dc/da = 1, dc/db = 1
 */
export function adjAdd(a: AdjointVar, b: AdjointVar): AdjointVar {
  const c = adjVar(a.value + b.value);
  c.parents = [a, b];
  c.backwardFn = () => {
    a.adjoint += c.adjoint;
    b.adjoint += c.adjoint;
  };
  return c;
}

/**
 * Subtraction: c = a - b
 * dc/da = 1, dc/db = -1
 */
export function adjSub(a: AdjointVar, b: AdjointVar): AdjointVar {
  const c = adjVar(a.value - b.value);
  c.parents = [a, b];
  c.backwardFn = () => {
    a.adjoint += c.adjoint;
    b.adjoint -= c.adjoint;
  };
  return c;
}

/**
 * Multiplication: c = a * b
 * dc/da = b, dc/db = a
 */
export function adjMul(a: AdjointVar, b: AdjointVar): AdjointVar {
  const c = adjVar(a.value * b.value);
  c.parents = [a, b];
  c.backwardFn = () => {
    a.adjoint += c.adjoint * b.value;
    b.adjoint += c.adjoint * a.value;
  };
  return c;
}

/**
 * Division: c = a / b
 * dc/da = 1/b, dc/db = -a/b²
 */
export function adjDiv(a: AdjointVar, b: AdjointVar): AdjointVar {
  const c = adjVar(a.value / b.value);
  c.parents = [a, b];
  c.backwardFn = () => {
    a.adjoint += c.adjoint / b.value;
    b.adjoint -= (c.adjoint * a.value) / (b.value * b.value);
  };
  return c;
}

/**
 * Exponential: c = exp(a)
 * dc/da = exp(a) = c
 */
export function adjExp(a: AdjointVar): AdjointVar {
  const c = adjVar(Math.exp(a.value));
  c.parents = [a];
  c.backwardFn = () => {
    a.adjoint += c.adjoint * c.value;
  };
  return c;
}

/**
 * Natural logarithm: c = ln(a)
 * dc/da = 1/a
 */
export function adjLog(a: AdjointVar): AdjointVar {
  const c = adjVar(Math.log(a.value));
  c.parents = [a];
  c.backwardFn = () => {
    a.adjoint += c.adjoint / a.value;
  };
  return c;
}

/**
 * Square root: c = sqrt(a)
 * dc/da = 1/(2*sqrt(a))
 */
export function adjSqrt(a: AdjointVar): AdjointVar {
  const c = adjVar(Math.sqrt(a.value));
  c.parents = [a];
  c.backwardFn = () => {
    a.adjoint += c.adjoint / (2 * c.value);
  };
  return c;
}

/**
 * Power: c = a^b
 * dc/da = b * a^(b-1), dc/db = a^b * ln(a)
 */
export function adjPow(a: AdjointVar, b: AdjointVar): AdjointVar {
  const c = adjVar(Math.pow(a.value, b.value));
  c.parents = [a, b];
  c.backwardFn = () => {
    a.adjoint += c.adjoint * b.value * Math.pow(a.value, b.value - 1);
    b.adjoint += c.adjoint * c.value * Math.log(a.value);
  };
  return c;
}

/**
 * Maximum: c = max(a, b)
 * dc/da = 1 if a > b else 0, dc/db = 1 if b > a else 0
 */
export function adjMax(a: AdjointVar, b: AdjointVar): AdjointVar {
  const c = adjVar(Math.max(a.value, b.value));
  c.parents = [a, b];
  c.backwardFn = () => {
    if (a.value > b.value) a.adjoint += c.adjoint;
    else if (b.value > a.value) b.adjoint += c.adjoint;
    else {
      // At non-differentiable point, split gradient
      a.adjoint += c.adjoint * 0.5;
      b.adjoint += c.adjoint * 0.5;
    }
  };
  return c;
}

/**
 * Minimum: c = min(a, b)
 */
export function adjMin(a: AdjointVar, b: AdjointVar): AdjointVar {
  const c = adjVar(Math.min(a.value, b.value));
  c.parents = [a, b];
  c.backwardFn = () => {
    if (a.value < b.value) a.adjoint += c.adjoint;
    else if (b.value < a.value) b.adjoint += c.adjoint;
    else {
      a.adjoint += c.adjoint * 0.5;
      b.adjoint += c.adjoint * 0.5;
    }
  };
  return c;
}

/**
 * Conditional: c = condition ? a : b
 * Gradient flows through chosen branch
 */
export function adjSelect(
  cond: boolean,
  a: AdjointVar,
  b: AdjointVar,
): AdjointVar {
  const c = adjVar(cond ? a.value : b.value);
  c.backwardFn = () => {
    if (cond) a.adjoint += c.adjoint;
    else b.adjoint += c.adjoint;
  };
  return c;
}

/**
 * Smooth maximum (softplus approximation): c = log(exp(a) + exp(b))
 * Differentiable everywhere
 */
export function adjSoftMax(a: AdjointVar, b: AdjointVar): AdjointVar {
  const expA = adjExp(a);
  const expB = adjExp(b);
  const sum = adjAdd(expA, expB);
  const c = adjLog(sum);
  return c;
}

/**
 * Smooth indicator: σ(x) = 1/(1+exp(-kx)) ≈ 1_{x>0}
 * k controls sharpness
 */
export function adjSigmoid(a: AdjointVar, k: number = 100): AdjointVar {
  const kVar = adjConst(k);
  const negA = adjMul(kVar, adjMul(adjConst(-1), a)); // -k*a
  const expNegA = adjExp(negA);
  const one = adjConst(1);
  const denom = adjAdd(one, expNegA);
  return adjDiv(one, denom);
}

/**
 * Black-Scholes formula with AAD for Greeks
 * Computes all Greeks in a single backward pass
 */
export interface BSInputs {
  S0: number; // Spot
  K: number; // Strike
  r: number; // Rate
  q: number; // Dividend
  sigma: number; // Volatility
  T: number; // Time
}

export interface BSGreeks {
  price: number;
  delta: number;
  gamma: number;
  vega: number;
  rho: number;
  theta: number;
  vanna: number; // d²/dS dσ
  volga: number; // d²/dσ²
}

export function blackScholesAAD(inputs: BSInputs, isCall: boolean): BSGreeks {
  // Create adjoint variables for all inputs
  const S0 = adjVar(inputs.S0);
  const K = adjVar(inputs.K);
  const r = adjVar(inputs.r);
  const q = adjVar(inputs.q);
  const sigma = adjVar(inputs.sigma);
  const T = adjVar(inputs.T);

  // Constants
  const half = adjConst(0.5);
  const one = adjConst(1);
  const two = adjConst(2);

  // d1 = (ln(S0/K) + (r - q + σ²/2)T) / (σ√T)
  const logTerm = adjLog(adjDiv(S0, K));
  const sigmaSq = adjMul(sigma, sigma);
  const sigmaSqHalf = adjMul(sigmaSq, half);
  const drift = adjAdd(adjSub(r, q), sigmaSqHalf);
  const driftT = adjMul(drift, T);
  const num = adjAdd(logTerm, driftT);

  const sqrtT = adjSqrt(T);
  const sigmaSqrtT = adjMul(sigma, sqrtT);
  const d1 = adjDiv(num, sigmaSqrtT);

  // d2 = d1 - σ√T
  const d2 = adjSub(d1, sigmaSqrtT);

  // N(d1), N(d2) using approximation
  const Nd1 = adjNormalCDF(d1);
  const Nd2 = adjNormalCDF(d2);

  // Discount factors
  const negRT = adjMul(adjMul(adjConst(-1), r), T);
  const discR = adjExp(negRT);

  const negQT = adjMul(adjMul(adjConst(-1), q), T);
  const discQ = adjExp(negQT);

  // Price = S0 * e^{-qT} * N(d1) - K * e^{-rT} * N(d2)  (call)
  // Price = K * e^{-rT} * N(-d2) - S0 * e^{-qT} * N(-d1) (put)

  const S0discQ = adjMul(S0, discQ);
  const KdiscR = adjMul(K, discR);

  let price: AdjointVar;
  if (isCall) {
    const term1 = adjMul(S0discQ, Nd1);
    const term2 = adjMul(KdiscR, Nd2);
    price = adjSub(term1, term2);
  } else {
    const nNd2 = adjSub(one, Nd2);
    const nNd1 = adjSub(one, Nd1);
    const term1 = adjMul(KdiscR, nNd2);
    const term2 = adjMul(S0discQ, nNd1);
    price = adjSub(term1, term2);
  }

  // Backward pass
  price.adjoint = 1;
  runBackward(price);

  return {
    price: price.value,
    delta: S0.adjoint,
    gamma: 0, // Would need second-order AAD
    vega: sigma.adjoint,
    rho: r.adjoint,
    theta: -T.adjoint, // θ = -dV/dT
    vanna: 0,
    volga: 0,
  };
}

/**
 * Run reverse-mode backward pass in exact reverse topological order.
 */
function runBackward(root: AdjointVar): void {
  const topo: AdjointVar[] = [];
  const visited = new Set<AdjointVar>();
  const visit = (node: AdjointVar) => {
    if (visited.has(node)) return;
    visited.add(node);
    if (node.parents) {
      for (const p of node.parents) visit(p);
    }
    topo.push(node);
  };
  visit(root);
  for (let i = topo.length - 1; i >= 0; i--) {
    topo[i]!.backwardFn();
  }
}

/**
 * Exact standard normal CDF primitive with analytical PDF derivative dN(x)/dx = n(x).
 * Properly handles both x >= 0 and x < 0 (Abramowitz & Stegun 26.2.17).
 */
function adjNormalCDF(x: AdjointVar): AdjointVar {
  const xv = x.value;
  const p = 0.2316419;
  const b1 = 0.31938153;
  const b2 = -0.356563782;
  const b3 = 1.781477937;
  const b4 = -1.821255978;
  const b5 = 1.330274429;
  const absX = Math.abs(xv);
  const t = 1 / (1 + p * absX);
  const poly = ((((b5 * t + b4) * t + b3) * t + b2) * t + b1) * t;
  const phi = Math.exp(-0.5 * xv * xv) / Math.sqrt(2 * Math.PI);
  const tail = phi * poly;
  const cdfVal = xv >= 0 ? 1 - tail : tail;

  const c = adjVar(cdfVal);
  c.parents = [x];
  c.backwardFn = () => {
    x.adjoint += c.adjoint * phi;
  };
  return c;
}

/**
 * Absolute value with AAD
 */
function adjAbs(x: AdjointVar): AdjointVar {
  const c = adjVar(Math.abs(x.value));
  c.parents = [x];
  c.backwardFn = () => {
    if (x.value > 0) x.adjoint += c.adjoint;
    else if (x.value < 0) x.adjoint -= c.adjoint;
    else x.adjoint += 0; // Subgradient at 0
  };
  return c;
}

/**
 * Tape-based AAD for large-scale computations
 * Records operations for efficient backward pass
 */
export interface TapeEntry {
  op: string;
  inputs: number[]; // Indices of input variables
  output: number; // Index of output variable
  derivatives: number[]; // Derivatives w.r.t each input
}

export class AADTape {
  private variables: number[] = [];
  private adjoints: number[] = [];
  private tape: TapeEntry[] = [];

  constructor() {
    this.variables = [];
    this.adjoints = [];
    this.tape = [];
  }

  /** Create a new variable and return its index */
  create(value: number): number {
    const idx = this.variables.length;
    this.variables.push(value);
    this.adjoints.push(0);
    return idx;
  }

  /** Get variable value */
  get(idx: number): number {
    return this.variables[idx]!;
  }

  /** Get variable adjoint */
  getAdjoint(idx: number): number {
    return this.adjoints[idx]!;
  }

  /** Set variable adjoint */
  setAdjoint(idx: number, value: number): void {
    this.adjoints[idx] = value;
  }

  /** Add to adjoint (for accumulation) */
  addAdjoint(idx: number, value: number): void {
    this.adjoints[idx]! += value;
  }

  /** Record binary operation */
  recordBinary(
    op: string,
    a: number,
    b: number,
    out: number,
    da: number,
    db: number,
  ): void {
    this.tape.push({ op, inputs: [a, b], output: out, derivatives: [da, db] });
  }

  /** Record unary operation */
  recordUnary(op: string, a: number, out: number, da: number): void {
    this.tape.push({ op, inputs: [a], output: out, derivatives: [da] });
  }

  /** Run backward pass */
  backward(outputIdx: number): void {
    this.adjoints[outputIdx] = 1;

    // Reverse tape
    for (let i = this.tape.length - 1; i >= 0; i--) {
      const entry = this.tape[i]!;
      const outAdj = this.adjoints[entry.output]!;

      if (outAdj === 0) continue;

      for (let j = 0; j < entry.inputs.length; j++) {
        const deriv = entry.derivatives[j]!;
        const inputIdx = entry.inputs[j]!;
        this.adjoints[inputIdx]! += outAdj * deriv;
      }
    }
  }

  /** Clear tape for reuse */
  clear(): void {
    this.tape = [];
  }

  /** Reset adjoints */
  resetAdjoints(): void {
    this.adjoints.fill(0);
  }
}

/**
 * Convenience functions for tape-based operations
 */
export function tapeAdd(tape: AADTape, a: number, b: number): number {
  const out = tape.create(tape.get(a) + tape.get(b));
  tape.recordBinary("add", a, b, out, 1, 1);
  return out;
}

export function tapeMul(tape: AADTape, a: number, b: number): number {
  const out = tape.create(tape.get(a) * tape.get(b));
  tape.recordBinary("mul", a, b, out, tape.get(b), tape.get(a));
  return out;
}

export function tapeExp(tape: AADTape, a: number): number {
  const val = tape.get(a);
  const out = tape.create(Math.exp(val));
  tape.recordUnary("exp", a, out, Math.exp(val));
  return out;
}

export function tapeLog(tape: AADTape, a: number): number {
  const val = tape.get(a);
  const out = tape.create(Math.log(val));
  tape.recordUnary("log", a, out, 1 / val);
  return out;
}

export function tapeSqrt(tape: AADTape, a: number): number {
  const val = tape.get(a);
  const out = tape.create(Math.sqrt(val));
  tape.recordUnary("sqrt", a, out, 1 / (2 * Math.sqrt(val)));
  return out;
}

export function tapeMax(tape: AADTape, a: number, b: number): number {
  const va = tape.get(a);
  const vb = tape.get(b);
  const out = tape.create(Math.max(va, vb));
  const da = va > vb ? 1 : va === vb ? 0.5 : 0;
  const db = vb > va ? 1 : va === vb ? 0.5 : 0;
  tape.recordBinary("max", a, b, out, da, db);
  return out;
}

/**
 * Example: Monte Carlo with AAD for path-dependent options
 * (Asian, Barrier, Lookback, etc.)
 */
export interface PathDependentPayoff {
  (path: number[], params: BSInputs): number;
}

export function asianCallPayoff(path: number[], params: BSInputs): number {
  const avg = path.reduce((a, b) => a + b, 0) / path.length;
  return Math.max(0, avg - params.K);
}

/**
 * AAD for path-dependent payoff with discrete monitoring
 */
export async function pathDependentAAD(
  payoff: PathDependentPayoff,
  params: BSInputs,
  nSteps: number,
  nPaths: number,
  seed?: number,
): Promise<BSGreeks> {
  const tape = new AADTape();
  const { createRNG } = await import("../random/rng");
  const rng = seed !== undefined ? createRNG(seed) : createRNG();

  // This is a conceptual implementation
  // Full implementation would tape the entire path generation
  // and payoff computation for each path

  return {
    price: 0,
    delta: 0,
    gamma: 0,
    vega: 0,
    rho: 0,
    theta: 0,
    vanna: 0,
    volga: 0,
  };
}

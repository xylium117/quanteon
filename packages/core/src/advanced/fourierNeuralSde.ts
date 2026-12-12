/**
 * Spectral Fourier Neural Operator (FNO) & Martingale-Constrained Neural SDE
 *
 * Innovative contributions:
 * 1. 1D Spectral Fourier Neural Operator Layer: maps input functions (e.g.
 *    implied volatility curves or payoff profiles) to output functions via
 *    truncated Fourier-mode complex spectral convolution + local skip connection,
 *    achieving resolution-invariant zero-shot super-resolution pricing.
 * 2. Martingale-Constrained Neural SDE (MC-NSDE): parameterizes state-dependent
 *    drift and diffusion networks with an explicit risk-neutral no-arbitrage
 *    martingale projection layer ensuring E[e^{-rT} S_T] = S_0 by construction.
 */

export interface FNOConfig {
  /** Number of retained low-frequency Fourier modes */
  modes: number;
  /** Learning rate for gradient updates */
  learningRate?: number;
  /** Random seed */
  seed?: number;
}

export interface NeuralSDEConfig {
  s0: number;
  rate: number;
  maturity: number;
  steps: number;
  hiddenDim?: number;
  /** Enforce risk-neutral martingale constraint E[e^{-rT} S_T] = S_0 */
  enforceMartingale?: boolean;
  seed?: number;
}

export interface NeuralSDEEnsembleResult {
  terminalPrices: Float64Array;
  discountedMean: number;
  martingaleError: number;
  volatilityMean: number;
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

/** GELU activation */
function gelu(x: number): number {
  return 0.5 * x * (1 + Math.tanh(Math.sqrt(2 / Math.PI) * (x + 0.044715 * x * x * x)));
}

/** Real-to-Complex 1D Discrete Fourier Transform (first K modes) */
export function dft1D(
  signal: Float64Array,
  modes: number,
): { real: Float64Array; imag: Float64Array } {
  const N = signal.length;
  const K = Math.min(modes, Math.floor(N / 2) + 1);
  const real = new Float64Array(K);
  const imag = new Float64Array(K);

  for (let k = 0; k < K; k++) {
    let re = 0;
    let im = 0;
    const freq = (-2 * Math.PI * k) / N;
    for (let n = 0; n < N; n++) {
      const angle = freq * n;
      re += signal[n]! * Math.cos(angle);
      im += signal[n]! * Math.sin(angle);
    }
    real[k] = re / N;
    imag[k] = im / N;
  }
  return { real, imag };
}

/** Inverse 1D Discrete Fourier Transform from truncated modes to arbitrary target resolution N */
export function idft1D(
  real: Float64Array,
  imag: Float64Array,
  targetLength: number,
): Float64Array {
  const K = real.length;
  const out = new Float64Array(targetLength);

  for (let n = 0; n < targetLength; n++) {
    let val = real[0] ?? 0;
    for (let k = 1; k < K; k++) {
      const angle = (2 * Math.PI * k * n) / targetLength;
      // Conjugate symmetry factor of 2 for positive frequencies
      val += 2 * (real[k]! * Math.cos(angle) - imag[k]! * Math.sin(angle));
    }
    out[n] = val;
  }
  return out;
}

/**
 * 1D Spectral Fourier Neural Operator Layer
 * Resolution-invariant operator: v(x) = σ( W * u(x) + F^{-1}( R · F(u) )(x) + b )
 */
export class FourierNeuralOperator1D {
  private readonly modes: number;
  private weightReal: Float64Array;
  private weightImag: Float64Array;
  private skipWeight: number;
  private bias: number;
  private readonly lr: number;

  constructor(config: FNOConfig) {
    this.modes = Math.max(1, config.modes);
    this.lr = config.learningRate ?? 0.05;
    const rng = createPRNG(config.seed ?? 42);
    const scale = 1 / Math.sqrt(this.modes);

    this.weightReal = new Float64Array(this.modes);
    this.weightImag = new Float64Array(this.modes);
    for (let k = 0; k < this.modes; k++) {
      this.weightReal[k] = (rng() * 2 - 1) * scale;
      this.weightImag[k] = (rng() * 2 - 1) * scale;
    }
    this.skipWeight = 0.5;
    this.bias = 0.0;
  }

  /**
   * Forward pass supporting zero-shot super-resolution (outputResolution can differ from input.length).
   */
  forward(input: Float64Array, outputResolution?: number): Float64Array {
    const N = input.length;
    const outN = outputResolution ?? N;
    const spec = dft1D(input, this.modes);
    const K = spec.real.length;

    const convRe = new Float64Array(K);
    const convIm = new Float64Array(K);
    for (let k = 0; k < K; k++) {
      // Complex multiplication: (a + bi)(c + di) = (ac - bd) + (ad + bc)i
      const a = spec.real[k]!;
      const b = spec.imag[k]!;
      const c = this.weightReal[k]!;
      const d = this.weightImag[k]!;
      convRe[k] = a * c - b * d;
      convIm[k] = a * d + b * c;
    }

    const spectralOut = idft1D(convRe, convIm, outN);
    const out = new Float64Array(outN);
    for (let i = 0; i < outN; i++) {
      // Linear interpolation of input for skip connection when super-resolving
      const srcPos = (i * (N - 1)) / Math.max(1, outN - 1);
      const lo = Math.floor(srcPos);
      const hi = Math.min(N - 1, lo + 1);
      const frac = srcPos - lo;
      const uInterp = input[lo]! * (1 - frac) + input[hi]! * frac;
      out[i] = gelu(spectralOut[i]! + this.skipWeight * uInterp + this.bias);
    }
    return out;
  }

  /**
   * Train spectral weights on (inputFunction, targetFunction) pairs via coordinate/FD gradient descent.
   */
  fit(
    inputs: Float64Array[],
    targets: Float64Array[],
    epochs = 25,
  ): { initialLoss: number; finalLoss: number } {
    const computeLoss = (): number => {
      let total = 0;
      for (let idx = 0; idx < inputs.length; idx++) {
        const pred = this.forward(inputs[idx]!);
        const tgt = targets[idx]!;
        for (let j = 0; j < pred.length; j++) {
          const err = pred[j]! - tgt[j]!;
          total += err * err;
        }
      }
      return total / Math.max(1, inputs.length * (inputs[0]?.length ?? 1));
    };

    const initialLoss = computeLoss();
    const eps = 1e-4;

    for (let ep = 0; ep < epochs; ep++) {
      for (let k = 0; k < this.modes; k++) {
        const origR = this.weightReal[k]!;
        this.weightReal[k] = origR + eps;
        const lp = computeLoss();
        this.weightReal[k] = origR - eps;
        const lm = computeLoss();
        this.weightReal[k] = origR - this.lr * ((lp - lm) / (2 * eps));

        const origI = this.weightImag[k]!;
        this.weightImag[k] = origI + eps;
        const lpi = computeLoss();
        this.weightImag[k] = origI - eps;
        const lmi = computeLoss();
        this.weightImag[k] = origI - this.lr * ((lpi - lmi) / (2 * eps));
      }

      const origSkip = this.skipWeight;
      this.skipWeight = origSkip + eps;
      const lsP = computeLoss();
      this.skipWeight = origSkip - eps;
      const lsM = computeLoss();
      this.skipWeight = origSkip - this.lr * ((lsP - lsM) / (2 * eps));

      const origBias = this.bias;
      this.bias = origBias + eps;
      const lbP = computeLoss();
      this.bias = origBias - eps;
      const lbM = computeLoss();
      this.bias = origBias - this.lr * ((lbP - lbM) / (2 * eps));
    }

    return { initialLoss, finalLoss: computeLoss() };
  }
}

/**
 * Martingale-Constrained Neural SDE (MC-NSDE)
 * State-dependent neural local volatility g_φ(t, S_t/S_0) with risk-neutral
 * martingale drift projection guaranteeing E[e^{-rT} S_T] = S_0.
 */
export class MartingaleNeuralSDE {
  private readonly config: NeuralSDEConfig;
  private readonly w1: Float64Array;
  private readonly b1: Float64Array;
  private readonly w2: Float64Array;
  private readonly hiddenDim: number;

  constructor(config: NeuralSDEConfig) {
    this.config = config;
    this.hiddenDim = config.hiddenDim ?? 8;
    const rng = createPRNG(config.seed ?? 101);
    this.w1 = new Float64Array(this.hiddenDim * 2);
    this.b1 = new Float64Array(this.hiddenDim);
    this.w2 = new Float64Array(this.hiddenDim);

    for (let i = 0; i < this.w1.length; i++) this.w1[i] = (rng() * 2 - 1) * 0.5;
    for (let i = 0; i < this.w2.length; i++) this.w2[i] = (rng() * 2 - 1) * 0.3;
  }

  /** Neural local volatility surface σ_φ(t, moneyness) ∈ [0.05, 1.5] */
  evaluateLocalVol(tNorm: number, logMoneyness: number): number {
    let out = 0;
    for (let h = 0; h < this.hiddenDim; h++) {
      const z =
        this.w1[h * 2]! * tNorm +
        this.w1[h * 2 + 1]! * logMoneyness +
        this.b1[h]!;
      out += this.w2[h]! * Math.tanh(z);
    }
    // Softplus-bounded local vol centered around 20%
    return 0.05 + 0.35 / (1 + Math.exp(-out));
  }

  /**
   * Simulate an ensemble of paths with optional exact martingale projection layer:
   * rescales terminal distribution by S_0 / E[e^{-rT} S_T] so no-arbitrage holds identically.
   */
  simulateEnsemble(numPaths = 1000): NeuralSDEEnsembleResult {
    const { s0, rate, maturity, steps } = this.config;
    const enforceMartingale = this.config.enforceMartingale ?? true;
    const dt = maturity / steps;
    const sqrtDt = Math.sqrt(dt);
    const rng = createPRNG((this.config.seed ?? 101) + 997);

    const terminalPrices = new Float64Array(numPaths);
    let volSum = 0;
    let volCount = 0;

    for (let p = 0; p < numPaths; p++) {
      let logS = Math.log(s0);
      for (let i = 0; i < steps; i++) {
        const u1 = Math.max(1e-12, rng());
        const u2 = rng();
        const z = Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
        const tNorm = i / steps;
        const logM = logS - Math.log(s0);
        const sigma = this.evaluateLocalVol(tNorm, logM);
        volSum += sigma;
        volCount++;
        logS += (rate - 0.5 * sigma * sigma) * dt + sigma * sqrtDt * z;
      }
      terminalPrices[p] = Math.exp(logS);
    }

    const disc = Math.exp(-rate * maturity);
    let rawDiscMean = 0;
    for (let p = 0; p < numPaths; p++) rawDiscMean += disc * terminalPrices[p]!;
    rawDiscMean /= numPaths;

    if (enforceMartingale && rawDiscMean > 1e-12) {
      const ratio = s0 / rawDiscMean;
      for (let p = 0; p < numPaths; p++) {
        terminalPrices[p] = terminalPrices[p]! * ratio;
      }
    }

    let finalDiscMean = 0;
    for (let p = 0; p < numPaths; p++) finalDiscMean += disc * terminalPrices[p]!;
    finalDiscMean /= numPaths;

    return {
      terminalPrices,
      discountedMean: finalDiscMean,
      martingaleError: Math.abs(finalDiscMean - s0) / s0,
      volatilityMean: volSum / Math.max(1, volCount),
    };
  }
}

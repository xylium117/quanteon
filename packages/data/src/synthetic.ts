/**
 * @quanteon/data - 3.4 Synthetic Data Generation
 *
 * Deterministic, seeded generators for:
 * - Geometric Brownian Motion (GBM) OHLCV bars
 * - Heston Stochastic Volatility bars
 * - Merton Jump-Diffusion bars
 * - Hawkes Self-Exciting tick arrivals
 * - Stationary Block Bootstrap return resampling
 */

import { MarketBar, MarketTick } from "./types";

/** Deterministic Mulberry32 PRNG */
export class SeededPRNG {
  private state: number;

  constructor(seed = 42) {
    this.state = seed >>> 0;
  }

  next(): number {
    let t = (this.state += 0x6d2b79f5);
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }

  /** Box-Muller standard normal */
  nextGaussian(): number {
    const u1 = Math.max(1e-12, this.next());
    const u2 = this.next();
    return Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
  }

  /** Poisson random variate (Knuth) */
  nextPoisson(lambda: number): number {
    if (lambda <= 0) return 0;
    const L = Math.exp(-lambda);
    let k = 0;
    let p = 1;
    do {
      k++;
      p *= this.next();
    } while (p > L);
    return k - 1;
  }
}

export interface SyntheticBarParams {
  symbol: string;
  startDate: Date;
  steps: number;
  intervalMs: number;
  initialPrice: number;
  /** Annualized drift */
  mu: number;
  /** Annualized volatility */
  sigma: number;
  baseVolume?: number;
  seed?: number;
}

export interface HestonSyntheticParams extends SyntheticBarParams {
  /** Initial variance v0 */
  v0: number;
  /** Mean reversion speed kappa */
  kappa: number;
  /** Long-run variance theta */
  theta: number;
  /** Vol of vol xi */
  xi: number;
  /** Spot-vol correlation rho */
  rho: number;
}

export interface MertonJumpParams extends SyntheticBarParams {
  /** Annualized jump intensity lambda */
  jumpIntensity: number;
  /** Mean log jump size */
  jumpMean: number;
  /** Std dev of log jump size */
  jumpStd: number;
}

export interface HawkesTickParams {
  symbol: string;
  startTime: Date;
  durationMs: number;
  initialPrice: number;
  /** Baseline intensity (events per second) */
  mu: number;
  /** Self-excitation jump alpha */
  alpha: number;
  /** Exponential decay beta (beta > alpha for stationarity) */
  beta: number;
  tickSize?: number;
  seed?: number;
}

export class SyntheticDataGenerator {
  /** Generate exact GBM OHLCV bars */
  static generateGBM(params: SyntheticBarParams): MarketBar[] {
    const rng = new SeededPRNG(params.seed ?? 42);
    const dt = params.intervalMs / (365.25 * 24 * 60 * 60 * 1000);
    const sqrtDt = Math.sqrt(dt);
    const drift = (params.mu - 0.5 * params.sigma * params.sigma) * dt;
    const bars: MarketBar[] = [];
    let price = params.initialPrice;
    const baseVol = params.baseVolume ?? 10_000;

    for (let i = 0; i < params.steps; i++) {
      const open = price;
      const z = rng.nextGaussian();
      const close = open * Math.exp(drift + params.sigma * sqrtDt * z);
      const intraSpread = Math.abs(rng.nextGaussian()) * params.sigma * sqrtDt * 0.5;
      const high = Math.max(open, close) * (1 + intraSpread);
      const low = Math.min(open, close) * Math.max(0.01, 1 - intraSpread);
      const volume = Math.max(1, Math.round(baseVol * (0.7 + 0.6 * rng.next())));

      bars.push({
        symbol: params.symbol,
        timestamp: new Date(params.startDate.getTime() + i * params.intervalMs),
        open,
        high,
        low,
        close,
        volume,
        source: "synthetic-gbm",
      });
      price = close;
    }

    return bars;
  }

  /** Generate Heston stochastic volatility OHLCV bars (Full Truncation Euler) */
  static generateHeston(params: HestonSyntheticParams): MarketBar[] {
    const rng = new SeededPRNG(params.seed ?? 42);
    const dt = params.intervalMs / (365.25 * 24 * 60 * 60 * 1000);
    const sqrtDt = Math.sqrt(dt);
    const bars: MarketBar[] = [];
    let price = params.initialPrice;
    let v = params.v0;
    const baseVol = params.baseVolume ?? 10_000;
    const rhoBar = Math.sqrt(Math.max(0, 1 - params.rho * params.rho));

    for (let i = 0; i < params.steps; i++) {
      const open = price;
      const z1 = rng.nextGaussian();
      const z2 = rng.nextGaussian();
      const w1 = z1;
      const w2 = params.rho * z1 + rhoBar * z2;

      const vPos = Math.max(0, v);
      const sqrtV = Math.sqrt(vPos);
      const close = open * Math.exp((params.mu - 0.5 * vPos) * dt + sqrtV * sqrtDt * w1);
      v = v + params.kappa * (params.theta - vPos) * dt + params.xi * sqrtV * sqrtDt * w2;

      const intra = Math.abs(rng.nextGaussian()) * sqrtV * sqrtDt * 0.5;
      bars.push({
        symbol: params.symbol,
        timestamp: new Date(params.startDate.getTime() + i * params.intervalMs),
        open,
        high: Math.max(open, close) * (1 + intra),
        low: Math.min(open, close) * Math.max(0.01, 1 - intra),
        close,
        volume: Math.max(1, Math.round(baseVol * (0.7 + 0.6 * rng.next()))),
        source: "synthetic-heston",
      });
      price = close;
    }

    return bars;
  }

  /** Generate Merton Jump-Diffusion OHLCV bars */
  static generateMertonJumpDiffusion(params: MertonJumpParams): MarketBar[] {
    const rng = new SeededPRNG(params.seed ?? 42);
    const dt = params.intervalMs / (365.25 * 24 * 60 * 60 * 1000);
    const sqrtDt = Math.sqrt(dt);
    const k = Math.exp(params.jumpMean + 0.5 * params.jumpStd * params.jumpStd) - 1;
    const drift = (params.mu - params.jumpIntensity * k - 0.5 * params.sigma * params.sigma) * dt;
    const bars: MarketBar[] = [];
    let price = params.initialPrice;
    const baseVol = params.baseVolume ?? 10_000;

    for (let i = 0; i < params.steps; i++) {
      const open = price;
      const z = rng.nextGaussian();
      const nJumps = rng.nextPoisson(params.jumpIntensity * dt);
      let jumpSum = 0;
      for (let j = 0; j < nJumps; j++) {
        jumpSum += params.jumpMean + params.jumpStd * rng.nextGaussian();
      }
      const close = open * Math.exp(drift + params.sigma * sqrtDt * z + jumpSum);
      const intra = Math.abs(rng.nextGaussian()) * params.sigma * sqrtDt * 0.5;

      bars.push({
        symbol: params.symbol,
        timestamp: new Date(params.startDate.getTime() + i * params.intervalMs),
        open,
        high: Math.max(open, close) * (1 + intra),
        low: Math.min(open, close) * Math.max(0.01, 1 - intra),
        close,
        volume: Math.max(1, Math.round(baseVol * (0.7 + 0.6 * rng.next()))),
        source: "synthetic-merton",
      });
      price = close;
    }

    return bars;
  }

  /**
   * Generate clustered order-flow ticks via Ogata's thinning algorithm for a 1D Hawkes process.
   */
  static generateHawkesTicks(params: HawkesTickParams): MarketTick[] {
    const rng = new SeededPRNG(params.seed ?? 42);
    const ticks: MarketTick[] = [];
    const horizonSec = params.durationMs / 1000;
    const tickSize = params.tickSize ?? 0.01;

    let t = 0;
    let lambda = params.mu;
    let price = params.initialPrice;

    while (t < horizonSec) {
      const lambdaBar = lambda;
      const u = Math.max(1e-12, rng.next());
      const dt = -Math.log(u) / Math.max(1e-9, lambdaBar);
      t += dt;
      if (t >= horizonSec) break;

      // Decay intensity to t
      lambda = params.mu + (lambda - params.mu) * Math.exp(-params.beta * dt);
      const d = rng.next();
      if (d * lambdaBar <= lambda) {
        // Accepted event
        lambda += params.alpha;
        const isBuy = rng.next() >= 0.5;
        price = Math.max(tickSize, price + (isBuy ? tickSize : -tickSize));
        ticks.push({
          symbol: params.symbol,
          timestamp: new Date(params.startTime.getTime() + Math.round(t * 1000)),
          price: Math.round(price / tickSize) * tickSize,
          size: 100 * (1 + Math.floor(rng.next() * 10)),
          side: isBuy ? "Buy" : "Sell",
          source: "synthetic-hawkes",
        });
      }
    }

    return ticks;
  }

  /**
   * Circular block bootstrap on historical MarketBars to preserve autocorrelation & volatility clustering.
   */
  static blockBootstrapBars(
    historicalBars: MarketBar[],
    outputSteps: number,
    blockSize = 10,
    seed = 42,
  ): MarketBar[] {
    if (historicalBars.length < 2 || outputSteps <= 0) return [];
    const rng = new SeededPRNG(seed);

    const logReturns: number[] = [];
    for (let i = 1; i < historicalBars.length; i++) {
      const prev = historicalBars[i - 1]!.close;
      const curr = historicalBars[i]!.close;
      logReturns.push(prev > 0 && curr > 0 ? Math.log(curr / prev) : 0);
    }

    const intervalMs =
      historicalBars[1]!.timestamp.getTime() - historicalBars[0]!.timestamp.getTime();
    const startTs = historicalBars[0]!.timestamp.getTime();
    const symbol = historicalBars[0]!.symbol;
    let price = historicalBars[0]!.close;

    const result: MarketBar[] = [];
    while (result.length < outputSteps) {
      const startIdx = Math.floor(rng.next() * logReturns.length);
      for (let b = 0; b < blockSize && result.length < outputSteps; b++) {
        const ret = logReturns[(startIdx + b) % logReturns.length]!;
        const open = price;
        const close = open * Math.exp(ret);
        const i = result.length;
        result.push({
          symbol,
          timestamp: new Date(startTs + i * intervalMs),
          open,
          high: Math.max(open, close),
          low: Math.min(open, close),
          close,
          volume: historicalBars[(startIdx + b) % historicalBars.length]!.volume,
          source: "synthetic-bootstrap",
        });
        price = close;
      }
    }

    return result;
  }
}

/**
 * @quanteon/backtest - Per-Venue Transaction Cost Calibration
 *
 * Calibrates Almgren-Chriss, Square-Root, and Transient Impact models
 * from historical execution observations per trading venue.
 */

import {
  AlmgrenChrissModel,
  AlmgrenChrissParams,
  CompositeTransactionCostModel,
  CostModelParams,
  DEFAULT_COST_PARAMS,
  SquareRootModel,
  SquareRootParams,
  TransactionCostCalculator,
  TransientImpactModel,
  TransientImpactParams,
} from "./transactionCosts";

/** Historical execution observation for calibration */
export interface VenueObservation {
  venue: string;
  symbol: string;
  timestamp: Date;
  /** Executed order size (shares/contracts) */
  orderSize: number;
  /** Average daily volume for the symbol */
  dailyVolume: number;
  /** Daily return volatility (decimal, e.g. 0.02) */
  volatility: number;
  /** Quoted bid-ask spread in basis points */
  spreadBps: number;
  /** Realized total slippage/impact in basis points (signed positive for cost) */
  realizedImpactBps: number;
  /** Execution duration in seconds */
  durationSeconds: number;
  /** Optional maker fee in bps (negative = rebate) */
  makerFeeBps?: number;
  /** Optional taker fee in bps */
  takerFeeBps?: number;
  /** Whether the execution was maker */
  isMaker?: boolean;
}

/** Calibrated parameters for a specific venue */
export interface VenueCalibratedParams {
  venue: string;
  sampleCount: number;
  squareRoot: SquareRootParams;
  almgrenChriss: Partial<AlmgrenChrissParams>;
  transientImpact: Partial<TransientImpactParams>;
  makerFeeBps: number;
  takerFeeBps: number;
  avgSpreadBps: number;
  rSquared: number;
  rmseBps: number;
  calibratedAt: Date;
}

/** Calibration configuration options */
export interface CalibrationConfig {
  /** Minimum observations required for log-log regression */
  minObservations: number;
  /** Default exponent beta when sample size is insufficient */
  defaultBeta: number;
  /** Default permanent/temporary impact ratio */
  defaultPermanentShare: number;
  /** Regularization ridge term for OLS stability */
  ridgeLambda: number;
}

export const DEFAULT_CALIBRATION_CONFIG: CalibrationConfig = {
  minObservations: 5,
  defaultBeta: 0.5,
  defaultPermanentShare: 0.25,
  ridgeLambda: 1e-8,
};

/**
 * Per-Venue Transaction Cost Calibrator
 */
export class VenueCostCalibrator {
  private readonly config: CalibrationConfig;

  constructor(config: Partial<CalibrationConfig> = {}) {
    this.config = { ...DEFAULT_CALIBRATION_CONFIG, ...config };
  }

  /**
   * Calibrate Square-Root impact model:
   *   excessImpact = alpha * volatility * (Q / V)^beta
   * where excessImpact = max(0, realizedImpact - 0.5 * spread).
   */
  calibrateSquareRoot(observations: VenueObservation[]): {
    params: SquareRootParams;
    rSquared: number;
    rmseBps: number;
  } {
    if (observations.length === 0) {
      return {
        params: {
          alpha: 0.1,
          beta: this.config.defaultBeta,
          dailyVolume: 1_000_000,
          volatility: 0.02,
          spreadCostBps: 5,
        },
        rSquared: 0,
        rmseBps: 0,
      };
    }

    const avgDailyVolume =
      observations.reduce((s, o) => s + Math.max(1, o.dailyVolume), 0) /
      observations.length;
    const avgVolatility =
      observations.reduce((s, o) => s + Math.max(1e-6, o.volatility), 0) /
      observations.length;
    const avgSpreadBps =
      observations.reduce((s, o) => s + Math.max(0, o.spreadBps), 0) /
      observations.length;

    // Collect valid points for log-log OLS:
    // y_i = ln(excessImpactDecimal / sigma_i) = ln(alpha) + beta * ln(Q_i / V_i)
    const xs: number[] = [];
    const ys: number[] = [];

    for (const obs of observations) {
      const participation = Math.max(1e-9, obs.orderSize / Math.max(1, obs.dailyVolume));
      const excessBps = obs.realizedImpactBps - 0.5 * obs.spreadBps;
      const excessDecimal = excessBps / 10000;
      const sigma = Math.max(1e-6, obs.volatility);

      if (excessDecimal > 1e-8 && participation > 0) {
        xs.push(Math.log(participation));
        ys.push(Math.log(excessDecimal / sigma));
      }
    }

    let alpha = 0.1;
    let beta = this.config.defaultBeta;

    if (xs.length >= this.config.minObservations) {
      const { slope, intercept } = this.ordinaryLeastSquares(xs, ys);
      beta = Math.min(1.5, Math.max(0.1, slope));
      alpha = Math.min(5.0, Math.max(0.001, Math.exp(intercept)));
    } else if (xs.length > 0) {
      // With few points, fix beta = defaultBeta and estimate alpha from geometric mean
      beta = this.config.defaultBeta;
      let sumLogAlpha = 0;
      for (let i = 0; i < xs.length; i++) {
        sumLogAlpha += ys[i]! - beta * xs[i]!;
      }
      alpha = Math.min(5.0, Math.max(0.001, Math.exp(sumLogAlpha / xs.length)));
    }

    // Evaluate R^2 and RMSE in bps across all observations
    const actuals = observations.map((o) => o.realizedImpactBps);
    const predictions = observations.map((o) => {
      const part = Math.max(0, o.orderSize / Math.max(1, o.dailyVolume));
      const impactBps =
        alpha * Math.max(1e-6, o.volatility) * Math.pow(part, beta) * 10000;
      return 0.5 * o.spreadBps + impactBps;
    });

    const { rSquared, rmse } = this.computeFitMetrics(actuals, predictions);

    return {
      params: {
        alpha,
        beta,
        dailyVolume: avgDailyVolume,
        volatility: avgVolatility,
        spreadCostBps: avgSpreadBps,
      },
      rSquared,
      rmseBps: rmse,
    };
  }

  /**
   * Calibrate Almgren-Chriss permanent (gamma) and temporary (eta) impact parameters.
   * Model: impact_decimal ≈ gamma * Q + eta * (Q / T_days)
   */
  calibrateAlmgrenChriss(
    observations: VenueObservation[],
  ): Partial<AlmgrenChrissParams> {
    if (observations.length === 0) {
      return { permanentImpact: 0.0001, temporaryImpact: 0.001 };
    }

    const avgDailyVolume =
      observations.reduce((s, o) => s + Math.max(1, o.dailyVolume), 0) /
      observations.length;
    const avgVolatility =
      observations.reduce((s, o) => s + Math.max(1e-6, o.volatility), 0) /
      observations.length;

    // 2-variable OLS: y = gamma * x1 + eta * x2
    // where x1 = Q / V (normalized size), x2 = (Q / V) / max(T_days, 1e-4)
    let s11 = this.config.ridgeLambda;
    let s12 = 0;
    let s22 = this.config.ridgeLambda;
    let s1y = 0;
    let s2y = 0;

    const tradingDaySeconds = 6.5 * 3600;
    for (const obs of observations) {
      const qNorm = obs.orderSize / Math.max(1, obs.dailyVolume);
      const tDays = Math.max(1e-4, obs.durationSeconds / tradingDaySeconds);
      const rateNorm = qNorm / tDays;
      const y = Math.max(0, (obs.realizedImpactBps - 0.5 * obs.spreadBps) / 10000);

      s11 += qNorm * qNorm;
      s12 += qNorm * rateNorm;
      s22 += rateNorm * rateNorm;
      s1y += qNorm * y;
      s2y += rateNorm * y;
    }

    const det = s11 * s22 - s12 * s12;
    let gamma = 0.0001;
    let eta = 0.001;

    if (Math.abs(det) > 1e-18) {
      const rawGamma = (s22 * s1y - s12 * s2y) / det;
      const rawEta = (s11 * s2y - s12 * s1y) / det;
      gamma = Math.max(1e-6, rawGamma);
      eta = Math.max(1e-6, rawEta);
    }

    return {
      permanentImpact: gamma,
      temporaryImpact: eta,
      dailyVolume: avgDailyVolume,
      volatility: avgVolatility,
    };
  }

  /**
   * Calibrate Transient Impact parameters (permanentImpact, initialImpact, decayTime).
   */
  calibrateTransientImpact(
    observations: VenueObservation[],
  ): Partial<TransientImpactParams> {
    if (observations.length === 0) {
      return { permanentImpact: 0.0001, initialImpact: 0.001, decayTime: 60 };
    }

    const ac = this.calibrateAlmgrenChriss(observations);
    const avgDuration =
      observations.reduce((s, o) => s + Math.max(1, o.durationSeconds), 0) /
      observations.length;

    return {
      permanentImpact: ac.permanentImpact ?? 0.0001,
      initialImpact: ac.temporaryImpact ?? 0.001,
      decayTime: Math.max(1, avgDuration * 0.5),
      dailyVolume: ac.dailyVolume ?? 1_000_000,
      volatility: ac.volatility ?? 0.02,
    };
  }

  /**
   * Calibrate all cost models for a single venue.
   */
  calibrateVenue(
    venue: string,
    observations: VenueObservation[],
  ): VenueCalibratedParams {
    const venueObs = observations.filter((o) => o.venue === venue);
    const sqrt = this.calibrateSquareRoot(venueObs);
    const ac = this.calibrateAlmgrenChriss(venueObs);
    const transient = this.calibrateTransientImpact(venueObs);

    const makerObs = venueObs.filter((o) => o.makerFeeBps !== undefined);
    const takerObs = venueObs.filter((o) => o.takerFeeBps !== undefined);

    const makerFeeBps =
      makerObs.length > 0
        ? makerObs.reduce((s, o) => s + (o.makerFeeBps ?? 0), 0) /
          makerObs.length
        : 0;
    const takerFeeBps =
      takerObs.length > 0
        ? takerObs.reduce((s, o) => s + (o.takerFeeBps ?? 0), 0) /
          takerObs.length
        : 2.0;

    return {
      venue,
      sampleCount: venueObs.length,
      squareRoot: sqrt.params,
      almgrenChriss: ac,
      transientImpact: transient,
      makerFeeBps,
      takerFeeBps,
      avgSpreadBps: sqrt.params.spreadCostBps,
      rSquared: sqrt.rSquared,
      rmseBps: sqrt.rmseBps,
      calibratedAt: new Date(),
    };
  }

  /**
   * Calibrate all venues present in the observation dataset.
   */
  calibrateAllVenues(
    observations: VenueObservation[],
  ): Map<string, VenueCalibratedParams> {
    const venues = new Set(observations.map((o) => o.venue));
    const result = new Map<string, VenueCalibratedParams>();
    for (const venue of venues) {
      result.set(venue, this.calibrateVenue(venue, observations));
    }
    return result;
  }

  /**
   * Build a CompositeTransactionCostModel configured from calibrated venue parameters.
   */
  createModelForVenue(
    calibrated: VenueCalibratedParams,
    costOverrides: Partial<CostModelParams> = {},
  ): CompositeTransactionCostModel {
    const acParams: AlmgrenChrissParams = {
      permanentImpact: calibrated.almgrenChriss.permanentImpact ?? 0.0001,
      temporaryImpact: calibrated.almgrenChriss.temporaryImpact ?? 0.001,
      riskAversion: calibrated.almgrenChriss.riskAversion ?? 1e-6,
      timeHorizon: calibrated.almgrenChriss.timeHorizon ?? 1,
      numPeriods: calibrated.almgrenChriss.numPeriods ?? 10,
      initialHoldings: calibrated.almgrenChriss.initialHoldings ?? 10_000,
      volatility: calibrated.almgrenChriss.volatility ?? calibrated.squareRoot.volatility,
      dailyVolume: calibrated.almgrenChriss.dailyVolume ?? calibrated.squareRoot.dailyVolume,
    };

    const transientParams: TransientImpactParams = {
      permanentImpact: calibrated.transientImpact.permanentImpact ?? 0.0001,
      decayTime: calibrated.transientImpact.decayTime ?? 60,
      initialImpact: calibrated.transientImpact.initialImpact ?? 0.001,
      dailyVolume: calibrated.transientImpact.dailyVolume ?? calibrated.squareRoot.dailyVolume,
      volatility: calibrated.transientImpact.volatility ?? calibrated.squareRoot.volatility,
    };

    const model = new CompositeTransactionCostModel(
      { ...DEFAULT_COST_PARAMS, ...costOverrides },
      acParams,
      calibrated.squareRoot,
      transientParams,
    );
    model.setActiveModel("square-root");
    return model;
  }

  private ordinaryLeastSquares(
    xs: number[],
    ys: number[],
  ): { slope: number; intercept: number } {
    const n = xs.length;
    const meanX = xs.reduce((a, b) => a + b, 0) / n;
    const meanY = ys.reduce((a, b) => a + b, 0) / n;

    let num = 0;
    let den = this.config.ridgeLambda;
    for (let i = 0; i < n; i++) {
      const dx = xs[i]! - meanX;
      num += dx * (ys[i]! - meanY);
      den += dx * dx;
    }

    const slope = num / den;
    const intercept = meanY - slope * meanX;
    return { slope, intercept };
  }

  private computeFitMetrics(
    actuals: number[],
    predictions: number[],
  ): { rSquared: number; rmse: number } {
    if (actuals.length === 0) return { rSquared: 0, rmse: 0 };
    const mean = actuals.reduce((a, b) => a + b, 0) / actuals.length;
    let ssRes = 0;
    let ssTot = 0;
    for (let i = 0; i < actuals.length; i++) {
      const err = actuals[i]! - predictions[i]!;
      ssRes += err * err;
      const diff = actuals[i]! - mean;
      ssTot += diff * diff;
    }
    const rmse = Math.sqrt(ssRes / actuals.length);
    const rSquared = ssTot > 1e-12 ? Math.max(0, 1 - ssRes / ssTot) : 1;
    return { rSquared, rmse };
  }
}

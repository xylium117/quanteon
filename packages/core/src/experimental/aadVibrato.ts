/**
 * Hybrid AAD–Vibrato Greeks engine for discontinuous payoffs.
 */

import { SeededRng } from "../baselines";

export interface VibratoParams {
  s0: number;
  strike: number;
  rate: number;
  vol: number;
  maturity: number;
  steps: number;
}

export interface VibratoGreeks {
  price: number;
  delta: number;
  vega: number;
  deltaStdError: number;
}

export function digitalCallAadVibrato(
  p: VibratoParams,
  paths: number,
  seed = 42,
): VibratoGreeks {
  const rng = new SeededRng(seed);
  const dt = p.maturity / p.steps;
  const sqrtDt = Math.sqrt(dt);
  const disc = Math.exp(-p.rate * p.maturity);

  let sumP = 0;
  let sumD = 0;
  let sumDSq = 0;
  let sumV = 0;

  for (let i = 0; i < paths; i++) {
    let logS = Math.log(p.s0);
    let dLogSdSigma = 0;
    const driftDt = (p.rate - 0.5 * p.vol * p.vol) * dt;
    for (let s = 0; s < p.steps - 1; s++) {
      const [z] = rng.nextNormalPair();
      logS += driftDt + p.vol * sqrtDt * z;
      dLogSdSigma += -p.vol * dt + sqrtDt * z;
    }

    const mu = logS + driftDt;
    const std = Math.max(p.vol * sqrtDt, 1e-12);
    const dMuDS0 = 1 / p.s0;
    const dMuDSigma = dLogSdSigma - p.vol * dt;
    const dStdDSigma = sqrtDt;

    const [z] = rng.nextNormalPair();
    const payP = Math.exp(mu + std * z) > p.strike ? disc : 0;
    const payM = Math.exp(mu - std * z) > p.strike ? disc : 0;
    const payoff = 0.5 * (payP + payM);
    const dMu = 0.5 * (payP * (z / std) + payM * (-z / std));
    const dStd = 0.5 * (payP + payM) * ((z * z - 1) / std);

    const delta = dMu * dMuDS0;
    const vega = dMu * dMuDSigma + dStd * dStdDSigma;

    sumP += payoff;
    sumD += delta;
    sumDSq += delta * delta;
    sumV += vega;
  }

  const meanD = sumD / paths;
  const varD = Math.max(0, sumDSq / paths - meanD * meanD);
  return {
    price: sumP / paths,
    delta: meanD,
    vega: sumV / paths,
    deltaStdError: Math.sqrt(varD / paths),
  };
}

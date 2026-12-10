/**
 * Experiment Comparison - Statistical comparison and distribution overlay utilities
 */

import { experimentDB } from "./store";
import type {
  ExperimentModel,
  SimulationResults,
  OutputResults,
  DescriptiveStatistics,
  ExperimentComparison,
  ComparisonMetric,
  DistributionOverlay,
  StoredExperiment,
} from "../types";

/**
 * Compare multiple experiments by their simulation results (internal implementation)
 */
export function compareExperimentsByObjects(
  experiments: StoredExperiment[],
  variableId?: string,
): ExperimentComparison {
  const experimentIds = experiments.map((e) => e.id);
  const metrics: ComparisonMetric[] = [];
  const distributionOverlays: DistributionOverlay[] = [];

  // Get the output variables to compare
  const outputsToCompare = variableId
    ? experiments.flatMap(
        (exp) =>
          exp.results?.outputs.filter((o) => o.variableId === variableId) || [],
      )
    : experiments.flatMap((exp) => exp.results?.outputs || []);

  // Group by variable ID
  const outputsByVariable = new Map<string, OutputResults[]>();
  for (const output of outputsToCompare) {
    const existing = outputsByVariable.get(output.variableId) || [];
    existing.push(output);
    outputsByVariable.set(output.variableId, existing);
  }

  // Compare each variable
  for (const [varId, outputs] of outputsByVariable) {
    if (outputs.length < 2) continue;

    const variableName = outputs[0]!.variableName;
    const variableSymbol = outputs[0]!.variableSymbol;

    // Basic statistics comparison
    metrics.push(
      createComparisonMetric(
        `${variableName} - Mean`,
        outputs,
        (o) => o.statistics.mean,
      ),
      createComparisonMetric(
        `${variableName} - Median`,
        outputs,
        (o) => o.statistics.median,
      ),
      createComparisonMetric(
        `${variableName} - Std Dev`,
        outputs,
        (o) => o.statistics.standardDeviation,
      ),
      createComparisonMetric(
        `${variableName} - Variance`,
        outputs,
        (o) => o.statistics.variance,
      ),
      createComparisonMetric(
        `${variableName} - Min`,
        outputs,
        (o) => o.statistics.min,
      ),
      createComparisonMetric(
        `${variableName} - Max`,
        outputs,
        (o) => o.statistics.max,
      ),
      createComparisonMetric(
        `${variableName} - Skewness`,
        outputs,
        (o) => o.statistics.skewness,
      ),
      createComparisonMetric(
        `${variableName} - Kurtosis`,
        outputs,
        (o) => o.statistics.kurtosis,
      ),
      createComparisonMetric(`${variableName} - CV`, outputs, (o) =>
        o.statistics.mean !== 0
          ? o.statistics.standardDeviation / Math.abs(o.statistics.mean)
          : 0,
      ),
      createComparisonMetric(
        `${variableName} - 95% CI Width`,
        outputs,
        (o) =>
          o.statistics.confidenceInterval.upper -
          o.statistics.confidenceInterval.lower,
      ),
      createComparisonMetric(
        `${variableName} - Q1`,
        outputs,
        (o) => o.statistics.q1,
      ),
      createComparisonMetric(
        `${variableName} - Q3`,
        outputs,
        (o) => o.statistics.q3,
      ),
      createComparisonMetric(
        `${variableName} - IQR`,
        outputs,
        (o) => o.statistics.iqr,
      ),
    );

    // Distribution overlays
    for (const output of outputs) {
      distributionOverlays.push({
        experimentId: output.variableId, // This will be overridden below
        variableId: varId,
        histogram: output.histogram,
        pdf: output.histogram.density,
      });
    }

    // Fix experimentId in overlays
    for (let i = 0; i < outputs.length; i++) {
      const overlayIndex = distributionOverlays.length - outputs.length + i;
      distributionOverlays[overlayIndex]!.experimentId = experimentIds[i]!;
    }
  }

  // Add experiment-level metrics
  for (const exp of experiments) {
    if (!exp.results) continue;
    const results = exp.results!;

    metrics.push(
      createComparisonMetric(
        "Iterations Completed",
        [results],
        (r) => r.iterationsCompleted,
      ),
      createComparisonMetric(
        "Execution Time (ms)",
        [results],
        (r) => r.executionTimeMs,
      ),
      createComparisonMetric(
        "Sampling Method",
        [results],
        (r) => r.config.samplingMethod as unknown as number,
      ),
    );
  }

  return {
    experimentIds,
    metrics,
    distributionOverlays,
  };
}

function createComparisonMetric<
  T extends { experimentId?: string; variableId?: string },
>(
  name: string,
  outputs: T[],
  extractor: (output: T) => number,
): ComparisonMetric {
  const values: Record<string, number> = {};
  for (const output of outputs) {
    const id = output.experimentId || output.variableId || "unknown";
    values[id] = extractor(output);
  }
  return { name, values };
}

/**
 * Statistical comparison of results across experiments
 */
export function statisticalComparison(
  results: SimulationResults[],
  variableId: string,
): ComparisonMetrics {
  const outputs = results
    .map((r) => r.outputs.find((o) => o.variableId === variableId))
    .filter((o): o is OutputResults => o !== undefined);

  if (outputs.length < 2) {
    throw new Error(
      "Need at least 2 experiments with the same output variable for comparison",
    );
  }

  const stats = outputs.map((o) => o.statistics);
  const samples = outputs.map((o) => o.samples);

  // Pairwise statistical tests
  const pairwiseTests: PairwiseTest[] = [];
  for (let i = 0; i < outputs.length; i++) {
    for (let j = i + 1; j < outputs.length; j++) {
      pairwiseTests.push({
        experimentA: outputs[i]!.variableId, // Would need experiment ID
        experimentB: outputs[j]!.variableId,
        tTest: performTTest(samples[i]!, samples[j]!),
        ksTest: performKSTest(samples[i]!, samples[j]!),
        mwTest: performMannWhitneyTest(samples[i]!, samples[j]!),
      });
    }
  }

  // Effect sizes
  const effectSizes: EffectSize[] = [];
  for (let i = 0; i < outputs.length; i++) {
    for (let j = i + 1; j < outputs.length; j++) {
      effectSizes.push({
        experimentA: outputs[i]!.variableId,
        experimentB: outputs[j]!.variableId,
        cohenD: calculateCohenD(samples[i]!, samples[j]!),
        hedgesG: calculateHedgesG(samples[i]!, samples[j]!),
        cliffDelta: calculateCliffDelta(samples[i]!, samples[j]!),
      });
    }
  }

  // Summary statistics
  const summary = {
    variableId,
    variableName: outputs[0]!.variableName,
    experimentCount: outputs.length,
    meanRange: {
      min: Math.min(...stats.map((s) => s.mean)),
      max: Math.max(...stats.map((s) => s.mean)),
    },
    stdRange: {
      min: Math.min(...stats.map((s) => s.standardDeviation)),
      max: Math.max(...stats.map((s) => s.standardDeviation)),
    },
    significantDifferences: pairwiseTests.filter((t) => t.tTest.pValue < 0.05)
      .length,
  };

  return {
    summary,
    pairwiseTests,
    effectSizes,
    descriptiveStats: stats.map((s, i) => ({
      experimentId: outputs[i]!.variableId,
      ...s,
    })),
  };
}

/**
 * Create distribution overlays for visual comparison
 */
export function distributionOverlay(
  experiments: StoredExperiment[],
  variableId: string,
): DistributionOverlay[] {
  const overlays: DistributionOverlay[] = [];

  for (const exp of experiments) {
    if (!exp.results) continue;

    const output = exp.results.outputs.find((o) => o.variableId === variableId);
    if (!output) continue;

    overlays.push({
      experimentId: exp.id,
      variableId,
      histogram: output.histogram,
      pdf: output.histogram.density,
    });
  }

  return overlays;
}

// ============================================================================
// Statistical Test Implementations
// ============================================================================

interface PairwiseTest {
  experimentA: string;
  experimentB: string;
  tTest: TTestResult;
  ksTest: KSTestResult;
  mwTest: MWTestResult;
}

interface TTestResult {
  tStatistic: number;
  pValue: number;
  degreesOfFreedom: number;
  meanDifference: number;
  confidenceInterval: { lower: number; upper: number };
}

interface KSTestResult {
  statistic: number;
  pValue: number;
}

interface MWTestResult {
  statistic: number;
  pValue: number;
}

interface EffectSize {
  experimentA: string;
  experimentB: string;
  cohenD: number;
  hedgesG: number;
  cliffDelta: number;
}

export interface ComparisonMetrics {
  summary: {
    variableId: string;
    variableName: string;
    experimentCount: number;
    meanRange: { min: number; max: number };
    stdRange: { min: number; max: number };
    significantDifferences: number;
  };
  pairwiseTests: PairwiseTest[];
  effectSizes: EffectSize[];
  descriptiveStats: Array<DescriptiveStatistics & { experimentId: string }>;
}

function mean(arr: number[]): number {
  return arr.reduce((a, b) => a + b, 0) / arr.length;
}

function variance(arr: number[], sampleMean?: number): number {
  const m = sampleMean ?? mean(arr);
  return arr.reduce((sum, x) => sum + (x - m) ** 2, 0) / (arr.length - 1);
}

function stdDev(arr: number[]): number {
  return Math.sqrt(variance(arr));
}

function performTTest(sample1: number[], sample2: number[]): TTestResult {
  const n1 = sample1.length;
  const n2 = sample2.length;
  const mean1 = mean(sample1);
  const mean2 = mean(sample2);
  const var1 = variance(sample1, mean1);
  const var2 = variance(sample2, mean2);

  // Welch's t-test (unequal variances)
  const tStat = (mean1 - mean2) / Math.sqrt(var1 / n1 + var2 / n2);
  const df =
    (var1 / n1 + var2 / n2) ** 2 /
    ((var1 / n1) ** 2 / (n1 - 1) + (var2 / n2) ** 2 / (n2 - 1));

  // Two-tailed p-value approximation using Student's t-distribution
  const pValue = 2 * (1 - studentTCDF(Math.abs(tStat), df));

  // Confidence interval for mean difference
  const se = Math.sqrt(var1 / n1 + var2 / n2);
  const tCrit = studentTQuantile(0.975, df);
  const margin = tCrit * se;
  const meanDiff = mean1 - mean2;

  return {
    tStatistic: tStat,
    pValue,
    degreesOfFreedom: df,
    meanDifference: meanDiff,
    confidenceInterval: { lower: meanDiff - margin, upper: meanDiff + margin },
  };
}

function performKSTest(sample1: number[], sample2: number[]): KSTestResult {
  // Two-sample Kolmogorov-Smirnov test
  const sorted1 = [...sample1].sort((a, b) => a - b);
  const sorted2 = [...sample2].sort((a, b) => a - b);

  let i = 0;
  let j = 0;
  let d = 0;
  const n1 = sorted1.length;
  const n2 = sorted2.length;

  while (i < n1 && j < n2) {
    const f1 = (i + 1) / n1;
    const f2 = (j + 1) / n2;
    d = Math.max(d, Math.abs(f1 - f2));

    if (sorted1[i]! < sorted2[j]!) {
      i++;
    } else if (sorted1[i]! > sorted2[j]!) {
      j++;
    } else {
      i++;
      j++;
    }
  }

  // Remaining elements
  while (i < n1) {
    const f1 = (i + 1) / n1;
    const f2 = j / n2;
    d = Math.max(d, Math.abs(f1 - f2));
    i++;
  }
  while (j < n2) {
    const f1 = i / n1;
    const f2 = (j + 1) / n2;
    d = Math.max(d, Math.abs(f1 - f2));
    j++;
  }

  // Approximate p-value
  const en = Math.sqrt((n1 * n2) / (n1 + n2));
  const pValue = 2 * Math.exp(-2 * d * d * en * en);

  return { statistic: d, pValue: Math.min(1, pValue) };
}

function performMannWhitneyTest(
  sample1: number[],
  sample2: number[],
): MWTestResult {
  const n1 = sample1.length;
  const n2 = sample2.length;

  // Combine and rank
  const combined = [
    ...sample1.map((v) => ({ value: v, group: 1 })),
    ...sample2.map((v) => ({ value: v, group: 2 })),
  ].sort((a, b) => a.value - b.value);

  // Handle ties
  const ranks = new Array(combined.length);
  let i = 0;
  while (i < combined.length) {
    let j = i;
    while (j < combined.length && combined[j]!.value === combined[i]!.value)
      j++;
    const avgRank = (i + 1 + j) / 2;
    for (let k = i; k < j; k++) ranks[k] = avgRank;
    i = j;
  }

  // Sum of ranks for group 1
  const r1 = combined
    .map((_, idx) => (combined[idx]!.group === 1 ? ranks[idx]! : 0))
    .reduce((a, b) => a + b, 0);

  // U statistic
  const u1 = r1 - (n1 * (n1 + 1)) / 2;
  const u2 = n1 * n2 - u1;
  const u = Math.min(u1, u2);

  // Normal approximation for large samples
  const meanU = (n1 * n2) / 2;
  const stdU = Math.sqrt((n1 * n2 * (n1 + n2 + 1)) / 12);
  const z = (u - meanU) / stdU;

  // Two-tailed p-value
  const pValue = 2 * (1 - normalCDF(Math.abs(z)));

  return { statistic: u, pValue };
}

function calculateCohenD(sample1: number[], sample2: number[]): number {
  const n1 = sample1.length;
  const n2 = sample2.length;
  const mean1 = mean(sample1);
  const mean2 = mean(sample2);
  const var1 = variance(sample1, mean1);
  const var2 = variance(sample2, mean2);

  // Pooled standard deviation
  const pooledSD = Math.sqrt(
    ((n1 - 1) * var1 + (n2 - 1) * var2) / (n1 + n2 - 2),
  );
  return (mean1 - mean2) / pooledSD;
}

function calculateHedgesG(sample1: number[], sample2: number[]): number {
  const d = calculateCohenD(sample1, sample2);
  const n1 = sample1.length;
  const n2 = sample2.length;
  const correction = 1 - 3 / (4 * (n1 + n2) - 9);
  return d * correction;
}

function calculateCliffDelta(sample1: number[], sample2: number[]): number {
  let greater = 0;
  let less = 0;

  for (const x of sample1) {
    for (const y of sample2) {
      if (x > y) greater++;
      else if (x < y) less++;
    }
  }

  const total = sample1.length * sample2.length;
  return (greater - less) / total;
}

// ============================================================================
// Statistical Distribution Functions
// ============================================================================

function normalCDF(x: number): number {
  // Approximation using error function
  return 0.5 * (1 + erf(x / Math.sqrt(2)));
}

function erf(x: number): number {
  // Abramowitz and Stegun approximation
  const a1 = 0.254829592;
  const a2 = -0.284496736;
  const a3 = 1.421413741;
  const a4 = -1.453152027;
  const a5 = 1.061405429;
  const p = 0.3275911;

  const sign = x < 0 ? -1 : 1;
  x = Math.abs(x);

  const t = 1 / (1 + p * x);
  const y =
    1 - ((((a5 * t + a4) * t + a3) * t + a2) * t + a1) * t * Math.exp(-x * x);
  return sign * y;
}

function studentTCDF(t: number, df: number): number {
  // Incomplete beta function approximation for Student's t CDF
  // Using symmetry: CDF(t) = 1 - 0.5 * I_{df/(df+t^2)}(df/2, 0.5) for t > 0
  if (t < 0) return 1 - studentTCDF(-t, df);
  if (df === Infinity) return normalCDF(t);

  const x = df / (df + t * t);
  const a = df / 2;
  const b = 0.5;
  const ibeta = incompleteBeta(x, a, b);
  return 1 - 0.5 * ibeta;
}

function studentTQuantile(p: number, df: number): number {
  // Approximation for t-distribution quantile
  if (df === Infinity) return normalQuantile(p);

  // Cornish-Fisher expansion
  const z = normalQuantile(p);
  const z2 = z * z;
  const z3 = z2 * z;
  const z4 = z3 * z;

  const z5 = z4 * z;
  const d1 = (z3 + z) / 4;
  const d2 = (5 * z4 + 16 * z2 + 3) / 96;
  const d3 = (3 * z5 + 19 * z3 + 17 * z) / 384;

  return z + d1 / df + d2 / (df * df) + d3 / (df * df * df);
}

function normalQuantile(p: number): number {
  // Acklam's approximation for normal quantile
  if (p <= 0 || p >= 1) throw new Error("p must be between 0 and 1");

  const a = [
    -3.969683028665376e1, 2.209460984245205e2, -2.759285104469687e2,
    1.38357751867269e2, -3.066479806614716e1, 2.506628277459239,
  ];
  const b = [
    -5.447609879822406e1, 1.615858368580409e2, -1.556989798598866e2,
    6.680131188771972e1, -1.328068155288572e1,
  ];
  const c = [
    -7.784894002430293e-3, -3.223964580411365e-1, -2.400758277161838,
    -2.549732539343734, 4.374664141464968, 2.938163982698783,
  ];
  const d = [
    7.784695709041462e-3, 3.224671290700398e-1, 2.445134137142996,
    3.754408661907416,
  ];

  const pLow = 0.02425;
  const pHigh = 1 - pLow;

  let q, r, x;

  if (p < pLow) {
    q = Math.sqrt(-2 * Math.log(p));
    x =
      (((((c[0]! * q + c[1]!) * q + c[2]!) * q + c[3]!) * q + c[4]!) * q +
        c[5]!) /
      ((((d[0]! * q + d[1]!) * q + d[2]!) * q + d[3]!) * q + 1);
  } else if (p <= pHigh) {
    q = p - 0.5;
    r = q * q;
    x =
      ((((((a[0]! * r + a[1]!) * r + a[2]!) * r + a[3]!) * r + a[4]!) * r +
        a[5]!) *
        q) /
      (((((b[0]! * r + b[1]!) * r + b[2]!) * r + b[3]!) * r + b[4]!) * r + 1);
  } else {
    q = Math.sqrt(-2 * Math.log(1 - p));
    x =
      -(
        ((((c[0]! * q + c[1]!) * q + c[2]!) * q + c[3]!) * q + c[4]!) * q +
        c[5]!
      ) /
      ((((d[0]! * q + d[1]!) * q + d[2]!) * q + d[3]!) * q + 1);
  }

  return x;
}

function incompleteBeta(x: number, a: number, b: number): number {
  // Regularized incomplete beta function I_x(a, b)
  // Using continued fraction approximation
  if (x <= 0) return 0;
  if (x >= 1) return 1;

  const bt = Math.exp(
    logGamma(a + b) -
      logGamma(a) -
      logGamma(b) +
      a * Math.log(x) +
      b * Math.log(1 - x),
  );

  if (x < (a + 1) / (a + b + 2)) {
    return (bt * betaCF(x, a, b)) / a;
  } else {
    return 1 - (bt * betaCF(1 - x, b, a)) / b;
  }
}

function betaCF(x: number, a: number, b: number): number {
  const maxIter = 200;
  const eps = 3e-7;
  const fpmin = 1e-30;

  let qab = a + b;
  let qap = a + 1;
  let qam = a - 1;
  let c = 1;
  let d = 1 - (qab * x) / qap;
  if (Math.abs(d) < fpmin) d = fpmin;
  d = 1 / d;
  let h = d;

  for (let m = 1; m <= maxIter; m++) {
    const m2 = 2 * m;
    let aa = (m * (b - m) * x) / ((qam + m2) * (a + m2));
    d = 1 + aa * d;
    if (Math.abs(d) < fpmin) d = fpmin;
    c = 1 + aa / c;
    if (Math.abs(c) < fpmin) c = fpmin;
    d = 1 / d;
    h *= d * c;
    aa = (-(a + m) * (qab + m) * x) / ((a + m2) * (qap + m2));
    d = 1 + aa * d;
    if (Math.abs(d) < fpmin) d = fpmin;
    c = 1 + aa / c;
    if (Math.abs(c) < fpmin) c = fpmin;
    d = 1 / d;
    const del = d * c;
    h *= del;
    if (Math.abs(del - 1) < eps) break;
  }

  return h;
}

function logGamma(x: number): number {
  // Lanczos approximation
  const cof = [
    76.18009172947146, -86.50532032941677, 24.01409824083091,
    -1.231739572450155, 0.1208650973866179e-2, -0.5395239384953e-5,
  ];
  let y = x;
  let tmp = x + 5.5;
  tmp -= (x + 0.5) * Math.log(tmp);
  let ser = 1.000000000190015;
  for (let j = 0; j < 6; j++) {
    ser += cof[j]! / ++y;
  }
  return Math.log((2.5066282746310005 * ser) / x) - tmp;
}

/**
 * Compare experiment configurations (without results)
 */
export function compareConfigurations(
  experiments: StoredExperiment[],
): ConfigurationComparison {
  const expIds = experiments.map((e) => e.id);

  return {
    experimentIds: expIds,
    variableComparison: compareVariables(experiments),
    parameterComparison: compareParameters(experiments),
    expressionComparison: compareExpressions(experiments),
    outputComparison: compareOutputs(experiments),
  };
}

function compareVariables(experiments: StoredExperiment[]): VariableComparison {
  const allVariables = new Map<
    string,
    Map<string, ExperimentModel["variables"][0]>
  >();

  for (const exp of experiments) {
    for (const v of exp.model.variables) {
      const varMap = allVariables.get(v.symbol) || new Map();
      varMap.set(exp.id, v);
      allVariables.set(v.symbol, varMap);
    }
  }

  const shared: string[] = [];
  const unique: Record<string, string[]> = {};

  for (const [symbol, varMap] of allVariables) {
    if (varMap.size === experiments.length) {
      // Check if all have same distribution and parameters
      const first = varMap.values().next().value!;
      const allSame = Array.from(varMap.values()).every(
        (v) =>
          v.distribution === first.distribution &&
          JSON.stringify(v.parameters) === JSON.stringify(first.parameters),
      );
      if (allSame) {
        shared.push(symbol);
      }
    } else {
      for (const [expId] of varMap) {
        unique[expId] = unique[expId] || [];
        unique[expId].push(symbol);
      }
    }
  }

  return {
    shared,
    unique,
    allVariables: Object.fromEntries(
      Array.from(allVariables.entries(), ([k, v]) => [
        k,
        Object.fromEntries(v),
      ]),
    ),
  };
}

function compareParameters(
  experiments: StoredExperiment[],
): ParameterComparison {
  const allParams = new Map<
    string,
    Map<string, ExperimentModel["parameters"][0]>
  >();

  for (const exp of experiments) {
    for (const p of exp.model.parameters) {
      const paramMap = allParams.get(p.symbol) || new Map();
      paramMap.set(exp.id, p);
      allParams.set(p.symbol, paramMap);
    }
  }

  const shared: string[] = [];
  const differing: Record<string, Record<string, number>> = {};
  const unique: Record<string, string[]> = {};

  for (const [symbol, paramMap] of allParams) {
    if (paramMap.size === experiments.length) {
      const first = paramMap.values().next().value!;
      const allSame = Array.from(paramMap.values()).every(
        (p) => p.value === first.value,
      );
      if (allSame) {
        shared.push(symbol);
      } else {
        differing[symbol] = {};
        for (const [expId, param] of paramMap) {
          differing[symbol][expId] = param.value;
        }
      }
    } else {
      for (const [expId] of paramMap) {
        unique[expId] = unique[expId] || [];
        unique[expId].push(symbol);
      }
    }
  }

  return { shared, differing, unique };
}

function compareExpressions(
  experiments: StoredExperiment[],
): ExpressionComparison {
  const allExprs = new Map<
    string,
    Map<string, ExperimentModel["expressions"][0]>
  >();

  for (const exp of experiments) {
    for (const e of exp.model.expressions) {
      const exprMap = allExprs.get(e.symbol) || new Map();
      exprMap.set(exp.id, e);
      allExprs.set(e.symbol, exprMap);
    }
  }

  const shared: string[] = [];
  const differing: Record<string, Record<string, string>> = {};
  const unique: Record<string, string[]> = {};

  for (const [symbol, exprMap] of allExprs) {
    if (exprMap.size === experiments.length) {
      const first = exprMap.values().next().value!;
      const allSame = Array.from(exprMap.values()).every(
        (e) => e.formula === first.formula,
      );
      if (allSame) {
        shared.push(symbol);
      } else {
        differing[symbol] = {};
        for (const [expId, expr] of exprMap) {
          differing[symbol][expId] = expr.formula;
        }
      }
    } else {
      for (const [expId] of exprMap) {
        unique[expId] = unique[expId] || [];
        unique[expId].push(symbol);
      }
    }
  }

  return { shared, differing, unique };
}

function compareOutputs(experiments: StoredExperiment[]): OutputComparison {
  const allOutputs = new Map<
    string,
    Map<string, ExperimentModel["outputVariables"][0]>
  >();

  for (const exp of experiments) {
    for (const o of exp.model.outputVariables) {
      const outMap = allOutputs.get(o.symbol) || new Map();
      outMap.set(exp.id, o);
      allOutputs.set(o.symbol, outMap);
    }
  }

  const shared: string[] = [];
  const unique: Record<string, string[]> = {};

  for (const [symbol, outMap] of allOutputs) {
    if (outMap.size === experiments.length) {
      shared.push(symbol);
    } else {
      for (const [expId] of outMap) {
        unique[expId] = unique[expId] || [];
        unique[expId].push(symbol);
      }
    }
  }

  return { shared, unique };
}

export interface ConfigurationComparison {
  experimentIds: string[];
  variableComparison: VariableComparison;
  parameterComparison: ParameterComparison;
  expressionComparison: ExpressionComparison;
  outputComparison: OutputComparison;
}

export interface VariableComparison {
  shared: string[];
  unique: Record<string, string[]>;
  allVariables: Record<string, Record<string, ExperimentModel["variables"][0]>>;
}

export interface ParameterComparison {
  shared: string[];
  differing: Record<string, Record<string, number>>;
  unique: Record<string, string[]>;
}

export interface ExpressionComparison {
  shared: string[];
  differing: Record<string, Record<string, string>>;
  unique: Record<string, string[]>;
}

export interface OutputComparison {
  shared: string[];
  unique: Record<string, string[]>;
}

// ============================================================================
// Task-specific API (matching the exact signatures from requirements)
// ============================================================================

/**
 * Compare experiments by their IDs - loads from storage and compares
 * @param ids - Array of experiment IDs to compare
 * @returns ExperimentComparison with metrics and distribution overlays
 */
export async function compareExperiments(
  ids: string[],
): Promise<ExperimentComparison> {
  const experiments: StoredExperiment[] = [];
  for (const id of ids) {
    const exp = await experimentDB.loadExperiment(id);
    if (exp) experiments.push(exp);
  }
  if (experiments.length === 0) {
    throw new Error("No valid experiments found for comparison");
  }
  return compareExperimentsByObjects(experiments);
}

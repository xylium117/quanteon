/**
 * One-At-A-Time (OAT) Local Sensitivity Analysis
 */

export interface OATResult {
  parameter: string;
  baseValue: number;
  lowValue: number;
  highValue: number;
  lowOutput: number;
  highOutput: number;
  baseOutput: number;
  swing: number;
}

export interface ParamRanges {
  [paramName: string]: { min: number; max: number };
}

export interface ModelFunction {
  (params: Record<string, number>): number;
}

/**
 * Perturbs a single parameter by a given factor
 */
export function perturbParameter(
  params: Record<string, number>,
  paramName: string,
  factor: number
): Record<string, number> {
  const newParams = { ...params };
  const baseValue = params[paramName];

  if (baseValue === 0) {
    newParams[paramName] = factor;
  } else {
    newParams[paramName] = baseValue * (1 + factor);
  }

  return newParams;
}

/**
 * Performs One-At-A-Time sensitivity analysis
 *
 * @param baseParams - Base parameter values
 * @param paramRanges - Parameter ranges { min, max } for each parameter
 * @param model - Model function that takes parameters and returns output
 * @param nSamples - Number of samples per parameter (default: 2 for low/high)
 * @returns Array of OATResult for each parameter
 */
export function oneAtATime(
  baseParams: Record<string, number>,
  paramRanges: ParamRanges,
  model: ModelFunction,
  nSamples: number = 2
): OATResult[] {
  const results: OATResult[] = [];
  const baseOutput = model(baseParams);

  for (const [paramName, range] of Object.entries(paramRanges)) {
    const baseValue = baseParams[paramName];
    const delta = (range.max - range.min) * 0.1; // 10% of range

    const lowValue = Math.max(range.min, baseValue - delta);
    const highValue = Math.min(range.max, baseValue + delta);

    const lowParams = { ...baseParams, [paramName]: lowValue };
    const highParams = { ...baseParams, [paramName]: highValue };

    const lowOutput = model(lowParams);
    const highOutput = model(highParams);

    const swing = Math.abs(highOutput - lowOutput);

    results.push({
      parameter: paramName,
      baseValue,
      lowValue,
      highValue,
      lowOutput,
      highOutput,
      baseOutput,
      swing,
    });
  }

  // Sort by swing magnitude descending
  return results.sort((a, b) => b.swing - a.swing);
}
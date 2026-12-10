/**
 * Entropy Regularization Objective Implementation
 * Objective: Maximize entropy of portfolio weights
 * Entropy = -Σ w_i log(w_i) for w_i > 0
 * Used for regularization and diversification
 */

import type {
  ObjectiveFunction,
  ObjectiveConfig,
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
} from '../types';

/**
 * Create entropy objective function
 * Maximizes: -Σ w_i log(w_i)
 * Temperature parameter controls strength of regularization
 */
export function createEntropyObjective(config: ObjectiveConfig): ObjectiveFunction {
  // Temperature parameter (higher = more uniform weights)
  const temperature = config.customParams?.temperature ?? 1.0;

  return {
    id: 'entropy',
    name: 'Entropy Regularization',
    type: 'entropy',
    config,
    direction: 'maximize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      let entropy = 0;
      for (let i = 0; i < weights.length; i++) {
        const w = weights[i];
        if (w > 0) {
          entropy -= w * Math.log(w);
        }
      }
      return temperature * entropy;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = new Float64Array(n);

      for (let i = 0; i < n; i++) {
        const w = weights[i];
        if (w > 0) {
          grad[i] = -temperature * (Math.log(w) + 1);
        } else {
          grad[i] = 0; // Subgradient at 0
        }
      }

      return grad;
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const hess = new Float64Array(n * n);

      for (let i = 0; i < n; i++) {
        const w = weights[i];
        if (w > 0) {
          hess[i * n + i] = -temperature / w;
        }
      }

      return hess;
    },

    isConvex(): boolean {
      // Negative entropy is convex, so maximizing entropy is concave
      return false;
    },
  };
}

/**
 * Create entropy-regularized mean-variance objective
 * Maximizes: w'μ - λ/2 * w'Σw + τ * H(w)
 * where H(w) = -Σ w_i log(w_i) is entropy
 */
export function createEntropyRegularizedMeanVarianceObjective(
  riskAversion: number = 1.0,
  temperature: number = 0.1
): ObjectiveFunction {
  return {
    id: 'entropy-regularized-mean-variance',
    name: 'Entropy-Regularized Mean-Variance',
    type: 'custom',
    config: { type: 'custom', riskAversion, customParams: { temperature } },
    direction: 'maximize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      const n = weights.length;

      // Mean-variance term
      let ret = 0;
      for (let i = 0; i < n; i++) {
        ret += weights[i] * expectedReturns[i];
      }

      let var_ = 0;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        var_ += weights[i] * sum;
      }

      // Entropy term
      let entropy = 0;
      for (let i = 0; i < n; i++) {
        const w = weights[i];
        if (w > 0) {
          entropy -= w * Math.log(w);
        }
      }

      return ret - 0.5 * riskAversion * var_ + temperature * entropy;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = new Float64Array(n);

      // Return gradient
      for (let i = 0; i < n; i++) {
        grad[i] = expectedReturns[i];
      }

      // Variance gradient: -λ * Σw
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        grad[i] -= riskAversion * sum;
      }

      // Entropy gradient: τ * (-log(w) - 1)
      for (let i = 0; i < n; i++) {
        const w = weights[i];
        if (w > 0) {
          grad[i] += temperature * (-Math.log(w) - 1);
        }
      }

      return grad;
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const hess = new Float64Array(n * n);

      // Variance hessian: -λ * Σ
      for (let i = 0; i < n * n; i++) {
        hess[i] = -riskAversion * covariance[i];
      }

      // Entropy hessian: -τ * diag(1/w)
      for (let i = 0; i < n; i++) {
        const w = weights[i];
        if (w > 0) {
          hess[i * n + i] -= temperature / w;
        }
      }

      return hess;
    },

    isConvex(): boolean {
      // The negative of this objective is convex if riskAversion > 0
      return riskAversion > 0;
    },
  };
}

/**
 * Create Tsallis entropy objective (generalization of Shannon entropy)
 * Tsallis entropy: (1 - Σ w_i^q) / (q - 1) for q > 0, q ≠ 1
 * As q → 1, converges to Shannon entropy
 */
export function createTsallisEntropyObjective(
  config: ObjectiveConfig
): ObjectiveFunction {
  const q = config.customParams?.q ?? 2.0; // Default to q=2 (quadratic entropy)

  return {
    id: 'tsallis-entropy',
    name: `Tsallis Entropy (q=${q})`,
    type: 'entropy',
    config: { ...config, customParams: { ...config.customParams, q } },
    direction: 'maximize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      if (Math.abs(q - 1) < 1e-10) {
        // Limit case: Shannon entropy
        let entropy = 0;
        for (let i = 0; i < weights.length; i++) {
          const w = weights[i];
          if (w > 0) {
            entropy -= w * Math.log(w);
          }
        }
        return entropy;
      }

      let sum = 0;
      for (let i = 0; i < weights.length; i++) {
        const w = weights[i];
        if (w > 0) {
          sum += Math.pow(w, q);
        }
      }
      return (1 - sum) / (q - 1);
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = new Float64Array(n);

      if (Math.abs(q - 1) < 1e-10) {
        // Shannon entropy gradient
        for (let i = 0; i < n; i++) {
          const w = weights[i];
          if (w > 0) {
            grad[i] = -(Math.log(w) + 1);
          }
        }
        return grad;
      }

      // Tsallis entropy gradient: -q * w_i^(q-1) / (q - 1)
      for (let i = 0; i < n; i++) {
        const w = weights[i];
        if (w > 0) {
          grad[i] = -q * Math.pow(w, q - 1) / (q - 1);
        }
      }

      return grad;
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const hess = new Float64Array(n * n);

      if (Math.abs(q - 1) < 1e-10) {
        // Shannon entropy hessian
        for (let i = 0; i < n; i++) {
          const w = weights[i];
          if (w > 0) {
            hess[i * n + i] = -1 / w;
          }
        }
        return hess;
      }

      // Tsallis entropy hessian: -q * (q-1) * w_i^(q-2) / (q-1) = -q * w_i^(q-2)
      for (let i = 0; i < n; i++) {
        const w = weights[i];
        if (w > 0) {
          hess[i * n + i] = -q * Math.pow(w, q - 2);
        }
      }

      return hess;
    },

    isConvex(): boolean {
      // Tsallis entropy is concave for q > 0
      return false;
    },
  };
}

/**
 * Create combined entropy + risk parity objective
 * Encourages both diversification (entropy) and equal risk contributions
 */
export function createEntropyRiskParityObjective(
  entropyWeight: number = 1.0,
  riskParityWeight: number = 1.0
): ObjectiveFunction {
  return {
    id: 'entropy-risk-parity',
    name: 'Entropy + Risk Parity',
    type: 'custom',
    config: {
      type: 'custom',
      customParams: { entropyWeight, riskParityWeight },
    },
    direction: 'maximize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      const n = weights.length;

      // Entropy term
      let entropy = 0;
      for (let i = 0; i < n; i++) {
        const w = weights[i];
        if (w > 0) {
          entropy -= w * Math.log(w);
        }
      }

      // Risk parity term (negative sum of squared deviations)
      let portVar = 0;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        portVar += weights[i] * sum;
      }

      if (portVar === 0) return entropyWeight * entropy;

      let riskParityObj = 0;
      const targetRC = 1 / n;
      for (let i = 0; i < n; i++) {
        let marginalRisk = 0;
        for (let j = 0; j < n; j++) {
          marginalRisk += covariance[i * n + j] * weights[j];
        }
        const rc = weights[i] * marginalRisk / portVar;
        const diff = rc - targetRC;
        riskParityObj -= diff * diff;
      }

      return entropyWeight * entropy + riskParityWeight * riskParityObj;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = new Float64Array(n);

      // Entropy gradient
      for (let i = 0; i < n; i++) {
        const w = weights[i];
        if (w > 0) {
          grad[i] += entropyWeight * (-Math.log(w) - 1);
        }
      }

      // Risk parity gradient
      let portVar = 0;
      const marginalRisk = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        marginalRisk[i] = sum;
        portVar += weights[i] * sum;
      }

      if (portVar > 0) {
        const riskContrib = new Float64Array(n);
        for (let i = 0; i < n; i++) {
          riskContrib[i] = weights[i] * marginalRisk[i] / portVar;
        }

        const targetRC = 1 / n;
        for (let k = 0; k < n; k++) {
          let sum = 0;
          for (let i = 0; i < n; i++) {
            const diff = riskContrib[i] - targetRC;
            if (diff === 0) continue;

            let dRC_dwk = 0;
            if (i === k) {
              dRC_dwk += marginalRisk[i] / portVar;
            }
            dRC_dwk += weights[i] * covariance[i * n + k] / portVar;
            dRC_dwk -= 2 * weights[i] * marginalRisk[i] * marginalRisk[k] / (portVar * portVar);

            sum += -2 * riskParityWeight * diff * dRC_dwk;
          }
          grad[k] += sum;
        }
      }

      return grad;
    },

    isConvex(): boolean {
      return false;
    },
  };
}
/**
 * Hierarchical Risk Parity (HRP) Implementation
 * Based on "Building Diversified Portfolios that Outperform Out-of-Sample"
 * by Marcos Lopez de Prado (2016)
 */

import type {
  Weights,
  CovarianceMatrix,
  ExpectedReturns,
  HRPConfig,
  HRPResult,
  ClusterTreeNode,
} from "./graphTypes";
import { DEFAULT_HRP_CONFIG } from "./graphTypes";
import {
  hierarchicalClustering,
  seriation,
  quasiDiagonalize,
  recursiveBisection,
  computeDistanceMatrix,
} from "./hierarchicalClustering";
import {
  asWeights,
  asCovarianceMatrix,
  asExpectedReturns,
} from "../../utils/linearAlgebra";

/**
 * Compute portfolio variance
 */
function portfolioVariance(weights: Weights, cov: CovarianceMatrix): number {
  const n = weights.length;
  let var_p = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += cov[i * n + j] * weights[j];
    }
    var_p += weights[i] * sum;
  }
  return var_p;
}

/**
 * Compute risk contributions
 */
function riskContributions(
  weights: Weights,
  cov: CovarianceMatrix,
): Float64Array {
  const n = weights.length;
  const rc = new Float64Array(n);
  const var_p = portfolioVariance(weights, cov);

  for (let i = 0; i < n; i++) {
    let mrc = 0; // Marginal risk contribution
    for (let j = 0; j < n; j++) {
      mrc += cov[i * n + j] * weights[j];
    }
    rc[i] = (weights[i] * mrc) / var_p;
  }
  return rc;
}

/**
 * Compute diversification ratio
 * DR = (w' * sigma) / sqrt(w' * Sigma * w)
 */
function diversificationRatio(weights: Weights, cov: CovarianceMatrix): number {
  const n = weights.length;
  let weightedVol = 0;
  for (let i = 0; i < n; i++) {
    weightedVol += weights[i] * Math.sqrt(Math.max(cov[i * n + i], 1e-12));
  }
  const portVol = Math.sqrt(Math.max(portfolioVariance(weights, cov), 1e-12));
  return weightedVol / portVol;
}

/**
 * Hierarchical Risk Parity (HRP) allocation
 *
 * Steps:
 * 1. Compute distance matrix from correlation/covariance
 * 2. Hierarchical clustering (agglomerative)
 * 3. Quasi-diagonalization (seriation)
 * 4. Recursive bisection for weight allocation
 */
export function hrpAllocation(
  cov: CovarianceMatrix,
  nAssets: number,
  config: Partial<HRPConfig> = {},
): HRPResult {
  const fullConfig = { ...DEFAULT_HRP_CONFIG, ...config };

  // Step 1 & 2: Hierarchical clustering
  const { tree, linkageMatrix } = hierarchicalClustering(
    cov,
    nAssets,
    fullConfig,
  );

  // Step 3: Seriation (quasi-diagonalization)
  const assetOrder = seriation(tree);
  const reorderedCov = quasiDiagonalize(cov, nAssets, assetOrder);

  // Step 4: Recursive bisection
  const weights = recursiveBisection(
    reorderedCov,
    nAssets,
    assetOrder,
    fullConfig.minClusterSize,
    fullConfig.regularization,
  );

  // Reorder weights back to original asset order
  const finalWeights = new Float64Array(nAssets);
  for (let i = 0; i < nAssets; i++) {
    finalWeights[assetOrder[i]] = weights[i];
  }

  // Compute risk contributions and diversification ratio
  const rc = riskContributions(asWeights(finalWeights), cov);
  const divRatio = diversificationRatio(asWeights(finalWeights), cov);

  // Generate cluster assignments at each level
  const clusterAssignments = generateClusterAssignments(tree, nAssets);

  return {
    weights: asWeights(finalWeights),
    clusterTree: tree,
    assetOrder,
    clusterAssignments,
    riskContributions: rc,
    diversificationRatio: divRatio,
  };
}

/**
 * Generate cluster assignments at each level of the hierarchy
 */
function generateClusterAssignments(
  tree: ClusterTreeNode,
  nAssets: number,
): number[][] {
  const assignments: number[][] = [];
  const maxDepth = getTreeDepth(tree);

  for (let depth = 0; depth <= maxDepth; depth++) {
    const levelAssignments = new Array(nAssets).fill(-1);
    assignClustersAtDepth(tree, depth, 0, levelAssignments);
    assignments.push(levelAssignments);
  }

  return assignments;
}

/**
 * Get maximum depth of cluster tree
 */
function getTreeDepth(node: ClusterTreeNode): number {
  if (node.left === null && node.right === null) {
    return 0;
  }
  return 1 + Math.max(getTreeDepth(node.left!), getTreeDepth(node.right!));
}

/**
 * Assign cluster labels at a specific depth
 */
function assignClustersAtDepth(
  node: ClusterTreeNode,
  targetDepth: number,
  currentDepth: number,
  assignments: number[],
): number {
  if (currentDepth === targetDepth) {
    const clusterId = node.index;
    for (const asset of node.assets) {
      assignments[asset] = clusterId;
    }
    return clusterId;
  }

  if (node.left === null && node.right === null) {
    return node.index;
  }

  const leftId = assignClustersAtDepth(
    node.left!,
    targetDepth,
    currentDepth + 1,
    assignments,
  );
  const rightId = assignClustersAtDepth(
    node.right!,
    targetDepth,
    currentDepth + 1,
    assignments,
  );

  return Math.min(leftId, rightId);
}

/**
 * HRP with expected returns (Mean-HRP)
 * Incorporates expected returns into the recursive bisection
 */
export function meanHRPAllocation(
  cov: CovarianceMatrix,
  mean: ExpectedReturns,
  nAssets: number,
  config: Partial<HRPConfig> = {},
): HRPResult {
  const fullConfig = { ...DEFAULT_HRP_CONFIG, ...config };

  // Hierarchical clustering
  const { tree, linkageMatrix } = hierarchicalClustering(
    cov,
    nAssets,
    fullConfig,
  );
  const assetOrder = seriation(tree);
  const reorderedCov = quasiDiagonalize(cov, nAssets, assetOrder);
  const reorderedMean = new Float64Array(nAssets);
  for (let i = 0; i < nAssets; i++) {
    reorderedMean[i] = mean[assetOrder[i]];
  }

  // Recursive bisection with mean adjustment
  const weights = recursiveBisectionWithMean(
    reorderedCov,
    reorderedMean,
    nAssets,
    assetOrder,
    fullConfig.minClusterSize,
    fullConfig.regularization,
  );

  // Reorder weights back
  const finalWeights = new Float64Array(nAssets);
  for (let i = 0; i < nAssets; i++) {
    finalWeights[assetOrder[i]] = weights[i];
  }

  const rc = riskContributions(asWeights(finalWeights), cov);
  const divRatio = diversificationRatio(asWeights(finalWeights), cov);
  const clusterAssignments = generateClusterAssignments(tree, nAssets);

  return {
    weights: asWeights(finalWeights),
    clusterTree: tree,
    assetOrder,
    clusterAssignments,
    riskContributions: rc,
    diversificationRatio: divRatio,
  };
}

/**
 * Recursive bisection incorporating expected returns
 */
function recursiveBisectionWithMean(
  cov: Float64Array,
  mean: Float64Array,
  n: number,
  order: number[],
  minClusterSize: number,
  regularization: number,
): Float64Array {
  const weights = new Float64Array(n);

  function bisect(assetIndices: number[]) {
    if (assetIndices.length <= minClusterSize) {
      // Equal weight for small clusters
      const w = 1 / assetIndices.length;
      for (const idx of assetIndices) {
        weights[idx] = w;
      }
      return;
    }

    const mid = Math.floor(assetIndices.length / 2);
    const leftAssets = assetIndices.slice(0, mid);
    const rightAssets = assetIndices.slice(mid);

    // Compute cluster statistics
    const leftVar = computeClusterVariance(cov, leftAssets, n);
    const rightVar = computeClusterVariance(cov, rightAssets, n);
    const leftMean = computeClusterMean(mean, leftAssets);
    const rightMean = computeClusterMean(mean, rightAssets);

    // Mean-variance utility for allocation
    const leftUtil = leftMean - 0.5 * leftVar;
    const rightUtil = rightMean - 0.5 * rightVar;
    const totalUtil = leftUtil + rightUtil;

    const leftWeight = Math.max(0, leftUtil / totalUtil);
    const rightWeight = Math.max(0, rightUtil / totalUtil);

    // Normalize
    const sum = leftWeight + rightWeight;
    const normLeft = leftWeight / sum;
    const normRight = rightWeight / sum;

    bisect(leftAssets);
    bisect(rightAssets);

    for (const idx of leftAssets) {
      weights[idx] *= normLeft;
    }
    for (const idx of rightAssets) {
      weights[idx] *= normRight;
    }
  }

  bisect(order);
  return weights;
}

function computeClusterVariance(
  cov: Float64Array,
  assets: number[],
  n: number,
): number {
  if (assets.length === 0) return 0;
  if (assets.length === 1) return cov[assets[0] * n + assets[0]];

  const w = 1 / assets.length;
  let var_p = 0;
  for (const i of assets) {
    for (const j of assets) {
      var_p += w * w * cov[i * n + j];
    }
  }
  return var_p;
}

function computeClusterMean(mean: Float64Array, assets: number[]): number {
  if (assets.length === 0) return 0;
  let sum = 0;
  for (const idx of assets) {
    sum += mean[idx];
  }
  return sum / assets.length;
}

/**
 * HRP with risk parity objective at each cluster
 * More sophisticated risk allocation within clusters
 */
export function hrpRiskParity(
  cov: CovarianceMatrix,
  nAssets: number,
  config: Partial<HRPConfig> = {},
): HRPResult {
  const fullConfig = { ...DEFAULT_HRP_CONFIG, ...config };

  const { tree } = hierarchicalClustering(cov, nAssets, fullConfig);
  const assetOrder = seriation(tree);
  const reorderedCov = quasiDiagonalize(cov, nAssets, assetOrder);

  // Risk parity recursive bisection
  const weights = recursiveBisectionRiskParity(
    reorderedCov,
    nAssets,
    assetOrder,
    fullConfig.minClusterSize,
  );

  const finalWeights = new Float64Array(nAssets);
  for (let i = 0; i < nAssets; i++) {
    finalWeights[assetOrder[i]] = weights[i];
  }

  const rc = riskContributions(asWeights(finalWeights), cov);
  const divRatio = diversificationRatio(asWeights(finalWeights), cov);
  const clusterAssignments = generateClusterAssignments(tree, nAssets);

  return {
    weights: asWeights(finalWeights),
    clusterTree: tree,
    assetOrder,
    clusterAssignments,
    riskContributions: rc,
    diversificationRatio: divRatio,
  };
}

/**
 * Recursive bisection with risk parity within clusters
 */
function recursiveBisectionRiskParity(
  cov: Float64Array,
  n: number,
  order: number[],
  minClusterSize: number,
): Float64Array {
  const weights = new Float64Array(n);

  function bisect(assetIndices: number[]) {
    if (assetIndices.length <= minClusterSize) {
      // Risk parity for small clusters (inverse volatility)
      const vols = assetIndices.map((idx) =>
        Math.sqrt(Math.max(cov[idx * n + idx], 1e-12)),
      );
      const invVols = vols.map((v) => 1 / v);
      const sumInv = invVols.reduce((a, b) => a + b, 0);
      for (let i = 0; i < assetIndices.length; i++) {
        weights[assetIndices[i]] = invVols[i] / sumInv;
      }
      return;
    }

    const mid = Math.floor(assetIndices.length / 2);
    const leftAssets = assetIndices.slice(0, mid);
    const rightAssets = assetIndices.slice(mid);

    // Risk parity allocation between clusters
    const leftRisk = computeClusterRiskParity(cov, leftAssets, n);
    const rightRisk = computeClusterRiskParity(cov, rightAssets, n);

    const totalRisk = leftRisk + rightRisk;
    const leftWeight = rightRisk / totalRisk; // Inverse risk
    const rightWeight = leftRisk / totalRisk;

    bisect(leftAssets);
    bisect(rightAssets);

    for (const idx of leftAssets) {
      weights[idx] *= leftWeight;
    }
    for (const idx of rightAssets) {
      weights[idx] *= rightWeight;
    }
  }

  bisect(order);
  return weights;
}

function computeClusterRiskParity(
  cov: Float64Array,
  assets: number[],
  n: number,
): number {
  if (assets.length === 0) return 0;
  if (assets.length === 1)
    return Math.sqrt(Math.max(cov[assets[0] * n + assets[0]], 1e-12));

  // Equal risk contribution portfolio risk
  const vols = assets.map((idx) =>
    Math.sqrt(Math.max(cov[idx * n + idx], 1e-12)),
  );
  const invVols = vols.map((v) => 1 / v);
  const sumInv = invVols.reduce((a, b) => a + b, 0);
  const weights = invVols.map((iv) => iv / sumInv);

  let risk = 0;
  for (let i = 0; i < assets.length; i++) {
    for (let j = 0; j < assets.length; j++) {
      risk += weights[i] * weights[j] * cov[assets[i] * n + assets[j]];
    }
  }
  return Math.sqrt(Math.max(risk, 1e-12));
}

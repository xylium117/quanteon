/**
 * Clustering-Based Portfolio Allocation
 * Portfolio construction using clustering algorithms (K-means, Spectral, Hierarchical)
 */

import type {
  Weights,
  CovarianceMatrix,
  ExpectedReturns,
  ClusteringAllocationConfig,
  ClusteringAllocationResult,
  ClusteringResult,
  DistanceMetric,
} from "./graphTypes";
import { DEFAULT_CLUSTERING_CONFIG } from "./graphTypes";
import {
  kmeansClustering,
  spectralClustering,
  hierarchicalClustering,
  computeDistanceMatrix,
} from "./hierarchicalClustering";
import {
  asWeights,
  asCovarianceMatrix,
  asExpectedReturns,
} from "../../utils/linearAlgebra";

/**
 * Convert returns data to correlation matrix for clustering
 */
function returnsToCorrelation(
  returns: Float64Array,
  nAssets: number,
  nObservations: number,
): Float64Array {
  const mean = new Float64Array(nAssets);
  for (let j = 0; j < nAssets; j++) {
    let sum = 0;
    for (let t = 0; t < nObservations; t++) {
      sum += returns[t * nAssets + j];
    }
    mean[j] = sum / nObservations;
  }

  const cov = new Float64Array(nAssets * nAssets);
  for (let i = 0; i < nAssets; i++) {
    for (let j = 0; j < nAssets; j++) {
      let sum = 0;
      for (let t = 0; t < nObservations; t++) {
        sum +=
          (returns[t * nAssets + i] - mean[i]) *
          (returns[t * nAssets + j] - mean[j]);
      }
      cov[i * nAssets + j] = sum / (nObservations - 1);
    }
  }

  // Convert to correlation
  const corr = new Float64Array(nAssets * nAssets);
  const std = new Float64Array(nAssets);
  for (let i = 0; i < nAssets; i++) {
    std[i] = Math.sqrt(Math.max(cov[i * nAssets + i], 1e-12));
  }
  for (let i = 0; i < nAssets; i++) {
    for (let j = 0; j < nAssets; j++) {
      if (i === j) {
        corr[i * nAssets + j] = 1;
      } else {
        corr[i * nAssets + j] = cov[i * nAssets + j] / (std[i] * std[j]);
      }
    }
  }
  return corr;
}

/**
 * Determine optimal number of clusters using elbow method / silhouette
 */
function determineOptimalClusters(
  returns: Float64Array,
  nAssets: number,
  nObservations: number,
  maxClusters: number,
  metric: DistanceMetric,
): number {
  if (nAssets <= 2) return nAssets;

  const maxK = Math.min(maxClusters, nAssets - 1);
  let bestK = 2;
  let bestScore = -Infinity;

  for (let k = 2; k <= maxK; k++) {
    const result = kmeansClustering(
      returns,
      nAssets,
      nObservations,
      k,
      50,
      1e-4,
    );
    const score = silhouetteScore(
      returns,
      result.labels,
      nAssets,
      nObservations,
      metric,
    );
    if (score > bestScore) {
      bestScore = score;
      bestK = k;
    }
  }

  return bestK;
}

/**
 * Compute silhouette score for clustering quality
 */
function silhouetteScore(
  returns: Float64Array,
  labels: number[],
  nAssets: number,
  nObservations: number,
  metric: DistanceMetric,
): number {
  const nClusters = Math.max(...labels) + 1;
  let totalScore = 0;
  let count = 0;

  for (let i = 0; i < nObservations; i++) {
    const clusterI = labels[i];
    let a = 0; // Mean intra-cluster distance
    let aCount = 0;

    // Intra-cluster distance
    for (let j = 0; j < nObservations; j++) {
      if (i !== j && labels[j] === clusterI) {
        a += distance(returns, i, j, nAssets);
        aCount++;
      }
    }
    a = aCount > 0 ? a / aCount : 0;

    // Nearest cluster distance
    let b = Infinity;
    for (let c = 0; c < nClusters; c++) {
      if (c === clusterI) continue;
      let sum = 0;
      let bCount = 0;
      for (let j = 0; j < nObservations; j++) {
        if (labels[j] === c) {
          sum += distance(returns, i, j, nAssets);
          bCount++;
        }
      }
      if (bCount > 0) {
        b = Math.min(b, sum / bCount);
      }
    }
    b = b === Infinity ? 0 : b;

    const s = (b - a) / Math.max(a, b);
    totalScore += s;
    count++;
  }

  return count > 0 ? totalScore / count : 0;
}

function distance(
  returns: Float64Array,
  i: number,
  j: number,
  nAssets: number,
): number {
  let sum = 0;
  for (let k = 0; k < nAssets; k++) {
    const diff = returns[i * nAssets + k] - returns[j * nAssets + k];
    sum += diff * diff;
  }
  return Math.sqrt(sum);
}

/**
 * Allocate weights within a cluster using specified method
 */
function allocateWithinCluster(
  cov: CovarianceMatrix,
  assets: number[],
  nAssets: number,
  method: "equal" | "risk-parity" | "inverse-volatility" | "custom",
): Float64Array {
  const weights = new Float64Array(assets.length);

  if (method === "equal") {
    const w = 1 / assets.length;
    weights.fill(w);
  } else if (method === "inverse-volatility") {
    const vols = assets.map((idx) =>
      Math.sqrt(Math.max(cov[idx * nAssets + idx], 1e-12)),
    );
    const invVols = vols.map((v) => 1 / v);
    const sumInv = invVols.reduce((a, b) => a + b, 0);
    for (let i = 0; i < assets.length; i++) {
      weights[i] = invVols[i] / sumInv;
    }
  } else if (method === "risk-parity") {
    // Iterative risk parity (Newton's method)
    const n = assets.length;
    let w = new Float64Array(n).fill(1 / n);

    for (let iter = 0; iter < 100; iter++) {
      // Compute risk contributions
      const rc = new Float64Array(n);
      let totalRisk = 0;
      for (let i = 0; i < n; i++) {
        let mrc = 0;
        for (let j = 0; j < n; j++) {
          mrc += cov[assets[i] * nAssets + assets[j]] * w[j];
        }
        rc[i] = w[i] * mrc;
        totalRisk += rc[i];
      }

      // Target risk contribution
      const target = totalRisk / n;

      // Update weights
      let maxDiff = 0;
      for (let i = 0; i < n; i++) {
        const newW = w[i] * (target / Math.max(rc[i], 1e-12));
        maxDiff = Math.max(maxDiff, Math.abs(newW - w[i]));
        w[i] = newW;
      }

      // Normalize
      const sum = w.reduce((a, b) => a + b, 0);
      for (let i = 0; i < n; i++) w[i] /= sum;

      if (maxDiff < 1e-6) break;
    }

    for (let i = 0; i < n; i++) {
      weights[i] = w[i];
    }
  } else if (method === "custom") {
    // Default to equal weight for custom
    const w = 1 / assets.length;
    weights.fill(w);
  }

  return weights;
}

/**
 * Allocate weights across clusters
 */
function allocateAcrossClusters(
  cov: CovarianceMatrix,
  clusterAssets: number[][],
  nAssets: number,
  method: "equal" | "risk-parity" | "inverse-volatility" | "custom",
): Float64Array {
  const nClusters = clusterAssets.length;
  const clusterWeights = new Float64Array(nClusters);

  if (method === "equal") {
    clusterWeights.fill(1 / nClusters);
  } else if (method === "inverse-volatility") {
    const vols = clusterAssets.map((assets) =>
      clusterVolatility(cov, assets, nAssets),
    );
    const invVols = vols.map((v) => 1 / v);
    const sumInv = invVols.reduce((a, b) => a + b, 0);
    for (let i = 0; i < nClusters; i++) {
      clusterWeights[i] = invVols[i] / sumInv;
    }
  } else if (method === "risk-parity") {
    // Risk parity at cluster level
    const n = nClusters;
    let w = new Float64Array(n).fill(1 / n);

    // Cluster covariance matrix
    const clusterCov = new Float64Array(n * n);
    for (let i = 0; i < n; i++) {
      for (let j = 0; j < n; j++) {
        let cov_ij = 0;
        for (const a of clusterAssets[i]) {
          for (const b of clusterAssets[j]) {
            cov_ij += cov[a * nAssets + b];
          }
        }
        cov_ij /= clusterAssets[i].length * clusterAssets[j].length;
        clusterCov[i * n + j] = cov_ij;
      }
    }

    for (let iter = 0; iter < 100; iter++) {
      const rc = new Float64Array(n);
      let totalRisk = 0;
      for (let i = 0; i < n; i++) {
        let mrc = 0;
        for (let j = 0; j < n; j++) {
          mrc += clusterCov[i * n + j] * w[j];
        }
        rc[i] = w[i] * mrc;
        totalRisk += rc[i];
      }

      const target = totalRisk / n;
      let maxDiff = 0;
      for (let i = 0; i < n; i++) {
        const newW = w[i] * (target / Math.max(rc[i], 1e-12));
        maxDiff = Math.max(maxDiff, Math.abs(newW - w[i]));
        w[i] = newW;
      }

      const sum = w.reduce((a, b) => a + b, 0);
      for (let i = 0; i < n; i++) w[i] /= sum;

      if (maxDiff < 1e-6) break;
    }

    for (let i = 0; i < n; i++) {
      clusterWeights[i] = w[i];
    }
  } else if (method === "custom") {
    // Default to equal weight for custom
    clusterWeights.fill(1 / nClusters);
  }

  return clusterWeights;
}

function clusterVolatility(
  cov: Float64Array,
  assets: number[],
  nAssets: number,
): number {
  if (assets.length === 0) return 0;
  if (assets.length === 1)
    return Math.sqrt(Math.max(cov[assets[0] * nAssets + assets[0]], 1e-12));

  const n = assets.length;
  const w = 1 / n;
  let var_p = 0;
  for (const i of assets) {
    for (const j of assets) {
      var_p += w * w * cov[i * nAssets + j];
    }
  }
  return Math.sqrt(Math.max(var_p, 1e-12));
}

/**
 * Clustering-based portfolio allocation
 */
export function clusteringAllocation(
  returns: Float64Array,
  cov: CovarianceMatrix,
  mean: ExpectedReturns,
  nAssets: number,
  nObservations: number,
  config: Partial<ClusteringAllocationConfig> = {},
): ClusteringAllocationResult {
  const fullConfig = { ...DEFAULT_CLUSTERING_CONFIG, ...config };

  // Determine number of clusters if not specified
  let nClusters = fullConfig.nClusters;
  if (!nClusters) {
    nClusters = determineOptimalClusters(
      returns,
      nAssets,
      nObservations,
      Math.floor(Math.sqrt(nAssets)),
      fullConfig.distanceMetric,
    );
  }

  let clustering: ClusteringResult;

  switch (fullConfig.algorithm) {
    case "kmeans":
      clustering = runKMeans(
        returns,
        nAssets,
        nObservations,
        nClusters,
        fullConfig,
      );
      break;
    case "spectral":
      clustering = runSpectral(
        returns,
        cov,
        nAssets,
        nObservations,
        nClusters,
        fullConfig,
      );
      break;
    case "hierarchical":
      clustering = runHierarchical(cov, nAssets, nClusters, fullConfig);
      break;
    case "gmm":
      clustering = runGMM(
        returns,
        nAssets,
        nObservations,
        nClusters,
        fullConfig,
      );
      break;
    default:
      clustering = runKMeans(
        returns,
        nAssets,
        nObservations,
        nClusters,
        fullConfig,
      );
  }

  // Group assets by cluster
  const clusterAssets: number[][] = [];
  for (let c = 0; c < clustering.nClusters; c++) {
    clusterAssets.push(
      clustering.labels.map((l, i) => (l === c ? i : -1)).filter((i) => i >= 0),
    );
  }

  // Allocate within clusters
  const assetWeights = new Map<number, Float64Array>();
  for (let c = 0; c < clustering.nClusters; c++) {
    const weights = allocateWithinCluster(
      cov,
      clusterAssets[c],
      nAssets,
      fullConfig.clusterAllocation,
    );
    assetWeights.set(c, weights);
  }

  // Allocate across clusters
  const clusterWeights = allocateAcrossClusters(
    cov,
    clusterAssets,
    nAssets,
    fullConfig.clusterAllocation,
  );

  // Combine weights
  const finalWeights = new Float64Array(nAssets);
  for (let c = 0; c < clustering.nClusters; c++) {
    const assets = clusterAssets[c];
    const wCluster = clusterWeights[c];
    const wAssets = assetWeights.get(c)!;
    for (let i = 0; i < assets.length; i++) {
      finalWeights[assets[i]] = wCluster * wAssets[i];
    }
  }

  // Risk contributions
  const riskContrib = computeRiskContributions(finalWeights, cov, nAssets);

  // Diversification ratio
  const divRatio = diversificationRatio(finalWeights, cov);

  return {
    weights: asWeights(finalWeights),
    clustering,
    clusterWeights,
    assetWeights,
    riskContributions: riskContrib,
    diversificationRatio: divRatio,
  };
}

function runKMeans(
  returns: Float64Array,
  nAssets: number,
  nObservations: number,
  nClusters: number,
  config: ClusteringAllocationConfig,
): ClusteringResult {
  // Build correlation matrix for asset clustering
  const corr = returnsToCorrelation(returns, nAssets, nObservations);

  // Use correlation rows as features for each asset
  // Each asset is represented by its correlations with all other assets
  const assetFeatures = new Float64Array(nAssets * nAssets);
  for (let i = 0; i < nAssets; i++) {
    for (let j = 0; j < nAssets; j++) {
      assetFeatures[i * nAssets + j] = corr[i * nAssets + j];
    }
  }

  // K-means on asset correlation profiles
  const result = kmeansClustering(
    assetFeatures,
    nAssets,
    nAssets,
    nClusters,
    config.maxIterations,
    config.tolerance,
  );

  return {
    labels: result.labels,
    nClusters,
    centers: result.centers,
    inertia: result.inertia,
    silhouetteScore: silhouetteScore(
      assetFeatures,
      result.labels,
      nAssets,
      nAssets,
      config.distanceMetric,
    ),
  };
}

function runSpectral(
  returns: Float64Array,
  cov: Float64Array,
  nAssets: number,
  nObservations: number,
  nClusters: number,
  config: ClusteringAllocationConfig,
): ClusteringResult {
  // Build similarity matrix from correlation
  const corr = returnsToCorrelation(returns, nAssets, nObservations);
  const labels = spectralClustering(corr, nAssets, nClusters);

  return {
    labels,
    nClusters,
    silhouetteScore: silhouetteScore(
      returns,
      labels,
      nAssets,
      nObservations,
      config.distanceMetric,
    ),
  };
}

function runHierarchical(
  cov: Float64Array,
  nAssets: number,
  nClusters: number,
  config: ClusteringAllocationConfig,
): ClusteringResult {
  // Use hierarchical clustering and cut tree at nClusters
  const { tree, linkageMatrix } = hierarchicalClustering(cov, nAssets, {
    linkage: "ward",
    distanceMetric: config.distanceMetric,
    minClusterSize: 1,
    useCovariance: true,
    regularization: 1e-8,
  });

  // Cut tree to get nClusters
  const labels = cutTree(tree, nAssets, nClusters);

  return {
    labels,
    nClusters,
    linkageMatrix,
    silhouetteScore: 0, // Would need to compute
  };
}

function cutTree(tree: any, nAssets: number, nClusters: number): number[] {
  // Get all internal nodes sorted by distance (descending)
  const internalNodes: any[] = [];

  function collectInternal(node: any) {
    if (node.left !== null || node.right !== null) {
      internalNodes.push(node);
      collectInternal(node.left);
      collectInternal(node.right);
    }
  }

  collectInternal(tree);
  internalNodes.sort((a, b) => b.distance - a.distance);

  // Cut at nClusters - 1 highest distances
  const cutNodes = new Set(
    internalNodes.slice(0, nClusters - 1).map((n) => n.index),
  );

  const labels = new Array(nAssets).fill(-1);
  let currentLabel = 0;

  function assignLabels(node: any, label: number) {
    if (node.left === null && node.right === null) {
      labels[node.index] = label;
    } else {
      if (cutNodes.has(node.index)) {
        // This node is cut - assign different labels to left and right
        assignLabels(node.left, currentLabel);
        currentLabel++;
        assignLabels(node.right, currentLabel);
        currentLabel++;
      } else {
        // Not cut - pass same label to both children
        assignLabels(node.left, label);
        assignLabels(node.right, label);
      }
    }
  }

  assignLabels(tree, currentLabel);
  currentLabel++;

  // Renumber labels to be consecutive from 0
  const labelMap = new Map<number, number>();
  let nextLabel = 0;
  for (let i = 0; i < nAssets; i++) {
    const l = labels[i];
    if (!labelMap.has(l)) {
      labelMap.set(l, nextLabel++);
    }
    labels[i] = labelMap.get(l)!;
  }

  return labels;
}

function runGMM(
  returns: Float64Array,
  nAssets: number,
  nObservations: number,
  nClusters: number,
  config: ClusteringAllocationConfig,
): ClusteringResult {
  // Simplified GMM using K-means initialization
  // In practice, would use proper EM algorithm
  return runKMeans(returns, nAssets, nObservations, nClusters, config);
}

function computeRiskContributions(
  weights: Float64Array,
  cov: Float64Array,
  n: number,
): Float64Array {
  const rc = new Float64Array(n);
  let var_p = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += cov[i * n + j] * weights[j];
    }
    var_p += weights[i] * sum;
  }

  for (let i = 0; i < n; i++) {
    let mrc = 0;
    for (let j = 0; j < n; j++) {
      mrc += cov[i * n + j] * weights[j];
    }
    rc[i] = (weights[i] * mrc) / var_p;
  }
  return rc;
}

function diversificationRatio(
  weights: Float64Array,
  cov: Float64Array,
): number {
  const n = weights.length;
  let weightedVol = 0;
  for (let i = 0; i < n; i++) {
    weightedVol += weights[i] * Math.sqrt(Math.max(cov[i * n + i], 1e-12));
  }
  let var_p = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += cov[i * n + j] * weights[j];
    }
    var_p += weights[i] * sum;
  }
  const portVol = Math.sqrt(Math.max(var_p, 1e-12));
  return weightedVol / portVol;
}

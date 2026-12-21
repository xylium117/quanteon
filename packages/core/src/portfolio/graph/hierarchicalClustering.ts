/**
 * Hierarchical Clustering Implementation
 * Used for Hierarchical Risk Parity (HRP) and clustering-based allocation
 */

import type {
  LinkageMethod,
  DistanceMetric,
  ClusteringResult,
  ClusterTreeNode,
  HRPConfig,
} from "./graphTypes";
import { dotProduct } from "../../utils/linearAlgebra";

/**
 * Compute distance matrix from correlation/covariance matrix
 */
export function computeDistanceMatrix(
  matrix: Float64Array,
  n: number,
  metric: DistanceMetric,
  useCovariance: boolean = false,
): Float64Array {
  const dist = new Float64Array(n * n);

  // Extract diagonal (variances)
  const diag = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    diag[i] = matrix[i * n + i];
  }

  for (let i = 0; i < n; i++) {
    dist[i * n + i] = 0;
    for (let j = i + 1; j < n; j++) {
      const cov = matrix[i * n + j];
      let corr: number;

      if (useCovariance) {
        const std_i = Math.sqrt(Math.max(diag[i], 1e-12));
        const std_j = Math.sqrt(Math.max(diag[j], 1e-12));
        corr = cov / (std_i * std_j);
      } else {
        corr = cov; // Already correlation
      }

      // Clamp correlation to [-1, 1]
      corr = Math.max(-1, Math.min(1, corr));

      let d: number;
      switch (metric) {
        case "angular":
          d = Math.sqrt(0.5 * (1 - corr));
          break;
        case "absolute":
          d = Math.sqrt(1 - corr * corr);
          break;
        case "squared":
          d = 1 - corr * corr;
          break;
        case "correlation":
          d = 1 - Math.abs(corr);
          break;
      }

      dist[i * n + j] = d;
      dist[j * n + i] = d;
    }
  }

  return dist;
}

/**
 * Single linkage: minimum distance between clusters
 */
function singleLinkage(
  dist: Float64Array,
  clusterA: number[],
  clusterB: number[],
  n: number,
): number {
  let minDist = Infinity;
  for (const i of clusterA) {
    for (const j of clusterB) {
      minDist = Math.min(minDist, dist[i * n + j]);
    }
  }
  return minDist;
}

/**
 * Complete linkage: maximum distance between clusters
 */
function completeLinkage(
  dist: Float64Array,
  clusterA: number[],
  clusterB: number[],
  n: number,
): number {
  let maxDist = -Infinity;
  for (const i of clusterA) {
    for (const j of clusterB) {
      maxDist = Math.max(maxDist, dist[i * n + j]);
    }
  }
  return maxDist;
}

/**
 * Average linkage: average distance between clusters
 */
function averageLinkage(
  dist: Float64Array,
  clusterA: number[],
  clusterB: number[],
  n: number,
): number {
  let sum = 0;
  let count = 0;
  for (const i of clusterA) {
    for (const j of clusterB) {
      sum += dist[i * n + j];
      count++;
    }
  }
  return sum / count;
}

/**
 * Ward linkage: increase in within-cluster variance
 */
function wardLinkage(
  dist: Float64Array,
  clusterA: number[],
  clusterB: number[],
  n: number,
): number {
  const sizeA = clusterA.length;
  const sizeB = clusterB.length;
  const avgDist = averageLinkage(dist, clusterA, clusterB, n);
  return Math.sqrt((sizeA * sizeB) / (sizeA + sizeB)) * avgDist;
}

/**
 * Get linkage function by method
 */
function getLinkageFunction(method: LinkageMethod) {
  switch (method) {
    case "single":
      return singleLinkage;
    case "complete":
      return completeLinkage;
    case "average":
      return averageLinkage;
    case "ward":
      return wardLinkage;
  }
}

/**
 * Perform hierarchical agglomerative clustering
 */
export function hierarchicalClustering(
  matrix: Float64Array,
  n: number,
  config: HRPConfig,
): {
  tree: ClusterTreeNode;
  linkageMatrix: Float64Array[];
} {
  const dist = computeDistanceMatrix(
    matrix,
    n,
    config.distanceMetric,
    config.useCovariance,
  );
  const linkageFn = getLinkageFunction(config.linkage);

  // Initialize clusters (each asset is its own cluster)
  const clusters: ClusterTreeNode[] = [];
  for (let i = 0; i < n; i++) {
    clusters.push({
      index: i,
      left: null,
      right: null,
      assets: [i],
      distance: 0,
      size: 1,
    });
  }

  // Distance matrix between clusters (initially same as asset distances)
  // Max size: 2n - 1 clusters total
  const maxClusters = 2 * n;
  const clusterDist = new Float64Array(maxClusters * maxClusters);
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      clusterDist[i * maxClusters + j] = dist[i * n + j];
    }
  }

  // Active cluster indices
  let activeIndices = [...Array(n).keys()];
  const linkageMatrix: Float64Array[] = [];
  let nextIndex = n;

  // Agglomerative clustering
  while (activeIndices.length > 1) {
    // Canonicalize left/right child order helper using a permutation-invariant key
    // (cluster size, then sorted ascending leaf diagonal variances) (D25).
    const clusterSig = (c: ClusterTreeNode): number[] =>
      c.assets.map((idx) => matrix[idx * n + idx]!).sort((a, b) => a - b);
    const cmpClusters = (a: ClusterTreeNode, b: ClusterTreeNode): number => {
      if (a.size !== b.size) return a.size - b.size;
      const sa = clusterSig(a);
      const sb = clusterSig(b);
      for (let k = 0; k < sa.length; k++) {
        if (Math.abs(sa[k]! - sb[k]!) > 1e-13) return sa[k]! - sb[k]!;
      }
      return 0;
    };
    const cmpPairs = (a1: number, a2: number, b1: number, b2: number): number => {
      const [al, ar] = cmpClusters(clusters[a1]!, clusters[a2]!) <= 0 ? [clusters[a1]!, clusters[a2]!] : [clusters[a2]!, clusters[a1]!];
      const [bl, br] = cmpClusters(clusters[b1]!, clusters[b2]!) <= 0 ? [clusters[b1]!, clusters[b2]!] : [clusters[b2]!, clusters[b1]!];
      const cl = cmpClusters(al, bl);
      if (cl !== 0) return cl;
      return cmpClusters(ar, br);
    };

    // Find closest pair of clusters with permutation-invariant floating-point tie-breaking (D25)
    let minDist = Infinity;
    let minI = -1;
    let minJ = -1;

    for (let ii = 0; ii < activeIndices.length; ii++) {
      for (let jj = ii + 1; jj < activeIndices.length; jj++) {
        const i = activeIndices[ii];
        const j = activeIndices[jj];
        const d = clusterDist[i * maxClusters + j];
        if (
          minI === -1 ||
          d < minDist - 1e-12 ||
          (Math.abs(d - minDist) <= 1e-12 && cmpPairs(i, j, minI, minJ) < 0)
        ) {
          minDist = d;
          minI = i;
          minJ = j;
        }
      }
    }

    const [clusterI, clusterJ] =
      cmpClusters(clusters[minI]!, clusters[minJ]!) <= 0
        ? [clusters[minI]!, clusters[minJ]!]
        : [clusters[minJ]!, clusters[minI]!];

    const newCluster: ClusterTreeNode = {
      index: nextIndex,
      left: clusterI,
      right: clusterJ,
      assets: [...clusterI.assets, ...clusterJ.assets],
      distance: minDist,
      size: clusterI.size + clusterJ.size,
    };

    clusters.push(newCluster);
    linkageMatrix.push(
      new Float64Array([minI, minJ, minDist, newCluster.size]),
    );

    // Update distances
    for (const k of activeIndices) {
      if (k !== minI && k !== minJ) {
        const newDist = linkageFn(dist, clusterI.assets, clusters[k].assets, n);
        clusterDist[nextIndex * maxClusters + k] = newDist;
        clusterDist[k * maxClusters + nextIndex] = newDist;
      }
    }

    // Remove merged clusters from active set
    activeIndices = activeIndices.filter((idx) => idx !== minI && idx !== minJ);
    activeIndices.push(nextIndex);
    nextIndex++;
  }

  return {
    tree: clusters[clusters.length - 1],
    linkageMatrix,
  };
}

/**
 * Seriation: order assets by traversing the cluster tree
 * This places similar assets next to each other
 */
export function seriation(tree: ClusterTreeNode): number[] {
  const order: number[] = [];

  function traverse(node: ClusterTreeNode) {
    if (node.left === null && node.right === null) {
      order.push(node.index);
    } else {
      traverse(node.left!);
      traverse(node.right!);
    }
  }

  traverse(tree);
  return order;
}

/**
 * Quasi-diagonalization: reorder correlation matrix by seriation order
 */
export function quasiDiagonalize(
  matrix: Float64Array,
  n: number,
  order: number[],
): Float64Array {
  const reordered = new Float64Array(n * n);
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      reordered[i * n + j] = matrix[order[i] * n + order[j]];
    }
  }
  return reordered;
}

/**
 * Recursive bisection for HRP weight allocation
 */
export function recursiveBisection(
  cov: Float64Array,
  n: number,
  order: number[],
  minClusterSize: number = 1,
  regularization: number = 1e-8,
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

    // Split into two halves
    const mid = Math.floor(assetIndices.length / 2);
    const leftAssets = assetIndices.slice(0, mid);
    const rightAssets = assetIndices.slice(mid);

    // Compute variance of each cluster
    const leftVar = computeClusterVariance(cov, leftAssets, n);
    const rightVar = computeClusterVariance(cov, rightAssets, n);

    // Allocate inversely proportional to variance
    const totalVar = leftVar + rightVar;
    const leftWeight = rightVar / totalVar;
    const rightWeight = leftVar / totalVar;

    // Recurse
    bisect(leftAssets);
    bisect(rightAssets);

    // Scale weights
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

/**
 * Compute cluster variance
 */
function computeClusterVariance(
  cov: Float64Array,
  assets: number[],
  n: number,
): number {
  if (assets.length === 0) return 0;
  if (assets.length === 1) return cov[assets[0] * n + assets[0]];

  // Equal weight portfolio variance
  const w = 1 / assets.length;
  let var_p = 0;
  for (const i of assets) {
    for (const j of assets) {
      var_p += w * w * cov[i * n + j];
    }
  }
  return var_p;
}

/**
 * K-means clustering for portfolio assets
 */
export interface KMeansResult {
  labels: number[];
  centers: Float64Array[];
  inertia: number;
  iterations: number;
}

export function kmeansClustering(
  returns: Float64Array,
  nAssets: number,
  nObservations: number,
  nClusters: number,
  maxIterations: number = 100,
  tolerance: number = 1e-4,
): KMeansResult {
  // Initialize centers randomly
  const centers: Float64Array[] = [];
  const indices = new Set<number>();
  while (indices.size < nClusters) {
    indices.add(Math.floor(Math.random() * nObservations));
  }
  for (const idx of indices) {
    const center = new Float64Array(nAssets);
    for (let j = 0; j < nAssets; j++) {
      center[j] = returns[idx * nAssets + j];
    }
    centers.push(center);
  }

  const labels = new Array(nObservations).fill(0);
  let prevInertia = Infinity;

  for (let iter = 0; iter < maxIterations; iter++) {
    // Assign points to nearest center
    let inertia = 0;
    for (let i = 0; i < nObservations; i++) {
      let minDist = Infinity;
      let bestCluster = 0;
      for (let k = 0; k < nClusters; k++) {
        let dist = 0;
        for (let j = 0; j < nAssets; j++) {
          const diff = returns[i * nAssets + j] - centers[k][j];
          dist += diff * diff;
        }
        if (dist < minDist) {
          minDist = dist;
          bestCluster = k;
        }
      }
      labels[i] = bestCluster;
      inertia += minDist;
    }

    // Check convergence
    if (Math.abs(inertia - prevInertia) < tolerance) {
      return { labels, centers, inertia, iterations: iter + 1 };
    }
    prevInertia = inertia;

    // Update centers
    const newCenters = new Array(nClusters)
      .fill(0)
      .map(() => new Float64Array(nAssets));
    const counts = new Array(nClusters).fill(0);

    for (let i = 0; i < nObservations; i++) {
      const k = labels[i];
      counts[k]++;
      for (let j = 0; j < nAssets; j++) {
        newCenters[k][j] += returns[i * nAssets + j];
      }
    }

    for (let k = 0; k < nClusters; k++) {
      if (counts[k] > 0) {
        for (let j = 0; j < nAssets; j++) {
          centers[k][j] = newCenters[k][j] / counts[k];
        }
      }
    }
  }

  // Compute final inertia
  let inertia = 0;
  for (let i = 0; i < nObservations; i++) {
    const k = labels[i];
    for (let j = 0; j < nAssets; j++) {
      const diff = returns[i * nAssets + j] - centers[k][j];
      inertia += diff * diff;
    }
  }

  return { labels, centers, inertia, iterations: maxIterations };
}

/**
 * Spectral clustering using normalized cuts
 */
export function spectralClustering(
  similarity: Float64Array,
  n: number,
  nClusters: number,
): number[] {
  // Compute degree matrix
  const degree = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += similarity[i * n + j];
    }
    degree[i] = sum;
  }

  // Normalized Laplacian: L = I - D^(-1/2) * W * D^(-1/2)
  const D_inv_sqrt = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    D_inv_sqrt[i] = degree[i] > 0 ? 1 / Math.sqrt(degree[i]) : 0;
  }

  const laplacian = new Float64Array(n * n);
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (i === j) {
        laplacian[i * n + j] =
          1 - similarity[i * n + j] * D_inv_sqrt[i] * D_inv_sqrt[j];
      } else {
        laplacian[i * n + j] =
          -similarity[i * n + j] * D_inv_sqrt[i] * D_inv_sqrt[j];
      }
    }
  }

  // Compute eigenvectors (simplified - use power iteration for smallest eigenvalues)
  // In practice, use a proper eigensolver
  const eigenvectors = computeSmallestEigenvectors(laplacian, n, nClusters);

  // K-means on eigenvectors
  const kmeansResult = kmeansOnEigenvectors(eigenvectors, n, nClusters);

  return kmeansResult.labels;
}

/**
 * Compute smallest eigenvectors using power iteration (simplified)
 */
function computeSmallestEigenvectors(
  matrix: Float64Array,
  n: number,
  k: number,
): Float64Array {
  // Shift matrix to make smallest eigenvalues largest
  const maxDiag = Math.max(
    ...Array.from({ length: n }, (_, i) => matrix[i * n + i]),
  );
  const shifted = new Float64Array(n * n);
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      shifted[i * n + j] = (i === j ? maxDiag : 0) - matrix[i * n + j];
    }
  }

  const eigenvectors = new Float64Array(n * k);

  // Power iteration for each eigenvector (with deflation)
  for (let vecIdx = 0; vecIdx < k; vecIdx++) {
    let v = new Float64Array(n);
    for (let i = 0; i < n; i++) {
      v[i] = Math.random();
    }

    // Orthogonalize against previous eigenvectors
    for (let prev = 0; prev < vecIdx; prev++) {
      let dot = 0;
      for (let i = 0; i < n; i++) {
        dot += v[i] * eigenvectors[i * k + prev];
      }
      for (let i = 0; i < n; i++) {
        v[i] -= dot * eigenvectors[i * k + prev];
      }
    }

    // Normalize
    let norm = 0;
    for (let i = 0; i < n; i++) norm += v[i] * v[i];
    norm = Math.sqrt(norm);
    for (let i = 0; i < n; i++) v[i] /= norm;

    // Power iteration
    for (let iter = 0; iter < 50; iter++) {
      const Av = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += shifted[i * n + j] * v[j];
        }
        Av[i] = sum;
      }

      // Orthogonalize
      for (let prev = 0; prev < vecIdx; prev++) {
        let dot = 0;
        for (let i = 0; i < n; i++) {
          dot += Av[i] * eigenvectors[i * k + prev];
        }
        for (let i = 0; i < n; i++) {
          Av[i] -= dot * eigenvectors[i * k + prev];
        }
      }

      // Normalize
      norm = 0;
      for (let i = 0; i < n; i++) norm += Av[i] * Av[i];
      norm = Math.sqrt(norm);
      if (norm > 0) {
        for (let i = 0; i < n; i++) {
          v[i] = Av[i] / norm;
        }
      }
    }

    for (let i = 0; i < n; i++) {
      eigenvectors[i * k + vecIdx] = v[i];
    }
  }

  return eigenvectors;
}

/**
 * K-means on eigenvector rows
 */
function kmeansOnEigenvectors(
  eigenvectors: Float64Array,
  n: number,
  k: number,
): { labels: number[]; centers: Float64Array[] } {
  const nFeatures = k;
  const labels = new Array(n).fill(0);

  // Initialize centers
  const centers: Float64Array[] = [];
  const indices = new Set<number>();
  while (indices.size < k) {
    indices.add(Math.floor(Math.random() * n));
  }
  for (const idx of indices) {
    const center = new Float64Array(nFeatures);
    for (let f = 0; f < nFeatures; f++) {
      center[f] = eigenvectors[idx * k + f];
    }
    centers.push(center);
  }

  // K-means
  for (let iter = 0; iter < 20; iter++) {
    // Assign
    for (let i = 0; i < n; i++) {
      let minDist = Infinity;
      let bestCluster = 0;
      for (let c = 0; c < k; c++) {
        let dist = 0;
        for (let f = 0; f < nFeatures; f++) {
          const diff = eigenvectors[i * k + f] - centers[c][f];
          dist += diff * diff;
        }
        if (dist < minDist) {
          minDist = dist;
          bestCluster = c;
        }
      }
      labels[i] = bestCluster;
    }

    // Update centers
    const newCenters = new Array(k)
      .fill(0)
      .map(() => new Float64Array(nFeatures));
    const counts = new Array(k).fill(0);

    for (let i = 0; i < n; i++) {
      const c = labels[i];
      counts[c]++;
      for (let f = 0; f < nFeatures; f++) {
        newCenters[c][f] += eigenvectors[i * k + f];
      }
    }

    for (let c = 0; c < k; c++) {
      if (counts[c] > 0) {
        for (let f = 0; f < nFeatures; f++) {
          centers[c][f] = newCenters[c][f] / counts[c];
        }
      }
    }
  }

  return { labels, centers };
}

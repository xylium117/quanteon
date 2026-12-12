/**
 * Graph-Based Portfolio Allocation
 * Portfolio construction using network/graph theory
 * Includes MST, k-NN graphs, community detection, and centrality-based allocation
 */

import type {
  Weights,
  CovarianceMatrix,
  ExpectedReturns,
  GraphAllocationConfig,
  GraphAllocationResult,
  NetworkCentrality,
} from "./graphTypes";
import { DEFAULT_GRAPH_CONFIG } from "./graphTypes";
import { asWeights, asCovarianceMatrix } from "../../utils/linearAlgebra";

/**
 * Build correlation-based graph adjacency matrix
 */
export function buildCorrelationGraph(
  cov: CovarianceMatrix,
  nAssets: number,
  config: GraphAllocationConfig,
): Float64Array {
  const adj = new Float64Array(nAssets * nAssets);

  // Extract standard deviations
  const std = new Float64Array(nAssets);
  for (let i = 0; i < nAssets; i++) {
    std[i] = Math.sqrt(Math.max(cov[i * nAssets + i], 1e-12));
  }

  // Compute correlations
  const corr = new Float64Array(nAssets * nAssets);
  for (let i = 0; i < nAssets; i++) {
    for (let j = 0; j < nAssets; j++) {
      if (i === j) {
        corr[i * nAssets + j] = 1;
      } else {
        corr[i * nAssets + j] = cov[i * nAssets + j] / (std[i] * std[j]);
      }
    }
  }

  switch (config.graphType) {
    case "mst":
      return buildMST(corr, nAssets);
    case "knn":
      return buildKNN(corr, nAssets, config.k ?? 5);
    case "threshold":
      return buildThresholdGraph(corr, nAssets, config.threshold ?? 0.5);
    case "full":
    default:
      // Full graph with absolute correlations as weights
      for (let i = 0; i < nAssets; i++) {
        for (let j = 0; j < nAssets; j++) {
          adj[i * nAssets + j] = Math.abs(corr[i * nAssets + j]);
        }
      }
      return adj;
  }
}

/**
 * Build Minimum Spanning Tree using Kruskal's algorithm
 */
function buildMST(corr: Float64Array, n: number): Float64Array {
  const adj = new Float64Array(n * n);

  // Create edges with weights = 1 - |correlation| (distance)
  const edges: { u: number; v: number; weight: number }[] = [];
  for (let i = 0; i < n; i++) {
    for (let j = i + 1; j < n; j++) {
      edges.push({
        u: i,
        v: j,
        weight: 1 - Math.abs(corr[i * n + j]),
      });
    }
  }

  // Sort by weight (ascending)
  edges.sort((a, b) => a.weight - b.weight);

  // Union-Find for MST
  const parent = Array.from({ length: n }, (_, i) => i);
  const rank = new Array(n).fill(0);

  function find(x: number): number {
    if (parent[x] !== x) {
      parent[x] = find(parent[x]);
    }
    return parent[x];
  }

  function union(x: number, y: number): boolean {
    const rx = find(x);
    const ry = find(y);
    if (rx === ry) return false;

    if (rank[rx] < rank[ry]) {
      parent[rx] = ry;
    } else if (rank[rx] > rank[ry]) {
      parent[ry] = rx;
    } else {
      parent[ry] = rx;
      rank[rx]++;
    }
    return true;
  }

  let edgeCount = 0;
  for (const edge of edges) {
    if (union(edge.u, edge.v)) {
      adj[edge.u * n + edge.v] = Math.abs(corr[edge.u * n + edge.v]);
      adj[edge.v * n + edge.u] = adj[edge.u * n + edge.v];
      edgeCount++;
      if (edgeCount === n - 1) break;
    }
  }

  return adj;
}

/**
 * Build k-Nearest Neighbors graph
 */
function buildKNN(corr: Float64Array, n: number, k: number): Float64Array {
  const adj = new Float64Array(n * n);

  for (let i = 0; i < n; i++) {
    // Find k nearest neighbors by correlation
    const neighbors: { idx: number; corr: number }[] = [];
    for (let j = 0; j < n; j++) {
      if (i !== j) {
        neighbors.push({ idx: j, corr: Math.abs(corr[i * n + j]) });
      }
    }
    neighbors.sort((a, b) => b.corr - a.corr);

    for (let idx = 0; idx < Math.min(k, neighbors.length); idx++) {
      const j = neighbors[idx].idx;
      adj[i * n + j] = neighbors[idx].corr;
      adj[j * n + i] = neighbors[idx].corr; // Make symmetric
    }
  }

  return adj;
}

/**
 * Build threshold graph
 */
function buildThresholdGraph(
  corr: Float64Array,
  n: number,
  threshold: number,
): Float64Array {
  const adj = new Float64Array(n * n);

  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (i !== j && Math.abs(corr[i * n + j]) >= threshold) {
        adj[i * n + j] = Math.abs(corr[i * n + j]);
      }
    }
  }

  return adj;
}

/**
 * Louvain community detection algorithm
 */
export function louvainCommunities(
  adj: Float64Array,
  n: number,
  resolution: number = 1.0,
): { communities: number[]; modularity: number } {
  // Initialize: each node in its own community
  let communities = Array.from({ length: n }, (_, i) => i);
  let bestModularity = -Infinity;
  let bestCommunities = [...communities];

  // Compute total weight
  let totalWeight = 0;
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      totalWeight += adj[i * n + j];
    }
  }

  // Degree of each node
  const degree = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += adj[i * n + j];
    }
    degree[i] = sum;
  }

  let improved = true;
  while (improved) {
    improved = false;

    // Random order of nodes
    const order = Array.from({ length: n }, (_, i) => i);
    for (let i = n - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [order[i], order[j]] = [order[j], order[i]];
    }

    for (const node of order) {
      const nodeComm = communities[node];

      // Find neighbor communities
      const neighborComms = new Map<number, number>();
      for (let j = 0; j < n; j++) {
        if (adj[node * n + j] > 0 && j !== node) {
          const comm = communities[j];
          neighborComms.set(
            comm,
            (neighborComms.get(comm) ?? 0) + adj[node * n + j],
          );
        }
      }

      // Compute modularity gain for moving to each neighbor community
      let bestGain = 0;
      let bestComm = nodeComm;

      for (const [comm, weightToComm] of neighborComms) {
        if (comm === nodeComm) continue;

        // Modularity gain formula
        const commWeight = getCommunityWeight(adj, communities, comm, n);
        const nodeDegree = degree[node];

        const gain =
          weightToComm - (resolution * (nodeDegree * commWeight)) / totalWeight;

        if (gain > bestGain) {
          bestGain = gain;
          bestComm = comm;
        }
      }

      if (bestComm !== nodeComm) {
        communities[node] = bestComm;
        improved = true;
      }
    }

    // Compute modularity
    const mod = computeModularity(
      adj,
      communities,
      degree,
      totalWeight,
      resolution,
      n,
    );
    if (mod > bestModularity) {
      bestModularity = mod;
      bestCommunities = [...communities];
    }
  }

  // Renumber communities to be consecutive
  const commMap = new Map<number, number>();
  let nextComm = 0;
  for (let i = 0; i < n; i++) {
    const comm = bestCommunities[i];
    if (!commMap.has(comm)) {
      commMap.set(comm, nextComm++);
    }
    bestCommunities[i] = commMap.get(comm)!;
  }

  return { communities: bestCommunities, modularity: bestModularity };
}

function getCommunityWeight(
  adj: Float64Array,
  communities: number[],
  comm: number,
  n: number,
): number {
  let weight = 0;
  for (let i = 0; i < n; i++) {
    if (communities[i] === comm) {
      for (let j = 0; j < n; j++) {
        if (communities[j] === comm) {
          weight += adj[i * n + j];
        }
      }
    }
  }
  return weight;
}

function computeModularity(
  adj: Float64Array,
  communities: number[],
  degree: Float64Array,
  totalWeight: number,
  resolution: number,
  n: number,
): number {
  let mod = 0;
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (communities[i] === communities[j]) {
        mod +=
          adj[i * n + j] - (resolution * (degree[i] * degree[j])) / totalWeight;
      }
    }
  }
  return mod / totalWeight;
}

/**
 * Compute network centrality measures
 */
export function computeCentrality(
  adj: Float64Array,
  n: number,
): NetworkCentrality {
  // Degree centrality
  const degree = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += adj[i * n + j];
    }
    degree[i] = sum;
  }

  // Eigenvector centrality (power iteration)
  const eigenvector = new Float64Array(n);
  for (let i = 0; i < n; i++) eigenvector[i] = 1 / Math.sqrt(n);

  for (let iter = 0; iter < 100; iter++) {
    const newVec = new Float64Array(n);
    for (let i = 0; i < n; i++) {
      let sum = 0;
      for (let j = 0; j < n; j++) {
        sum += adj[i * n + j] * eigenvector[j];
      }
      newVec[i] = sum;
    }

    // Normalize
    let norm = 0;
    for (let i = 0; i < n; i++) norm += newVec[i] * newVec[i];
    norm = Math.sqrt(norm);
    if (norm > 0) {
      for (let i = 0; i < n; i++) {
        eigenvector[i] = newVec[i] / norm;
      }
    }
  }

  // Betweenness centrality (approximate - Brandes algorithm simplified)
  const betweenness = new Float64Array(n);
  // Use random sampling for approximation
  const numSamples = Math.min(100, n);
  for (let s = 0; s < numSamples; s++) {
    const source = Math.floor(Math.random() * n);
    const { dist, pred, sigma } = bfsShortestPaths(adj, n, source);
    const delta = new Float64Array(n).fill(0);

    // Process nodes in reverse distance order
    const nodesByDist = Array.from({ length: n }, (_, i) => i);
    nodesByDist.sort((a, b) => dist[b] - dist[a]);

    for (const w of nodesByDist) {
      for (const v of pred[w]) {
        const coeff = (sigma[v] / sigma[w]) * (1 + delta[w]);
        delta[v] += coeff;
      }
      if (w !== source) {
        betweenness[w] += delta[w];
      }
    }
  }

  // Normalize betweenness
  const maxBetweenness = Math.max(...betweenness);
  if (maxBetweenness > 0) {
    for (let i = 0; i < n; i++) {
      betweenness[i] /= maxBetweenness;
    }
  }

  // Closeness centrality
  const closeness = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    const { dist } = bfsShortestPaths(adj, n, i);
    let sumDist = 0;
    let reachable = 0;
    for (let j = 0; j < n; j++) {
      if (dist[j] < Infinity && i !== j) {
        sumDist += dist[j];
        reachable++;
      }
    }
    closeness[i] = reachable > 0 ? reachable / sumDist : 0;
  }

  // PageRank
  const pagerank = new Float64Array(n).fill(1 / n);
  const damping = 0.85;
  for (let iter = 0; iter < 50; iter++) {
    const newPR = new Float64Array(n).fill((1 - damping) / n);
    for (let i = 0; i < n; i++) {
      for (let j = 0; j < n; j++) {
        if (adj[j * n + i] > 0) {
          const outDegree = degree[j];
          if (outDegree > 0) {
            newPR[i] += damping * pagerank[j] * (adj[j * n + i] / outDegree);
          }
        }
      }
    }
    // Check convergence
    let diff = 0;
    for (let i = 0; i < n; i++) {
      diff += Math.abs(newPR[i] - pagerank[i]);
      pagerank[i] = newPR[i];
    }
    if (diff < 1e-6) break;
  }

  return { degree, eigenvector, betweenness, closeness, pagerank };
}

function bfsShortestPaths(
  adj: Float64Array,
  n: number,
  source: number,
): { dist: number[]; pred: number[][]; sigma: number[] } {
  const dist = new Array(n).fill(Infinity);
  const pred = new Array(n).fill(0).map(() => [] as number[]);
  const sigma = new Array(n).fill(0);

  dist[source] = 0;
  sigma[source] = 1;

  const queue = [source];
  const queueHead = 0;

  for (let qi = 0; qi < queue.length; qi++) {
    const v = queue[qi];
    for (let w = 0; w < n; w++) {
      if (adj[v * n + w] > 0) {
        if (dist[w] === Infinity) {
          dist[w] = dist[v] + 1;
          queue.push(w);
        }
        if (dist[w] === dist[v] + 1) {
          sigma[w] += sigma[v];
          pred[w].push(v);
        }
      }
    }
  }

  return { dist, pred, sigma };
}

/**
 * Graph-based allocation using community detection and risk parity
 */
export function graphAllocation(
  cov: CovarianceMatrix,
  mean: ExpectedReturns,
  nAssets: number,
  config: Partial<GraphAllocationConfig> = {},
): GraphAllocationResult {
  const fullConfig = { ...DEFAULT_GRAPH_CONFIG, ...config };

  // Build graph
  const adj = buildCorrelationGraph(cov, nAssets, fullConfig);

  // Community detection
  let communities: number[];
  let modularity: number;
  let nCommunities: number;

  if (fullConfig.communityDetection === "louvain") {
    const result = louvainCommunities(
      adj,
      nAssets,
      fullConfig.resolution ?? 1.0,
    );
    communities = result.communities;
    modularity = result.modularity;
    nCommunities = Math.max(...communities) + 1;
  } else {
    // Fallback: each asset its own community
    communities = Array.from({ length: nAssets }, (_, i) => i);
    modularity = 0;
    nCommunities = nAssets;
  }

  // Allocate within communities
  const weights = new Float64Array(nAssets);

  if (fullConfig.riskParityWithinCommunities) {
    // Risk parity within each community
    for (let comm = 0; comm < nCommunities; comm++) {
      const commAssets = communities
        .map((c, i) => (c === comm ? i : -1))
        .filter((i) => i >= 0);

      if (commAssets.length === 1) {
        weights[commAssets[0]] = 1;
      } else {
        // Inverse volatility within community
        const vols = commAssets.map((idx) =>
          Math.sqrt(Math.max(cov[idx * nAssets + idx], 1e-12)),
        );
        const invVols = vols.map((v) => 1 / v);
        const sumInv = invVols.reduce((a, b) => a + b, 0);
        for (let i = 0; i < commAssets.length; i++) {
          weights[commAssets[i]] = invVols[i] / sumInv;
        }
      }
    }

    // Equal weight across communities, then normalize
    const commWeight = 1 / nCommunities;
    for (let i = 0; i < nAssets; i++) {
      weights[i] *= commWeight;
    }
  } else {
    // Equal weight
    for (let i = 0; i < nAssets; i++) {
      weights[i] = 1 / nAssets;
    }
  }

  // Compute graph metrics
  const graphMetrics = computeGraphMetrics(adj, nAssets);

  // Risk contributions
  const riskContrib = computeRiskContributions(weights, cov, nAssets);

  return {
    weights: asWeights(weights),
    adjacencyMatrix: adj,
    communities,
    nCommunities,
    modularity,
    graphMetrics,
    riskContributions: riskContrib,
  };
}

function computeGraphMetrics(
  adj: Float64Array,
  n: number,
): {
  avgDegree: number;
  clusteringCoefficient: number;
  avgPathLength: number;
  diameter: number;
} {
  // Average degree
  let totalDegree = 0;
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (adj[i * n + j] > 0) totalDegree++;
    }
  }
  const avgDegree = totalDegree / n;

  // Clustering coefficient
  let totalCC = 0;
  for (let i = 0; i < n; i++) {
    const neighbors: number[] = [];
    for (let j = 0; j < n; j++) {
      if (adj[i * n + j] > 0 && i !== j) neighbors.push(j);
    }
    if (neighbors.length < 2) continue;

    let triangles = 0;
    for (let a = 0; a < neighbors.length; a++) {
      for (let b = a + 1; b < neighbors.length; b++) {
        if (adj[neighbors[a] * n + neighbors[b]] > 0) triangles++;
      }
    }
    const possible = (neighbors.length * (neighbors.length - 1)) / 2;
    totalCC += triangles / possible;
  }
  const clusteringCoefficient = totalCC / n;

  // Average path length and diameter (approximate)
  let totalPathLength = 0;
  let diameter = 0;
  let reachablePairs = 0;

  for (let i = 0; i < Math.min(n, 20); i++) {
    const { dist } = bfsShortestPaths(adj, n, i);
    for (let j = 0; j < n; j++) {
      if (dist[j] < Infinity && i !== j) {
        totalPathLength += dist[j];
        diameter = Math.max(diameter, dist[j]);
        reachablePairs++;
      }
    }
  }

  return {
    avgDegree,
    clusteringCoefficient,
    avgPathLength: reachablePairs > 0 ? totalPathLength / reachablePairs : 0,
    diameter,
  };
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

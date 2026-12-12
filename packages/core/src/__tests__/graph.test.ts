/**
 * Tests for Graph-Based Portfolio Allocation
 */

import { describe, it, expect } from "vitest";
import { hrpAllocation, meanHRPAllocation, hrpRiskParity } from "../portfolio/graph/hrp";
import {
  graphAllocation,
  buildCorrelationGraph,
  computeCentrality,
  louvainCommunities,
} from "../portfolio/graph/graphAllocation";
import { clusteringAllocation } from "../portfolio/graph/clusteringAllocation";
import {
  hierarchicalClustering,
  kmeansClustering,
  seriation,
  computeDistanceMatrix,
} from "../portfolio/graph/hierarchicalClustering";
import type { CovarianceMatrix, ExpectedReturns } from "../portfolio/types";
import {
  asCovarianceMatrix,
  asExpectedReturns,
  asWeights,
} from "../utils/linearAlgebra";

// Helper to create a sample covariance matrix
function createSampleCovariance(n: number): Float64Array {
  const cov = new Float64Array(n * n);
  // First pass: set diagonal (variances)
  const variances = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    variances[i] = 0.04 + Math.random() * 0.02; // Variance 0.04-0.06
    cov[i * n + i] = variances[i];
  }
  // Second pass: set off-diagonal (covariances)
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (i !== j) {
        // Correlation structure: block diagonal
        const blockI = Math.floor(i / 3);
        const blockJ = Math.floor(j / 3);
        const corr = blockI === blockJ ? 0.6 : 0.1;
        const std_i = Math.sqrt(variances[i]);
        const std_j = Math.sqrt(variances[j]);
        cov[i * n + j] = corr * std_i * std_j;
      }
    }
  }
  return cov;
}

function createSampleReturns(nAssets: number, nObs: number): Float64Array {
  const returns = new Float64Array(nObs * nAssets);
  for (let t = 0; t < nObs; t++) {
    for (let i = 0; i < nAssets; i++) {
      returns[t * nAssets + i] = (Math.random() - 0.5) * 0.04;
    }
  }
  return returns;
}

function createSampleMean(n: number): Float64Array {
  const mean = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    mean[i] = 0.001 + Math.random() * 0.002;
  }
  return mean;
}

describe("Graph-Based Portfolio Allocation", () => {
  const nAssets = 12;
  const nObs = 250;
  const cov = asCovarianceMatrix(createSampleCovariance(nAssets));
  const mean = asExpectedReturns(createSampleMean(nAssets));
  const returns = createSampleReturns(nAssets, nObs);

  describe("Distance Matrix", () => {
    it("should compute angular distance matrix", () => {
      const dist = computeDistanceMatrix(cov, nAssets, "angular", false);
      expect(dist.length).toBe(nAssets * nAssets);
      // Diagonal should be 0
      for (let i = 0; i < nAssets; i++) {
        expect(dist[i * nAssets + i]).toBeCloseTo(0, 5);
      }
      // Symmetric
      for (let i = 0; i < nAssets; i++) {
        for (let j = 0; j < nAssets; j++) {
          expect(dist[i * nAssets + j]).toBeCloseTo(dist[j * nAssets + i], 5);
        }
      }
    });

    it("should compute different distance metrics", () => {
      const angular = computeDistanceMatrix(cov, nAssets, "angular", false);
      const absolute = computeDistanceMatrix(cov, nAssets, "absolute", false);
      const squared = computeDistanceMatrix(cov, nAssets, "squared", false);
      const correlation = computeDistanceMatrix(
        cov,
        nAssets,
        "correlation",
        false,
      );

      // All should be valid distance matrices
      for (const dist of [angular, absolute, squared, correlation]) {
        for (let i = 0; i < nAssets; i++) {
          expect(dist[i * nAssets + i]).toBeCloseTo(0, 5);
          for (let j = 0; j < nAssets; j++) {
            expect(dist[i * nAssets + j]).toBeGreaterThanOrEqual(0);
          }
        }
      }
    });
  });

  describe("Hierarchical Clustering", () => {
    it("should perform hierarchical clustering with Ward linkage", () => {
      const { tree, linkageMatrix } = hierarchicalClustering(cov, nAssets, {
        linkage: "ward",
        distanceMetric: "angular",
        minClusterSize: 1,
        useCovariance: false,
        regularization: 1e-8,
      });

      expect(tree).toBeDefined();
      expect(tree.assets.length).toBe(nAssets);
      expect(linkageMatrix.length).toBe(nAssets - 1);
    });

    it("should perform hierarchical clustering with different linkages", () => {
      for (const linkage of [
        "single",
        "complete",
        "average",
        "ward",
      ] as const) {
        const { tree } = hierarchicalClustering(cov, nAssets, {
          linkage,
          distanceMetric: "angular",
          minClusterSize: 1,
          useCovariance: false,
          regularization: 1e-8,
        });
        expect(tree.assets.length).toBe(nAssets);
      }
    });

    it("should seriate assets correctly", () => {
      const { tree } = hierarchicalClustering(cov, nAssets, {
        linkage: "ward",
        distanceMetric: "angular",
        minClusterSize: 1,
        useCovariance: false,
        regularization: 1e-8,
      });

      const order = seriation(tree);
      expect(order.length).toBe(nAssets);
      // Should contain all assets exactly once
      const sorted = [...order].sort((a, b) => a - b);
      expect(sorted).toEqual(Array.from({ length: nAssets }, (_, i) => i));
    });
  });

  describe("K-means Clustering", () => {
    it("should cluster returns data", () => {
      const result = kmeansClustering(returns, nAssets, nObs, 3, 50, 1e-4);
      expect(result.labels.length).toBe(nObs);
      expect(result.centers.length).toBe(3);
      expect(result.centers[0].length).toBe(nAssets);
      expect(result.iterations).toBeGreaterThan(0);
      expect(result.inertia).toBeGreaterThanOrEqual(0);
    });

    it("should handle different cluster counts", () => {
      for (const k of [2, 3, 4, 5]) {
        const result = kmeansClustering(returns, nAssets, nObs, k, 50, 1e-4);
        expect(result.centers.length).toBe(k);
      }
    });
  });

  describe("Hierarchical Risk Parity (HRP)", () => {
    it("should compute HRP allocation", () => {
      const result = hrpAllocation(cov, nAssets);
      expect(result.weights.length).toBe(nAssets);
      expect(result.assetOrder.length).toBe(nAssets);
      expect(result.clusterTree).toBeDefined();
      expect(result.clusterAssignments.length).toBeGreaterThan(0);
      expect(result.riskContributions.length).toBe(nAssets);
      expect(result.diversificationRatio).toBeGreaterThan(1);

      // Weights should sum to 1
      const sum = result.weights.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 5);

      // All weights should be positive
      for (const w of result.weights) {
        expect(w).toBeGreaterThanOrEqual(0);
      }
    });

    it("should compute Mean-HRP allocation", () => {
      const result = meanHRPAllocation(cov, mean, nAssets);
      expect(result.weights.length).toBe(nAssets);
      const sum = result.weights.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 5);
    });

    it("should compute HRP with risk parity", () => {
      const result = hrpRiskParity(cov, nAssets);
      expect(result.weights.length).toBe(nAssets);
      const sum = result.weights.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 5);
    });

    it("should respect minClusterSize config", () => {
      const result = hrpAllocation(cov, nAssets, { minClusterSize: 3 });
      expect(result.weights.length).toBe(nAssets);
      const sum = result.weights.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 5);
    });

    it("should work with different linkage methods", () => {
      for (const linkage of [
        "single",
        "complete",
        "average",
        "ward",
      ] as const) {
        const result = hrpAllocation(cov, nAssets, { linkage });
        expect(result.weights.length).toBe(nAssets);
        const sum = result.weights.reduce((a, b) => a + b, 0);
        expect(sum).toBeCloseTo(1, 5);
      }
    });
  });

  describe("Graph-Based Allocation", () => {
    it("should build MST graph", () => {
      const adj = buildCorrelationGraph(cov, nAssets, {
        graphType: "mst",
        communityDetection: "none",
        riskParityWithinCommunities: false,
      });
      expect(adj.length).toBe(nAssets * nAssets);

      // Count edges in MST
      let edges = 0;
      for (let i = 0; i < nAssets; i++) {
        for (let j = i + 1; j < nAssets; j++) {
          if (adj[i * nAssets + j] > 0) edges++;
        }
      }
      // MST should have n-1 edges
      expect(edges).toBe(nAssets - 1);
    });

    it("should build k-NN graph", () => {
      const adj = buildCorrelationGraph(cov, nAssets, {
        graphType: "knn",
        k: 3,
        communityDetection: "none",
        riskParityWithinCommunities: false,
      });
      // Each node should have at most k edges from its neighbors, plus incoming from others
      for (let i = 0; i < nAssets; i++) {
        let degree = 0;
        for (let j = 0; j < nAssets; j++) {
          if (adj[i * nAssets + j] > 0) degree++;
        }
        // k-NN is made symmetric, so degree can be up to n-1 in worst case
        // but typically around 2*k
        expect(degree).toBeGreaterThan(0);
        expect(degree).toBeLessThanOrEqual(nAssets);
      }
    });

    it("should build threshold graph", () => {
      const adj = buildCorrelationGraph(cov, nAssets, {
        graphType: "threshold",
        threshold: 0.5,
        communityDetection: "none",
        riskParityWithinCommunities: false,
      });
      // All edges should have weight >= threshold
      for (let i = 0; i < nAssets; i++) {
        for (let j = 0; j < nAssets; j++) {
          if (adj[i * nAssets + j] > 0) {
            expect(adj[i * nAssets + j]).toBeGreaterThanOrEqual(0.5);
          }
        }
      }
    });

    it("should compute graph allocation with Louvain communities", () => {
      const result = graphAllocation(cov, mean, nAssets, {
        graphType: "mst",
        communityDetection: "louvain",
        riskParityWithinCommunities: true,
      });

      expect(result.weights.length).toBe(nAssets);
      expect(result.communities.length).toBe(nAssets);
      expect(result.nCommunities).toBeGreaterThan(0);
      expect(result.modularity).toBeGreaterThanOrEqual(0);
      expect(result.adjacencyMatrix.length).toBe(nAssets * nAssets);
      expect(result.riskContributions.length).toBe(nAssets);
      expect(result.graphMetrics).toBeDefined();

      const sum = result.weights.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 5);
    });

    it("should compute network centrality", () => {
      const adj = buildCorrelationGraph(cov, nAssets, {
        graphType: "mst",
        communityDetection: "none",
        riskParityWithinCommunities: false,
      });
      const centrality = computeCentrality(adj, nAssets);

      expect(centrality.degree.length).toBe(nAssets);
      expect(centrality.eigenvector.length).toBe(nAssets);
      expect(centrality.betweenness.length).toBe(nAssets);
      expect(centrality.closeness.length).toBe(nAssets);
      expect(centrality.pagerank.length).toBe(nAssets);

      // PageRank should sum to 1
      const prSum = centrality.pagerank.reduce((a, b) => a + b, 0);
      expect(prSum).toBeCloseTo(1, 5);
    });

    it("should detect communities with Louvain", () => {
      const adj = buildCorrelationGraph(cov, nAssets, {
        graphType: "full",
        communityDetection: "none",
        riskParityWithinCommunities: false,
      });
      const { communities, modularity } = louvainCommunities(adj, nAssets, 1.0);

      expect(communities.length).toBe(nAssets);
      expect(modularity).toBeGreaterThanOrEqual(0);

      // Communities should be numbered consecutively from 0
      const uniqueCommunities = new Set(communities);
      expect(Math.max(...communities)).toBe(uniqueCommunities.size - 1);
    });
  });

  describe("Clustering-Based Allocation", () => {
    it("should compute clustering allocation with K-means", () => {
      const result = clusteringAllocation(returns, cov, mean, nAssets, nObs, {
        algorithm: "kmeans",
        nClusters: 3,
        riskParityWithinClusters: true,
        clusterAllocation: "risk-parity",
      });

      expect(result.weights.length).toBe(nAssets);
      expect(result.clustering.nClusters).toBe(3);
      expect(result.clusterWeights.length).toBe(3);
      expect(result.assetWeights.size).toBe(3);
      expect(result.riskContributions.length).toBe(nAssets);
      expect(result.diversificationRatio).toBeGreaterThan(1);

      const sum = result.weights.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 5);
    });

    it("should compute clustering allocation with Spectral", () => {
      const result = clusteringAllocation(returns, cov, mean, nAssets, nObs, {
        algorithm: "spectral",
        nClusters: 3,
        riskParityWithinClusters: true,
        clusterAllocation: "inverse-volatility",
      });

      expect(result.weights.length).toBe(nAssets);
      expect(result.clustering.nClusters).toBe(3);
      const sum = result.weights.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 5);
    });

    it("should compute clustering allocation with Hierarchical", () => {
      const result = clusteringAllocation(returns, cov, mean, nAssets, nObs, {
        algorithm: "hierarchical",
        nClusters: 3,
        riskParityWithinClusters: true,
        clusterAllocation: "equal",
      });

      expect(result.weights.length).toBe(nAssets);
      expect(result.clustering.nClusters).toBe(3);
      expect(result.clustering.linkageMatrix).toBeDefined();
      const sum = result.weights.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 5);
    });

    it("should auto-determine number of clusters", () => {
      const result = clusteringAllocation(returns, cov, mean, nAssets, nObs, {
        algorithm: "kmeans",
        // nClusters not specified
        riskParityWithinClusters: true,
        clusterAllocation: "risk-parity",
      });

      expect(result.weights.length).toBe(nAssets);
      expect(result.clustering.nClusters).toBeGreaterThanOrEqual(2);
      expect(result.clustering.nClusters).toBeLessThanOrEqual(
        Math.floor(Math.sqrt(nAssets)),
      );
      const sum = result.weights.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 5);
    });

    it("should work with different cluster allocation methods", () => {
      for (const method of [
        "equal",
        "risk-parity",
        "inverse-volatility",
      ] as const) {
        const result = clusteringAllocation(returns, cov, mean, nAssets, nObs, {
          algorithm: "kmeans",
          nClusters: 3,
          riskParityWithinClusters: true,
          clusterAllocation: method,
        });
        expect(result.weights.length).toBe(nAssets);
        const sum = result.weights.reduce((a, b) => a + b, 0);
        expect(sum).toBeCloseTo(1, 5);
      }
    });
  });

  describe("Integration: Different methods produce different allocations", () => {
    it("should produce different weights for different methods", () => {
      const hrp = hrpAllocation(cov, nAssets);
      const graph = graphAllocation(cov, mean, nAssets, { graphType: "mst" });
      const cluster = clusteringAllocation(returns, cov, mean, nAssets, nObs, {
        algorithm: "kmeans",
        nClusters: 3,
      });

      // All should be valid allocations
      for (const result of [hrp, graph, cluster]) {
        const sum = result.weights.reduce((a, b) => a + b, 0);
        expect(sum).toBeCloseTo(1, 5);
      }

      // They should generally be different (not exactly equal)
      const hrpVsGraph = hrp.weights.reduce(
        (sum, w, i) => sum + Math.abs(w - graph.weights[i]),
        0,
      );
      expect(hrpVsGraph).toBeGreaterThan(0.01); // At least some difference
    });
  });
});

/**
 * Graph-Based Portfolio Allocation Module
 *
 * This module provides advanced portfolio allocation methods based on graph theory
 * and clustering algorithms:
 *
 * - Hierarchical Risk Parity (HRP)
 * - Graph-based allocation (MST, k-NN, community detection)
 * - Clustering-based allocation (K-means, Spectral, Hierarchical, GMM)
 * - Network centrality measures
 */

// Types
export * from "./graphTypes";

// Hierarchical Clustering
export * from "./hierarchicalClustering";

// Hierarchical Risk Parity
export * from "./hrp";

// Graph-based Allocation
export * from "./graphAllocation";

// Clustering-based Allocation
export * from "./clusteringAllocation";

/**
 * Main entry point for graph-based portfolio optimization
 */
import { hrpAllocation, meanHRPAllocation, hrpRiskParity } from "./hrp";
import {
  graphAllocation,
  computeCentrality,
  buildCorrelationGraph,
  louvainCommunities,
} from "./graphAllocation";
import { clusteringAllocation } from "./clusteringAllocation";

export const graphAllocationMethods = {
  hrp: hrpAllocation,
  meanHRP: meanHRPAllocation,
  hrpRiskParity: hrpRiskParity,
  graphAllocation: graphAllocation,
  clusteringAllocation: clusteringAllocation,
  computeCentrality: computeCentrality,
  buildCorrelationGraph: buildCorrelationGraph,
  louvainCommunities: louvainCommunities,
};

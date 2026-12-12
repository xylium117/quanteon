/**
 * Graph-Based Portfolio Allocation Types
 * Types for hierarchical risk parity, clustering, and graph-based allocation
 */

import type { Weights, CovarianceMatrix, ExpectedReturns } from "../types";

/** Re-export branded types for graph-based allocation module */
export type { Weights, CovarianceMatrix, ExpectedReturns };

/**
 * Linkage criteria for hierarchical clustering
 */
export type LinkageMethod =
  | "single" // Minimum distance between clusters
  | "complete" // Maximum distance between clusters
  | "average" // Average distance between clusters
  | "ward"; // Ward's minimum variance method

/**
 * Distance metric for correlation/covariance matrices
 */
export type DistanceMetric =
  | "angular" // d = sqrt(0.5 * (1 - rho))
  | "absolute" // d = sqrt(1 - rho^2)
  | "squared" // d = 1 - rho^2
  | "correlation"; // d = 1 - |rho|

/**
 * Configuration for Hierarchical Risk Parity (HRP)
 */
export interface HRPConfig {
  /** Linkage method for hierarchical clustering */
  linkage: LinkageMethod;
  /** Distance metric */
  distanceMetric: DistanceMetric;
  /** Minimum cluster size for recursive bisection */
  minClusterSize: number;
  /** Whether to use covariance (true) or correlation (false) */
  useCovariance: boolean;
  /** Regularization for near-singular matrices */
  regularization: number;
}

/**
 * Configuration for graph-based allocation
 */
export interface GraphAllocationConfig {
  /** Graph construction method */
  graphType: "mst" | "knn" | "threshold" | "full";
  /** Number of neighbors for k-NN graph */
  k?: number;
  /** Correlation threshold for threshold graph */
  threshold?: number;
  /** Community detection algorithm */
  communityDetection: "louvain" | "spectral" | "label-propagation" | "none";
  /** Resolution parameter for community detection */
  resolution?: number;
  /** Whether to use risk parity within communities */
  riskParityWithinCommunities: boolean;
  /** Diversification target */
  diversificationTarget?: number;
}

/**
 * Configuration for clustering-based allocation
 */
export interface ClusteringAllocationConfig {
  /** Clustering algorithm */
  algorithm: "kmeans" | "spectral" | "hierarchical" | "gmm";
  /** Number of clusters (if known) */
  nClusters?: number;
  /** Distance metric */
  distanceMetric: DistanceMetric;
  /** Maximum iterations for k-means */
  maxIterations?: number;
  /** Convergence tolerance */
  tolerance?: number;
  /** Whether to use risk parity within clusters */
  riskParityWithinClusters: boolean;
  /** Cluster allocation method */
  clusterAllocation: "equal" | "risk-parity" | "inverse-volatility" | "custom";
}

/**
 * Result of hierarchical clustering
 */
export interface ClusteringResult {
  /** Cluster assignments for each asset */
  labels: number[];
  /** Number of clusters */
  nClusters: number;
  /** Cluster centers (for k-means) */
  centers?: Float64Array[];
  /** Hierarchical linkage matrix (for hierarchical) - array of [cluster1, cluster2, distance, size] */
  linkageMatrix?: Float64Array[];
  /** Silhouette score */
  silhouetteScore?: number;
  /** Inertia (within-cluster sum of squares) */
  inertia?: number;
}

/**
 * Result of hierarchical clustering tree
 */
export interface ClusterTreeNode {
  /** Node index */
  index: number;
  /** Left child */
  left: ClusterTreeNode | null;
  /** Right child */
  right: ClusterTreeNode | null;
  /** Assets in this cluster */
  assets: number[];
  /** Distance between merged clusters */
  distance: number;
  /** Size of cluster */
  size: number;
}

/**
 * HRP allocation result
 */
export interface HRPResult {
  /** Portfolio weights */
  weights: Weights;
  /** Cluster tree */
  clusterTree: ClusterTreeNode;
  /** Asset ordering from seriation */
  assetOrder: number[];
  /** Cluster assignments at each level */
  clusterAssignments: number[][];
  /** Risk contributions */
  riskContributions: Float64Array;
  /** Diversification ratio */
  diversificationRatio: number;
}

/**
 * Graph-based allocation result
 */
export interface GraphAllocationResult {
  /** Portfolio weights */
  weights: Weights;
  /** Adjacency matrix of the graph */
  adjacencyMatrix: Float64Array;
  /** Community assignments */
  communities: number[];
  /** Number of communities */
  nCommunities: number;
  /** Modularity score */
  modularity: number;
  /** Graph metrics */
  graphMetrics: {
    avgDegree: number;
    clusteringCoefficient: number;
    avgPathLength: number;
    diameter: number;
  };
  /** Risk contributions */
  riskContributions: Float64Array;
}

/**
 * Clustering-based allocation result
 */
export interface ClusteringAllocationResult {
  /** Portfolio weights */
  weights: Weights;
  /** Clustering result */
  clustering: ClusteringResult;
  /** Cluster-level weights */
  clusterWeights: Float64Array;
  /** Asset-level weights within clusters */
  assetWeights: Map<number, Float64Array>;
  /** Risk contributions */
  riskContributions: Float64Array;
  /** Diversification ratio */
  diversificationRatio: number;
}

/**
 * Network centrality measures for assets
 */
export interface NetworkCentrality {
  /** Degree centrality */
  degree: Float64Array;
  /** Eigenvector centrality */
  eigenvector: Float64Array;
  /** Betweenness centrality */
  betweenness: Float64Array;
  /** Closeness centrality */
  closeness: Float64Array;
  /** PageRank centrality */
  pagerank: Float64Array;
}

/**
 * Default configurations
 */
export const DEFAULT_HRP_CONFIG: HRPConfig = {
  linkage: "ward",
  distanceMetric: "angular",
  minClusterSize: 1,
  useCovariance: false,
  regularization: 1e-8,
};

export const DEFAULT_GRAPH_CONFIG: GraphAllocationConfig = {
  graphType: "mst",
  communityDetection: "louvain",
  resolution: 1.0,
  riskParityWithinCommunities: true,
};

export const DEFAULT_CLUSTERING_CONFIG: ClusteringAllocationConfig = {
  algorithm: "kmeans",
  distanceMetric: "angular",
  maxIterations: 100,
  tolerance: 1e-4,
  riskParityWithinClusters: true,
  clusterAllocation: "risk-parity",
};

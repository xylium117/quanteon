/**
 * Zero-Copy Memory Architecture
 *
 * Provides high-performance memory management for Monte Carlo simulation:
 * - SharedArrayBuffer for cross-worker sharing
 * - Memory pools for allocation-free hot paths
 * - Ring buffers for streaming data
 * - Zero-copy views and reinterpretation
 * - Transferable objects for worker communication
 * - Structured buffer layouts for common patterns
 */

export * from "./zeroCopy";

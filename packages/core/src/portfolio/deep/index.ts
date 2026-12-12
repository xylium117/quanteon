/**
 * Deep Learning Portfolio Allocation Module
 *
 * Neural network-based portfolio optimization including:
 * - Feedforward networks for static allocation
 * - LSTM networks for temporal patterns
 * - Attention mechanisms for feature interaction
 * - Ensemble methods for robust predictions
 * - Custom loss functions (Sharpe, risk-parity, etc.)
 */

export * from "./deepTypes";
export * from "./tensor";
export * from "./model";
export * from "./features";
export * from "./allocation";

import {
  trainDeepAllocationModel,
  predictDeepAllocation,
  deepPortfolioAllocation,
} from "./allocation";
import {
  PortfolioModel,
  ModelEnsemble,
  createDefaultModel,
  createLSTMModel,
  createAttentionModel,
} from "./model";

export const deepAllocationMethods = {
  trainDeepAllocationModel,
  predictDeepAllocation,
  deepPortfolioAllocation,
  PortfolioModel,
  ModelEnsemble,
  createDefaultModel,
  createLSTMModel,
  createAttentionModel,
};

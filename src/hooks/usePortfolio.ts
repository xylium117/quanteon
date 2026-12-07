/**
 * React hooks for Quanteon Portfolio API (qallocation)
 * Portfolio optimization, risk metrics, backtesting
 */

import { useState, useCallback } from "react";
import {
  getApiClient,
  QuanteonApiClient,
  ApiError,
  PortfolioOptimizeRequest,
  OptimizationResult,
  RiskMetricsRequest,
  RiskMetricsResult,
  BacktestSubmitRequest,
  BacktestJobResponse,
} from "@/api";

// ============================================================================
// Types
// ============================================================================

export interface UsePortfolioOptimizationReturn {
  optimize: (
    request: PortfolioOptimizeRequest,
  ) => Promise<OptimizationResult | null>;
  loading: boolean;
  error: ApiError | null;
}

export interface UseRiskMetricsReturn {
  calculate: (request: RiskMetricsRequest) => Promise<RiskMetricsResult | null>;
  loading: boolean;
  error: ApiError | null;
}

export interface UseBacktestReturn {
  submit: (
    request: BacktestSubmitRequest,
  ) => Promise<BacktestJobResponse | null>;
  loading: boolean;
  error: ApiError | null;
}

// ============================================================================
// Hooks
// ============================================================================

export function usePortfolioOptimization(): UsePortfolioOptimizationReturn {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const optimize = useCallback(
    async (
      request: PortfolioOptimizeRequest,
    ): Promise<OptimizationResult | null> => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.optimizePortfolio(request);
      } catch (err) {
        const apiError =
          err instanceof ApiError ? err : new ApiError(String(err));
        setError(apiError);
        return null;
      } finally {
        setLoading(false);
      }
    },
    [apiClient],
  );

  return { optimize, loading, error };
}

export function useRiskMetrics(): UseRiskMetricsReturn {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const calculate = useCallback(
    async (request: RiskMetricsRequest): Promise<RiskMetricsResult | null> => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.calculateRiskMetrics(request);
      } catch (err) {
        const apiError =
          err instanceof ApiError ? err : new ApiError(String(err));
        setError(apiError);
        return null;
      } finally {
        setLoading(false);
      }
    },
    [apiClient],
  );

  return { calculate, loading, error };
}

export function useBacktest(): UseBacktestReturn {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const submit = useCallback(
    async (
      request: BacktestSubmitRequest,
    ): Promise<BacktestJobResponse | null> => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.submitBacktest(request);
      } catch (err) {
        const apiError =
          err instanceof ApiError ? err : new ApiError(String(err));
        setError(apiError);
        return null;
      } finally {
        setLoading(false);
      }
    },
    [apiClient],
  );

  return { submit, loading, error };
}

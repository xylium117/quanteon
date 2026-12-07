/**
 * React hooks for Quanteon Compute API (quantcore)
 * Monte Carlo simulation, analytical pricing, Greeks
 */

import { useState, useCallback } from "react";
import {
  getApiClient,
  QuanteonApiClient,
  ApiError,
  MonteCarloRequest,
  MonteCarloResult,
  AnalyticalPricingRequest,
  PricingResult,
  GreeksRequest,
  GreeksResult,
} from "@/api";

// ============================================================================
// Types
// ============================================================================

export interface UseMonteCarloReturn {
  run: (request: MonteCarloRequest) => Promise<MonteCarloResult | null>;
  loading: boolean;
  error: ApiError | null;
}

export interface UseAnalyticalPricingReturn {
  price: (request: AnalyticalPricingRequest) => Promise<PricingResult | null>;
  loading: boolean;
  error: ApiError | null;
}

export interface UseGreeksReturn {
  calculate: (request: GreeksRequest) => Promise<GreeksResult | null>;
  loading: boolean;
  error: ApiError | null;
}

// ============================================================================
// Hooks
// ============================================================================

export function useMonteCarlo(): UseMonteCarloReturn {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const run = useCallback(
    async (request: MonteCarloRequest): Promise<MonteCarloResult | null> => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.runMonteCarlo(request);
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

  return { run, loading, error };
}

export function useAnalyticalPricing(): UseAnalyticalPricingReturn {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const price = useCallback(
    async (
      request: AnalyticalPricingRequest,
    ): Promise<PricingResult | null> => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.priceOption(request);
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

  return { price, loading, error };
}

export function useGreeks(): UseGreeksReturn {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const calculate = useCallback(
    async (request: GreeksRequest): Promise<GreeksResult | null> => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.calculateGreeks(request);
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

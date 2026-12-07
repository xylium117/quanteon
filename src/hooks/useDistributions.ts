/**
 * React hooks for Quanteon Distributions API (quantcore)
 */

import { useState, useCallback, useEffect } from "react";
import {
  getApiClient,
  QuanteonApiClient,
  ApiError,
  DistributionInfo,
  FitResult,
} from "@/api";

// ============================================================================
// Types
// ============================================================================

export interface UseDistributionsReturn {
  distributions: DistributionInfo[];
  loading: boolean;
  error: ApiError | null;
  refetch: () => Promise<void>;
}

export interface UseDistributionReturn {
  distribution: DistributionInfo | null;
  loading: boolean;
  error: ApiError | null;
  refetch: () => Promise<void>;
}

export interface UseSampleDistributionReturn {
  sample: (
    name: string,
    parameters: Record<string, unknown>,
    n: number,
    seed?: number,
  ) => Promise<number[]>;
  loading: boolean;
  error: ApiError | null;
}

export interface UseDistributionFunctionsReturn {
  pdf: (
    name: string,
    parameters: Record<string, unknown>,
    x: number,
  ) => Promise<number>;
  cdf: (
    name: string,
    parameters: Record<string, unknown>,
    x: number,
  ) => Promise<number>;
  quantile: (
    name: string,
    parameters: Record<string, unknown>,
    p: number,
  ) => Promise<number>;
  loading: boolean;
  error: ApiError | null;
}

export interface UseFitDistributionReturn {
  fit: (
    data: number[],
    candidates: string[],
    method?: "mle" | "mom",
  ) => Promise<FitResult>;
  loading: boolean;
  error: ApiError | null;
}

// ============================================================================
// Hooks
// ============================================================================

export function useDistributions(params?: {
  page?: number;
  perPage?: number;
}): UseDistributionsReturn {
  const apiClient = getApiClient();
  const [distributions, setDistributions] = useState<DistributionInfo[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const fetchDistributions = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const response = await apiClient.listDistributions(params);
      setDistributions(response.items);
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(String(err)));
    } finally {
      setLoading(false);
    }
  }, [apiClient, params?.page, params?.perPage]);

  useEffect(() => {
    fetchDistributions();
  }, [fetchDistributions]);

  return { distributions, loading, error, refetch: fetchDistributions };
}

export function useDistribution(name: string): UseDistributionReturn {
  const apiClient = getApiClient();
  const [distribution, setDistribution] = useState<DistributionInfo | null>(
    null,
  );
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const fetchDistribution = useCallback(async () => {
    if (!name) return;
    setLoading(true);
    setError(null);
    try {
      const data = await apiClient.getDistribution(name);
      setDistribution(data);
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(String(err)));
    } finally {
      setLoading(false);
    }
  }, [apiClient, name]);

  useEffect(() => {
    fetchDistribution();
  }, [fetchDistribution]);

  return { distribution, loading, error, refetch: fetchDistribution };
}

export function useSampleDistribution(): UseSampleDistributionReturn {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const sample = useCallback(
    async (
      name: string,
      parameters: Record<string, unknown>,
      n: number,
      seed?: number,
    ) => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.sampleDistribution(name, parameters, n, seed);
      } catch (err) {
        const apiError =
          err instanceof ApiError ? err : new ApiError(String(err));
        setError(apiError);
        return [];
      } finally {
        setLoading(false);
      }
    },
    [apiClient],
  );

  return { sample, loading, error };
}

export function useDistributionFunctions(): UseDistributionFunctionsReturn {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const pdf = useCallback(
    async (name: string, parameters: Record<string, unknown>, x: number) => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.distributionPdf(name, parameters, x);
      } catch (err) {
        const apiError =
          err instanceof ApiError ? err : new ApiError(String(err));
        setError(apiError);
        return NaN;
      } finally {
        setLoading(false);
      }
    },
    [apiClient],
  );

  const cdf = useCallback(
    async (name: string, parameters: Record<string, unknown>, x: number) => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.distributionCdf(name, parameters, x);
      } catch (err) {
        const apiError =
          err instanceof ApiError ? err : new ApiError(String(err));
        setError(apiError);
        return NaN;
      } finally {
        setLoading(false);
      }
    },
    [apiClient],
  );

  const quantile = useCallback(
    async (name: string, parameters: Record<string, unknown>, p: number) => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.distributionQuantile(name, parameters, p);
      } catch (err) {
        const apiError =
          err instanceof ApiError ? err : new ApiError(String(err));
        setError(apiError);
        return NaN;
      } finally {
        setLoading(false);
      }
    },
    [apiClient],
  );

  return { pdf, cdf, quantile, loading, error };
}

export function useFitDistribution(): UseFitDistributionReturn {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const fit = useCallback(
    async (
      data: number[],
      candidates: string[],
      method: "mle" | "mom" = "mle",
    ) => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.fitDistribution(data, candidates, method);
      } catch (err) {
        const apiError =
          err instanceof ApiError ? err : new ApiError(String(err));
        setError(apiError);
        throw apiError;
      } finally {
        setLoading(false);
      }
    },
    [apiClient],
  );

  return { fit, loading, error };
}

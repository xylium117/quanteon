/**
 * React hooks for Quanteon Market Data API (qdata)
 * Historical bars, ticks, symbol search, provider status
 */

import { useState, useCallback, useEffect } from "react";
import {
  getApiClient,
  QuanteonApiClient,
  ApiError,
  BarsRequest,
  BarData,
  TickData,
  SymbolSearchRequest,
  SymbolInfo,
  ProviderStatus,
} from "@/api";

// ============================================================================
// Types
// ============================================================================

export interface UseBarsReturn {
  bars: BarData[];
  loading: boolean;
  error: ApiError | null;
  refetch: () => Promise<void>;
}

export interface UseTicksReturn {
  ticks: TickData[];
  loading: boolean;
  error: ApiError | null;
  fetch: (symbols: string[], start: Date, end: Date) => Promise<void>;
}

export interface UseSymbolSearchReturn {
  results: SymbolInfo[];
  loading: boolean;
  error: ApiError | null;
  search: (
    query: string,
    options?: { exchange?: string; assetType?: string; limit?: number },
  ) => Promise<void>;
}

export interface UseProviderStatusReturn {
  status: ProviderStatus | null;
  loading: boolean;
  error: ApiError | null;
  refetch: () => Promise<void>;
}

// ============================================================================
// Hooks
// ============================================================================

export function useBars(params: BarsRequest): UseBarsReturn {
  const apiClient = getApiClient();
  const [bars, setBars] = useState<BarData[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const fetchBars = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await apiClient.getBars(params);
      setBars(data);
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(String(err)));
    } finally {
      setLoading(false);
    }
  }, [
    apiClient,
    params.symbols.join(","),
    params.timeframe,
    params.start.toISOString(),
    params.end.toISOString(),
    params.adjustment,
  ]);

  useEffect(() => {
    fetchBars();
  }, [fetchBars]);

  return { bars, loading, error, refetch: fetchBars };
}

export function useTicks(): UseTicksReturn {
  const apiClient = getApiClient();
  const [ticks, setTicks] = useState<TickData[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const fetch = useCallback(
    async (symbols: string[], start: Date, end: Date) => {
      setLoading(true);
      setError(null);
      try {
        const data = await apiClient.getTicks(symbols, start, end);
        setTicks(data);
      } catch (err) {
        setError(err instanceof ApiError ? err : new ApiError(String(err)));
      } finally {
        setLoading(false);
      }
    },
    [apiClient],
  );

  return { ticks, loading, error, fetch };
}

export function useSymbolSearch(): UseSymbolSearchReturn {
  const apiClient = getApiClient();
  const [results, setResults] = useState<SymbolInfo[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const search = useCallback(
    async (
      query: string,
      options?: { exchange?: string; assetType?: string; limit?: number },
    ) => {
      if (!query.trim()) {
        setResults([]);
        return;
      }

      setLoading(true);
      setError(null);
      try {
        const data = await apiClient.searchSymbols({
          query,
          exchange: options?.exchange,
          asset_type: options?.assetType,
          limit: options?.limit,
        });
        setResults(data);
      } catch (err) {
        setError(err instanceof ApiError ? err : new ApiError(String(err)));
      } finally {
        setLoading(false);
      }
    },
    [apiClient],
  );

  return { results, loading, error, search };
}

export function useProviderStatus(): UseProviderStatusReturn {
  const apiClient = getApiClient();
  const [status, setStatus] = useState<ProviderStatus | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const fetchStatus = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await apiClient.getProviderStatus();
      setStatus(data);
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(String(err)));
    } finally {
      setLoading(false);
    }
  }, [apiClient]);

  useEffect(() => {
    fetchStatus();
  }, [fetchStatus]);

  return { status, loading, error, refetch: fetchStatus };
}

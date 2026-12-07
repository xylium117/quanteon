/**
 * React hooks for Quanteon Visualization API (qvizz)
 * Chart rendering, templates
 */

import { useState, useCallback, useEffect } from "react";
import {
  getApiClient,
  QuanteonApiClient,
  ApiError,
  VizRenderRequest,
  VizRenderResponse,
  ChartTemplate,
} from "@/api";

// ============================================================================
// Types
// ============================================================================

export interface UseRenderChartReturn {
  render: (request: VizRenderRequest) => Promise<VizRenderResponse | null>;
  loading: boolean;
  error: ApiError | null;
}

export interface UseChartTemplatesReturn {
  templates: ChartTemplate[];
  loading: boolean;
  error: ApiError | null;
  refetch: () => Promise<void>;
}

// ============================================================================
// Hooks
// ============================================================================

export function useRenderChart(): UseRenderChartReturn {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const render = useCallback(
    async (request: VizRenderRequest): Promise<VizRenderResponse | null> => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.renderChart(request);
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

  return { render, loading, error };
}

export function useChartTemplates(): UseChartTemplatesReturn {
  const apiClient = getApiClient();
  const [templates, setTemplates] = useState<ChartTemplate[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const fetchTemplates = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await apiClient.listChartTemplates();
      setTemplates(data);
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(String(err)));
    } finally {
      setLoading(false);
    }
  }, [apiClient]);

  useEffect(() => {
    fetchTemplates();
  }, [fetchTemplates]);

  return { templates, loading, error, refetch: fetchTemplates };
}

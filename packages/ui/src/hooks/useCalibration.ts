/**
 * React hooks for Quanteon Calibration API (qalibrate)
 * Model calibration, parameter estimation
 */

import { useState, useCallback, useEffect } from "react";
import {
  getApiClient,
  QuanteonApiClient,
  ApiError,
  CalibrationJobRequest,
  CalibrationJobResponse,
} from "@/api";

// ============================================================================
// Types
// ============================================================================

export interface UseCalibrationModelsReturn {
  models: string[];
  loading: boolean;
  error: ApiError | null;
  refetch: () => Promise<void>;
}

export interface UseSubmitCalibrationReturn {
  submit: (
    request: CalibrationJobRequest,
  ) => Promise<CalibrationJobResponse | null>;
  loading: boolean;
  error: ApiError | null;
}

// ============================================================================
// Hooks
// ============================================================================

export function useCalibrationModels(): UseCalibrationModelsReturn {
  const apiClient = getApiClient();
  const [models, setModels] = useState<string[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const fetchModels = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await apiClient.listCalibrationModels();
      setModels(data);
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(String(err)));
    } finally {
      setLoading(false);
    }
  }, [apiClient]);

  useEffect(() => {
    fetchModels();
  }, [fetchModels]);

  return { models, loading, error, refetch: fetchModels };
}

export function useSubmitCalibration(): UseSubmitCalibrationReturn {
  const apiClient = getApiClient();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const submit = useCallback(
    async (
      request: CalibrationJobRequest,
    ): Promise<CalibrationJobResponse | null> => {
      setLoading(true);
      setError(null);
      try {
        return await apiClient.submitCalibration(request);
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

/**
 * React hooks for Quanteon Job Management API
 * Async job polling, cancellation
 */

import { useState, useCallback, useEffect, useRef } from "react";
import { getApiClient, QuanteonApiClient, ApiError, JobInfo } from "@/api";

// ============================================================================
// Types
// ============================================================================

export interface UseJobStatusReturn {
  job: JobInfo | null;
  loading: boolean;
  error: ApiError | null;
  refetch: () => Promise<void>;
  cancel: () => Promise<void>;
}

export interface UseJobPollReturn {
  job: JobInfo | null;
  loading: boolean;
  error: ApiError | null;
  startPolling: (jobId: string, interval?: number) => void;
  stopPolling: () => void;
}

// ============================================================================
// Hooks
// ============================================================================

export function useJobStatus(jobId: string | null): UseJobStatusReturn {
  const apiClient = getApiClient();
  const [job, setJob] = useState<JobInfo | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const fetchJob = useCallback(async () => {
    if (!jobId) return;
    setLoading(true);
    setError(null);
    try {
      const data = await apiClient.getJobStatus(jobId);
      setJob(data);
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(String(err)));
    } finally {
      setLoading(false);
    }
  }, [apiClient, jobId]);

  const cancel = useCallback(async () => {
    if (!jobId) return;
    setError(null);
    try {
      await apiClient.cancelJob(jobId);
      await fetchJob();
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(String(err)));
    }
  }, [apiClient, jobId, fetchJob]);

  useEffect(() => {
    fetchJob();
  }, [fetchJob]);

  return { job, loading, error, refetch: fetchJob, cancel };
}

export function useJobPoll(): UseJobPollReturn {
  const apiClient = getApiClient();
  const [job, setJob] = useState<JobInfo | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);

  const intervalRef = useRef<number | null>(null);
  const jobIdRef = useRef<string | null>(null);

  const poll = useCallback(async () => {
    if (!jobIdRef.current) return;
    try {
      const data = await apiClient.getJobStatus(jobIdRef.current);
      setJob(data);
      if (data.status === "completed" || data.status === "failed") {
        if (intervalRef.current) {
          clearInterval(intervalRef.current);
          intervalRef.current = null;
        }
      }
    } catch (err) {
      setError(err instanceof ApiError ? err : new ApiError(String(err)));
      if (intervalRef.current) {
        clearInterval(intervalRef.current);
        intervalRef.current = null;
      }
    }
  }, [apiClient]);

  const startPolling = useCallback(
    (jobId: string, interval = 1000) => {
      stopPolling();
      jobIdRef.current = jobId;
      setLoading(true);
      setError(null);
      poll();
      intervalRef.current = window.setInterval(poll, interval);
    },
    [poll],
  );

  const stopPolling = useCallback(() => {
    if (intervalRef.current) {
      clearInterval(intervalRef.current);
      intervalRef.current = null;
    }
    jobIdRef.current = null;
    setLoading(false);
  }, []);

  useEffect(() => {
    return () => {
      if (intervalRef.current) {
        clearInterval(intervalRef.current);
      }
    };
  }, []);

  return { job, loading, error, startPolling, stopPolling };
}

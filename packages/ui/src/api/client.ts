export interface ApiClientConfig {
  baseUrl?: string;
  timeout?: number;
}

export class ApiError extends Error {
  constructor(
    message: string,
    public status?: number,
    public code?: string,
  ) {
    super(message);
    this.name = "ApiError";
  }
}

export type CalibrationJobRequest = Record<string, any>;
export type CalibrationJobResponse = Record<string, any>;
export type MonteCarloRequest = Record<string, any>;
export type MonteCarloResult = Record<string, any>;
export type AnalyticalPricingRequest = Record<string, any>;
export type PricingResult = Record<string, any>;
export type GreeksRequest = Record<string, any>;
export type GreeksResult = Record<string, any>;
export type DistributionInfo = Record<string, any>;
export type FitResult = Record<string, any>;
export type JobInfo = Record<string, any>;
export type BarsRequest = Record<string, any>;
export type BarData = Record<string, any>;
export type TickData = Record<string, any>;
export type SymbolSearchRequest = Record<string, any>;
export type SymbolInfo = Record<string, any>;
export type ProviderStatus = Record<string, any>;
export type PortfolioOptimizeRequest = Record<string, any>;
export type OptimizationResult = Record<string, any>;
export type RiskMetricsRequest = Record<string, any>;
export type RiskMetricsResult = Record<string, any>;
export type BacktestSubmitRequest = Record<string, any>;
export type BacktestJobResponse = Record<string, any>;
export type VizRenderRequest = Record<string, any>;
export type VizRenderResponse = Record<string, any>;
export type ChartTemplate = Record<string, any>;

export class QuanteonApiClient {
  constructor(public config: ApiClientConfig = {}) {}

  async get<T = any>(_url: string, _params?: Record<string, any>): Promise<T> {
    throw new ApiError("API client not configured");
  }

  async post<T = any>(_url: string, _body?: any): Promise<T> {
    throw new ApiError("API client not configured");
  }

  [key: string]: any;
}

export const ApiClient = QuanteonApiClient;
export const apiClient = new QuanteonApiClient();
export const api = apiClient;
export function getApiClient(): QuanteonApiClient {
  return apiClient;
}
export default apiClient;

/**
 * Quanteon API Client
 * Communicates with the Quanteon backend via GraphQL and REST endpoints
 * Covers all crate capabilities: quantcore, qdata, qallocation, qexec, qalibrate, qvizz
 */

export interface ApiConfig {
  baseUrl: string;
  wsUrl?: string;
  graphqlEndpoint?: string;
  authToken?: string;
}

export interface GraphQLRequest {
  query: string;
  operationName?: string;
  variables?: Record<string, unknown>;
}

export interface GraphQLResponse<T = unknown> {
  data?: T;
  errors?: Array<{ message: string }>;
}

// ============================================================================
// API Client Class
// ============================================================================

export class QuanteonApiClient {
  private config: ApiConfig;
  private defaultHeaders: Record<string, string>;

  constructor(config: ApiConfig) {
    this.config = config;
    this.defaultHeaders = {
      "Content-Type": "application/json",
    };
  }

  setAuthToken(token: string): void {
    this.config.authToken = token;
  }

  private getHeaders(): Record<string, string> {
    const headers = { ...this.defaultHeaders };
    if (this.config.authToken) {
      headers["Authorization"] = `Bearer ${this.config.authToken}`;
    }
    return headers;
  }

  // ---------------------------------------------------------------------------
  // Generic REST Helper
  // ---------------------------------------------------------------------------

  private async request<T>(
    path: string,
    options: RequestInit = {},
  ): Promise<T> {
    const url = `${this.config.baseUrl}${path}`;
    const response = await fetch(url, {
      ...options,
      headers: {
        ...this.getHeaders(),
        ...options.headers,
      },
    });

    if (!response.ok) {
      const error = await response.json().catch(() => ({}));
      throw new ApiError(
        error.detail ||
          `Request failed: ${response.status} ${response.statusText}`,
        response.status,
        error,
      );
    }

    if (response.status === 204) {
      return undefined as T;
    }

    return response.json() as Promise<T>;
  }

  private async requestPost<T>(path: string, body: unknown): Promise<T> {
    return this.request<T>(path, {
      method: "POST",
      body: JSON.stringify(body),
    });
  }

  // ---------------------------------------------------------------------------
  // GraphQL Methods
  // ---------------------------------------------------------------------------

  async graphql<T = unknown>(
    query: string,
    variables?: Record<string, unknown>,
    operationName?: string,
  ): Promise<GraphQLResponse<T>> {
    const endpoint =
      this.config.graphqlEndpoint || `${this.config.baseUrl}/graphql`;

    const response = await fetch(endpoint, {
      method: "POST",
      headers: this.getHeaders(),
      body: JSON.stringify({
        query,
        variables,
        operationName,
      } as GraphQLRequest),
    });

    if (!response.ok) {
      throw new ApiError(
        `GraphQL request failed: ${response.status} ${response.statusText}`,
        response.status,
      );
    }

    return response.json() as Promise<GraphQLResponse<T>>;
  }

  // ---------------------------------------------------------------------------
  // DISTRIBUTIONS (quantcore)
  // ---------------------------------------------------------------------------

  async listDistributions(params?: {
    page?: number;
    perPage?: number;
  }): Promise<{
    items: DistributionInfo[];
    total: number;
    page: number;
    perPage: number;
  }> {
    const queryParams = new URLSearchParams();
    if (params?.page) queryParams.set("page", params.page.toString());
    if (params?.perPage) queryParams.set("per_page", params.perPage.toString());

    return this.request<{
      items: DistributionInfo[];
      total: number;
      page: number;
      perPage: number;
    }>(`/api/v1/distributions?${queryParams.toString()}`);
  }

  async getDistribution(name: string): Promise<DistributionInfo> {
    return this.request<DistributionInfo>(
      `/api/v1/distributions/${encodeURIComponent(name)}`,
    );
  }

  async sampleDistribution(
    name: string,
    parameters: Record<string, unknown>,
    n: number,
    seed?: number,
  ): Promise<number[]> {
    const response = await this.requestPost<{
      distribution: string;
      n: number;
      samples: number[];
    }>(`/api/v1/distributions/${encodeURIComponent(name)}/sample`, {
      parameters,
      n,
      seed,
    });
    return response.samples;
  }

  async distributionPdf(
    name: string,
    parameters: Record<string, unknown>,
    x: number,
  ): Promise<number> {
    const response = await this.requestPost<{ x: number; pdf: number }>(
      `/api/v1/distributions/${encodeURIComponent(name)}/pdf`,
      { parameters, x },
    );
    return response.pdf;
  }

  async distributionCdf(
    name: string,
    parameters: Record<string, unknown>,
    x: number,
  ): Promise<number> {
    const response = await this.requestPost<{ x: number; cdf: number }>(
      `/api/v1/distributions/${encodeURIComponent(name)}/cdf`,
      { parameters, x },
    );
    return response.cdf;
  }

  async distributionQuantile(
    name: string,
    parameters: Record<string, unknown>,
    p: number,
  ): Promise<number> {
    const response = await this.requestPost<{ p: number; quantile: number }>(
      `/api/v1/distributions/${encodeURIComponent(name)}/quantile`,
      { parameters, p },
    );
    return response.quantile;
  }

  async fitDistribution(
    data: number[],
    candidates: string[],
    method: "mle" | "mom" = "mle",
  ): Promise<FitResult> {
    return this.requestPost<FitResult>("/api/v1/distributions/fit", {
      data,
      candidates,
      method,
    });
  }

  async validateDistribution(
    name: string,
    parameters: Record<string, unknown>,
  ): Promise<{ valid: boolean; name: string }> {
    return this.requestPost<{ valid: boolean; name: string }>(
      "/api/v1/distributions/validate",
      { name, parameters },
    );
  }

  // GraphQL distribution methods (for compatibility)
  async getDistributionsGraphQL(): Promise<DistributionInfo[]> {
    const query = `
      query GetDistributions {
        distributions {
          name
          category
          parameters
          description
        }
      }
    `;

    const response = await this.graphql<{ distributions: DistributionInfo[] }>(
      query,
    );
    if (response.errors) {
      throw new ApiError(response.errors[0].message);
    }
    return response.data?.distributions || [];
  }

  async sampleDistributionGraphQL(
    name: string,
    parameters: Record<string, unknown>,
    n: number,
    seed?: number,
  ): Promise<number[]> {
    const query = `
      mutation SampleDistribution($name: String!, $parameters: JSON, $n: Int!, $seed: Int) {
        sampleDistribution(name: $name, parameters: $parameters, n: $n, seed: $seed)
      }
    `;

    const response = await this.graphql<{ sampleDistribution: number[] }>(
      query,
      {
        name,
        parameters,
        n,
        seed,
      },
    );

    if (response.errors) {
      throw new ApiError(response.errors[0].message);
    }
    return response.data?.sampleDistribution || [];
  }

  // ---------------------------------------------------------------------------
  // COMPUTE (quantcore) - Monte Carlo, Pricing, Greeks
  // ---------------------------------------------------------------------------

  async runMonteCarlo(request: MonteCarloRequest): Promise<MonteCarloResult> {
    const response = await this.requestPost<
      MonteCarloResult | { job_id: string; status: string }
    >("/api/v1/compute/monte-carlo", request);

    // Handle async job submission
    if ("job_id" in response) {
      return this.pollJob(response.job_id) as Promise<MonteCarloResult>;
    }

    return response as MonteCarloResult;
  }

  async priceOption(request: AnalyticalPricingRequest): Promise<PricingResult> {
    return this.requestPost<PricingResult>("/api/v1/compute/price", request);
  }

  async calculateGreeks(request: GreeksRequest): Promise<GreeksResult> {
    return this.requestPost<GreeksResult>("/api/v1/compute/greeks", request);
  }

  // ---------------------------------------------------------------------------
  // PORTFOLIO (qallocation) - Optimization, Risk, Backtest
  // ---------------------------------------------------------------------------

  async optimizePortfolio(
    request: PortfolioOptimizeRequest,
  ): Promise<OptimizationResult> {
    return this.requestPost<OptimizationResult>(
      "/api/v1/portfolio/optimize",
      request,
    );
  }

  async calculateRiskMetrics(
    request: RiskMetricsRequest,
  ): Promise<RiskMetricsResult> {
    return this.requestPost<RiskMetricsResult>(
      "/api/v1/portfolio/risk",
      request,
    );
  }

  async submitBacktest(
    request: BacktestSubmitRequest,
  ): Promise<BacktestJobResponse> {
    return this.requestPost<BacktestJobResponse>(
      "/api/v1/portfolio/backtest",
      request,
    );
  }

  // ---------------------------------------------------------------------------
  // DATA (qdata) - Market Data
  // ---------------------------------------------------------------------------

  async getBars(params: BarsRequest): Promise<BarData[]> {
    const queryParams = new URLSearchParams();
    queryParams.set("symbols", params.symbols.join(","));
    queryParams.set("timeframe", params.timeframe);
    queryParams.set("start", params.start.toISOString());
    queryParams.set("end", params.end.toISOString());
    if (params.adjustment) queryParams.set("adjustment", params.adjustment);

    return this.request<BarData[]>(
      `/api/v1/data/bars?${queryParams.toString()}`,
    );
  }

  async getTicks(
    symbols: string[],
    start: Date,
    end: Date,
  ): Promise<TickData[]> {
    return this.requestPost<TickData[]>("/api/v1/data/ticks", {
      symbols,
      start,
      end,
    });
  }

  async searchSymbols(params: SymbolSearchRequest): Promise<SymbolInfo[]> {
    const queryParams = new URLSearchParams();
    queryParams.set("query", params.query);
    if (params.exchange) queryParams.set("exchange", params.exchange);
    if (params.asset_type) queryParams.set("asset_type", params.asset_type);
    if (params.limit) queryParams.set("limit", params.limit.toString());

    return this.request<SymbolInfo[]>(
      `/api/v1/data/symbols?${queryParams.toString()}`,
    );
  }

  async getProviderStatus(): Promise<ProviderStatus> {
    return this.request<ProviderStatus>("/api/v1/data/providers/status");
  }

  // ---------------------------------------------------------------------------
  // CALIBRATION (qalibrate)
  // ---------------------------------------------------------------------------

  async listCalibrationModels(): Promise<string[]> {
    return this.request<string[]>("/api/v1/calibration/models");
  }

  async submitCalibration(
    request: CalibrationJobRequest,
  ): Promise<CalibrationJobResponse> {
    return this.requestPost<CalibrationJobResponse>(
      "/api/v1/calibration/estimate",
      request,
    );
  }

  // ---------------------------------------------------------------------------
  // VISUALIZATION (qvizz) - Chart Rendering
  // ---------------------------------------------------------------------------

  async renderChart(request: VizRenderRequest): Promise<VizRenderResponse> {
    return this.requestPost<VizRenderResponse>("/api/v1/viz/render", request);
  }

  async listChartTemplates(): Promise<ChartTemplate[]> {
    return this.request<ChartTemplate[]>("/api/v1/viz/templates");
  }

  // ---------------------------------------------------------------------------
  // JOB MANAGEMENT
  // ---------------------------------------------------------------------------

  async getJobStatus(jobId: string): Promise<JobInfo> {
    return this.request<JobInfo>(`/api/v1/jobs/${jobId}`);
  }

  async cancelJob(jobId: string): Promise<void> {
    await this.request(`/api/v1/jobs/${jobId}`, { method: "DELETE" });
  }

  private async pollJob(
    jobId: string,
    interval = 1000,
  ): Promise<MonteCarloResult> {
    while (true) {
      const job = await this.getJobStatus(jobId);
      if (job.status === "completed") {
        return job.result as MonteCarloResult;
      }
      if (job.status === "failed") {
        throw new ApiError(job.error || "Job failed");
      }
      await new Promise((resolve) => setTimeout(resolve, interval));
    }
  }

  // ---------------------------------------------------------------------------
  // WebSocket Connection for Real-time Updates
  // ---------------------------------------------------------------------------

  createJobWebSocket(
    jobId: string,
    onMessage: (data: unknown) => void,
  ): WebSocket {
    const wsUrl =
      this.config.wsUrl || this.config.baseUrl.replace(/^http/, "ws");
    const ws = new WebSocket(`${wsUrl}/ws/jobs/${jobId}`);

    ws.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data);
        onMessage(data);
      } catch (e) {
        console.warn("Failed to parse WS message:", e);
      }
    };

    ws.onerror = (error) => {
      console.error("WebSocket error:", error);
    };

    return ws;
  }

  // ---------------------------------------------------------------------------
  // Health Check
  // ---------------------------------------------------------------------------

  async healthCheck(): Promise<string> {
    const query = `
      query Health {
        health
      }
    `;

    const response = await this.graphql<{ health: string }>(query);
    return response.data?.health || "unknown";
  }

  async healthCheckRest(): Promise<string> {
    return this.request<string>("/api/v1/health");
  }
}

// ============================================================================
// API Error Class
// ============================================================================

export class ApiError extends Error {
  constructor(
    message: string,
    public readonly status: number = 500,
    public readonly details?: unknown,
  ) {
    super(message);
    this.name = "ApiError";
  }
}

// ============================================================================
// Type Definitions matching Backend
// ============================================================================

// Distributions
export interface DistributionInfo {
  name: string;
  category: string;
  parameters: Record<string, unknown>;
  description: string;
}

export interface FitResult {
  distribution: string;
  parameters: Record<string, number>;
  log_likelihood: number;
  aic: number;
  bic: number;
  method: string;
  goodness_of_fit: {
    ks_statistic: number;
    ks_p_value: number;
  };
}

// Compute
export interface MonteCarloRequest {
  n_paths: number;
  n_steps: number;
  initial_value: number;
  drift: number;
  volatility: number;
  time_horizon: number;
  seed?: number;
  stream?: boolean;
}

export interface MonteCarloResult {
  paths: number[][];
  final_values: number[];
  statistics: {
    mean: number;
    std: number;
    min: number;
    max: number;
    percentiles: Record<string, number>;
  };
  execution_time_ms: number;
}

export interface AnalyticalPricingRequest {
  option_type:
    "european_call" | "european_put" | "american_call" | "american_put";
  spot: number;
  strike: number;
  time_to_expiry: number;
  risk_free_rate: number;
  volatility: number;
  dividend_yield?: number;
}

export interface PricingResult {
  price: number;
  greeks?: Record<string, number>;
}

export interface GreeksRequest {
  option_type:
    "european_call" | "european_put" | "american_call" | "american_put";
  spot: number;
  strike: number;
  time_to_expiry: number;
  risk_free_rate: number;
  volatility: number;
  dividend_yield?: number;
  greeks: (
    "delta" | "gamma" | "vega" | "theta" | "rho" | "lambda" | "vanna" | "volga"
  )[];
}

export interface GreeksResult {
  delta?: number;
  gamma?: number;
  vega?: number;
  theta?: number;
  rho?: number;
  lambda?: number;
  vanna?: number;
  volga?: number;
}

// Portfolio
export interface PortfolioOptimizeRequest {
  expected_returns: number[];
  covariance_matrix: number[];
  n_assets: number;
  objective?:
    | "max_sharpe"
    | "min_variance"
    | "max_return"
    | "risk_parity"
    | "hrp"
    | "custom";
  constraints?: PortfolioConstraints;
  risk_free_rate?: number;
}

export interface PortfolioConstraints {
  min_weight?: number;
  max_weight?: number;
  target_return?: number;
  target_risk?: number;
  sector_constraints?: SectorConstraint[];
}

export interface SectorConstraint {
  sector: string;
  assets: number[];
  min_allocation?: number;
  max_allocation?: number;
}

export interface OptimizationResult {
  weights: number[];
  expected_return: number;
  expected_risk: number;
  sharpe_ratio: number;
  objective_value: number;
  iterations: number;
  converged: boolean;
}

export interface RiskMetricsRequest {
  weights: number[];
  covariance_matrix: number[];
  n_assets: number;
}

export interface RiskMetricsResult {
  portfolio_variance: number;
  portfolio_volatility: number;
  marginal_contributions: number[];
  component_contributions: number[];
  risk_contributions_pct: number[];
}

export interface BacktestSubmitRequest {
  strategy: Record<string, unknown>;
  universe: string[];
  start_date: string; // YYYY-MM-DD
  end_date: string;
  initial_capital: number;
  commission?: number;
  slippage?: Record<string, unknown>;
}

export interface BacktestJobResponse {
  job_id: string;
  status: string;
  status_url: string;
  ws_url: string;
}

// Data
export interface BarsRequest {
  symbols: string[];
  timeframe:
    | "tick"
    | "second"
    | "minute"
    | "5min"
    | "15min"
    | "30min"
    | "hour"
    | "4hour"
    | "day"
    | "week"
    | "month";
  start: Date;
  end: Date;
  adjustment?: "raw" | "split" | "dividend" | "all";
}

export interface BarData {
  symbol: string;
  timestamp: string;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
  adjusted_close?: number;
}

export interface TickData {
  symbol: string;
  timestamp: string;
  price: number;
  size: number;
  side?: "buy" | "sell";
}

export interface SymbolSearchRequest {
  query: string;
  exchange?: string;
  asset_type?: string;
  limit?: number;
}

export interface SymbolInfo {
  symbol: string;
  name: string;
  exchange: string;
  asset_type: string;
  currency: string;
}

export interface ProviderStatus {
  providers: ProviderInfo[];
}

export interface ProviderInfo {
  name: string;
  status: string;
  latency_ms: number;
  symbols_count: number;
}

// Calibration
export interface CalibrationJobRequest {
  model: string;
  market_data: Record<string, unknown>;
  initial_params?: Record<string, unknown>;
  method?: "least_squares" | "mle" | "bayesian" | "mcmc";
  options?: CalibrationOptions;
}

export interface CalibrationOptions {
  max_iter?: number;
  tolerance?: number;
  mcmc_samples?: number;
  chains?: number;
}

export interface CalibrationJobResponse {
  job_id: string;
  status: string;
  status_url: string;
  ws_url: string;
}

// Visualization
export interface VizRenderRequest {
  chart_type: string;
  data: Record<string, unknown>;
  options?: Record<string, unknown>;
  format?: "json" | "png" | "svg" | "html" | "pdf";
}

export interface VizRenderResponse {
  format: string;
  data: string; // Base64 encoded or JSON
  metadata: Record<string, unknown>;
}

export interface ChartTemplate {
  name: string;
  chart_type: string;
  description: string;
}

// Jobs
export interface JobInfo {
  id: string;
  kind: string;
  status: "pending" | "running" | "completed" | "failed";
  progress: number;
  result?: unknown;
  error?: string;
}

// ============================================================================
// Singleton Instance & React Hook
// ============================================================================

let apiClientInstance: QuanteonApiClient | null = null;

export function createApiClient(config: ApiConfig): QuanteonApiClient {
  apiClientInstance = new QuanteonApiClient(config);
  return apiClientInstance;
}

export function getApiClient(): QuanteonApiClient {
  if (!apiClientInstance) {
    // Default to localhost for development
    apiClientInstance = new QuanteonApiClient({
      baseUrl: import.meta.env.VITE_API_URL || "http://localhost:8080",
      wsUrl: import.meta.env.VITE_WS_URL || "ws://localhost:8080",
      graphqlEndpoint:
        import.meta.env.VITE_GRAPHQL_URL || "http://localhost:8080/graphql",
    });
  }
  return apiClientInstance;
}

// React hook for using the API client
export function useApiClient(): QuanteonApiClient {
  return getApiClient();
}

export default QuanteonApiClient;

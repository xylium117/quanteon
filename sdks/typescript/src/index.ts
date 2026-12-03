/** Quanteon TypeScript SDK — Typed fetch client for the Quanteon REST API. */

export interface QuanteonClientOptions {
  baseUrl?: string;
  apiVersion?: string;
  bearerToken?: string;
  apiKey?: string;
}

export class QuanteonClient {
  private readonly baseUrl: string;
  private readonly apiVersion: string;
  private readonly bearerToken?: string;
  private readonly apiKey?: string;

  constructor(options: QuanteonClientOptions = {}) {
    this.baseUrl = (options.baseUrl ?? 'http://localhost:8080').replace(/\/+$/, '');
    this.apiVersion = options.apiVersion ?? 'v1';
    this.bearerToken = options.bearerToken;
    this.apiKey = options.apiKey;
  }

  private async request<T>(method: string, path: string, body?: unknown): Promise<T> {
    const headers: Record<string, string> = { 'Content-Type': 'application/json' };
    if (this.bearerToken) headers['Authorization'] = `Bearer ${this.bearerToken}`;
    if (this.apiKey) headers['X-API-Key'] = this.apiKey;

    const res = await fetch(`${this.baseUrl}/api/${this.apiVersion}${path}`, {
      method,
      headers,
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });
    if (!res.ok) {
      const text = await res.text();
      throw new Error(`Quanteon API error ${res.status}: ${text}`);
    }
    return (await res.json()) as T;
  }

  health() {
    return fetch(`${this.baseUrl}/health`).then((r) => r.json());
  }

  listDistributions(page = 1, perPage = 50) {
    return this.request('GET', `/distributions?page=${page}&per_page=${perPage}`);
  }

  fitDistribution(data: number[], candidates: string[], method = 'mle') {
    return this.request('POST', '/distributions/fit', { data, candidates, method });
  }

  sampleDistribution(name: string, parameters: Record<string, unknown>, n = 100, seed?: number) {
    return this.request('POST', `/distributions/${encodeURIComponent(name)}/sample`, {
      parameters,
      n,
      seed,
    });
  }

  priceOption(req: {
    spot: number;
    strike: number;
    time: number;
    rate: number;
    volatility: number;
    option_type: 'call' | 'put';
    dividend_yield?: number;
  }) {
    return this.request('POST', '/compute/price', req);
  }

  monteCarlo(req: Record<string, unknown>) {
    return this.request('POST', '/compute/monte-carlo', req);
  }

  descriptiveStats(data: number[]) {
    return this.request('POST', '/stats/descriptive', { data });
  }

  getBars(symbol: string, timeframe = '1d', limit?: number, provider?: string) {
    const params = new URLSearchParams({ symbol, timeframe });
    if (limit !== undefined) params.set('limit', String(limit));
    if (provider !== undefined) params.set('provider', provider);
    return this.request('GET', `/data/bars?${params.toString()}`);
  }

  optimizePortfolio(req: Record<string, unknown>) {
    return this.request('POST', '/portfolio/optimize', req);
  }

  submitCalibration(model: string, data: number[]) {
    return this.request('POST', '/calibration/estimate', { model, data });
  }

  renderChart(chartType: string, values: number[], format = 'svg', options: Record<string, unknown> = {}) {
    return this.request('POST', '/viz/render', {
      chart_type: chartType,
      data: { values },
      options,
      format,
    });
  }

  getJob(jobId: string) {
    return this.request('GET', `/jobs/${encodeURIComponent(jobId)}`);
  }
}

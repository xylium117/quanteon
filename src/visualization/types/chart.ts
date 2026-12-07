/**
 * Core Chart Types - Quanteon Visualization Library
 *
 * Defines the Chart Trait interface, output formats, and base configurations.
 * Following the dataviz methodology: form first, color last, validation always.
 */

export type ChartOutputFormat = 'svg' | 'html' | 'png' | 'plotly-json' | 'canvas' | 'pdf' | 'gif' | 'mp4';

export type ChartCategory = 'statistical' | 'financial' | 'portfolio' | 'timeseries';

export interface ChartMetadata {
  width: number;
  height: number;
  chartType: string;
  category: ChartCategory;
  timestamp: number;
  backend: string;
  format: ChartOutputFormat;
  dataHash?: string;
}

export interface ChartOutput {
  format: ChartOutputFormat;
  data: string | Blob | object;
  metadata: ChartMetadata;
}

export interface ValidationResult {
  valid: boolean;
  errors: ValidationError[];
  warnings: ValidationWarning[];
}

export interface ValidationError {
  field: string;
  message: string;
  code: string;
}

export interface ValidationWarning {
  field: string;
  message: string;
  code: string;
}

export interface Margin {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

export interface AxisConfig {
  label?: string;
  min?: number;
  max?: number;
  tickFormat?: string | ((value: number) => string);
  tickCount?: number;
  grid?: boolean;
  position?: 'bottom' | 'top' | 'left' | 'right';
  scale?: 'linear' | 'log' | 'time' | 'ordinal';
  domain?: [number, number];
  nice?: boolean;
}

export interface LegendConfig {
  show: boolean;
  position?: 'top' | 'bottom' | 'left' | 'right' | 'inside';
  orientation?: 'horizontal' | 'vertical';
  maxItems?: number;
  itemWidth?: number;
  itemHeight?: number;
  padding?: number;
}

export interface TooltipConfig {
  enabled: boolean;
  format?: (value: number, series: string, datum: any) => string;
  showAllSeries?: boolean;
  position?: 'top' | 'bottom' | 'left' | 'right' | 'auto';
  background?: string;
  border?: string;
  fontSize?: number;
}

export interface CrosshairConfig {
  enabled: boolean;
  snapToData: boolean;
  lineColor?: string;
  lineWidth?: number;
  lineDash?: number[];
  showXLabel?: boolean;
  showYLabel?: boolean;
}

export interface ExportConfig {
  formats: ChartOutputFormat[];
  filename?: string;
  scale?: number;
  quality?: number; // 0-1 for JPEG/PNG
  backgroundColor?: string;
}

export interface ChartConfig {
  // Dimensions
  width?: number;
  height?: number;
  margin?: Margin;

  // Theme
  theme?: 'light' | 'dark' | 'auto';
  customTheme?: Partial<Theme>;

  // Titles
  title?: string;
  subtitle?: string;
  footnote?: string;

  // Axes
  xAxis?: AxisConfig;
  yAxis?: AxisConfig;

  // Legend
  legend?: LegendConfig;

  // Interaction
  interactive?: boolean;
  tooltip?: TooltipConfig;
  crosshair?: CrosshairConfig;

  // Export
  export?: ExportConfig;

  // Accessibility
  texture?: boolean;
  ariaLabel?: string;
  ariaDescribedBy?: string;

  // Animation
  animation?: boolean;
  animationDuration?: number;
  animationEasing?: string;
}

export interface Theme {
  name: string;
  mode: 'light' | 'dark';

  // Surfaces
  surface: string;
  surfaceElevated: string;
  pagePlane: string;

  // Text
  textPrimary: string;
  textSecondary: string;
  textMuted: string;
  textOnFill: string;

  // Categorical palette (8 slots, fixed order - CVD safety mechanism)
  categorical: CategoricalPalette;

  // Sequential ramp (single hue, 100-700)
  sequential: SequentialRamp;

  // Diverging (two hues + neutral midpoint)
  diverging: DivergingPalette;

  // Status (fixed, never themed)
  status: StatusPalette;

  // Chart chrome
  gridline: string;
  baseline: string;
  border: string;

  // Delta colors
  deltaUpGood: string;
  deltaDownGood: string;

  // Texture
  texturePattern: string;
}

export interface CategoricalPalette {
  slots: readonly [string, string, string, string, string, string, string, string];
}

export interface SequentialRamp {
  hue: string;
  steps: Record<number, string>;
}

export interface DivergingPalette {
  positive: SequentialRamp;
  negative: SequentialRamp;
  midpoint: string;
}

export interface StatusPalette {
  good: string;
  warning: string;
  serious: string;
  critical: string;
}

export interface ChartTrait<TData, TConfig extends ChartConfig> {
  render(data: TData, config: TConfig): Promise<ChartOutput>;
  validate(data: TData): ValidationResult;
  supportedFormats(): ChartOutputFormat[];
  defaultConfig(): TConfig;
  readonly type: string;
  readonly category: ChartCategory;
  readonly version: string;
}

export interface ChartBackend {
  readonly name: string;
  readonly supportedFormats: ChartOutputFormat[];
  readonly capabilities: BackendCapabilities;

  render<TData, TConfig extends ChartConfig>(
    chart: ChartTrait<TData, TConfig>,
    data: TData,
    config: TConfig
  ): Promise<ChartOutput>;

  mount?(element: HTMLElement, chart: ChartTrait<any, any>, data: any, config: any): Promise<void>;
  unmount?(): void;
  update?(data: any, config: any): Promise<void>;
  resize?(width: number, height: number): Promise<void>;
}

export interface BackendCapabilities {
  interactive: boolean;
  animation: boolean;
  webGL: boolean;
  maxDataPoints: number;
  supportsTexture: boolean;
  supportsCrosshair: boolean;
  supportsZoomPan: boolean;
  supportsSelection: boolean;
  exportFormats: ChartOutputFormat[];
}

export interface SeriesData {
  name: string;
  color?: string;
  data: number[];
  metadata?: Record<string, any>;
}

export interface MultiSeriesData {
  series: SeriesData[];
  xValues?: (number | string)[];
  categories?: string[];
}

export interface TimeSeriesPoint {
  timestamp: number | Date;
  value: number;
  label?: string;
}

export interface TimeSeriesData {
  name: string;
  color?: string;
  points: TimeSeriesPoint[];
}

export type DistributionType =
  | 'uniform' | 'normal' | 'exponential' | 'gamma' | 'beta'
  | 'weibull' | 'lognormal' | 'triangular' | 'chisquare' | 'studentst' | 'fdistribution'
  | 'bernoulli' | 'binomial' | 'poisson' | 'geometric' | 'negativebinomial' | 'discreteuniform' | 'categorical'
  | 'pareto' | 'mixture' | 'empirical';

export interface DistributionParameter {
  name: string;
  type: 'number' | 'integer' | 'positive' | 'probability';
  min?: number;
  max?: number;
  default?: number;
  description: string;
  validator?: (value: number) => boolean;
}

export interface DistributionDefinition {
  type: DistributionType;
  name: string;
  category: 'continuous' | 'discrete';
  description: string;
  parameters: DistributionParameter[];
  support: { min: number | '-inf'; max: number | '+inf' };
  pdf: (x: number, params: Record<string, number>) => number;
  cdf: (x: number, params: Record<string, number>) => number;
  mean: (params: Record<string, number>) => number;
  variance: (params: Record<string, number>) => number;
  sample: (params: Record<string, number>, rng: () => number) => number;
}

export interface SimulationResult {
  variables: Record<string, number[]>;
  statistics: Record<string, DescriptiveStatistics>;
  histograms: Record<string, HistogramData>;
  convergence: ConvergenceData;
  metadata: SimulationMetadata;
}

export interface DescriptiveStatistics {
  count: number;
  mean: number;
  median: number;
  variance: number;
  standardDeviation: number;
  standardError: number;
  min: number;
  max: number;
  q1: number;
  q3: number;
  iqr: number;
  skewness: number;
  kurtosis: number;
  confidenceInterval: { lower: number; upper: number; level: number };
  percentiles: Record<number, number>;
}

export interface HistogramData {
  bins: number[];
  counts: number[];
  density: number[];
  binWidth: number;
  binEdges: number[];
}

export interface ConvergenceData {
  iterations: number[];
  means: number[];
  stdErrors: number[];
  confidenceIntervals: { lower: number; upper: number }[];
}

export interface SimulationMetadata {
  iterations: number;
  seed: number | null;
  samplingMethod: string;
  confidenceLevel: number;
  duration: number;
  timestamp: number;
}

export interface Portfolio {
  assets: PortfolioAsset[];
  weights: number[];
  covarianceMatrix: number[][];
  expectedReturns: number[];
  metadata?: Record<string, any>;
}

export interface PortfolioAsset {
  symbol: string;
  name: string;
  weight: number;
  sector?: string;
  region?: string;
  assetClass?: string;
  currency?: string;
}

export interface FactorModel {
  factors: Factor[];
  factorReturns: number[][];
  factorCovariance: number[][];
  loadings: number[][];
  specificRisk: number[];
}

export interface Factor {
  name: string;
  category: 'style' | 'sector' | 'macro' | 'custom';
  description?: string;
}

export interface BacktestResult {
  equityCurve: TimeSeriesPoint[];
  drawdowns: DrawdownPeriod[];
  trades: Trade[];
  metrics: BacktestMetrics;
  monthlyReturns: number[][];
  rollingMetrics: RollingMetricsData;
  regimes?: Regime[];
  metadata: BacktestMetadata;
}

export interface DrawdownPeriod {
  start: number;
  end: number;
  peak: number;
  trough: number;
  depth: number;
  duration: number;
  recovery?: number;
}

export interface Trade {
  entryTime: number;
  exitTime: number;
  symbol: string;
  side: 'long' | 'short';
  entryPrice: number;
  exitPrice: number;
  quantity: number;
  pnl: number;
  return: number;
}

export interface BacktestMetrics {
  totalReturn: number;
  annualizedReturn: number;
  volatility: number;
  sharpeRatio: number;
  sortinoRatio: number;
  maxDrawdown: number;
  maxDrawdownDuration: number;
  calmarRatio: number;
  winRate: number;
  profitFactor: number;
  expectancy: number;
  totalTrades: number;
}

export interface RollingMetricsData {
  timestamps: number[];
  sharpe?: number[];
  sortino?: number[];
  volatility?: number[];
  beta?: number[];
  alpha?: number[];
  correlation?: number[];
  window?: number;
  minPeriods?: number;
}

export interface Regime {
  start: number;
  end: number;
  label: string;
  color?: string;
  metadata?: Record<string, any>;
}

export interface BacktestMetadata {
  startDate: number;
  endDate: number;
  initialCapital: number;
  currency: string;
  benchmark?: string;
}

export interface OptionLeg {
  type: 'call' | 'put';
  strike: number;
  expiry: number;
  quantity: number;
  premium: number;
  position: 'long' | 'short';
}

export interface Greeks {
  delta: number;
  gamma: number;
  vega: number;
  theta: number;
  rho: number;
}

export interface VolSurfacePoint {
  strike: number;
  expiry: number;
  impliedVol: number;
  moneyness?: number;
}

export interface TermStructurePoint {
  tenor: number;
  rate: number;
  type: 'yield' | 'forward' | 'zero' | 'volatility';
}

export interface DensityData {
  x: number[];
  y: number[];
  bandwidth?: number;
  mean?: number;
  median?: number;
  mode?: number;
  stdDev?: number;
}

export type QuantileData = number[];

export interface CDFData {
  x: number[];
  y: number[];
}

export interface BoxPlotData {
  variable?: string;
  min: number;
  q1: number;
  median: number;
  q3: number;
  max: number;
  outliers: number[];
  whiskerLow: number;
  whiskerHigh: number;
  mean?: number;
}

export interface ViolinData {
  x: number[];
  density: number[];
  stats: BoxPlotData;
}

export interface RidgeData {
  series: Array<{
    variable: string;
    x: number[];
    density: number[];
    mean: number;
  }>;
}

export interface QQPlotData {
  theoretical: number[];
  sample: number[];
  line?: { slope: number; intercept: number };
}

export interface PPPlotData {
  theoretical: number[];
  empirical: number[];
  sample?: number[];
}

export interface ECDFData {
  x: number[];
  y: number[];
  confidenceLower?: number[];
  confidenceUpper?: number[];
}

export interface ScatterMatrixData {
  labels: string[];
  data: number[][];
  correlations: number[][];
  variables?: string[];
}

export interface CorrelationMatrixData {
  correlations: number[][];
  labels: string[];
  assets?: PortfolioAsset[];
  clustering?: string | number[];
}

export interface FactorExposureData {
  factorNames: string[];
  exposures: number[];
  tStats?: number[];
  residualRisk?: number;
  factorCovariance?: number[][];
  loadings?: number[][];
}

export interface RiskDecompositionData {
  type: 'factor' | 'asset' | 'sector' | 'region';
  labels: string[];
  contributions: number[];
  totalRisk: number;
  idiosyncratic?: number;
}

export interface AttributionData {
  labels: string[];
  values: number[];
  cumulative: number;
  groupBy?: 'factor' | 'asset' | 'sector';
  periods?: number;
}

export interface FrontierData {
  returns: number[];
  risks: number[];
  weights: number[][];
  sharpeRatios?: number[];
  currentPortfolio?: { return: number; risk: number; sharpe?: number };
  tangencyPortfolio?: { return: number; risk: number; weights: number[] };
  minVariancePortfolio?: { return: number; risk: number; weights: number[] };
  targetReturn?: number;
}

export interface AllocationData {
  byAsset: Array<{ symbol: string; name: string; weight: number; value: number }>;
  bySector?: Array<{ sector: string; weight: number }>;
  byRegion?: Array<{ region: string; weight: number }>;
  byAssetClass?: Array<{ assetClass: string; weight: number }>;
}

export interface EquityCurveData {
  equity: TimeSeriesPoint[];
  benchmark?: TimeSeriesPoint[];
  initialCapital?: number;
  currency?: string;
}

export interface DrawdownData {
  drawdowns: { timestamp: number | Date; drawdown: number; peak: number }[];
  periods: DrawdownPeriod[];
  worstDrawdowns: DrawdownPeriod[];
  maxDrawdown: number;
  maxDrawdownDuration: number;
}

export interface RegimeData {
  regimes: Regime[];
  equityCurve: Array<{ timestamp: number | Date; value: number }>;
}

export interface TradeDistributionData {
  returns: number[];
  pnls: number[];
  durations: number[];
  winRate: number;
  profitFactor: number;
  expectancy: number;
  totalTrades?: number;
  winningTrades?: number;
  losingTrades?: number;
  avgWin?: number;
  avgLoss?: number;
}

export interface MonthlyReturnsData {
  years: number[];
  months: string[];
  returns: number[][];
  annualReturns?: number[];
}
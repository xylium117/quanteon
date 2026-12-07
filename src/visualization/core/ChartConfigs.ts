/**
 * Chart-Specific Config Builders - Quanteon Visualization Library
 *
 * Extends base config with chart-specific options.
 * All configs serializable to JSON/TOML for reproducibility.
 */

import { ChartConfigBuilder } from './ConfigBuilder';
import {
  ChartConfig,
  AxisConfig,
  LegendConfig,
  Margin
} from '../types/chart';

// ============================================================================
// Statistical Chart Configs
// ============================================================================

export interface HistogramConfig extends ChartConfig {
  bins?: number | 'fd' | 'sturges' | 'rice' | 'scott';
  density?: boolean;
  cumulative?: boolean;
  showNormalOverlay?: boolean;
  normalParams?: { mean: number; stdDev: number };
  barGap?: number; // 2px surface gap per dataviz spec
}

export class HistogramConfigBuilder extends ChartConfigBuilder<HistogramConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 40, left: 60 },
      theme: 'auto',
      bins: 'fd',
      density: false,
      cumulative: false,
      showNormalOverlay: false,
      barGap: 2,
      interactive: true,
      animation: true,
      legend: { show: false }, // Single series - no legend per dataviz spec
      tooltip: { enabled: true, showAllSeries: false }
    };
  }

  bins(b: number | 'fd' | 'sturges' | 'rice' | 'scott'): this { this.config.bins = b; return this; }
  density(d: boolean): this { this.config.density = d; return this; }
  cumulative(c: boolean): this { this.config.cumulative = c; return this; }
  showNormalOverlay(show: boolean, params?: { mean: number; stdDev: number }): this {
    this.config.showNormalOverlay = show;
    if (params) this.config.normalParams = params;
    return this;
  }
  barGap(gap: number): this { this.config.barGap = gap; return this; }

  build(): HistogramConfig {
    return this.config as HistogramConfig;
  }
}

export interface DensityConfig extends ChartConfig {
  bandwidth?: number;
  kernel?: 'gaussian' | 'epanechnikov' | 'uniform' | 'triangular';
  showHistogram?: boolean;
  histogramOpacity?: number;
  fillOpacity?: number; // ~10% per dataviz spec
}

export class DensityConfigBuilder extends ChartConfigBuilder<DensityConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 40, left: 60 },
      theme: 'auto',
      kernel: 'gaussian',
      showHistogram: false,
      histogramOpacity: 0.3,
      fillOpacity: 0.1,
      interactive: true,
      animation: true,
      legend: { show: false },
      tooltip: { enabled: true }
    };
  }

  bandwidth(b: number): this { this.config.bandwidth = b; return this; }
  kernel(k: DensityConfig['kernel']): this { this.config.kernel = k; return this; }
  showHistogram(show: boolean, opacity?: number): this {
    this.config.showHistogram = show;
    if (opacity) this.config.histogramOpacity = opacity;
    return this;
  }
  fillOpacity(opacity: number): this { this.config.fillOpacity = opacity; return this; }

  build(): DensityConfig {
    return this.config as DensityConfig;
  }
}

export interface BoxPlotConfig extends ChartConfig {
  orientation?: 'horizontal' | 'vertical';
  showOutliers?: boolean;
  whiskerMethod?: 'tukey' | 'minmax' | 'percentile';
  percentileRange?: [number, number]; // e.g., [5, 95]
  notch?: boolean;
  boxWidth?: number; // <= 24px per dataviz spec
  showPoints?: boolean;
  pointJitter?: number;
}

export class BoxPlotConfigBuilder extends ChartConfigBuilder<BoxPlotConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 60, left: 60 },
      theme: 'auto',
      orientation: 'vertical',
      showOutliers: true,
      whiskerMethod: 'tukey',
      notch: false,
      boxWidth: 24,
      showPoints: false,
      pointJitter: 0.3,
      interactive: true,
      animation: true,
      legend: { show: true, position: 'bottom' },
      tooltip: { enabled: true, showAllSeries: true }
    };
  }

  orientation(o: BoxPlotConfig['orientation']): this { this.config.orientation = o; return this; }
  showOutliers(show: boolean): this { this.config.showOutliers = show; return this; }
  whiskerMethod(m: BoxPlotConfig['whiskerMethod']): this { this.config.whiskerMethod = m; return this; }
  notch(n: boolean): this { this.config.notch = n; return this; }
  boxWidth(w: number): this { this.config.boxWidth = Math.min(w, 24); return this; }
  showPoints(show: boolean, jitter?: number): this { this.config.showPoints = show; if (jitter) this.config.pointJitter = jitter; return this; }

  build(): BoxPlotConfig {
    return this.config as BoxPlotConfig;
  }
}

export interface ViolinConfig extends ChartConfig {
  bandwidth?: number;
  showBox?: boolean;
  showPoints?: boolean;
  pointSize?: number; // >= 8px per dataviz spec
  orientation?: 'horizontal' | 'vertical';
  maxWidth?: number;
}

export class ViolinConfigBuilder extends ChartConfigBuilder<ViolinConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 60, left: 60 },
      theme: 'auto',
      showBox: true,
      showPoints: false,
      pointSize: 8,
      orientation: 'vertical',
      maxWidth: 120,
      interactive: true,
      animation: true,
      legend: { show: true, position: 'bottom' },
      tooltip: { enabled: true, showAllSeries: true }
    };
  }

  bandwidth(b: number): this { this.config.bandwidth = b; return this; }
  showBox(show: boolean): this { this.config.showBox = show; return this; }
  showPoints(show: boolean, size?: number): this { this.config.showPoints = show; if (size) this.config.pointSize = Math.max(size, 8); return this; }
  orientation(o: ViolinConfig['orientation']): this { this.config.orientation = o; return this; }
  maxWidth(w: number): this { this.config.maxWidth = w; return this; }

  build(): ViolinConfig {
    return this.config as ViolinConfig;
  }
}

export interface RidgeConfig extends ChartConfig {
  overlap?: number; // 0-1
  bandwidth?: number;
  minHeight?: number;
  showBaseline?: boolean;
  sortBy?: 'mean' | 'median' | 'name' | 'none';
}

export class RidgeConfigBuilder extends ChartConfigBuilder<RidgeConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 500,
      margin: { top: 40, right: 40, bottom: 40, left: 80 },
      theme: 'auto',
      overlap: 0.3,
      minHeight: 20,
      showBaseline: true,
      sortBy: 'mean',
      interactive: true,
      animation: true,
      legend: { show: false },
      tooltip: { enabled: true, showAllSeries: true }
    };
  }

  overlap(o: number): this { this.config.overlap = Math.max(0, Math.min(1, o)); return this; }
  bandwidth(b: number): this { this.config.bandwidth = b; return this; }
  minHeight(h: number): this { this.config.minHeight = h; return this; }
  sortBy(s: RidgeConfig['sortBy']): this { this.config.sortBy = s; return this; }

  build(): RidgeConfig {
    return this.config as RidgeConfig;
  }
}

export interface QQPlotConfig extends ChartConfig {
  theoreticalDist: string;
  theoreticalParams?: Record<string, number>;
  showLine?: boolean;
  lineType?: 'reference' | 'fitted';
  showConfidenceBand?: boolean;
  confidenceLevel?: number;
}

export class QQPlotConfigBuilder extends ChartConfigBuilder<QQPlotConfig> {
  constructor() {
    super();
    this.config = {
      width: 400,
      height: 400,
      margin: { top: 40, right: 40, bottom: 40, left: 40 },
      theme: 'auto',
      theoreticalDist: 'normal',
      showLine: true,
      lineType: 'reference',
      showConfidenceBand: true,
      confidenceLevel: 0.95,
      interactive: true,
      animation: true,
      legend: { show: false },
      tooltip: { enabled: true }
    };
  }

  theoreticalDist(dist: string): this { this.config.theoreticalDist = dist; return this; }
  theoreticalParams(params: Record<string, number>): this { this.config.theoreticalParams = params; return this; }
  showLine(show: boolean): this { this.config.showLine = show; return this; }
  lineType(t: QQPlotConfig['lineType']): this { this.config.lineType = t; return this; }
  showConfidenceBand(show: boolean, level?: number): this { this.config.showConfidenceBand = show; if (level) this.config.confidenceLevel = level; return this; }

  build(): QQPlotConfig {
    return this.config as QQPlotConfig;
  }
}

export interface ScatterMatrixConfig extends ChartConfig {
  variables: string[];
  diagonal?: 'histogram' | 'density' | 'none';
  showCorrelation?: boolean;
  correlationMethod?: 'pearson' | 'spearman';
  pointSize?: number; // >= 8px
  pointOpacity?: number;
}

export class ScatterMatrixConfigBuilder extends ChartConfigBuilder<ScatterMatrixConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 800,
      margin: { top: 40, right: 40, bottom: 40, left: 40 },
      theme: 'auto',
      variables: [],
      diagonal: 'density',
      showCorrelation: true,
      correlationMethod: 'pearson',
      pointSize: 8,
      pointOpacity: 0.6,
      interactive: true,
      animation: true,
      legend: { show: false },
      tooltip: { enabled: true, showAllSeries: false }
    };
  }

  variables(vars: string[]): this { this.config.variables = vars; return this; }
  diagonal(d: ScatterMatrixConfig['diagonal']): this { this.config.diagonal = d; return this; }
  showCorrelation(show: boolean, method?: ScatterMatrixConfig['correlationMethod']): this { this.config.showCorrelation = show; if (method) this.config.correlationMethod = method; return this; }
  pointSize(size: number): this { this.config.pointSize = Math.max(size, 8); return this; }
  pointOpacity(opacity: number): this { this.config.pointOpacity = opacity; return this; }

  build(): ScatterMatrixConfig {
    return this.config as ScatterMatrixConfig;
  }
}

// ============================================================================
// Financial Chart Configs
// ============================================================================

export interface PayoffConfig extends ChartConfig {
  options: Array<{
    type: 'call' | 'put';
    strike: number;
    expiry: number;
    quantity: number;
    premium: number;
    position: 'long' | 'short';
  }>;
  spotRange?: [number, number];
  showGreeks?: boolean;
  greekType?: 'delta' | 'gamma' | 'vega' | 'theta' | 'rho';
  expiry?: number;
  showBreakeven?: boolean;
  showMaxPain?: boolean;
}

export class PayoffConfigBuilder extends ChartConfigBuilder<PayoffConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 60, left: 60 },
      theme: 'auto',
      options: [],
      showGreeks: false,
      showBreakeven: true,
      showMaxPain: false,
      interactive: true,
      animation: true,
      legend: { show: true, position: 'bottom' },
      tooltip: { enabled: true, showAllSeries: true }
    };
  }

  options(opts: PayoffConfig['options']): this { this.config.options = opts; return this; }
  addOption(opt: PayoffConfig['options'][0]): this { this.config.options = [...(this.config.options || []), opt]; return this; }
  spotRange(range: [number, number]): this { this.config.spotRange = range; return this; }
  showGreeks(show: boolean, type?: PayoffConfig['greekType']): this { this.config.showGreeks = show; if (type) this.config.greekType = type; return this; }
  expiry(exp: number): this { this.config.expiry = exp; return this; }

  build(): PayoffConfig {
    return this.config as PayoffConfig;
  }
}

export interface GreeksSurfaceConfig extends Omit<ChartConfig, 'xAxis' | 'yAxis'> {
  greek: 'delta' | 'gamma' | 'vega' | 'theta' | 'rho';
  xAxis: 'spot' | 'strike' | 'time' | 'volatility';
  yAxis: 'spot' | 'strike' | 'time' | 'volatility';
  fixedParams: Record<string, number>;
  showContours?: boolean;
  contourLevels?: number[];
  colorScheme?: 'sequential' | 'diverging';
  interpolation?: 'linear' | 'bicubic';
}

export class GreeksSurfaceConfigBuilder extends ChartConfigBuilder<GreeksSurfaceConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 600,
      margin: { top: 40, right: 80, bottom: 60, left: 80 },
      theme: 'auto',
      greek: 'delta',
      xAxis: 'spot',
      yAxis: 'time',
      fixedParams: {},
      showContours: true,
      colorScheme: 'sequential',
      interpolation: 'bicubic',
      interactive: true,
      animation: false,
      legend: { show: true, position: 'right', orientation: 'vertical' },
      tooltip: { enabled: true, showAllSeries: false },
      crosshair: { enabled: true, snapToData: true }
    };
  }

  greek(g: GreeksSurfaceConfig['greek']): this { this.config.greek = g; return this; }
  xAxis(x: GreeksSurfaceConfig['xAxis'] | import('../types/chart').AxisConfig): this { this.config.xAxis = x as GreeksSurfaceConfig['xAxis']; return this; }
  yAxis(y: GreeksSurfaceConfig['yAxis'] | import('../types/chart').AxisConfig): this { this.config.yAxis = y as GreeksSurfaceConfig['yAxis']; return this; }
  fixedParams(params: Record<string, number>): this { this.config.fixedParams = params; return this; }
  showContours(show: boolean, levels?: number[]): this { this.config.showContours = show; if (levels) this.config.contourLevels = levels; return this; }
  colorScheme(scheme: GreeksSurfaceConfig['colorScheme']): this { this.config.colorScheme = scheme; return this; }

  build(): GreeksSurfaceConfig {
    return this.config as GreeksSurfaceConfig;
  }
}

export interface VolSmileConfig extends ChartConfig {
  expiries: number[];
  showATM?: boolean;
  showForward?: boolean;
  interpolation?: 'linear' | 'spline' | 'svr';
  moneynessRange?: [number, number];
  showBidAsk?: boolean;
}

export class VolSmileConfigBuilder extends ChartConfigBuilder<VolSmileConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 60, left: 60 },
      theme: 'auto',
      expiries: [],
      showATM: true,
      showForward: true,
      interpolation: 'spline',
      showBidAsk: false,
      interactive: true,
      animation: true,
      legend: { show: true, position: 'bottom' },
      tooltip: { enabled: true, showAllSeries: true }
    };
  }

  expiries(exps: number[]): this { this.config.expiries = exps; return this; }
  showATM(show: boolean): this { this.config.showATM = show; return this; }
  showForward(show: boolean): this { this.config.showForward = show; return this; }
  interpolation(i: VolSmileConfig['interpolation']): this { this.config.interpolation = i; return this; }

  build(): VolSmileConfig {
    return this.config as VolSmileConfig;
  }
}

export interface TermStructureConfig extends ChartConfig {
  curveType: 'yield' | 'forward' | 'zero' | 'volatility';
  showSpot?: boolean;
  extrapolation?: 'flat' | 'linear' | 'none';
  tenorRange?: [number, number];
  showCurvePoints?: boolean;
}

export class TermStructureConfigBuilder extends ChartConfigBuilder<TermStructureConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 60, left: 60 },
      theme: 'auto',
      curveType: 'yield',
      showSpot: true,
      extrapolation: 'flat',
      showCurvePoints: true,
      interactive: true,
      animation: true,
      legend: { show: false },
      tooltip: { enabled: true }
    };
  }

  curveType(t: TermStructureConfig['curveType']): this { this.config.curveType = t; return this; }
  showSpot(show: boolean): this { this.config.showSpot = show; return this; }
  extrapolation(e: TermStructureConfig['extrapolation']): this { this.config.extrapolation = e; return this; }

  build(): TermStructureConfig {
    return this.config as TermStructureConfig;
  }
}

// ============================================================================
// Portfolio Chart Configs
// ============================================================================

export interface CorrelationHeatmapConfig extends ChartConfig {
  clustering?: 'none' | 'hierarchical' | 'kmeans';
  colorScheme?: 'diverging' | 'sequential';
  showValues?: boolean;
  valueFormat?: string;
  minCorrelation?: number;
  maxCorrelation?: number;
  showDendrogram?: boolean;
  labelRotation?: number;
}

export class CorrelationHeatmapConfigBuilder extends ChartConfigBuilder<CorrelationHeatmapConfig> {
  constructor() {
    super();
    this.config = {
      width: 600,
      height: 600,
      margin: { top: 80, right: 80, bottom: 80, left: 80 },
      theme: 'auto',
      clustering: 'hierarchical',
      colorScheme: 'diverging',
      showValues: true,
      valueFormat: '.2f',
      minCorrelation: -1,
      maxCorrelation: 1,
      showDendrogram: true,
      labelRotation: 45,
      interactive: true,
      animation: true,
      legend: { show: true, position: 'right', orientation: 'vertical' },
      tooltip: { enabled: true, showAllSeries: false }
    };
  }

  clustering(c: CorrelationHeatmapConfig['clustering']): this { this.config.clustering = c; return this; }
  colorScheme(s: CorrelationHeatmapConfig['colorScheme']): this { this.config.colorScheme = s; return this; }
  showValues(show: boolean, format?: string): this { this.config.showValues = show; if (format) this.config.valueFormat = format; return this; }
  correlationRange(min: number, max: number): this { this.config.minCorrelation = min; this.config.maxCorrelation = max; return this; }

  build(): CorrelationHeatmapConfig {
    return this.config as CorrelationHeatmapConfig;
  }
}

export interface FactorExposureConfig extends ChartConfig {
  factors: string[];
  showResidual?: boolean;
  sortBy?: 'exposure' | 'tStat' | 'name';
  showConfidence?: boolean;
  confidenceLevel?: number;
}

export class FactorExposureConfigBuilder extends ChartConfigBuilder<FactorExposureConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 80, left: 60 },
      theme: 'auto',
      factors: [],
      showResidual: true,
      sortBy: 'exposure',
      showConfidence: true,
      confidenceLevel: 0.95,
      interactive: true,
      animation: true,
      legend: { show: false },
      tooltip: { enabled: true }
    };
  }

  factors(f: string[]): this { this.config.factors = f; return this; }
  showResidual(show: boolean): this { this.config.showResidual = show; return this; }
  sortBy(s: FactorExposureConfig['sortBy']): this { this.config.sortBy = s; return this; }

  build(): FactorExposureConfig {
    return this.config as FactorExposureConfig;
  }
}

export interface RiskDecompositionConfig extends ChartConfig {
  decompositionType: 'factor' | 'asset' | 'sector' | 'region';
  showIdiosyncratic?: boolean;
  stackOrder?: 'top-down' | 'bottom-up';
  showPercentages?: boolean;
}

export class RiskDecompositionConfigBuilder extends ChartConfigBuilder<RiskDecompositionConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 60, left: 60 },
      theme: 'auto',
      decompositionType: 'factor',
      showIdiosyncratic: true,
      stackOrder: 'top-down',
      showPercentages: true,
      interactive: true,
      animation: true,
      legend: { show: true, position: 'bottom' },
      tooltip: { enabled: true, showAllSeries: true }
    };
  }

  decompositionType(t: RiskDecompositionConfig['decompositionType']): this { this.config.decompositionType = t; return this; }
  showIdiosyncratic(show: boolean): this { this.config.showIdiosyncratic = show; return this; }
  stackOrder(o: RiskDecompositionConfig['stackOrder']): this { this.config.stackOrder = o; return this; }

  build(): RiskDecompositionConfig {
    return this.config as RiskDecompositionConfig;
  }
}

export interface AttributionWaterfallConfig extends ChartConfig {
  benchmark: any; // Portfolio type
  periods: number;
  showCumulative?: boolean;
  groupBy?: 'factor' | 'asset' | 'sector';
  showResidual?: boolean;
}

export class AttributionWaterfallConfigBuilder extends ChartConfigBuilder<AttributionWaterfallConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 60, left: 60 },
      theme: 'auto',
      benchmark: null,
      periods: 1,
      showCumulative: true,
      groupBy: 'factor',
      showResidual: true,
      interactive: true,
      animation: true,
      legend: { show: true, position: 'bottom' },
      tooltip: { enabled: true, showAllSeries: true }
    };
  }

  benchmark(b: any): this { this.config.benchmark = b; return this; }
  periods(p: number): this { this.config.periods = p; return this; }
  showCumulative(show: boolean): this { this.config.showCumulative = show; return this; }
  groupBy(g: AttributionWaterfallConfig['groupBy']): this { this.config.groupBy = g; return this; }

  build(): AttributionWaterfallConfig {
    return this.config as AttributionWaterfallConfig;
  }
}

// ============================================================================
// Time Series Chart Configs
// ============================================================================

export interface EquityCurveConfig extends ChartConfig {
  showBenchmark?: boolean;
  benchmarkData?: Array<{ timestamp: number; value: number }>;
  logScale?: boolean;
  showDrawdown?: boolean;
  showUnderwater?: boolean;
}

export class EquityCurveConfigBuilder extends ChartConfigBuilder<EquityCurveConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 60, left: 60 },
      theme: 'auto',
      showBenchmark: false,
      logScale: false,
      showDrawdown: false,
      interactive: true,
      animation: true,
      legend: { show: true, position: 'top' },
      tooltip: { enabled: true, showAllSeries: true },
      crosshair: { enabled: true, snapToData: true }
    };
  }

  showBenchmark(show: boolean, data?: EquityCurveConfig['benchmarkData']): this { this.config.showBenchmark = show; if (data) this.config.benchmarkData = data; return this; }
  logScale(log: boolean): this { this.config.logScale = log; return this; }
  showDrawdown(show: boolean): this { this.config.showDrawdown = show; return this; }

  build(): EquityCurveConfig {
    return this.config as EquityCurveConfig;
  }
}

export interface DrawdownConfig extends ChartConfig {
  showPeak?: boolean;
  showRecovery?: boolean;
  highlightWorst?: number;
  showUnderwater?: boolean;
  fillOpacity?: number;
}

export class DrawdownConfigBuilder extends ChartConfigBuilder<DrawdownConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 300,
      margin: { top: 40, right: 40, bottom: 60, left: 60 },
      theme: 'auto',
      showPeak: true,
      showRecovery: true,
      highlightWorst: 5,
      showUnderwater: true,
      fillOpacity: 0.3,
      interactive: true,
      animation: true,
      legend: { show: false },
      tooltip: { enabled: true }
    };
  }

  showPeak(show: boolean): this { this.config.showPeak = show; return this; }
  showRecovery(show: boolean): this { this.config.showRecovery = show; return this; }
  highlightWorst(n: number): this { this.config.highlightWorst = n; return this; }

  build(): DrawdownConfig {
    return this.config as DrawdownConfig;
  }
}

export interface RollingMetricsConfig extends ChartConfig {
  metrics: Array<'sharpe' | 'sortino' | 'volatility' | 'beta' | 'alpha' | 'correlation'>;
  window: number;
  minPeriods?: number;
  showConfidence?: boolean;
  confidenceLevel?: number;
  benchmarkData?: Array<{ timestamp: number; value: number }>;
}

export class RollingMetricsConfigBuilder extends ChartConfigBuilder<RollingMetricsConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 400,
      margin: { top: 40, right: 40, bottom: 60, left: 60 },
      theme: 'auto',
      metrics: ['sharpe', 'volatility'],
      window: 60,
      minPeriods: 20,
      showConfidence: false,
      confidenceLevel: 0.95,
      interactive: true,
      animation: true,
      legend: { show: true, position: 'bottom' },
      tooltip: { enabled: true, showAllSeries: true },
      crosshair: { enabled: true, snapToData: true }
    };
  }

  metrics(m: RollingMetricsConfig['metrics']): this { this.config.metrics = m; return this; }
  window(w: number): this { this.config.window = w; return this; }
  showConfidence(show: boolean, level?: number): this { this.config.showConfidence = show; if (level) this.config.confidenceLevel = level; return this; }
  benchmarkData(data: RollingMetricsConfig['benchmarkData']): this { this.config.benchmarkData = data; return this; }

  build(): RollingMetricsConfig {
    return this.config as RollingMetricsConfig;
  }
}

export interface RegimeShadingConfig extends ChartConfig {
  regimes: Array<{
    start: number;
    end: number;
    label: string;
    color?: string;
    metadata?: Record<string, any>;
  }>;
  showTransitions?: boolean;
  transitionOpacity?: number;
  showLabels?: boolean;
}

export class RegimeShadingConfigBuilder extends ChartConfigBuilder<RegimeShadingConfig> {
  constructor() {
    super();
    this.config = {
      width: 800,
      height: 300,
      margin: { top: 20, right: 40, bottom: 40, left: 60 },
      theme: 'auto',
      regimes: [],
      showTransitions: true,
      transitionOpacity: 0.5,
      showLabels: true,
      interactive: true,
      animation: true,
      legend: { show: true, position: 'top' },
      tooltip: { enabled: true }
    };
  }

  regimes(r: RegimeShadingConfig['regimes']): this { this.config.regimes = r; return this; }
  showTransitions(show: boolean, opacity?: number): this { this.config.showTransitions = show; if (opacity) this.config.transitionOpacity = opacity; return this; }

  build(): RegimeShadingConfig {
    return this.config as RegimeShadingConfig;
  }
}

// ============================================================================
// Config Registry
// ============================================================================

export const CONFIG_BUILDERS: Record<string, new () => ChartConfigBuilder<any>> = {
  // Statistical
  histogram: HistogramConfigBuilder,
  density: DensityConfigBuilder,
  box: BoxPlotConfigBuilder,
  violin: ViolinConfigBuilder,
  ridge: RidgeConfigBuilder,
  qq: QQPlotConfigBuilder,
  'scatter-matrix': ScatterMatrixConfigBuilder,

  // Financial
  payoff: PayoffConfigBuilder,
  'greeks-surface': GreeksSurfaceConfigBuilder,
  'vol-smile': VolSmileConfigBuilder,
  'term-structure': TermStructureConfigBuilder,

  // Portfolio
  'correlation-heatmap': CorrelationHeatmapConfigBuilder,
  'factor-exposure': FactorExposureConfigBuilder,
  'risk-decomposition': RiskDecompositionConfigBuilder,
  'attribution-waterfall': AttributionWaterfallConfigBuilder,

  // Time Series
  'equity-curve': EquityCurveConfigBuilder,
  drawdown: DrawdownConfigBuilder,
  'rolling-metrics': RollingMetricsConfigBuilder,
  'regime-shading': RegimeShadingConfigBuilder
};

export function createConfigBuilder(chartType: string): ChartConfigBuilder<any> | null {
  const Builder = CONFIG_BUILDERS[chartType];
  return Builder ? new Builder() : null;
}
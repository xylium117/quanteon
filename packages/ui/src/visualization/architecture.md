# Quanteon Visualization Library Architecture

## Overview

A modular, type-safe visualization library built on the dataviz methodology, supporting multiple rendering backends (Plotly, SVG, Canvas, WebGL) with declarative configuration, theme system, and data adapters for Quanteon core engine types.

---

## Architecture Diagram

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         QUANTEON VISUALIZATION LAYER                    │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                         │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌────────────┐ │
│  │  Chart Trait │  │Data Adapters │  │ Theme System │  │  Config    │ │
│  │  (Interface) │  │  (Core Types)│  │  (Light/Dark)│  │ (Builder)  │ │
│  └──────┬───────┘  └──────┬───────┘  └──────┬───────┘  └─────┬──────┘ │
│         │                 │                 │                 │        │
│         └─────────────────┼─────────────────┼─────────────────┘        │
│                           ▼                 ▼                          │
│              ┌──────────────────────────────────────────┐             │
│              │           Chart Registry                  │             │
│              │  (Statistical, Financial, Portfolio, TS) │             │
│              └────────────────────┬─────────────────────┘             │
│                                   │                                    │
│         ┌─────────────────────────┼─────────────────────────┐         │
│         ▼                         ▼                         ▼         │
│  ┌─────────────┐          ┌─────────────┐          ┌─────────────┐  │
│  │   Plotly    │          │    SVG      │          │   Canvas    │  │
│  │  Backend    │          │  Backend    │          │  Backend    │  │
│  │ (Interactive)           │ (Static)    │          │ (High-Freq) │  │
│  └─────────────┘          └─────────────┘          └─────────────┘  │
│         │                         │                         │         │
│         └─────────────────────────┼─────────────────────────┘         │
│                                   ▼                                    │
│              ┌──────────────────────────────────────────┐             │
│              │         Export Pipeline                  │             │
│              │  (PNG, SVG, PDF, HTML, Plotly JSON, GIF) │             │
│              └──────────────────────────────────────────┘             │
│                                                                         │
└─────────────────────────────────────────────────────────────────────────┘
```

---

## 1. Chart Trait (Core Interface)

### ChartOutput Types
```typescript
type ChartOutputFormat = 'svg' | 'html' | 'png' | 'plotly-json' | 'canvas';

interface ChartOutput {
  format: ChartOutputFormat;
  data: string | Blob | object;  // SVG string, HTML string, PNG Blob, Plotly JSON, Canvas
  metadata: ChartMetadata;
}

interface ChartMetadata {
  width: number;
  height: number;
  chartType: string;
  timestamp: number;
  backend: string;
}
```

### Chart Trait Interface
```typescript
interface ChartTrait<TData, TConfig extends ChartConfig> {
  // Render to specific format
  render(data: TData, config: TConfig): Promise<ChartOutput>;
  
  // Validate data before rendering
  validate(data: TData): ValidationResult;
  
  // Get supported output formats
  supportedFormats(): ChartOutputFormat[];
  
  // Get default config for this chart type
  defaultConfig(): TConfig;
  
  // Chart identity
  readonly type: string;
  readonly category: ChartCategory;
  readonly version: string;
}

type ChartCategory = 
  | 'statistical' 
  | 'financial' 
  | 'portfolio' 
  | 'timeseries';
```

---

## 2. Data Adapters

### Core Engine Type Adapters
```typescript
// Distribution → Histogram/Density data
interface DistributionAdapter {
  toHistogram(dist: Distribution, samples: number): HistogramData;
  toDensity(dist: Distribution, points: number): DensityData;
  toQuantiles(dist: Distribution, probs: number[]): QuantileData;
  toCDF(dist: Distribution, points: number): CDFData;
}

// SimulationResult → Statistical charts
interface SimulationAdapter {
  toHistogram(result: SimulationResult, variable: string): HistogramData;
  toDensity(result: SimulationResult, variable: string): DensityData;
  toBoxPlot(result: SimulationResult, variables: string[]): BoxPlotData;
  toViolin(result: SimulationResult, variables: string[]): ViolinData;
  toRidge(result: SimulationResult, variables: string[]): RidgeData;
  toQQPlot(result: SimulationResult, variable: string, theoreticalDist: Distribution): QQPlotData;
  toPPPlot(result: SimulationResult, variable: string, theoreticalDist: Distribution): PPPlotData;
  toECDF(result: SimulationResult, variable: string): ECDFData;
  toScatterMatrix(result: SimulationResult, variables: string[]): ScatterMatrixData;
  toConvergence(result: SimulationResult): ConvergenceData;
}

// Portfolio → Portfolio charts
interface PortfolioAdapter {
  toCorrelationMatrix(portfolio: Portfolio): CorrelationMatrixData;
  toFactorExposure(portfolio: Portfolio, factors: FactorModel): FactorExposureData;
  toRiskDecomposition(portfolio: Portfolio): RiskDecompositionData;
  toAttributionWaterfall(portfolio: Portfolio, benchmark: Portfolio): AttributionData;
  toEfficientFrontier(portfolio: Portfolio, constraints: OptimizationConstraints): FrontierData;
  toAllocationChart(portfolio: Portfolio): AllocationData;
}

// BacktestResult → Time Series charts
interface BacktestAdapter {
  toEquityCurve(backtest: BacktestResult): EquityCurveData;
  toDrawdownUnderwater(backtest: BacktestResult): DrawdownData;
  toRollingMetrics(backtest: BacktestResult, window: number): RollingMetricsData;
  toRegimeShading(backtest: BacktestResult, regimes: Regime[]): RegimeData;
  toTradeDistribution(backtest: BacktestResult): TradeDistributionData;
  toMonthlyReturns(backtest: BacktestResult): MonthlyReturnsData;
}
```

---

## 3. Theme System

### Theme Definition
```typescript
interface Theme {
  name: string;
  mode: 'light' | 'dark';
  
  // Surfaces
  surface: string;        // Chart background
  surfaceElevated: string; // Tooltip, dropdown backgrounds
  pagePlane: string;      // Page background
  
  // Text
  textPrimary: string;
  textSecondary: string;
  textMuted: string;
  textOnFill: string;     // For labels inside colored fills
  
  // Categorical palette (8 slots, fixed order)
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
  texturePattern: string;  // SVG pattern ID for 45°/135° lines
}

interface CategoricalPalette {
  slots: readonly [string, string, string, string, string, string, string, string];
  // Slot order is CVD-safety mechanism - never cycle
}

interface SequentialRamp {
  hue: string;  // Base hue (e.g., 'blue')
  steps: Record<number, string>;  // 100, 150, 200... 700
}

interface DivergingPalette {
  positive: SequentialRamp;  // e.g., blue ramp
  negative: SequentialRamp;  // e.g., red ramp
  midpoint: string;          // Neutral gray
}

interface StatusPalette {
  good: string;      // #0ca30c
  warning: string;   // #fab219
  serious: string;   // #ec835a
  critical: string;  // #d03b3b
}
```

### Default Themes
- **Light Theme** (validated against `#fcfcfb` surface)
- **Dark Theme** (validated against `#1a1a19` surface)
- Both use same hue families, stepped for surface contrast

### Theme Provider
```typescript
interface ThemeProvider {
  getTheme(mode: 'light' | 'dark'): Theme;
  registerTheme(theme: Theme): void;
  getCSSVariables(theme: Theme): Record<string, string>;
}
```

---

## 4. Config System (Declarative, Builder Pattern)

### Base Chart Config
```typescript
interface ChartConfig {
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
  texture?: boolean;  // Enable texture for CVD/print
  ariaLabel?: string;
}

interface Margin {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

interface AxisConfig {
  label?: string;
  min?: number;
  max?: number;
  tickFormat?: string | ((value: number) => string);
  tickCount?: number;
  grid?: boolean;
  position?: 'bottom' | 'top' | 'left' | 'right';
  scale?: 'linear' | 'log' | 'time' | 'ordinal';
}

interface LegendConfig {
  show: boolean;
  position?: 'top' | 'bottom' | 'left' | 'right' | 'inside';
  orientation?: 'horizontal' | 'vertical';
  maxItems?: number;  // Fold excess into "Other"
}

interface TooltipConfig {
  enabled: boolean;
  format?: (value: number, series: string) => string;
  showAllSeries?: boolean;  // Crosshair shows all series at X
}

interface CrosshairConfig {
  enabled: boolean;
  snapToData: boolean;
}

interface ExportConfig {
  formats: ChartOutputFormat[];
  filename?: string;
  scale?: number;  // For raster exports
}
```

### Chart-Specific Configs (Extending Base)
```typescript
// Statistical Charts
interface HistogramConfig extends ChartConfig {
  bins?: number | 'fd' | 'sturges' | 'rice' | 'scott';
  density?: boolean;
  cumulative?: boolean;
  showNormalOverlay?: boolean;
  normalParams?: { mean: number; stdDev: number };
}

interface BoxPlotConfig extends ChartConfig {
  orientation?: 'horizontal' | 'vertical';
  showOutliers?: boolean;
  whiskerMethod?: 'tukey' | 'minmax' | 'percentile';
  notch?: boolean;
}

interface ViolinConfig extends ChartConfig {
  bandwidth?: number;
  showBox?: boolean;
  showPoints?: boolean;
  pointSize?: number;
}

interface RidgeConfig extends ChartConfig {
  overlap?: number;  // 0-1, overlap between ridges
  bandwidth?: number;
  minHeight?: number;
}

interface QQPlotConfig extends ChartConfig {
  theoreticalDist: DistributionType;
  theoreticalParams?: Record<string, number>;
  showLine?: boolean;
  lineType?: 'reference' | 'fitted';
}

interface ScatterMatrixConfig extends ChartConfig {
  variables: string[];
  diagonal?: 'histogram' | 'density' | 'none';
  showCorrelation?: boolean;
  correlationMethod?: 'pearson' | 'spearman';
}

// Financial Charts
interface PayoffConfig extends ChartConfig {
  options: OptionLeg[];
  spotRange?: [number, number];
  showGreeks?: boolean;
  greekType?: 'delta' | 'gamma' | 'vega' | 'theta' | 'rho';
  expiry?: number;
}

interface GreeksSurfaceConfig extends ChartConfig {
  greek: 'delta' | 'gamma' | 'vega' | 'theta' | 'rho';
  xAxis: 'spot' | 'strike' | 'time' | 'volatility';
  yAxis: 'spot' | 'strike' | 'time' | 'volatility';
  fixedParams: Record<string, number>;
  showContours?: boolean;
  contourLevels?: number[];
}

interface VolSmileConfig extends ChartConfig {
  expiries: number[];
  showATM?: boolean;
  showForward?: boolean;
  interpolation?: 'linear' | 'spline' | 'svr';
}

interface TermStructureConfig extends ChartConfig {
  curveType: 'yield' | 'forward' | 'zero' | 'volatility';
  showSpot?: boolean;
  extrapolation?: 'flat' | 'linear' | 'none';
}

// Portfolio Charts
interface CorrelationHeatmapConfig extends ChartConfig {
  clustering?: 'none' | 'hierarchical' | 'kmeans';
  colorScheme?: 'diverging' | 'sequential';
  showValues?: boolean;
  valueFormat?: string;
  minCorrelation?: -1;
  maxCorrelation?: 1;
}

interface FactorExposureConfig extends ChartConfig {
  factors: string[];
  showResidual?: boolean;
  sortBy?: 'exposure' | 'tStat' | 'name';
}

interface RiskDecompositionConfig extends ChartConfig {
  decompositionType: 'factor' | 'asset' | 'sector' | 'region';
  showIdiosyncratic?: boolean;
  stackOrder?: 'top-down' | 'bottom-up';
}

interface AttributionWaterfallConfig extends ChartConfig {
  benchmark: Portfolio;
  periods: number;
  showCumulative?: boolean;
  groupBy?: 'factor' | 'asset' | 'sector';
}

// Time Series Charts
interface EquityCurveConfig extends ChartConfig {
  showBenchmark?: boolean;
  benchmarkData?: TimeSeriesPoint[];
  logScale?: boolean;
  showDrawdown?: boolean;
}

interface DrawdownConfig extends ChartConfig {
  showPeak?: boolean;
  showRecovery?: boolean;
  highlightWorst?: number;  // Number of worst drawdowns to highlight
}

interface RollingMetricsConfig extends ChartConfig {
  metrics: ('sharpe' | 'sortino' | 'volatility' | 'beta' | 'alpha' | 'correlation')[];
  window: number;
  minPeriods?: number;
  showConfidence?: boolean;
}

interface RegimeShadingConfig extends ChartConfig {
  regimes: Regime[];
  showTransitions?: boolean;
  transitionOpacity?: number;
}
```

### Builder Pattern Implementation
```typescript
abstract class ChartConfigBuilder<T extends ChartConfig> {
  protected config: Partial<T> = {};
  
  width(w: number): this { this.config.width = w; return this; }
  height(h: number): this { this.config.height = h; return this; }
  margin(m: Margin): this { this.config.margin = m; return this; }
  theme(t: 'light' | 'dark' | 'auto'): this { this.config.theme = t; return this; }
  title(t: string): this { this.config.title = t; return this; }
  subtitle(s: string): this { this.config.subtitle = s; return this; }
  footnote(f: string): this { this.config.footnote = f; return this; }
  
  xAxis(cfg: AxisConfig): this { this.config.xAxis = cfg; return this; }
  yAxis(cfg: AxisConfig): this { this.config.yAxis = cfg; return this; }
  
  legend(cfg: LegendConfig): this { this.config.legend = cfg; return this; }
  
  interactive(enabled: boolean): this { this.config.interactive = enabled; return this; }
  tooltip(cfg: TooltipConfig): this { this.config.tooltip = cfg; return this; }
  crosshair(cfg: CrosshairConfig): this { this.config.crosshair = cfg; return this; }
  
  export(cfg: ExportConfig): this { this.config.export = cfg; return this; }
  
  texture(enabled: boolean): this { this.config.texture = enabled; return this; }
  ariaLabel(label: string): this { this.config.ariaLabel = label; return this; }
  
  abstract build(): T;
  
  // Serialize to JSON/TOML
  toJSON(): string { return JSON.stringify(this.config, null, 2); }
  toTOML(): string { /* TOML serialization */ }
  
  // Deserialize
  static fromJSON<T>(json: string): T { return JSON.parse(json); }
  static fromTOML<T>(toml: string): T { /* TOML parsing */ }
}
```

---

## 5. Backends

### Backend Interface
```typescript
interface ChartBackend {
  readonly name: string;
  readonly supportedFormats: ChartOutputFormat[];
  readonly capabilities: BackendCapabilities;
  
  render<TData, TConfig extends ChartConfig>(
    chart: ChartTrait<TData, TConfig>,
    data: TData,
    config: TConfig
  ): Promise<ChartOutput>;
  
  // For interactive backends
  mount?(element: HTMLElement, chart: ChartTrait<any, any>, data: any, config: any): Promise<void>;
  unmount?(): void;
  update?(data: any, config: any): Promise<void>;
}

interface BackendCapabilities {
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
```

### Backend Implementations

#### Plotly Backend (Interactive)
- Full interactivity: hover, zoom, pan, selection, crosshair
- WebGL acceleration for large datasets
- Export: HTML, Plotly JSON, PNG, SVG
- Best for: Dashboards, exploratory analysis

#### SVG Backend (Static, Print-Quality)
- Resolution-independent vector output
- Precise typography and mark specs
- Export: SVG, PNG (via rasterization), PDF
- Best for: Reports, publications, static exports

#### Canvas Backend (High-Frequency)
- Immediate-mode rendering
- 60fps+ for streaming data
- Export: PNG, GIF (animated)
- Best for: Real-time monitoring, high-frequency updates

#### WebGL Backend (Large Data)
- GPU-accelerated via WebGL2
- Handles 100k+ points
- Export: PNG, HTML (with canvas)
- Best for: Large scatter plots, heatmaps, 3D surfaces

---

## 6. Chart Registry

### Chart Categories & Types

```typescript
const CHART_REGISTRY: Record<ChartCategory, ChartType[]> = {
  statistical: [
    'histogram',
    'density',
    'box',
    'violin',
    'ridge',
    'qq',
    'pp',
    'ecdf',
    'scatter-matrix',
    'convergence'
  ],
  financial: [
    'payoff',
    'greeks-surface',
    'vol-smile',
    'vol-surface',
    'term-structure',
    'greeks-profile'
  ],
  portfolio: [
    'correlation-heatmap',
    'factor-exposure',
    'risk-decomposition',
    'attribution-waterfall',
    'efficient-frontier',
    'allocation'
  ],
  timeseries: [
    'equity-curve',
    'drawdown-underwater',
    'rolling-metrics',
    'regime-shading',
    'trade-distribution',
    'monthly-returns'
  ]
};
```

---

## 7. Export Pipeline

```typescript
interface ExportPipeline {
  // Static exports
  toPNG(chartOutput: ChartOutput, scale?: number): Promise<Blob>;
  toSVG(chartOutput: ChartOutput): Promise<string>;
  toPDF(chartOutput: ChartOutput, options?: PDFOptions): Promise<Blob>;
  
  // Animated exports
  toGIF(frames: ChartOutput[], options?: GIFOptions): Promise<Blob>;
  toMP4(frames: ChartOutput[], options?: MP4Options): Promise<Blob>;
  
  // Embeddable
  toHTML(chartOutput: ChartOutput, options?: HTMLOptions): Promise<string>;
  toNotebook(chartOutput: ChartOutput): Promise<NotebookOutput>;
  
  // Data
  toPlotlyJSON(chartOutput: ChartOutput): Promise<object>;
  toCSV(data: any): Promise<string>;
}
```

---

## 8. Integration Points

### WASM (Browser)
```typescript
// Compile core engine + visualization to WASM
// Use wasm-bindgen for Rust → JS bindings
// Visualization runs entirely in browser, no server needed
```

### Python Bindings (Jupyter)
```python
# quanteon_viz.py
from quanteon_viz import Chart, HistogramConfig, PlotlyBackend

chart = Chart(HistogramConfig().bins(30).title("Returns Distribution"))
output = chart.render(simulation_result, "returns")
output.show()  # Displays in Jupyter
output.save("histogram.html")
```

### CLI (Static Export)
```bash
# quanteon-viz export --chart histogram --data results.json --config config.toml --output chart.png
# quanteon-viz batch --config batch.toml --output-dir ./charts
```

---

## 9. TypeScript Module Structure

```
src/visualization/
├── types/
│   ├── chart.ts           # ChartTrait, ChartOutput, ChartConfig
│   ├── data.ts            # Data adapter types
│   ├── theme.ts           # Theme types
│   ├── config.ts          # Config builder types
│   └── backend.ts         # Backend types
├── core/
│   ├── ChartRegistry.ts   # Chart registration & discovery
│   ├── ThemeProvider.ts   # Theme management
│   ├── ConfigBuilder.ts   # Base config builder
│   ├── ExportPipeline.ts  # Export orchestration
│   └── Validation.ts      # Data/config validation
├── adapters/
│   ├── DistributionAdapter.ts
│   ├── SimulationAdapter.ts
│   ├── PortfolioAdapter.ts
│   └── BacktestAdapter.ts
├── charts/
│   ├── statistical/
│   │   ├── HistogramChart.ts
│   │   ├── DensityChart.ts
│   │   ├── BoxPlotChart.ts
│   │   ├── ViolinChart.ts
│   │   ├── RidgeChart.ts
│   │   ├── QQPlotChart.ts
│   │   ├── PPPlotChart.ts
│   │   ├── ECDFChart.ts
│   │   └── ScatterMatrixChart.ts
│   ├── financial/
│   │   ├── PayoffChart.ts
│   │   ├── GreeksSurfaceChart.ts
│   │   ├── VolSmileChart.ts
│   │   ├── VolSurfaceChart.ts
│   │   └── TermStructureChart.ts
│   ├── portfolio/
│   │   ├── CorrelationHeatmapChart.ts
│   │   ├── FactorExposureChart.ts
│   │   ├── RiskDecompositionChart.ts
│   │   └── AttributionWaterfallChart.ts
│   └── timeseries/
│       ├── EquityCurveChart.ts
│       ├── DrawdownChart.ts
│       ├── RollingMetricsChart.ts
│       └── RegimeShadingChart.ts
├── backends/
│   ├── PlotlyBackend.ts
│   ├── SVGBackend.ts
│   ├── CanvasBackend.ts
│   └── WebGLBackend.ts
├── themes/
│   ├── defaultLight.ts
│   ├── defaultDark.ts
│   └── validator.ts       # Palette validation (port of validate_palette.js)
└── index.ts               # Public API exports
```

---

## 10. Usage Examples

### Basic Usage
```typescript
import { 
  ChartRegistry, 
  HistogramConfig, 
  PlotlyBackend,
  SimulationAdapter 
} from '@quanteon/visualization';

// Get chart implementation
const histogramChart = ChartRegistry.get('histogram');

// Create config using builder
const config = new HistogramConfig()
  .width(800)
  .height(400)
  .title("Portfolio Returns Distribution")
  .bins(50)
  .density(true)
  .theme('auto')
  .build();

// Adapt simulation data
const adapter = new SimulationAdapter();
const chartData = adapter.toHistogram(simulationResult, 'portfolio_return');

// Render with Plotly backend
const backend = new PlotlyBackend();
const output = await backend.render(histogramChart, chartData, config);

// Mount in DOM
await backend.mount(document.getElementById('chart'), histogramChart, chartData, config);
```

### Static Export
```typescript
import { SVGBackend, ExportPipeline } from '@quanteon/visualization';

const svgBackend = new SVGBackend();
const output = await svgBackend.render(histogramChart, chartData, config);

const pipeline = new ExportPipeline();
const pngBlob = await pipeline.toPNG(output, 2);  // 2x scale
const svgString = await pipeline.toSVG(output);
```

### Jupyter / Python
```python
import quanteon_viz as qv

chart = qv.Chart(qv.HistogramConfig()
    .bins(50)
    .title("Returns Distribution")
    .theme("dark"))

fig = chart.render(simulation_result, "portfolio_return")
fig.show()  # Interactive in Jupyter
fig.save("returns.html")
```

---

## 11. Validation & Quality Gates

### Palette Validation (Port of validate_palette.js)
- Runs all 6 checks from dataviz methodology
- CVD Delta E ≥ 8 (target), ≥ 6 (floor with secondary encoding)
- Normal vision Delta E ≥ 15 (hard floor)
- Contrast ≥ 3:1 (WARN obligates labels/table view)
- Lightness band, chroma floor checks

### Chart Validation
- Data shape validation before render
- Config schema validation (Zod)
- Output format validation
- Accessibility audit (color-only encoding check)

### Testing Strategy
- Visual regression tests (Chromatic/Playwright)
- Snapshot tests for config serialization
- Property-based tests for data adapters
- Integration tests for each backend
- Performance benchmarks (render time, memory)

---

## 12. Versioning & Compatibility

- Semantic versioning
- Config schema versioned (migrations for breaking changes)
- Backend API stable within major version
- Theme format versioned separately
- Data adapter contracts tested against core engine types

---

*Document Version: 1.0*  
*Generated: 2026-11-25*  
*Part of: Quanteon Visualization Library*
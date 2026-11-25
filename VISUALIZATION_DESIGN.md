# Quanteon Visualization Library — Design Specification

## 1. Overview

A multi-backend, type-safe visualization library for quantitative finance. Produces publication-quality static outputs (SVG, PNG) and interactive web outputs (Plotly, WebGL) from Quanteon core engine types.

**Key Principles**:
- **Config-first**: Declarative, serializable configs (JSON/TOML) for reproducibility
- **Backend-agnostic**: Same config renders to Plotly (interactive), SVG (print), Canvas (streaming), WebGL (large data)
- **Data-adapter pattern**: Clean transformation from engine types → chart data
- **Theme system**: Light/dark, colorblind-safe (CVD ΔE ≥ 8), validated palettes
- **WASM + Python + CLI**: Browser, Jupyter, and batch export from one codebase

---

## 2. Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        User API                                 │
│  Chart::new(config) → .render(data) → ChartOutput               │
└──────────────────────────┬──────────────────────────────────────┘
                           │
         ┌─────────────────┼─────────────────┐
         ▼                 ▼                 ▼
    ┌─────────┐       ┌─────────┐       ┌─────────┐
    │ Config  │       │ Theme   │       │ Data    │
    │ Builder │       │ System  │       │ Adapter │
    └────┬────┘       └────┬────┘       └────┬────┘
         │                 │                 │
         └─────────────────┼─────────────────┘
                           ▼
              ┌─────────────────────────────┐
              │     Backend Registry        │
              │  Plotly │ SVG │ Canvas │WGL │
              └──────────────┬──────────────┘
                             ▼
                    ┌─────────────────┐
                    │  ChartOutput    │
                    │ SVG  HTML  PNG  │
                    │ Plotly JSON     │
                    └─────────────────┘
```

---

## 3. Core Types

### 3.1 Chart Trait

```rust
// Core trait — backend-agnostic
pub trait Chart: Send + Sync {
    type Config: Serialize + Deserialize + Clone + Debug;
    type Data;
    type Output: ChartOutput;

    /// Validate config before render
    fn validate_config(&self, config: &Self::Config) -> Result<(), ConfigError>;

    /// Transform engine data to chart data
    fn adapt_data(&self, data: &Self::Data, config: &Self::Config) -> Result<ChartData, AdapterError>;

    /// Render to specific backend
    fn render(&self, data: ChartData, config: &Self::Config, theme: &Theme, backend: &dyn Backend) -> Result<Self::Output, RenderError>;
}

// Output types
pub enum ChartOutput {
    Svg(String),
    Html(String),           // Self-contained HTML with embedded JS
    Png(Vec<u8>),
    PlotlyJson(serde_json::Value),  // For Plotly.js consumption
    CanvasSnapshot(Vec<u8>),         // For Canvas backend
}
```

### 3.2 Config — Declarative, Serializable

```rust
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(deny_unknown_fields)]  // Strict: catch typos at parse time
pub struct ChartConfig {
    /// Chart type identifier (e.g., "histogram", "payoff", "greeks_surface")
    pub chart_type: ChartType,

    /// Data mapping: which fields → which aesthetics
    pub mapping: DataMapping,

    /// Visual encoding
    pub encoding: EncodingConfig,

    /// Layout: axes, legends, annotations
    pub layout: LayoutConfig,

    /// Interaction (for interactive backends)
    pub interaction: Option<InteractionConfig>,

    /// Backend-specific overrides
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backend_overrides: Option<HashMap<String, serde_json::Value>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type")]
pub enum DataMapping {
    /// Single series: field → aesthetic
    Single { x: String, y: Option<String>, color: Option<String> },
    /// Multiple series: group by field
    Grouped { x: String, y: String, group: String },
    /// Matrix: rows × cols → value
    Matrix { rows: String, cols: String, value: String },
    /// Distribution: single field
    Distribution { field: String },
    /// Financial: structured (strikes, expiries, greeks)
    Financial { 
        underlying: String, 
        strikes: String, 
        expiries: String,
        greeks: Vec<GreekType>,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct EncodingConfig {
    pub color: Option<ColorEncoding>,
    pub size: Option<SizeEncoding>,
    pub shape: Option<ShapeEncoding>,
    pub opacity: Option<OpacityEncoding>,
    pub stroke: Option<StrokeEncoding>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ColorEncoding {
    pub field: String,
    pub palette: PaletteRef,      // Categorical | Sequential | Diverging | Status
    pub domain: Option<[f64; 2]>, // For sequential/diverging
    pub na_color: Option<String>, // Missing value color
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "kind")]
pub enum PaletteRef {
    Categorical { name: String },      // e.g., "tableau10", "colorblind8"
    Sequential { name: String, reverse: bool },  // e.g., "viridis", "blues"
    Diverging { name: String },        // e.g., "rdbu", "rgyb"
    Status { level: StatusLevel },     // good/warning/serious/critical
}
```

### 3.3 Theme System

```rust
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Theme {
    pub name: String,
    pub mode: ColorMode,  // Light | Dark | Auto
    
    /// Validated palettes (run through validate_palette.js)
    pub palettes: Palettes,
    
    /// Typography scale
    pub typography: Typography,
    
    /// Spacing/sizing tokens
    pub spacing: SpacingTokens,
    
    /// Chart surface colors
    pub surfaces: Surfaces,
    
    /// Grid/axis styling
    pub grid: GridStyle,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Palettes {
    /// Categorical: fixed hue order, never cycled
    pub categorical: Vec<CategoricalPalette>,
    
    /// Sequential: single hue, light→dark
    pub sequential: Vec<SequentialPalette>,
    
    /// Diverging: two hues + neutral midpoint
    pub diverging: Vec<DivergingPalette>,
    
    /// Status: reserved, never reused for series
    pub status: StatusPalette,
}

// Palette validation: CVD ΔE ≥ 8, normal-vision floor ≥ 15, contrast ≥ 4.5:1
// Run `validate_palette.js` on every palette at build time
```

**Default Palettes** (validated, colorblind-safe):
- Categorical: `tableau10` (10 hues), `colorblind8` (8 hues, CVD-safe), `okabe-ito` (9 hues)
- Sequential: `viridis`, `plasma`, `cividis`, `blues`, `greens`, `oranges`
- Diverging: `rdbu`, `rgyb`, `brbg`, `piyg`
- Status: `good` (green), `warning` (amber), `serious` (orange), `critical` (red)

---

## 4. Data Adapters

Transform Quanteon engine types → `ChartData` (generic tabular/array format).

```rust
pub trait DataAdapter<EngineType>: Send + Sync {
    fn adapt(&self, engine_data: &EngineType, mapping: &DataMapping) -> Result<ChartData, AdapterError>;
    fn validate(&self, engine_data: &EngineType) -> Result<(), ValidationError>;
    fn infer_mapping(&self, engine_data: &EngineType) -> DataMapping;  // Auto-detect
}

// Registry
pub struct AdapterRegistry {
    adapters: HashMap<TypeId, Box<dyn AnyAdapter>>,
}

impl AdapterRegistry {
    pub fn register<T: 'static>(&mut self, adapter: impl DataAdapter<T> + 'static);
    pub fn get<T: 'static>(&self) -> Option<&dyn DataAdapter<T>>;
    pub fn adapt<T: 'static>(&self, data: &T, mapping: &DataMapping) -> Result<ChartData>;
}

// Built-in adapters
impl DataAdapter<Distribution> for DistributionAdapter { ... }
impl DataAdapter<SimulationResult> for SimulationAdapter { ... }
impl DataAdapter<Portfolio> for PortfolioAdapter { ... }
impl DataAdapter<BacktestResult> for BacktestAdapter { ... }
```

**ChartData** — unified intermediate representation:
```rust
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ChartData {
    /// Tabular data (rows × columns)
    pub table: Option<ArrowTable>,      // Apache Arrow for zero-copy
    /// Array data (for heatmaps, surfaces)
    pub arrays: HashMap<String, ArrayData>,
    /// Metadata for axes, legends
    pub meta: DataMeta,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DataMeta {
    pub x_axis: AxisMeta,
    pub y_axis: AxisMeta,
    pub color_axis: Option<AxisMeta>,
    pub facets: Vec<FacetMeta>,
}
```

---

## 5. Backends

Each backend implements the `Backend` trait:

```rust
pub trait Backend: Send + Sync {
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> BackendCapabilities;
    fn render(&self, spec: &RenderSpec, theme: &Theme) -> Result<ChartOutput, RenderError>;
    fn supports_streaming(&self) -> bool { false }
    fn update(&self, _output: &mut ChartOutput, _data: &ChartData) -> Result<(), RenderError> { 
        Err(RenderError::StreamingNotSupported) 
    }
}

#[derive(Clone, Debug)]
pub struct BackendCapabilities {
    pub interactive: bool,
    pub max_points: usize,
    pub streaming: bool,
    pub export_formats: Vec<OutputFormat>,
    pub requires_wasm: bool,
}
```

### 5.1 Plotly Backend (Interactive)
- **Target**: Browser, Jupyter, HTML export
- **Output**: `PlotlyJson` + `Html` (self-contained)
- **Max points**: ~50K (WebGL trace for >10K)
- **Features**: Hover, zoom, pan, selection, crossfilter
- **Implementation**: Serde → Plotly.js JSON schema

### 5.2 SVG Backend (Static, Print-Quality)
- **Target**: Publications, reports, PDF inclusion
- **Output**: `Svg` (scalable, text as text)
- **Max points**: ~10K (beyond → aggregate/downsample)
- **Features**: Crisp at any resolution, editable in Illustrator
- **Implementation**: `lyon` / `svg` crate, direct DOM generation

### 5.3 Canvas Backend (High-Frequency Streaming)
- **Target**: Real-time dashboards, streaming updates
- **Output**: `CanvasSnapshot` (PNG), live `HtmlCanvas`
- **Max points**: ~100K @ 60fps
- **Features**: Partial redraw, dirty rects, Web Workers
- **Implementation**: `canvas` crate (WASM) / `skia-safe` (native)

### 5.4 WebGL Backend (Large Data)
- **Target**: 100K–10M points, GPU-accelerated
- **Output**: `Html` (WebGL canvas), `PlotlyJson` (WebGL trace)
- **Max points**: 1M+ (instanced rendering)
- **Features**: Level-of-detail, frustum culling
- **Implementation**: `wgpu` (native) / `three.js` (WASM)

---

## 6. Chart Catalog

### 6.1 Statistical Charts

| Chart | Type ID | Data Adapter | Backends |
|-------|---------|--------------|----------|
| Histogram | `histogram` | Distribution | All |
| Density (KDE) | `density` | Distribution | All |
| Box Plot | `box` | Distribution | All |
| Violin Plot | `violin` | Distribution | All |
| Ridge Plot | `ridge` | Distribution | All |
| Q-Q Plot | `qq` | Distribution | All |
| P-P Plot | `pp` | Distribution | All |
| ECDF | `ecdf` | Distribution | All |
| Scatter Matrix | `scatter_matrix` | SimulationResult | Plotly, SVG |

### 6.2 Financial Charts

| Chart | Type ID | Data Adapter | Backends |
|-------|---------|--------------|----------|
| Payoff Diagram | `payoff` | BacktestResult | All |
| Greeks Surface (Δ,Γ,ν,θ,ρ) | `greeks_surface` | BacktestResult | Plotly, WebGL, SVG |
| Vol Smile | `vol_smile` | BacktestResult | All |
| Vol Surface | `vol_surface` | BacktestResult | Plotly, WebGL |
| Term Structure | `term_structure` | BacktestResult | All |

### 6.3 Portfolio Charts

| Chart | Type ID | Data Adapter | Backends |
|-------|---------|--------------|----------|
| Correlation Heatmap | `correlation_heatmap` | Portfolio | All |
| Factor Exposure | `factor_exposure` | Portfolio | All |
| Risk Decomposition | `risk_decomposition` | Portfolio | All |
| Attribution Waterfall | `attribution_waterfall` | Portfolio | All |

### 6.4 Time Series Charts

| Chart | Type ID | Data Adapter | Backends |
|-------|---------|--------------|----------|
| Equity Curve | `equity_curve` | SimulationResult | All |
| Drawdown Underwater | `drawdown_underwater` | SimulationResult | All |
| Rolling Metrics | `rolling_metrics` | SimulationResult | All |
| Regime Shading | `regime_shading` | SimulationResult | Plotly, SVG, Canvas |

---

## 7. Integration Targets

### 7.1 WASM (Browser)
```rust
// Cargo.toml
[lib]
crate-type = ["cdylib", "rlib"]

// wasm-bindgen exports
#[wasm_bindgen]
pub struct WasmChart {
    inner: Chart,
}

#[wasm_bindgen]
impl WasmChart {
    #[wasm_bindgen(constructor)]
    pub fn new(config_json: &str) -> Result<WasmChart, JsError>;
    
    pub fn render(&self, data_json: &str, backend: &str) -> Result<String, JsError>;
    pub fn render_to_canvas(&self, data_json: &str, canvas_id: &str) -> Result<(), JsError>;
    pub fn update(&self, data_json: &str) -> Result<(), JsError>;  // Streaming
}
```

**Bundle size target**: <500KB gzipped (core + one backend)

### 7.2 Python Bindings (Jupyter)
```python
# pyproject.toml
[tool.maturin]
name = "quanteon_viz"
bindings = "pyo3"

# Python API
from quanteon_viz import Chart, Theme, Backend

chart = Chart("histogram", config={"bins": 50})
chart.render(distribution, backend="plotly")  # Returns Plotly Figure
chart.render(distribution, backend="svg")     # Returns SVG string
chart.save("output.png", backend="svg")       # Static export

# Jupyter integration
chart.show()  # Auto-detects frontend, renders inline
```

### 7.3 CLI (Static Export)
```bash
# quanteon-viz CLI
quanteon-viz render \
  --config chart.toml \
  --data simulation.parquet \
  --backend svg \
  --output report/chart.svg \
  --theme dark

quanteon-viz batch \
  --config-dir charts/ \
  --data-dir data/ \
  --backend svg \
  --output-dir report/ \
  --parallel 4
```

---

## 8. Configuration Examples

### 8.1 Histogram (TOML)
```toml
chart_type = "histogram"
mapping = { type = "Distribution", field = "returns" }
encoding.color = { field = "regime", palette = { kind = "Categorical", name = "colorblind8" } }
layout = {
    title = "Return Distribution by Regime",
    x_axis = { title = "Daily Return", grid = true },
    y_axis = { title = "Frequency", grid = true },
    legend = { position = "top-right" },
}
interaction = { hover = true, brush = false }
```

### 8.2 Greeks Surface (JSON)
```json
{
  "chart_type": "greeks_surface",
  "mapping": {
    "type": "Financial",
    "underlying": "spot",
    "strikes": "strike",
    "expiries": "expiry",
    "greeks": ["delta", "gamma", "vega", "theta"]
  },
  "encoding": {
    "color": { "field": "vega", "palette": { "kind": "Sequential", "name": "viridis", "reverse": false } }
  },
  "layout": {
    "title": "Vega Surface",
    "facets": { "by": "greek", "layout": "grid", "columns": 2 }
  },
  "backend_overrides": {
    "webgl": { "lod": true, "max_points": 50000 }
  }
}
```

---

## 9. Validation & Quality Gates

### 9.1 Palette Validation (CI)
```bash
# Run on every palette change
node scripts/validate_palette.js "palettes/categorical/tableau10.json" --mode light
node scripts/validate_palette.js "palettes/categorical/tableau10.json" --mode dark
```
Checks: CVD ΔE ≥ 8, normal-vision floor ≥ 15, contrast ≥ 4.5:1, lightness bands

### 9.2 Config Round-Trip Test
```rust
#[test]
fn config_roundtrip() {
    let config = ChartConfig::from_toml(include_str!("histogram.toml")).unwrap();
    let json = serde_json::to_string(&config).unwrap();
    let reparsed: ChartConfig = serde_json::from_str(&json).unwrap();
    assert_eq!(config, reparsed);
}
```

### 9.3 Visual Regression (CI)
- Render each chart type with reference data
- Compare PNG hash to golden master (per backend)
- Tolerance: 0.1% pixel difference

### 9.4 Performance Benchmarks
```rust
#[bench]
fn bench_histogram_1m_points(b: &mut Bencher) {
    let data = generate_normal(1_000_000);
    b.iter(|| chart.render(&data, &config, &theme, &svg_backend));
}
// Target: <500ms for 1M points (SVG)
```

---

## 10. Error Handling

```rust
#[derive(Debug, thiserror::Error)]
pub enum VizError {
    #[error("Config validation failed: {0}")]
    Config(#[from] ConfigError),
    
    #[error("Data adapter error: {0}")]
    Adapter(#[from] AdapterError),
    
    #[error("Backend '{backend}' unavailable: {reason}")]
    BackendUnavailable { backend: String, reason: String },
    
    #[error("Render failed: {0}")]
    Render(#[from] RenderError),
    
    #[error("Theme validation failed: {0}")]
    Theme(#[from] ThemeError),
    
    #[error("WASM initialization failed: {0}")]
    WasmInit(#[from] WasmError),
}

// All errors implement: serde::Serialize for JSON error responses
```

---

## 11. Observability (Library-Instrumented)

```rust
// Structured logging (tracing)
tracing::info!(
    chart_type = %config.chart_type,
    backend = %backend.name(),
    data_points = data.row_count(),
    duration_ms = elapsed.as_millis(),
    fallback_used = fallback.is_some(),
    "chart_rendered"
);

// Metrics (prometheus)
static RENDER_LATENCY: Histogram = Histogram::new("quanteon_viz_render_duration_seconds");
static FALLBACK_COUNT: Counter = Counter::new("quanteon_viz_fallback_total");
static MEMORY_PEAK: Gauge = Gauge::new("quanteon_viz_memory_peak_bytes");
```

---

## 12. Project Structure

```
quanteon-viz/
├── Cargo.toml
├── crates/
│   ├── quanteon-viz-core/       # Chart trait, Config, Theme, ChartData, errors
│   ├── quanteon-viz-adapters/   # DataAdapter impls for engine types
│   ├── quanteon-viz-backends/   # Backend trait + implementations
│   │   ├── plotly/
│   │   ├── svg/
│   │   ├── canvas/
│   │   └── webgl/
│   ├── quanteon-viz-charts/     # Chart implementations (histogram, payoff, etc.)
│   ├── quanteon-viz-wasm/       # wasm-bindgen exports
│   ├── quanteon-viz-python/     # pyo3 bindings
│   └── quanteon-viz-cli/        # CLI binary
├── palettes/                    # JSON palette definitions
│   ├── categorical/
│   ├── sequential/
│   ├── diverging/
│   └── status/
├── scripts/
│   └── validate_palette.js      # CVD/contrast validator
├── tests/
│   ├── visual_regression/       # Golden master images
│   ├── config_roundtrip/
│   └── performance/
├── examples/
│   ├── jupyter/
│   ├── wasm/
│   └── cli/
└── docs/
    ├── chart_catalog.md
    ├── config_reference.md
    └── migration_guide.md
```

---

## 13. Implementation Priority

| Phase | Deliverable |
|-------|-------------|
| **1** | Core: `Chart` trait, `Config`, `Theme`, `ChartData`, `AdapterRegistry`, `Backend` trait |
| **2** | SVG Backend + Histogram, Density, Box, Violin, Q-Q, ECDF charts |
| **3** | Plotly Backend + Payoff, Greeks Surface, Vol Smile, Correlation Heatmap |
| **4** | Data Adapters for Distribution, SimulationResult, Portfolio, BacktestResult |
| **5** | Theme system with validated default palettes |
| **6** | WASM package + Python bindings + CLI |
| **7** | Canvas Backend (streaming) + WebGL Backend (large data) |
| **8** | Visual regression tests, performance benchmarks, docs |

---

## 14. Anti-Patterns to Avoid (from dataviz skill)

- ❌ Dual-axis charts → use small multiples or indexed base
- ❌ Rainbow/jet colormaps → use viridis/cividis (sequential) or rdbu (diverging)
- ❌ Cycling categorical hues → fixed order, fold to "Other" at 9+
- ❌ Color-only encoding → always pair with shape/size/texture
- ❌ Missing legend for ≥2 series → always present
- ❌ Status colors for series → reserved for good/warning/serious/critical
- ❌ Automatic dark mode flip → explicit dark palettes validated against dark surface
- ❌ No hover on interactive → ship crosshair+tooltip by default
- ❌ Numbers on every point → selective direct labels only
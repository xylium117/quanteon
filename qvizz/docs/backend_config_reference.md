# QVizz Backend & Configuration Reference

Complete reference for all render backends, the `ChartConfig` schema, fallback policies, and advanced configuration.

---

## Render Backends

QVizz supports **5 render backends** with different capabilities. Choose based on output format, interactivity needs, and 3D requirements.

### Backend Comparison

| Backend         | Feature Flag    | Output Type                          | Interactive   | Streaming | 3D Surface         | Bundle Size |
| --------------- | --------------- | ------------------------------------ | ------------- | --------- | ------------------ | ----------- |
| **SVG**         | `svg` (default) | `ChartOutput::Svg(String)`           | No            | No        | 2D projection only | ~180 KB     |
| **Plotly JSON** | `plotly`        | `ChartOutput::PlotlyJson(Value)`     | Via Plotly.js | No        | No                 | ~220 KB     |
| **Plotly HTML** | `plotly`        | `ChartOutput::PlotlyHtml(String)`    | **Yes**       | No        | **Yes**            | ~220 KB     |
| **Canvas 2D**   | `canvas`        | `ChartOutput::CanvasCommands(Value)` | **Yes**       | **Yes**   | No                 | ~210 KB     |
| **WebGL2**      | `webgl`         | `ChartOutput::WebGlBuffer(Value)`    | **Yes**       | **Yes**   | **Yes**            | ~280 KB     |

### Backend Selection

```rust
use qvizz::{BackendKind, BackendSelection, FallbackPolicy};

// Explicit backend
let backend = BackendKind::PlotlyHtml;

// With fallback chain
let selection = BackendSelection::with_fallback(
    BackendKind::WebGl,
    vec![BackendKind::Canvas, BackendKind::PlotlyHtml, BackendKind::Svg],
    FallbackPolicy::FallbackChain
);
```

### Capabilities Detail

#### SVG (`svg` - default feature)

- **Output**: Raw SVG string (`String`)
- **Best for**: Static reports, documentation, email, PDF generation, print
- **Pros**: Smallest output, no JS dependencies, scalable, fast render
- **Cons**: No interactivity, no true 3D (surfaces projected to 2D heatmap)
- **Use when**: Generating charts for docs, reports, or non-interactive contexts

#### Plotly JSON (`plotly` feature)

- **Output**: Plotly.js JSON specification (`serde_json::Value`)
- **Best for**: Embedding in existing Plotly.js React/Vue/Angular apps
- **Pros**: Full Plotly.js interactivity (zoom, hover, selection), small payload
- **Cons**: Requires Plotly.js loaded separately, no true 3D
- **Use when**: Building web dashboards with Plotly.js already present

#### Plotly HTML (`plotly` feature)

- **Output**: Complete standalone HTML file (`String`) with embedded Plotly.js
- **Best for**: Interactive reports, sharing via email/file, Jupyter notebooks
- **Pros**: Zero dependencies, full interactivity, true 3D surfaces, self-contained
- **Cons**: Larger output (~200KB base + data)
- **Use when**: Need standalone interactive charts without web framework

#### Canvas 2D (`canvas` feature)

- **Output**: Canvas 2D drawing commands (`serde_json::Value`)
- **Best for**: Custom canvas rendering, animation loops, game engines
- **Pros**: Streaming render, low-level control, 60fps animation capable
- **Cons**: Requires custom renderer, no 3D, manual implementation
- **Use when**: Building custom visualizers or animated charts

#### WebGL2 (`webgl` feature)

- **Output**: WebGL2 buffer data (`serde_json::Value`)
- **Best for**: High-performance 3D, large datasets (100k+ points), GPU acceleration
- **Pros**: Hardware accelerated, true 3D surfaces, massive point counts
- **Cons**: Requires WebGL2 context, complex setup, browser-only
- **Use when**: 3D volatility surfaces, large scatter plots, real-time streaming

---

## Fallback Policy

Control behavior when preferred backend is unavailable.

```rust
use qvizz::{FallbackPolicy, BackendSelection, BackendSelectionReason};

pub enum FallbackPolicy {
    /// Fail immediately if backend unavailable (default)
    Strict,
    /// Try fallbacks in order, populate `fallback_reason`
    FallbackChain(Vec<BackendKind>),
    /// Auto-select best available based on capabilities
    AutoSelect,
}

// Usage
let selection = BackendSelection::new(BackendKind::WebGl)
    .with_fallback(vec![BackendKind::Canvas, BackendKind::PlotlyHtml, BackendKind::Svg])
    .with_policy(FallbackPolicy::FallbackChain);

// Check result
match renderer.render(&config, &data, selection) {
    Ok(output) => {
        if let Some(reason) = output.fallback_reason {
            log::info!("Fell back due to: {}", reason);
        }
    }
    Err(e) => log::error!("All backends failed: {}", e),
}
```

**Fallback Reasons**:

- `BackendNotCompiled` — Feature not enabled at compile time
- `BackendUnavailable` — Runtime unavailable (e.g., no WebGL context)
- `CapabilityMismatch` — Backend doesn't support required feature (3D, streaming)

---

## ChartConfig Schema (Complete)

`ChartConfig` is the single source of truth — **declarative, backend-agnostic, strictly validated** (`#[serde(deny_unknown_fields)]`).

### TOML Example (Complete)

```toml
version = "1.0"
chart_type = "histogram"
theme = "dark"
palette = "viridis"

[layout]
width = 960
height = 540
title = "Portfolio Returns Distribution"
subtitle = "Daily returns, 2023-01-01 to 2024-01-01"
margin_top = 60
margin_right = 40
margin_bottom = 60
margin_left = 80

[x_axis]
title = "Daily Return"
grid = true
scale = "linear"
range = [-0.05, 0.05]
tick_format = ".2%"
tick_count = 10

[y_axis]
title = "Frequency"
grid = true
scale = "linear"
range = [0, 200]
tick_format = ".0f"

[legend]
position = "top_right"
show = true
orientation = "horizontal"
item_width = 120

[options]
bins = 50
normalized = true
missing_values = "drop"
max_points = 50000

# Custom theme (required when theme = "custom")
[theme]
background = "#1a1a2e"
foreground = "#eaeaea"
grid = "#333344"
primary = "#00d4aa"
secondary = "#ff6b6b"
accent = "#feca57"
```

### Schema Reference

#### Root Fields

| Field        | Type   | Required | Default     | Description                               |
| ------------ | ------ | -------- | ----------- | ----------------------------------------- |
| `version`    | string | **Yes**  | —           | Config schema version ("1.0")             |
| `chart_type` | string | **Yes**  | —           | One of 33 chart types                     |
| `theme`      | string | No       | `"dark"`    | `"light"`, `"dark"`, `"auto"`, `"custom"` |
| `palette`    | string | No       | `"default"` | See [Palettes](#palettes)                 |
| `layout`     | object | No       | —           | Layout configuration                      |
| `x_axis`     | object | No       | —           | X-axis configuration                      |
| `y_axis`     | object | No       | —           | Y-axis configuration                      |
| `legend`     | object | No       | —           | Legend configuration                      |
| `options`    | object | No       | `{}`        | Chart-type-specific options               |
| `theme`      | object | No*      | —           | Custom theme (required if theme="custom") |

#### LayoutConfig

```toml
[layout]
width = 960              # Canvas width in pixels
height = 540             # Canvas height in pixels
title = "Chart Title"    # Main title
subtitle = "Subtitle"    # Optional subtitle
margin_top = 60          # Top margin (px)
margin_right = 40        # Right margin (px)
margin_bottom = 60       # Bottom margin (px)
margin_left = 80         # Left margin (px)
```

#### AxisConfig

```toml
[x_axis]
title = "X Axis"         # Axis title
grid = true              # Show grid lines
scale = "linear"         # "linear" | "log" | "time" | "category"
range = [0, 100]         # Explicit [min, max] (optional)
tick_format = ".2f"      # d3-format specifier
tick_count = 10          # Approximate tick count
tick_values = [0, 25, 50, 75, 100]  # Explicit tick values
```

#### LegendConfig

```toml
[legend]
position = "top_right"   # "top_left" | "top_right" | "bottom_left" | "bottom_right" | "inside"
show = true              # Visibility
orientation = "horizontal"  # "horizontal" | "vertical"
item_width = 120         # Max item width (px)
font_size = 12           # Font size (px)
```

#### CustomThemeConfig

```toml
[theme]
background = "#1a1a2e"   # Canvas background
foreground = "#eaeaea"   # Primary text color
grid = "#333344"         # Grid line color
primary = "#00d4aa"      # Primary series color
secondary = "#ff6b6b"    # Secondary series color
accent = "#feca57"       # Accent/highlight color
```

---

## Palettes

### Built-in Palettes

| Name         | Type        | Colors                   | Best For             |
| ------------ | ----------- | ------------------------ | -------------------- |
| `default`    | Categorical | 10 Quanteon brand        | General use          |
| `colorblind` | Categorical | 8 Okabe-Ito              | Accessibility        |
| `viridis`    | Sequential  | 256 perceptually uniform | Heatmaps, density    |
| `plasma`     | Sequential  | 256 high-contrast        | 3D surfaces          |
| `cividis`    | Sequential  | 256 colorblind+print     | Publications         |
| `category10` | Categorical | 10 Tableau-style         | Discrete categories  |
| `tableau10`  | Categorical | 10 Tableau 10            | Dashboards           |
| `rdbu`       | Diverging   | 11 red-blue              | Correlation matrices |
| `rdylgn`     | Diverging   | 11 red-yellow-green      | P&L, returns         |
| `spectral`   | Diverging   | 11 spectral              | Statistical tests    |

### Custom Palette

```toml
palette = "custom"

[palette]
colors = [
  "#00d4aa", "#ff6b6b", "#feca57", "#48dbfb",
  "#ff9ff3", "#54a0ff", "#5f27cd", "#00d2d3"
]
type = "categorical"  # "categorical" | "sequential" | "diverging"
```

---

## Chart-Type-Specific Options

Each chart type accepts specific options under `[options]`. See [Chart Catalog](chart_catalog.md) for full details.

### Statistical Charts

```toml
# histogram
[options]
bins = 50
normalized = false
range = [-0.05, 0.05]
missing_values = "drop"

# density
[options]
bandwidth = 0.005
kernel = "gaussian"
n_points = 200

# box_plot
[options]
whisker_mult = 1.5
notch = false
show_outliers = true
orientation = "vertical"
group_by = "category"

# violin_plot
[options]
bandwidth = 0.01
scale = "area"
show_box = true
split_violins = false

# qq_plot / pp_plot
[options]
distribution = "normal"
fit_params = true
confidence_band = 0.95
```

### Financial Charts

```toml
# payoff_diagram
[options]
strategy = "bull_call_spread"
spot_range = [80, 120]
show_breakevens = true

# greeks_surface
[options]
greek = "delta"
model = "heston"
strike_range = [80, 120]
expiry_range = [0.1, 2.0]
surface_type = "surface"

# volatility_surface
[options]
model = "heston"
interpolation = "bicubic"
```

### Portfolio Charts

```toml
# correlation_heatmap
[options]
method = "pearson"
cluster = true
annotate = true
min_max = [-1, 1]
dendrogram = true

# efficient_frontier
[options]
show_assets = true
show_cml = true
risk_free_rate = 0.02
```

### Time-Series Charts

```toml
# equity_curve
[options]
benchmark = "SPY"
drawdown_overlay = true
rebase = 100
rolling_window = 63

# ohlcv
[options]
volume = true
ma_periods = [20, 50, 200]
ma_types = ["sma", "ema"]
```

### General-Purpose

```toml
# scatter
[options]
size = 5
opacity = 0.6
color_by = "category"
marginal = "density"
trendline = "lowess"

# heatmap
[options]
colorscale = "viridis"
annotate = false
```

---

## Universal Options

Available for **all chart types**:

```toml
[options]
max_points = 50000        # Auto-downsample if exceeded (default: 50000)
missing_values = "drop"   # "drop" | "zero" | "interpolate" | "error"
sampling = "systematic"   # "systematic" | "random" | "stratified"
seed = 42                 # RNG seed for reproducible sampling
```

---

## Programmatic Construction (Rust)

```rust
use qvizz::{
    ChartConfig, ChartType, Theme, Palette, LayoutConfig, AxisConfig, LegendConfig,
    BackendKind, BackendSelection, FallbackPolicy, ChartRenderer
};
use std::collections::HashMap;

let config = ChartConfig {
    version: "1.0".into(),
    chart_type: ChartType::Histogram,
    theme: Some(Theme::Dark),
    palette: Some(Palette::Viridis),
    layout: Some(LayoutConfig {
        width: 960,
        height: 540,
        title: Some("Returns Distribution".into()),
        subtitle: Some("Daily, 2023-2024".into()),
        ..Default::default()
    }),
    x_axis: Some(AxisConfig {
        title: Some("Daily Return".into()),
        grid: true,
        scale: ScaleType::Linear,
        ..Default::default()
    }),
    y_axis: Some(AxisConfig {
        title: Some("Frequency".into()),
        grid: true,
        ..Default::default()
    }),
    legend: Some(LegendConfig {
        position: LegendPosition::TopRight,
        show: true,
        ..Default::default()
    }),
    options: {
        let mut opts = HashMap::new();
        opts.insert("bins".into(), serde_json::json!(50));
        opts.insert("normalized".into(), serde_json::json!(true));
        opts
    },
    custom_theme: None,
};

// Render
let renderer = ChartRenderer::new();
let output = renderer.render(&config, &data, BackendSelection::default())?;
```

---

## Validation

### CLI Validation

```bash
# Validate config file
qnt viz validate --config chart.toml

# Validate with data
qnt viz validate --config chart.toml --data returns.csv
```

### Programmatic Validation

```rust
use qvizz::ChartConfig;

match ChartConfig::from_toml(&toml_string) {
    Ok(config) => println!("Valid: {:?}", config.chart_type),
    Err(e) => eprintln!("Invalid config: {}", e),
}

// Strict JSON validation
match serde_json::from_str::<ChartConfig>(&json_string) {
    Ok(config) => { /* valid */ }
    Err(e) => { /* invalid - unknown fields rejected */ }
}
```

**Validation Rules**:

- `deny_unknown_fields` — Extra fields cause error
- `version` must be "1.0"
- `chart_type` must be one of 33 known types
- Required fields present based on chart type
- Numeric ranges validated (e.g., `bins > 0`)

---

## Output Types

```rust
pub enum ChartOutput {
    Svg(String),                    // SVG markup
    PlotlyJson(serde_json::Value),  // Plotly.js spec
    PlotlyHtml(String),             // Standalone HTML
    CanvasCommands(serde_json::Value), // Canvas 2D commands
    WebGlBuffer(serde_json::Value), // WebGL2 buffers
}
```

### Fallback Info

```rust
pub struct RenderResult {
    pub output: ChartOutput,
    pub backend_used: BackendKind,
    pub fallback_reason: Option<BackendSelectionReason>,
    pub render_time_ms: u64,
    pub data_points: usize,
}
```

---

## Migration from Legacy Configs

### v0.x → v1.0

| Old Field          | New Location   |
| ------------------ | -------------- |
| `type`             | `chart_type`   |
| `style.theme`      | `theme`        |
| `style.palette`    | `palette`      |
| `dimensions.width` | `layout.width` |
| `axes.x.title`     | `x_axis.title` |
| `params`           | `options`      |

### Automated Migration

```bash
qnt viz migrate --input old_config.json --output new_config.toml
```

---

## See Also

- [Chart Catalog](chart_catalog.md) — All 33 chart types with complete option reference
- [WASM Guide](wasm_guide.md) — JavaScript/TypeScript usage
- [Python Guide](python_guide.md) — Python bindings usage
- [CLI Guide](cli_guide.md) — Command-line interface

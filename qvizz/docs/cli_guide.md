# QVizz CLI Guide

The Quanteon visualization ecosystem provides two CLI interfaces for chart generation:

- **`qnt viz`** — Integrated into the [qnt](https://github.com/xylium117/quanteon/tree/main/qnt) CLI (recommended for Quanteon users)
- **`qvizz-cli`** — Standalone binary from `cargo install qvizz-cli` (minimal dependency)

Both expose identical subcommands and share the same configuration format.

---

## Installation

### Via qnt (Recommended)

```bash
# Install qnt with visualization features
cargo install --git https://github.com/xylium117/quanteon --locked --features "core-integration" qnt

# Or use pre-built binary
cargo binstall qnt
```

### Standalone qvizz-cli

```bash
# From source (all backends)
cargo install --git https://github.com/xylium117/quanteon --locked qvizz-cli

# Pre-built (when available)
cargo binstall qvizz-cli
```

---

## Quick Start

### Single Chart Rendering

```bash
# From data file with inline config
qnt viz render \
  --type histogram \
  --data returns.csv \
  --output returns.svg \
  --backend svg \
  --theme dark

# From TOML config file
qnt viz render \
  --config chart_config.toml \
  --data series.parquet \
  --output chart.html \
  --backend plotly
```

### Batch Rendering

```bash
# Render all configs in directory against all data files
qnt viz batch \
  --config-dir charts/ \
  --data-dir data/ \
  --backend svg \
  --output-dir report/ \
  --parallel 4
```

### Utility Commands

```bash
# List available chart types
qnt viz types

# List available backends
qnt viz backends

# List available palettes
qnt viz palettes

# Validate config without rendering
qnt viz validate --config chart.toml
```

---

## Configuration Format

Charts are configured via TOML files with the `ChartConfig` schema:

```toml
# chart_config.toml
version = "1.0"
chart_type = "histogram"
theme = "dark"
palette = "viridis"

[layout]
width = 960
height = 540
title = "Portfolio Returns Distribution"
subtitle = "Daily returns, 2023-01-01 to 2024-01-01"

[x_axis]
title = "Daily Return"
grid = true
scale = "linear"

[y_axis]
title = "Frequency"
grid = true

[legend]
position = "top_right"
show = true

[options]
bins = 50
normalized = true
missing_values = "drop"
max_points = 50000
```

### Configuration Reference

| Field               | Type   | Required | Description                                                                                   |
| ------------------- | ------ | -------- | --------------------------------------------------------------------------------------------- |
| `version`           | string | Yes      | Config schema version ("1.0")                                                                 |
| `chart_type`        | string | Yes      | One of 33 chart types (see [Chart Catalog](chart_catalog.md))                                 |
| `theme`             | string | No       | `light`, `dark`, `auto`, or custom theme name                                                 |
| `palette`           | string | No       | `default`, `colorblind`, `viridis`, `plasma`, `cividis`, `category10`, `tableau10`, or custom |
| `layout`            | object | No       | Width, height, title, subtitle, margins                                                       |
| `x_axis` / `y_axis` | object | No       | Title, grid, scale (linear/log), range, tick format                                           |
| `legend`            | object | No       | Position, visibility, orientation                                                             |
| `options`           | object | No       | Chart-type-specific options (see per-chart docs)                                              |

---

## Data Input Formats

### CSV

```csv
# Single series (histogram, density, ecdf, etc.)
value
0.01
-0.02
0.015
...

# X-Y pairs (scatter, line, area)
x,y
1,2.5
2,3.1
3,2.8
...

# Multi-series (grouped_bar, stacked_bar, correlation_heatmap)
series,value
A,10
A,12
B,8
...
```

### Parquet

```bash
# Single column for univariate charts
qnt viz render --config hist.toml --data returns.parquet --column returns

# Multi-column for correlation heatmap
qnt viz render --config corr.toml --data factor_returns.parquet
```

### JSON

```json
{
  "values": [0.01, -0.02, 0.015, 0.008],
  "meta": { "symbol": "AAPL", "frequency": "1d" }
}
```

---

## Output Formats

| Backend     | Flag          | Output          | Interactive   | Use Case                    |
| ----------- | ------------- | --------------- | ------------- | --------------------------- |
| SVG         | `svg`         | `.svg` (string) | No            | Static docs, reports, print |
| Plotly JSON | `plotly`      | `.json`         | Via Plotly.js | Web embedding               |
| Plotly HTML | `plotly_html` | `.html`         | Yes           | Standalone interactive      |
| Canvas 2D   | `canvas`      | Commands JSON   | Yes           | WASM browser apps           |
| WebGL2      | `webgl`       | Buffer JSON     | Yes           | High-performance WASM       |

---

## Themes & Palettes

### Built-in Themes

```toml
theme = "light"   # Clean white background
theme = "dark"    # Dark mode (default)
theme = "auto"    # Follows system preference
theme = "custom"  # Requires [theme] section in config
```

### Built-in Palettes

```toml
palette = "default"        # Quanteon default
palette = "colorblind"     # Colorblind-safe (Okabe-Ito)
palette = "viridis"        # Perceptually uniform sequential
palette = "plasma"         # High-contrast sequential
palette = "cividis"        # Colorblind + print-friendly
palette = "category10"     # 10 categorical colors
palette = "tableau10"      # Tableau 10 categorical
```

### Custom Theme

```toml
theme = "custom"

[theme]
background = "#1a1a2e"
foreground = "#eaeaea"
grid = "#333344"
primary = "#00d4aa"
secondary = "#ff6b6b"
accent = "#feca57"
```

---

## Examples

### Portfolio Equity Curve

```toml
# equity_curve.toml
version = "1.0"
chart_type = "equity_curve"
theme = "dark"
palette = "viridis"

[layout]
width = 1000
height = 600
title = "Strategy Equity Curve"

[x_axis]
title = "Date"
scale = "time"

[y_axis]
title = "Equity ($)"

[options]
benchmark = "SPY"
drawdown_overlay = true
```

```bash
qnt viz render --config equity_curve.toml --data equity.parquet --output equity.svg
```

### Correlation Heatmap

```toml
# correlation.toml
version = "1.0"
chart_type = "correlation_heatmap"
theme = "light"
palette = "rdbu"

[layout]
width = 800
height = 800
title = "Asset Correlation Matrix"

[options]
method = "pearson"
cluster = true
annotate = true
```

```bash
qnt viz render --config correlation.toml --data returns.parquet --output corr.html --backend plotly
```

### Greeks Surface

```toml
# greeks.toml
version = "1.0"
chart_type = "greeks_surface"
theme = "dark"
palette = "plasma"

[layout]
width = 900
height = 700
title = "Heston Greeks Surface"

[options]
greek = "delta"  # delta, gamma, vega, theta, rho
model = "heston"
```

```bash
qnt viz render --config greeks.toml --data heston_params.json --output greeks.html --backend plotly
```

---

## Exit Codes

| Code | Meaning                 |
| ---- | ----------------------- |
| 0    | Success                 |
| 1    | Invalid arguments       |
| 2    | Config validation error |
| 3    | Data parsing error      |
| 4    | Rendering error         |
| 5    | Backend unavailable     |
| 6    | Output write error      |

---

## Integration with qnt

The `qnt viz` command is part of the unified Quanteon CLI. It integrates with:

- **Experiments**: `qnt experiment export exp_001 --format html --output report.html`
- **Reports**: `qnt report generate --template tearsheet --data results/ --output tearsheet.html`
- **Batch**: `qnt batch submit --command "qnt viz render --config {config} --data {data}"`

See the [qnt documentation](https://github.com/xylium117/quanteon/tree/main/qnt) for full integration details.

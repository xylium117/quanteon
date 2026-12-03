# qvizz

[![Crates.io](https://img.shields.io/crates/v/qvizz.svg)](https://crates.io/crates/qvizz)
[![Documentation](https://docs.rs/qvizz/badge.svg)](https://docs.rs/qvizz)
[![License](https://img.shields.io/crates/l/qvizz.svg)](https://opensource.org/licenses/MIT)
[![Rust Version](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)
[![Edition](https://img.shields.io/badge/edition-2024-blue.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![Dependencies](https://deps.rs/repo/github/xylium117/quanteon/status.svg)](https://deps.rs/repo/github/xylium117/quanteon)

> **qvizz** — Modular quantitative visualization ecosystem: canonical types (`ChartConfig`, `ChartData`, `Theme`, `Palette`, `RenderSpec`, unified traits, registries), 33 chart types across 8 categories (Distributions: Histogram/Density/ECDF/QQ/Ridge; Scatter: Scatter/Hexbin/Marginal/Pairs; Time Series: Line/Area/Step/Candlestick/OHLC; Categorical: Bar/Grouped/Stacked/Diverging; Statistical: Box/Violin/Boxen/Letter Value; Correlation: Heatmap/Correlogram/Network; 3D: Surface/Contour/Wireframe; Financial: Equity Curve/Drawdown/Greeks Surface/Payoff; Specialized: Sankey/Chord/Treemap/Sunburst/Parallel Coordinates), 4 render backends (SVG, Plotly JSON/HTML, Canvas 2D, WebGL2), 4 frontends (Rust library, CLI `qvizz-cli`, Python `qvizz-python` via PyO3, WASM `qvizz-wasm` via wasm-bindgen), theme system (Light/Dark/Auto/Custom, 8 palettes including ColorblindSafe/Viridis/Plasma/Cividis/Category10/Tableau10), Quanteon adapters for quantcore/qdata/qallocation/qexec.

---

## Overview

**qvizz** is the visualization crate of the [Quanteon](https://github.com/xylium117/quanteon) quantitative finance ecosystem. It provides a production-grade, modular visualization engine with:

- **Canonical Types** — `ChartConfig`, `ChartData`, `Theme`, `Palette`, `RenderSpec`, unified traits
- **33 Chart Types** — Histogram, density, scatter, line, bar, box, violin, heatmap, correlation, surface, and more
- **4 Render Backends** — SVG, Plotly JSON/HTML, Canvas 2D, WebGL2
- **Multiple Frontends** — Rust library, CLI (`qvizz-cli`), Python (`qvizz-python`), WebAssembly (`qvizz-wasm`)
- **Theme System** — Light/dark themes, custom palettes, accessibility-aware color schemes
- **Quanteon Adapters** — Native adapters for `quantcore`, `qdata`, `qallocation`, `qexec` data structures

---

## Crates

| Crate                                     | Role                                                                                                      |
| ----------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| [`qvizz`](crates/qvizz)                   | Public facade (`Chart::new(config)?.render(&data, BackendKind::Svg)?`)                                    |
| [`qvizz-core`](crates/qvizz-core)         | Canonical types, `ChartConfig`, `ChartData`, `Theme`, `Palette`, `RenderSpec`, traits, registries, errors |
| [`qvizz-adapters`](crates/qvizz-adapters) | Adapters for `quantcore`, `qdata`, `qallocation`, and `qexec`                                             |
| [`qvizz-charts`](crates/qvizz-charts)     | 33 chart types & `RenderSpec` builders                                                                    |
| [`qvizz-backends`](crates/qvizz-backends) | SVG, Plotly JSON/HTML, Canvas 2D, and WebGL2 renderers                                                    |
| [`qvizz-cli`](crates/qvizz-cli)           | Optional standalone CLI frontend                                                                          |
| [`qvizz-python`](crates/qvizz-python)     | PyO3 / maturin Python package (`qvizz`)                                                                   |
| [`qvizz-wasm`](crates/qvizz-wasm)         | `wasm-bindgen` browser bindings                                                                           |

---

## Features

| Feature  | Description              | Default |
| -------- | ------------------------ | :-----: |
| `svg`    | SVG backend              |   ✅    |
| `plotly` | Plotly JSON/HTML backend |         |
| `canvas` | Canvas 2D backend (WASM) |         |
| `webgl`  | WebGL2 backend (WASM)    |         |
| `python` | Python bindings via PyO3 |         |
| `wasm`   | WebAssembly bindings     |         |
| `cli`    | CLI binary (`qvizz-cli`) |         |

---

## Installation

### Rust

Add to your `Cargo.toml`:

```toml
[dependencies]
qvizz = { version = "0.1", features = ["svg"] }
# Or with all backends
qvizz = { version = "0.1", features = ["svg", "plotly"] }
```

### Python

```bash
pip install qvizz
```

### WebAssembly (npm)

```bash
npm install @quanteon/qvizz-wasm
```

### CLI

```bash
cargo install --git https://github.com/xylium117/quanteon --locked qvizz-cli
```

**Minimum Supported Rust Version (MSRV):** 1.75+

---

## Quick Start

### Rust (SVG Output)

```rust
use qvizz::{BackendKind, Chart, ChartConfig, ChartData, ChartType};

let mut config = ChartConfig::new(ChartType::Histogram);
config.layout.title = Some("Portfolio Returns".into());
config.layout.width = 800;
config.layout.height = 600;

let data = ChartData::from_values(vec![-0.02, -0.01, 0.0, 0.01, 0.02]);
let chart = Chart::new(config)?;
let output = chart.render(&data, BackendKind::Svg)?;

std::fs::write("histogram.svg", output)?;
```

### Rust (Plotly Interactive HTML)

```rust
use qvizz::{BackendKind, Chart, ChartConfig, ChartData, ChartType};

let mut config = ChartConfig::new(ChartType::Scatter);
config.layout.title = Some("Efficient Frontier".into());

let data = ChartData::from_xy(
    vec![0.1, 0.15, 0.2, 0.25],  // risk
    vec![0.05, 0.08, 0.12, 0.15] // return
);
let chart = Chart::new(config)?;
let html = chart.render(&data, BackendKind::PlotlyHtml)?;

std::fs::write("frontier.html", html)?;
```

### Python

```python
import qvizz
import numpy as np

# Generate data
returns = np.random.normal(0.0, 0.02, 1000)

# Create chart
config = qvizz.ChartConfig(qvizz.ChartType.Histogram)
config.layout.title = "Portfolio Returns"
config.layout.width = 800
config.layout.height = 600

chart = qvizz.Chart(config)
svg_output = chart.render(returns, qvizz.BackendKind.SVG)

with open("histogram.svg", "w") as f:
    f.write(svg_output)
```

### WebAssembly (Browser)

```javascript
import {
  Chart,
  ChartConfig,
  ChartType,
  BackendKind,
} from "@quanteon/qvizz-wasm";

const config = new ChartConfig(ChartType.Histogram);
config.layout.title = "Portfolio Returns";
config.layout.width = 800;
config.layout.height = 600;

const data = ChartData.fromValues([-0.02, -0.01, 0.0, 0.01, 0.02]);
const chart = new Chart(config);
const svg = chart.render(data, BackendKind.SVG);

document.getElementById("chart").innerHTML = svg;
```

### CLI

```bash
# Render chart from data file
qvizz-cli render --type histogram --data returns.csv --output histogram.svg

# Render with config file
qvizz-cli render --config chart_config.toml --data data.parquet --output chart.html

# List available chart types
qvizz-cli list-types

# List available backends
qvizz-cli list-backends
```

---

## Chart Types

| Category          | Types                                                  |
| ----------------- | ------------------------------------------------------ |
| **Distributions** | Histogram, Density, ECDF, QQ Plot, Ridge               |
| **Scatter**       | Scatter, Hexbin, Marginal, Pairs                       |
| **Time Series**   | Line, Area, Step, Candlestick, OHLC                    |
| **Categorical**   | Bar, Grouped Bar, Stacked Bar, Diverging Bar           |
| **Statistical**   | Box, Violin, Boxen, Letter Value                       |
| **Correlation**   | Heatmap, Correlogram, Network                          |
| **3D/Surface**    | Surface, Contour, Wireframe                            |
| **Financial**     | Equity Curve, Drawdown, Greeks Surface, Payoff Diagram |
| **Specialized**   | Sankey, Chord, Treemap, Sunburst, Parallel Coordinates |

### Chart Configuration

```rust
use qvizz::{ChartConfig, ChartType, Theme, Palette, AxisConfig, LegendConfig};

let mut config = ChartConfig::new(ChartType::Scatter);
config.layout.title = Some("Risk-Return".into());
config.layout.width = 1000;
config.layout.height = 700;
config.layout.theme = Theme::Dark;
config.layout.palette = Palette::ColorblindSafe;

config.x_axis = AxisConfig {
    title: Some("Annualized Volatility".into()),
    scale: AxisScale::Linear,
    grid: true,
    ..Default::default()
};
config.y_axis = AxisConfig {
    title: Some("Annualized Return".into()),
    scale: AxisScale::Linear,
    grid: true,
    ..Default::default()
};
config.legend = LegendConfig {
    position: LegendPosition::TopRight,
    show: true,
};
```

---

## Themes & Palettes

### Built-in Themes

```rust
use qvizz::{Theme, Palette};

config.layout.theme = Theme::Light;      // Clean light theme
config.layout.theme = Theme::Dark;       // Dark mode
config.layout.theme = Theme::Auto;       // System preference
config.layout.theme = Theme::Custom(custom_theme);
```

### Built-in Palettes

```rust
use qvizz::Palette;

config.layout.palette = Palette::Default;           // Quanteon default
config.layout.palette = Palette::ColorblindSafe;    // Colorblind accessible
config.layout.palette = Palette::Viridis;           // Perceptually uniform
config.layout.palette = Palette::Plasma;            // High contrast
config.layout.palette = Palette::Cividis;           // Colorblind + print
config.layout.palette = Palette::Category10;        // Categorical (10 colors)
config.layout.palette = Palette::Tableau10;         // Tableau categorical
config.layout.palette = Palette::Custom(vec![...]); // Custom palette
```

### Custom Theme

```rust
use qvizz::{Theme, Color};

let custom = Theme::builder()
    .background(Color::hex("#1a1a2e"))
    .foreground(Color::hex("#eaeaea"))
    .grid(Color::hex("#333344"))
    .primary(Color::hex("#00d4aa"))
    .secondary(Color::hex("#ff6b6b"))
    .accent(Color::hex("#feca57"))
    .build();

config.layout.theme = Theme::Custom(custom);
```

---

## Quanteon Adapters

qvizz provides native adapters for seamless integration with other Quanteon crates:

### quantcore Adapter

```rust
use qvizz::adapters::quantcore::{DistributionAdapter, MCMCAdapter};

let dist = Normal::new(0.0, 1.0).unwrap();
let chart = DistributionAdapter::pdf(&dist, -4.0..4.0, 200)
    .title("Standard Normal PDF")
    .render(BackendKind::Svg)?;

// MCMC trace plots
let chain = MCMCAdapter::from_chains(&chains);
chain.trace_plot().render(BackendKind::PlotlyHtml)?;
chain.posterior_density().render(BackendKind::Svg)?;
chain.autocorr_plot(50).render(BackendKind::Svg)?;
```

### qdata Adapter

```rust
use qvizz::adapters::qdata::{BarsAdapter, OrderBookAdapter};

let bars = provider.get_bars("AAPL", Timeframe::Day1, &range, None).await?;
BarsAdapter::candlestick(&bars).title("AAPL Daily").render(BackendKind::PlotlyHtml)?;
BarsAdapter::volume_profile(&bars).render(BackendKind::Svg)?;
BarsAdapter::returns_distribution(&bars).render(BackendKind::Svg)?;

// Order book depth
let ob = provider.get_order_book("BTCUSDT").await?;
OrderBookAdapter::depth(&ob).render(BackendKind::Canvas)?;
```

### qallocation Adapter

```rust
use qvizz::adapters::qallocation::{EfficientFrontierAdapter, WeightsAdapter};

let frontier = EfficientFrontierAdapter::new(&frontier);
frontier.plot().title("Efficient Frontier").render(BackendKind::PlotlyHtml)?;
frontier.transition_map().render(BackendKind::Svg)?;

WeightsAdapter::pie(&weights).render(BackendKind::Svg)?;
WeightsAdapter::bar(&weights, &labels).render(BackendKind::PlotlyHtml)?;
WeightsAdapter::treemap(&weights, &sectors).render(BackendKind::Svg)?;
```

### qexec Adapter

```rust
use qvizz::adapters::qexec::{EquityCurveAdapter, DrawdownAdapter, TradeAdapter};

let result = engine.run(&mut strategy)?;
EquityCurveAdapter::plot(&result).render(BackendKind::PlotlyHtml)?;
DrawdownAdapter::underwater(&result).render(BackendKind::Svg)?;
DrawdownAdapter::periods(&result).render(BackendKind::Svg)?;

TradeAdapter::scatter(&result).render(BackendKind::Svg)?;
TradeAdapter::pnl_distribution(&result).render(BackendKind::Svg)?;
TradeAdapter::monthly_heatmap(&result).render(BackendKind::PlotlyHtml)?;
```

---

## Documentation

- **Architecture & Audit**: [docs/architecture.md](docs/architecture.md)
- **Naming Migration Guide**: [docs/migration_guide.md](docs/migration_guide.md)
- **Chart Catalog**: [docs/chart_catalog.md](docs/chart_catalog.md)
- **Configuration Reference**: [docs/config_reference.md](docs/config_reference.md)
- **Backend Reference**: [docs/backend_reference.md](docs/backend_reference.md)
- **CLI Guide**: [docs/cli_guide.md](docs/cli_guide.md)
- **Python Guide**: [docs/python_guide.md](docs/python_guide.md)
- **WASM Guide**: [docs/wasm_guide.md](docs/wasm_guide.md)

---

## Module Structure

```
qvizz/
├── crates/
│   ├── qvizz/              # Public facade
│   ├── qvizz-core/         # Canonical types, traits, registries
│   ├── qvizz-adapters/     # Quanteon crate adapters
│   ├── qvizz-charts/       # 33 chart types & RenderSpec builders
│   ├── qvizz-backends/     # SVG, Plotly, Canvas, WebGL2
│   ├── qvizz-cli/          # CLI frontend
│   ├── qvizz-python/       # PyO3 Python package
│   └── qvizz-wasm/         # wasm-bindgen browser bindings
│
├── docs/                   # Documentation
│   ├── architecture.md
│   ├── migration_guide.md
│   ├── chart_catalog.md
│   ├── config_reference.md
│   ├── backend_reference.md
│   ├── cli_guide.md
│   ├── python_guide.md
│   └── wasm_guide.md
│
└── examples/               # Usage examples
    ├── rust/
    ├── python/
    └── wasm/
```

---

## Feature Flags

```toml
# Minimal (SVG only)
qvizz = { version = "0.1", default-features = false, features = ["svg"] }

# Default (SVG)
qvizz = "0.1"

# With Plotly
qvizz = { version = "0.1", features = ["svg", "plotly"] }

# Full native backends
qvizz = { version = "0.1", features = ["svg", "plotly", "canvas", "webgl"] }

# With Python bindings
qvizz = { version = "0.1", features = ["python"] }

# With WASM bindings
qvizz = { version = "0.1", features = ["wasm"] }

# Full features
qvizz = { version = "0.1", features = ["svg", "plotly", "canvas", "webgl", "python", "wasm", "cli"] }
```

---

## Testing

```bash
# Run all tests (Rust)
cargo test --workspace -p qvizz -p qvizz-core -p qvizz-adapters -p qvizz-charts -p qvizz-backends

# Run with specific features
cargo test --features "svg plotly"

# Run Python tests
cd crates/qvizz-python && maturin develop && pytest

# Run WASM tests
cd crates/qvizz-wasm && wasm-pack test --headless --firefox
```

---

## Documentation Links

- **API Documentation**: [docs.rs/qvizz](https://docs.rs/qvizz)
- **Crates.io**: [crates.io/crates/qvizz](https://crates.io/crates/qvizz)
- **Repository**: [github.com/xylium117/quanteon](https://github.com/xylium117/quanteon)

---

## Integration with Quanteon Ecosystem

| Crate           | Purpose                                                                 |
| --------------- | ----------------------------------------------------------------------- |
| **quantcore**   | RNG, distributions, stats (data source)                                 |
| **qdata**       | Market data, bars, ticks, order books (data source)                     |
| **qallocation** | Portfolio weights, efficient frontier, risk decomposition (data source) |
| **qexec**       | Equity curves, drawdowns, trade analysis (data source)                  |
| **qalibrate**   | MCMC chains, posteriors, PPC (data source)                              |
| **qvizz**       | Visualization engine (this crate)                                       |
| **qnt**         | CLI for chart generation, report rendering                              |

---

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Make your changes
4. Run tests: `cargo test --workspace --features "svg plotly"`
5. Run lints: `cargo clippy --workspace --features "svg plotly" -- -D warnings`
6. Format: `cargo fmt --check`
7. Submit a PR

---

## License

Licensed under the **MIT License** — see [LICENSE](LICENSE) for details.

---

## Citation

If you use qvizz in academic work, please cite:

```bibtex
@software{qvizz,
  title = {qvizz: Quantitative Visualization Ecosystem for Quanteon},
  author = {Ayushman Sarkar},
  year = {2026},
  url = {https://github.com/xylium117/quanteon},
  version = {0.1.0}
}
```

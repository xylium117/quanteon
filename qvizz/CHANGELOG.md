# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added

- **Canonical Types** (`qvizz-core`): `ChartConfig`, `ChartData`, `Theme`, `Palette`, `RenderSpec`, unified traits, registries, errors
- **33 Chart Types** (`qvizz-charts`): Histogram, Density, ECDF, QQ Plot, Ridge, Scatter, Hexbin, Marginal, Pairs, Line, Area, Step, Candlestick, OHLC, Bar, Grouped Bar, Stacked Bar, Diverging Bar, Box, Violin, Boxen, Letter Value, Heatmap, Correlogram, Network, Surface, Contour, Wireframe, Equity Curve, Drawdown, Greeks Surface, Payoff Diagram, Sankey, Chord, Treemap, Sunburst, Parallel Coordinates
- **4 Render Backends** (`qvizz-backends`): SVG, Plotly JSON/HTML, Canvas 2D, WebGL2
- **Multiple Frontends**:
  - Rust library facade (`qvizz`)
  - CLI (`qvizz-cli`) — standalone binary
  - Python (`qvizz-python`) — PyO3 / maturin package
  - WebAssembly (`qvizz-wasm`) — wasm-bindgen browser bindings
- **Theme System**: Light/dark themes, custom palettes, accessibility-aware color schemes (ColorblindSafe, Viridis, Plasma, Cividis, Category10, Tableau10)
- **Quanteon Adapters** (`qvizz-adapters`): Native adapters for `quantcore`, `qdata`, `qallocation`, `qexec` data structures

### Architecture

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
```

### Dependencies

- `qvizz-core`: `serde`, `thiserror`, `schemars`, `smol_str`, `tinyvec`
- `qvizz-charts`: `qvizz-core`, `nalgebra`, `statrs`, `kurbo`
- `qvizz-backends`: `qvizz-core`, `qvizz-charts`, `plotly`, `resvg`, `lyon`, `wasm-bindgen`
- `qvizz-adapters`: `quantcore`, `qdata`, `qallocation`, `qexec`
- `qvizz-python`: `pyo3`, `maturin`
- `qvizz-wasm`: `wasm-bindgen`, `web-sys`

### Infrastructure

- MSRV: Rust 1.75+
- Edition: 2024
- License: MIT
- Repository: https://github.com/xylium117/quanteon

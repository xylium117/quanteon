# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added

- WebAssembly bindings via `wasm-bindgen`
- `Chart` class exposed to JavaScript with `new`, `render`, `renderToElement`
- `ChartConfig`, `ChartData`, `ChartType`, `BackendKind`, `Theme`, `Palette` exposed
- `ChartData` factory methods: `fromValues`, `fromXY`, `fromOHLC`, `fromCategories`
- SVG and Plotly backend support in WASM
- Optional Canvas/WebGL backends via feature flags
- `serde-wasm-bindgen` for efficient data transfer

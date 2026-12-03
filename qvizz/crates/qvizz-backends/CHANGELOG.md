# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added

- 4 render backends:
  - SVG: `resvg`-based rendering to SVG string
  - Plotly: JSON and HTML output via `plotly` crate
  - Canvas 2D: WASM-only, renders to HTML `<canvas>` via `web-sys`
  - WebGL2: WASM-only, hardware-accelerated rendering via `web-sys`
- `BackendTrait` for unified rendering interface
- Backend registry with feature-gated compilation
- WASM feature flags: `canvas`, `webgl`, `all-backends`
- Native feature flags: `svg`, `plotly`, `all-backends`

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added

- Canonical types: `ChartConfig`, `ChartData`, `Theme`, `Palette`, `RenderSpec`, `BackendKind`, `BackendTrait`
- Registries for chart types, backends, themes, palettes
- Unified error type `QvizzError` with comprehensive variants
- `Color` type with hex, RGB, HSL, and named color support
- `AxisConfig`, `LegendConfig`, `LayoutConfig` for chart configuration
- Serialization support via `serde`
- Schema generation via `schemars`

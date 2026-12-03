# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added

- Python bindings via `PyO3` and `maturin`
- `ChartConfig`, `ChartData`, `ChartType`, `BackendKind`, `Theme`, `Palette` as Python classes
- `Chart` class with `render()` method returning `str` (SVG/HTML)
- NumPy array support for `ChartData` input
- `pip install qvizz` distribution via PyPI
- SVG and Plotly backend support

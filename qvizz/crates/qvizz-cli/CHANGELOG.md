# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added

- Standalone CLI binary `qvizz-cli`
- Commands:
  - `render`: Render chart from data file with `--config` and `--data` options
  - `list-types`: List all available chart types
  - `list-backends`: List all available render backends
- Output formats: SVG (default), Plotly HTML, JSON
- Input formats: CSV, Parquet, JSON
- TOML configuration file support
- Feature-gated backends: `svg`, `plotly`, `canvas`, `webgl`

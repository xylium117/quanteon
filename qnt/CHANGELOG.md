# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added

- **Core Quant Commands**: `distribution`, `rng`, `stats`, `compute`, `data`, `portfolio`, `calibration`, `backtest`, `viz`
- **Experiment Management**: `init`, `run`, `list`, `show`, `compare`/`diff`, `export`, `reproduce`, `version`, `delete`, `tag` with `blake3` content-addressed artifact store and SQLite index
- **Batch & Pipeline Orchestration**: `submit`, `sweep` (grid/random/Sobol-Halton), `dag`/`pipeline` topological execution, `schedule` (cron + market calendars), `status`, `logs`, `cancel`, `retry`, `aggregate`
- **Reporting**: HTML, Markdown, and Jupyter (`.ipynb`) report generation with embedded SVG charts, themes, and gallery tracking
- **Developer Experience & TUI**: Figment layered config & profiles, `libloading` + `semver` plugin system, `ratatui` interactive dashboard, `clap_complete` shell completions, `doctor`, and `self-update`

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added

- Quanteon crate adapters (feature-gated):
  - `quantcore`: Distribution PDF/CDF/quantile charts, MCMC trace plots, posterior densities, autocorrelation
  - `qdata`: Candlestick charts, volume profiles, returns distributions, order book depth
  - `qallocation`: Efficient frontier, transition maps, weight pie/bar/treemap charts
  - `qexec`: Equity curves, drawdown underwater/periods, trade scatter, PnL distribution, monthly heatmaps
- `Adapter` trait for unified adapter interface
- Automatic feature detection based on available dependencies

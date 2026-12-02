# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added

- **Event-Driven Backtesting Engine**: Virtual clock, deterministic bar/tick replay, event sourcing, and checkpointing
- **Execution Models**: Perfect, Next-Bar, VWAP, and Realistic slippage/commission models
- **Portfolio & Position Management**: Cash, margin, positions, order book, and risk limits
- **Strategy Framework**: Position sizing (Fixed Fractional, Kelly, Volatility Target, Risk Parity, ATR) and risk rules (Stop Loss, Take Profit, Max Position, Drawdown, Correlation)
- **Parallel Backtesting**: Monte Carlo paths, parameter sweeps, grid search, and walk-forward optimization
- **Performance Analytics**: Returns, risk metrics (Sharpe, Sortino, Calmar, VaR, CVaR), drawdown, trade analysis, rolling metrics, and attribution

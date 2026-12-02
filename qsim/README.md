# qsim

Event-driven backtesting engine for the Quanteon quantitative finance ecosystem.

## Features

- **Event-driven architecture**: Virtual clock, bar/tick replay, and deterministic event sourcing
- **Execution models**: Perfect, Next-Bar, VWAP, and Realistic slippage + transaction costs
- **Strategy framework**: Position sizing (Fixed Fractional, Kelly, Volatility Target, Risk Parity, ATR) and risk controls
- **Parallel sweeps**: Walk-forward optimization, grid search, and Monte Carlo path simulation
- **Performance analytics**: Sharpe, Sortino, Calmar, drawdown, trade attribution, and reporting

## Usage

Add to `Cargo.toml`:

```toml
[dependencies]
qsim = "0.1"
```

## License

MIT

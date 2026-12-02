# qnt — Quanteon CLI

Command-line interface for the Quanteon quantitative finance ecosystem: distributions, RNG, statistics, pricing/Greeks, market data, portfolio optimization, model calibration, backtesting, visualization, experiments, batch pipelines, reporting, and an interactive TUI dashboard.

## Installation

```bash
cargo install qnt
```

## Quick Start

```bash
qnt --help
qnt doctor
qnt distribution list
qnt rng bench --samples 1000000
qnt compute greeks --spot 100 --strike 100 --rate 0.05 --vol 0.2 -T 1.0
qnt dashboard run
```

## License

MIT OR Apache-2.0

# qnt — Quanteon Unified CLI

`qnt` is the single, modern command-line interface linking all 6 Quanteon Rust crates (`quantcore`, `qdata`, `qallocation`, `qexec`, `qalibrate`, and `qvizz`) with neon terminal styling, multi-format output (`table`, `json`, `yaml`, `csv`, `toml`), inline Unicode sparklines, and publication-grade `qvizz` SVG & Plotly HTML chart exports.

## Installation

```bash
cargo install qnt
```

Update or uninstall directly from crates.io:

```bash
qnt update                  # runs `cargo install qnt --force`
qnt update --version 0.2.0  # install a specific version
qnt uninstall --yes         # runs `cargo uninstall qnt`
```

## Commands

| Command | Linked Crate | Description |
| :--- | :--- | :--- |
| `qnt core aad \| gpu-mc \| sde \| risk \| sensitivity \| advanced` | `quantcore` | Reverse-mode AAD Greeks, GPU/CPU Monte Carlo, Heston/fBm SDEs, Tail Risk/EVT, Sobol sensitivity, Rough Bergomi, FNO, Neural SDE, QUBO SQA, MPS, Causal Discovery |
| `qnt data synthetic \| clean \| pit` | `qdata` | GBM/Merton/Hawkes/Block Bootstrap generators, Brownlees–Gallo & Lee–Ready cleaning, Bitemporal Alt-Data & PIT FeatureStore |
| `qnt portfolio hrp \| greeks` | `qallocation` | Hierarchical Risk Parity allocation & 1st/2nd-order Black-Scholes Greeks |
| `qnt backtest orderbook \| almgren-chriss \| route \| validate` | `qexec` | L2 FIFO OrderBook, Almgren–Chriss & Square-Root impact calibration, Multi-Venue SOR, Walk-Forward & Purged K-Fold CV |
| `qnt calibrate mle` | `qalibrate` | Gaussian MLE calibration with log-likelihood, AIC, and BIC |
| `qnt viz showcase [--html] \| palettes` | `qvizz` | Render SVG or interactive Plotly HTML chart gallery and inspect colorblind-safe palettes |
| `qnt pipeline --plot-dir ./out` | All 6 crates | End-to-end workflow chaining `qdata` → `quantcore` → `qallocation` → `qexec` → `qalibrate` → `qvizz` |
| `qnt doctor` | All 6 crates | Inspect all linked Quanteon crates and capabilities |
| `qnt completion <shell>` | — | Generate shell completions (`bash`, `zsh`, `fish`, `powershell`, `elvish`) |

## Quick Examples

```bash
# Reverse-mode AAD Greeks + SVG Delta profile via qvizz
qnt core aad --spot 100 --strike 100 --plot delta.svg

# Run the unified 6-crate pipeline and export SVG charts
qnt pipeline --steps 120 --plot-dir ./charts

# Generate a full qvizz interactive Plotly HTML showcase
qnt viz showcase --dir ./gallery --html

# Machine-readable JSON output
qnt --format json core risk --confidence 0.99
```

## Testing

```bash
cargo test --manifest-path qnt/Cargo.toml
```

## License

MIT — Copyright (c) 2026 Ayushman Sarkar.

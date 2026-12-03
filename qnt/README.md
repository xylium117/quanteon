# qnt

[![Crates.io](https://img.shields.io/crates/v/qnt.svg)](https://crates.io/crates/qnt)
[![Documentation](https://docs.rs/qnt/badge.svg)](https://docs.rs/qnt)
[![License](https://img.shields.io/crates/l/qnt.svg)](https://opensource.org/licenses/MIT)
[![Rust Version](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)
[![Edition](https://img.shields.io/badge/edition-2024-blue.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![Dependencies](https://deps.rs/repo/github/xylium117/quanteon/status.svg)](https://deps.rs/repo/github/xylium117/quanteon)

> **qnt** — Quanteon Quantitative Finance CLI: unified command-line interface integrating all 6 domain crates — quantcore (distribution fit/sample/pdf/cdf/quantile/plot, rng sample/benchmark/test/stream, stats describe/correlate/test/bootstrap/regress, compute monte-carlo/analytical/greeks/sensitivity), qdata (fetch/store/validate/adjust/symbols from 6 providers), qallocation (optimize 8 methods with constraints/risk models/returns estimators, risk, backtest, allocate), qalibrate (estimate MLE/moments, bayesian NUTS/HMC/ADVI, diagnose, simulate PPC), qexec (run/replay/analyze/optimize backtests with 7 execution models, costs, analytics), qvizz (generate reports/charts, serve, gallery) — plus experiment management (init/run/list/diff/export/reproduce with blake3 artifact store), batch pipelines (submit/sweep/pipeline DAG/schedule cron), reporting (HTML/PDF/Markdown/ipynb with embedded charts), TUI dashboard (ratatui), config profiles (figment TOML), plugins (libloading/semver), and shell completions.

---

## Overview

**qnt** is the command-line interface for the [Quanteon](https://github.com/xylium117/quanteon) quantitative finance ecosystem. It provides unified access to all Quanteon crates through a single, composable CLI:

- **Core Commands** — distributions, RNG, statistics, Monte Carlo, analytical pricing, Greeks
- **Data Commands** — fetch, store, validate, adjust market data from multiple providers
- **Portfolio Commands** — optimize (mean-variance, risk parity, Black-Litterman, HRP), risk analysis
- **Calibration Commands** — MLE, Bayesian MCMC, diagnostics, posterior predictive checks
- **Backtest Commands** — run, replay, analyze, optimize strategy parameters
- **Experiment Management** — init, run, list, diff, export, reproduce with full lineage
- **Batch & Pipeline** — parallel execution, parameter sweeps, DAG workflows, scheduling
- **Reporting** — HTML/PDF/Markdown/Jupyter reports with embedded charts
- **TUI Dashboard** — interactive terminal interface for real-time monitoring
- **Configuration** — TOML profiles, environment overrides, validation

---

## Features

| Feature            | Description                          | Default |
| ------------------ | ------------------------------------ | :-----: |
| `core-integration` | Integration with all Quanteon crates |   ✅    |
| `tui`              | Terminal UI dashboard (ratatui)      |         |
| `plugins`          | Dynamic plugin system                |         |

---

## Installation

### Pre-built Binaries (Recommended)

```bash
# cargo-binstall (fastest)
cargo binstall qnt

# Homebrew
brew install quanteon/tap/qnt

# Scoop (Windows)
scoop bucket add quanteon https://github.com/quanteon/scoop-bucket
scoop install qnt

# Docker
docker pull ghcr.io/xylium117/qnt:latest
```

### From Source

```bash
# With all integrations
cargo install --git https://github.com/xylium117/quanteon --locked qnt

# CLI only (no crate integrations)
cargo install --git https://github.com/xylium117/quanteon --locked --no-default-features qnt
```

**Minimum Supported Rust Version (MSRV):** 1.75+

---

## Quick Start

### Core Commands

```bash
# Distribution operations
qnt distribution fit --method mle --dist normal data.csv
qnt distribution sample --dist normal --n 1000 --seed 42 --output samples.csv
qnt distribution pdf --dist normal --mean 0 --std 1 --x "-2 -1 0 1 2"
qnt distribution plot --dist normal --mean 0 --std 1 --output dist.png

# Random number generation
qnt rng sample --engine pcg64 --n 1_000_000 --output random.bin
qnt rng benchmark --engine pcg64 --threads 8 --duration 10s
qnt rng test --engine pcg64 --suite testu01

# Statistics
qnt stats describe data.csv --columns close,volume
qnt stats correlate data.csv --method spearman --output corr.json
qnt stats test --type t_test --sample1 a.csv --sample2 b.csv
qnt stats bootstrap --stat mean --n 10000 data.csv

# Computation / Pricing
qnt compute monte-carlo --paths 100000 --steps 252 --model gbm --spot 100 --vol 0.2
qnt compute analytical --model black_scholes --call --spot 100 --strike 100 --ttm 1 --rate 0.05 --vol 0.2
qnt compute greeks --model black_scholes --spot 100 --strike 100 --ttm 1 --rate 0.05 --vol 0.2
qnt compute sensitivity --method adjoint --model heston --params params.json
```

### Data Commands

```bash
# Fetch market data
qnt data fetch --provider yahoo --symbols AAPL,MSFT,GOOGL --start 2023-01-01 --end 2024-01-01 --interval 1d --output data.parquet
qnt data fetch --provider binance --symbols BTCUSDT,ETHUSDT --interval 1h --limit 10000

# Store & validate
qnt data store --input data.csv --backend parquet --partition-by symbol,date
qnt data validate --input data.parquet --check gaps,outliers,splits,dividends
qnt data adjust --input raw.parquet --output adjusted.parquet --splits --dividends

# Symbol management
qnt data symbols --provider yahoo --search "tech"
qnt data symbols --provider binance --list
```

### Portfolio Commands

```bash
# Optimization
qnt portfolio optimize --method hrp --universe symbols.txt --data returns.parquet --output weights.json
qnt portfolio optimize --method mean_variance --risk-model sample --target-return 0.15
qnt portfolio optimize --method black_litterman --views views.yaml --prior market_cap
qnt portfolio optimize --method risk_parity --risk-budget equal

# Risk analysis
qnt portfolio risk --weights weights.json --data returns.parquet --var 0.95 --cvar 0.99
qnt portfolio risk --weights weights.json --factor-model fama_french_5
qnt portfolio backtest --strategy rebalance_monthly --weights weights.json --data data.parquet

# Allocation
qnt portfolio allocate --target weights.json --capital 1_000_000 --lot-size 100 --output orders.csv
```

### Calibration Commands

```bash
# Parameter estimation
qnt calibration estimate --model heston --data spx_options.parquet --method mle
qnt calibration estimate --model garch --data returns.csv --method moments

# Bayesian calibration
qnt calibration bayesian --model heston --data spx_options.parquet --prior prior.yaml --chains 4 --draws 2000
qnt calibration diagnose --chains chains.nc --rhat 1.01 --ess 400
qnt calibration simulate --posterior posterior.nc --n 1000 --output predictive.nc
```

### Backtest Commands

```bash
# Run backtest
qnt backtest run --strategy mean_reversion --data data.parquet --config backtest.toml --output results/
qnt backtest run --strategy-file strategy.rs --data data.parquet --execution twap --costs config.yaml

# Replay & analyze
qnt backtest replay --results results/ --step --speed 10x
qnt backtest analyze --results results/ --tearsheet --output tearsheet.html
qnt backtest trades --results results/ --filter "symbol=AAPL,side=buy" --output trades.csv

# Parameter optimization
qnt backtest optimize --strategy mean_reversion --data data.parquet --param "window=10..50" --metric sharpe
```

### Experiment Management

```bash
# Initialize experiment
qnt experiment init --name my_strategy --template backtest
qnt experiment init --name calibration_heston --template calibration

# Run experiments
qnt experiment run --name my_strategy --params params.yaml --seed 42
qnt experiment run --name my_strategy --sweep sweep.yaml --parallel 8

# List & compare
qnt experiment list --status completed --tag backtest
qnt experiment diff exp_001 exp_002 --show params,metrics,artifacts

# Export & reproduce
qnt experiment export exp_001 --format html --output report.html
qnt experiment export exp_001 --format notebook --output analysis.ipynb
qnt experiment reproduce exp_001 --lockfile --docker --output reproduce/
```

### Batch & Pipeline

```bash
# Submit jobs
qnt batch submit --config batch.toml --detached
qnt batch submit --sweep params.yaml --command "qnt backtest run --strategy {strategy} --data {data}"

# Monitor
qnt batch status --job job_123 --watch
qnt batch logs --job job_123 --follow --grep ERROR
qnt batch cancel --job job_123 --graceful

# Pipeline (DAG)
qnt batch pipeline --dag pipeline.yaml --parallelism 4
qnt batch schedule --cron "0 9 * * 1-5" --timezone America/New_York --command "qnt experiment run --name daily_rebalance"
```

### Reporting

```bash
# Generate reports
qnt report generate --template backtest_tearsheet --data results/ --output report.html
qnt report generate --template risk_report --data portfolio.json --output risk.pdf
qnt report generate --template calibration_diagnostics --data chains.nc --output diag.html

# Charts
qnt report chart --type equity_curve --data results/ --output equity.png
qnt report chart --type greeks_surface --model heston --params params.json --output greeks.html
qnt report chart --type correlation_heatmap --data returns.parquet --output corr.png

# Serve & gallery
qnt report serve --port 8080 --watch
qnt report gallery --index --tags backtest,calibration
```

### Configuration & Profiles

```bash
# Config management
qnt config show
qnt config get data.provider
qnt config set data.provider binance
qnt config edit

# Profiles
qnt profile list
qnt profile switch production
qnt profile create research --base default --set data.provider=mock
qnt profile delete old_profile
```

### TUI Dashboard

```bash
# Interactive dashboard
qnt dashboard
qnt dashboard --layout portfolio
qnt dashboard --layout backtest --job job_123
qnt dashboard --layout data --provider yahoo
```

### Plugins

```bash
# Plugin management
qnt plugin install github:user/custom-strategy
qnt plugin list
qnt plugin enable custom-strategy
qnt plugin develop --name my_plugin --template strategy
```

---

## Command Reference

```
qnt
├── distribution
│   ├── fit         # Fit distribution to data
│   ├── sample      # Generate random samples
│   ├── pdf         # Probability density function
│   ├── cdf         # Cumulative distribution function
│   ├── quantile    # Quantile function (inverse CDF)
│   ├── moments     # Raw/central moments
│   └── plot        # Visualize PDF/CDF/PPF
│
├── rng
│   ├── sample      # Generate random numbers
│   ├── benchmark   # Throughput/quality benchmarks
│   ├── test        # Statistical test suites
│   └── stream      # Parallel stream management
│
├── stats
│   ├── describe    # Descriptive statistics
│   ├── correlate   # Correlation matrix
│   ├── test        # Hypothesis tests
│   ├── bootstrap   # Bootstrap confidence intervals
│   └── regress     # Linear/ridge/lasso regression
│
├── compute
│   ├── monte-carlo # Monte Carlo simulation
│   ├── analytical  # Closed-form pricing
│   ├── greeks      # Option Greeks
│   └── sensitivity # Bump-and-revalue, AAD
│
├── data
│   ├── fetch       # Download market data
│   ├── store       # Write to storage backend
│   ├── validate    # Data quality checks
│   ├── adjust      # Split/dividend adjustment
│   └── symbols     # Symbol search/list
│
├── portfolio
│   ├── optimize    # Portfolio optimization
│   ├── risk        # Risk metrics & factor models
│   ├── backtest    # Walk-forward backtest
│   └── allocate    # Discrete allocation
│
├── calibration
│   ├── estimate    # MLE, method of moments
│   ├── bayesian    # MCMC, variational inference
│   ├── diagnose    # Convergence diagnostics
│   └── simulate    # Posterior predictive
│
├── backtest
│   ├── run         # Execute backtest
│   ├── replay      # Event replay
│   ├── analyze     # Performance analysis
│   └── optimize    # Parameter sweep
│
├── experiment
│   ├── init        # Scaffold experiment
│   ├── run         # Execute experiment
│   ├── list        # Filter experiments
│   ├── diff        # Compare experiments
│   ├── export      # Export results
│   └── reproduce   # Recreate environment
│
├── batch
│   ├── submit      # Submit job/pipeline
│   ├── status      # Progress & ETA
│   ├── logs        # Follow/tail/filter
│   ├── cancel      # Graceful shutdown
│   ├── sweep       # Parameter sweeps
│   ├── pipeline    # DAG execution
│   └── schedule    # Cron + market hours
│
├── report
│   ├── generate    # Render report
│   ├── template    # Manage templates
│   ├── chart       # Standalone charts
│   ├── serve       # Live preview
│   └── gallery     # Index/search reports
│
├── config
│   ├── show        # Show config
│   ├── get         # Get value
│   ├── set         # Set value
│   ├── edit        # Open in editor
│   ├── validate    # Validate schema
│   └── migrate     # Migrate version
│
├── profile
│   ├── list        # List profiles
│   ├── switch      # Switch profile
│   ├── create      # Create profile
│   ├── delete      # Delete profile
│   └── show        # Show profile
│
├── plugin
│   ├── install     # Install plugin
│   ├── list        # List plugins
│   ├── enable      # Enable plugin
│   ├── disable     # Disable plugin
│   ├── remove      # Remove plugin
│   └── develop     # Scaffold plugin
│
├── dashboard       # TUI dashboard
└── completion      # Shell completions
```

---

## Configuration

qnt uses a layered TOML configuration system (via figment):

```toml
# ~/.config/qnt/config.toml (global)
[profile.default]
data.provider = "yahoo"
data.storage = "parquet"
output.format = "table"
output.color = true

[profile.research]
data.provider = "mock"
backtest.execution = "market"
backtest.costs.commission = 0.0

[profile.production]
data.provider = "polygon"
data.storage = "duckdb"
backtest.execution = "twap"
backtest.costs.commission = 0.003
batch.backend = "kubernetes"

[experiment]
store = "~/.quanteon/experiments"
remote = "s3://my-bucket/quanteon"

[batch]
backend = "local"
parallelism = 8
queue = "redis://localhost:6379"

[report]
template_dir = "~/.quanteon/templates"
chart_backend = "plotly"
pdf_engine = "chrome"
```

### Environment Overrides

```bash
QUANTEON_CONFIG=/path/to/config.toml
QUANTEON_PROFILE=production
QUANTEON_WORKDIR=/workspace
NO_COLOR=1
QUANTEON_LOG=debug
```

---

## Shell Completions

```bash
# Generate completions
qnt completion bash > /usr/local/etc/bash_completion.d/qnt
qnt completion zsh > ~/.zsh/completions/_qnt
qnt completion fish > ~/.config/fish/completions/qnt.fish
qnt completion powershell > qnt.ps1

# Auto-install (detects shell)
qnt completion --install
```

---

## Architecture

```
qnt/
├── cli/                    # CLI framework (clap 4)
│   ├── args/               # Global arguments, output formats
│   ├── commands/           # Command implementations
│   │   ├── distribution.rs
│   │   ├── rng.rs
│   │   ├── stats.rs
│   │   ├── compute.rs
│   │   ├── data.rs
│   │   ├── portfolio.rs
│   │   ├── calibration.rs
│   │   ├── backtest.rs
│   │   ├── experiment.rs
│   │   ├── batch.rs
│   │   ├── report.rs
│   │   ├── config.rs
│   │   ├── plugin.rs
│   │   └── dashboard.rs
│   └── styles.rs           # Custom help styles
│
├── config/                 # Configuration management
│   ├── Config              # Merged configuration
│   ├── ConfigManager       # Layered loading (figment)
│   └── Profile             # Profile management
│
├── core/                   # Application context
│   └── Context             # Shared runtime context
│
├── output/                 # Output formatting
│   ├── OutputFormat        # Table, JSON, CSV, YAML, TOML
│   ├── OutputFormatter     # Trait for formatters
│   └── formatters/         # Table, JSON, CSV, YAML, TOML
│
├── plugin/                 # Plugin system
│   ├── PluginManager       # Load/manage plugins
│   ├── PluginManifest      # plugin.toml schema
│   └── CommandExt          # Trait for extending commands
│
├── experiment/             # Experiment management
│   ├── ExperimentManager   # CRUD + execution
│   ├── ArtifactStore       # Content-addressed storage
│   ├── Lockfile            # Reproducibility lock
│   └── templates/          # Experiment templates
│
├── batch/                  # Batch & pipeline
│   ├── BatchManager        # Job submission/monitoring
│   ├── SweepEngine         # Grid/random/Sobol/Bayesian
│   ├── Pipeline            # DAG execution
│   ├── Scheduler           # Cron + market calendar
│   └── backends/           # Local, K8s, Slurm, AWS Batch
│
├── report/                 # Report generation
│   ├── ReportGenerator     # Template rendering
│   ├── TemplateEngine      # Tera/Jinja2 compatible
│   ├── ChartRenderer       # qvizz integration
│   └── templates/          # Built-in templates
│
└── tui/                    # Terminal UI (ratatui)
    ├── Dashboard           # Main TUI application
    ├── panels/             # Portfolio, backtest, data, risk
    ├── widgets/            # Charts, tables, forms
    └── layouts/            # Saved layouts
```

---

## Feature Flags

```toml
# CLI only (no crate integrations)
qnt = { version = "0.1", default-features = false }

# With quantcore integration (default)
qnt = "0.1"

# Full integration with all crates
qnt = { version = "0.1", features = ["core-integration"] }
# Expands to: quantcore, qdata, qallocation, qexec, qalibrate, qvizz
```

---

## Development

```bash
# Build
cargo build --release

# Run tests
cargo test

# Run with specific features
cargo test --features "core-integration"

# Lint
cargo clippy --features "core-integration" -- -D warnings

# Format
cargo fmt --check

# Generate completions for development
cargo run -- completion bash > target/debug/qnt.bash
```

---

## Documentation

- **API Documentation**: [docs.rs/qnt](https://docs.rs/qnt)
- **Crates.io**: [crates.io/crates/qnt](https://crates.io/crates/qnt)
- **Repository**: [github.com/xylium117/quanteon](https://github.com/xylium117/quanteon)
- **CLI Design Doc**: [CLI_DESIGN.md](../CLI_DESIGN.md)

---

## Integration with Quanteon Ecosystem

| Crate           | CLI Commands                      | Purpose                |
| --------------- | --------------------------------- | ---------------------- |
| **quantcore**   | distribution, rng, stats, compute | Core math engine       |
| **qdata**       | data                              | Market data ingestion  |
| **qallocation** | portfolio                         | Portfolio optimization |
| **qexec**       | backtest                          | Backtesting engine     |
| **qalibrate**   | calibration                       | Model calibration      |
| **qvizz**       | report chart                      | Visualization          |

---

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Make your changes
4. Run tests: `cargo test --features "core-integration"`
5. Run lints: `cargo clippy --features "core-integration" -- -D warnings`
6. Format: `cargo fmt --check`
7. Submit a PR

---

## License

Licensed under the **MIT License** — see [LICENSE](../LICENSE) for details.

---

## Citation

If you use qnt in academic work, please cite:

```bibtex
@software{qnt,
  title = {qnt: Quanteon Quantitative Finance CLI},
  author = {Ayushman Sarkar},
  year = {2026},
  url = {https://github.com/xylium117/quanteon},
  version = {0.1.0}
}
```

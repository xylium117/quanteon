# qexec

[![Crates.io](https://img.shields.io/crates/v/qexec.svg)](https://crates.io/crates/qexec)
[![Documentation](https://docs.rs/qexec/badge.svg)](https://docs.rs/qexec)
[![License](https://img.shields.io/crates/l/qexec.svg)](https://opensource.org/licenses/MIT)
[![Rust Version](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)
[![Edition](https://img.shields.io/badge/edition-2024-blue.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![Dependencies](https://deps.rs/repo/github/xylium117/quanteon/status.svg)](https://deps.rs/repo/github/xylium117/quanteon)

> **qexec** — Event-driven backtesting engine: discrete event simulation with configurable clock (real-time, fast-forward, step-by-step), 7 execution models (Market, Limit, Stop, TWAP, VWAP, Implementation Shortfall/Almgren-Chriss, Adaptive), transaction costs (commissions tiered/per-share, slippage fixed/volume-based/sqrt, spread costs, market impact Almgren-Chriss/sqrt), portfolio management (positions, cash, margin, leverage, borrowing costs), performance analytics (returns, drawdowns, Sharpe/Sortino/Calmar, VaR/CVaR, factor attribution Fama-French 5, trade analysis win-rate/profit-factor), and parallel backtesting with Monte Carlo paths and walk-forward optimization.

---

## Overview

**qexec** is the backtesting crate of the [Quanteon](https://github.com/xylium117/quanteon) quantitative finance ecosystem. It provides a production-grade, event-driven simulation engine for testing trading strategies:

- **Event-Driven Architecture** — Discrete event simulation with configurable clock (real-time, fast-forward, step-by-step)
- **Execution Models** — Market orders, limit orders, stop orders, TWAP, VWAP, implementation shortfall, adaptive execution
- **Transaction Costs** — Commissions, slippage (fixed, volume-based, square-root), spread costs, market impact (Almgren-Chriss, square-root)
- **Portfolio Management** — Position tracking, cash management, margin, leverage, borrowing costs
- **Performance Analytics** — Returns, drawdowns, Sharpe/Sortino/Calmar ratios, factor attribution, trade analysis
- **Data Integration** — Seamless integration with qdata for historical and live market data

---

## Features

| Feature | Description                                             | Default |
| ------- | ------------------------------------------------------- | :-----: |
| `std`   | Standard library support                                |   ✅    |
| `osqp`  | OSQP quadratic programming solver for optimal execution |         |
| `serde` | Serialization/deserialization via `serde`               |         |

---

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
qexec = { version = "0.1", features = ["osqp"] }
# With qdata for market data
qexec = { version = "0.1", features = ["osqp"] }
qdata = { version = "0.1", features = ["provider-yahoo", "storage-parquet"] }
```

**Minimum Supported Rust Version (MSRV):** 1.75+

---

## Quick Start

### Basic Backtest

```rust
use qexec::{Engine, EngineConfig, Strategy, Portfolio, Clock};
use qexec::execution::{ExecutionModel, MarketOrder};
use qexec::costs::{TransactionCostModel, CommissionModel, SlippageModel};
use qexec::data::{DataFeed, Bar};
use quantcore::rng::Pcg64;
use chrono::{DateTime, Utc, Duration};

// Define a simple strategy
struct MovingAverageCross {
    short_window: usize,
    long_window: usize,
}

impl Strategy for MovingAverageCross {
    fn on_bar(&mut self, bar: &Bar, portfolio: &Portfolio, clock: &Clock) -> Vec<Order> {
        let short_ma = portfolio.indicators().sma("close", self.short_window);
        let long_ma = portfolio.indicators().sma("close", self.long_window);

        if short_ma > long_ma && !portfolio.is_long("AAPL") {
            vec![Order::market_buy("AAPL", 100)]
        } else if short_ma < long_ma && portfolio.is_long("AAPL") {
            vec![Order::market_sell("AAPL", 100)]
        } else {
            vec![]
        }
    }
}

// Configure the engine
let config = EngineConfig::builder()
    .initial_capital(1_000_000.0)
    .commission(CommissionModel::per_share(0.005))
    .slippage(SlippageModel::fixed_bps(5))
    .execution_model(ExecutionModel::Market)
    .build();

// Create data feed (from qdata)
let data_feed = DataFeed::from_parquet("data/aapl_1d.parquet")?;

// Run backtest
let mut engine = Engine::new(config, data_feed);
let mut strategy = MovingAverageCross { short_window: 20, long_window: 50 };
let result = engine.run(&mut strategy)?;

println!("Total Return: {:.2}%", result.total_return() * 100.0);
println!("Sharpe Ratio: {:.2}", result.sharpe_ratio());
println!("Max Drawdown: {:.2}%", result.max_drawdown() * 100.0);
println!("Total Trades: {}", result.trades().len());
```

### Advanced Execution Models

```rust
use qexec::execution::{TWAP, VWAP, ImplementationShortfall, AdaptiveExecution};

// Time-Weighted Average Price
let twap = TWAP::new()
    .duration(Duration::minutes(30))
    .num_slices(10)
    .randomize(true);

// Volume-Weighted Average Price
let vwap = VWAP::new()
    .participation_rate(0.1)
    .volume_profile(VolumeProfile::historical("AAPL"));

// Implementation Shortfall (Almgren-Chriss)
let is = ImplementationShortfall::new()
    .risk_aversion(1e-6)
    .volatility(0.2)
    .time_horizon(Duration::hours(2));

// Adaptive execution with real-time feedback
let adaptive = AdaptiveExecution::new()
    .target_participation(0.15)
    .max_participation(0.3)
    .urgency(Urgency::High);
```

### Transaction Cost Analysis

```rust
use qexec::costs::{TransactionCostModel, MarketImpactModel};

// Custom cost model
let cost_model = TransactionCostModel::builder()
    .commission(CommissionModel::tiered(vec![
        (0..10_000, 0.005),
        (10_000..100_000, 0.003),
        (100_000.., 0.001),
    ]))
    .slippage(SlippageModel::sqrt_volume(10.0))
    .market_impact(MarketImpactModel::almgren_chriss(
        0.1,    // temporary impact
        0.05,   // permanent impact
        0.2,    // daily volatility
        1_000_000.0, // daily volume
    ))
    .build();

// Analyze costs post-trade
let tca = result.transaction_cost_analysis();
println!("Total Cost: {:.2} bps", tca.total_cost_bps());
println!("  Commission: {:.2} bps", tca.commission_bps());
println!("  Slippage: {:.2} bps", tca.slippage_bps());
println!("  Market Impact: {:.2} bps", tca.market_impact_bps());
println!("  Timing: {:.2} bps", tca.timing_bps());
```

### Performance Analytics

```rust
use qexec::analytics::{PerformanceAnalytics, FactorModel, Attribution};

// Full performance report
let analytics = PerformanceAnalytics::new(&result)
    .risk_free_rate(0.02)
    .benchmark("SPY");

// Risk metrics
println!("Volatility: {:.2}%", analytics.annualized_volatility() * 100.0);
println!("VaR (95%): {:.2}%", analytics.var(0.95) * 100.0);
println!("CVaR (95%): {:.2}%", analytics.cvar(0.95) * 100.0);
println!("Skewness: {:.2}", analytics.skewness());
println!("Kurtosis: {:.2}", analytics.kurtosis());

// Factor attribution (requires qallocation)
let attribution = Attribution::new(&result, FactorModel::FamaFrench5);
println!("Alpha: {:.2}%", attribution.alpha() * 100.0);
println!("Beta: {:.2}", attribution.beta());
println!("Factor Contributions: {:?}", attribution.factor_contributions());

// Trade analysis
let trade_analysis = result.analyze_trades();
println!("Win Rate: {:.1}%", trade_analysis.win_rate() * 100.0);
println!("Avg Win: ${:.2}", trade_analysis.avg_win());
println!("Avg Loss: ${:.2}", trade_analysis.avg_loss());
println!("Profit Factor: {:.2}", trade_analysis.profit_factor());
```

---

## Module Structure

```
qexec/
├── engine/                 # Core simulation engine
│   ├── Engine              # Main backtest orchestrator
│   ├── EngineConfig        # Configuration builder
│   ├── Clock               # Simulation clock (real/fast/step)
│   ├── State               # Portfolio, orders, positions state
│   ├── Portfolio           # Position & cash management
│   ├── parallel/           # Parallel backtest execution
│   └── replay/             # Event replay & debugging
│
├── execution/              # Execution models
│   ├── ExecutionModel      # Trait for execution algorithms
│   ├── MarketOrder         # Immediate execution
│   ├── LimitOrder          # Price-limited execution
│   ├── StopOrder           # Trigger-based execution
│   ├── TWAP                # Time-weighted average price
│   ├── VWAP                # Volume-weighted average price
│   ├── ImplementationShortfall  # Almgren-Chriss optimal execution
│   └── AdaptiveExecution   # Real-time adaptive execution
│
├── costs/                  # Transaction cost models
│   ├── TransactionCostModel    # Composite cost model
│   ├── CommissionModel         # Per-share, per-trade, tiered
│   ├── SlippageModel           # Fixed, sqrt-volume, spread
│   ├── SpreadModel             # Bid-ask spread costs
│   └── MarketImpactModel       # Almgren-Chriss, square-root
│
├── data/                   # Data feed integration
│   ├── DataFeed            # Unified data interface
│   ├── Bar                 # OHLCV bar structure
│   ├── Tick                # Tick data structure
│   └── CorporateActions    # Splits, dividends, mergers
│
├── analytics/              # Performance analytics
│   ├── PerformanceAnalytics    # Risk/return metrics
│   ├── TradeAnalysis           # Trade-level analysis
│   ├── Attribution             # Factor attribution
│   ├── DrawdownAnalysis        # Drawdown periods & recovery
│   └── RollingMetrics          # Rolling window statistics
│
├── strategy/               # Strategy framework
│   ├── Strategy              # Core strategy trait
│   ├── Signal                # Signal generation
│   ├── PositionSizer         # Kelly, volatility targeting, risk parity
│   └── RiskManager           # Stop-loss, position limits, drawdown control
│
└── reporting/              # Report generation
    ├── Tearsheet           # Backtest tearsheet
    ├── TradeLog            # Detailed trade log
    └── EquityCurve         # Equity curve data
```

---

## Benchmarking

qexec includes benchmarks for engine performance and execution models.

### Run Benchmarks

```bash
# Quick benchmark
cd qexec/benches
./run.ps1 -Quick

# Specific benchmark
./run.ps1 -BenchName engine_bench
./run.ps1 -BenchName execution_bench
./run.ps1 -BenchName costs_bench
./run.ps1 -BenchName analytics_bench

# Full benchmark with plots
./run.ps1
```

### Available Benchmarks

| Benchmark         | Description                                       |
| ----------------- | ------------------------------------------------- |
| `engine_bench`    | Event loop throughput, clock modes, state updates |
| `execution_bench` | Execution model latency, fill rates, slippage     |
| `costs_bench`     | Cost model calculation, market impact             |
| `analytics_bench` | Metrics computation, rolling windows              |

---

## Feature Flags

```toml
# Minimal (no std, no alloc)
qexec = { version = "0.1", default-features = false }

# Standard library (default)
qexec = "0.1"

# With OSQP solver for optimal execution
qexec = { version = "0.1", features = ["osqp"] }

# With serialization
qexec = { version = "0.1", features = ["serde"] }

# Full features
qexec = { version = "0.1", features = ["osqp", "serde"] }
```

---

## Testing

```bash
# Run all tests
cargo test

# Run with specific features
cargo test --features "osqp serde"

# Run integration tests
cargo test --test integration
```

---

## Documentation

- **API Documentation**: [docs.rs/qexec](https://docs.rs/qexec)
- **Crates.io**: [crates.io/crates/qexec](https://crates.io/crates/qexec)
- **Repository**: [github.com/xylium117/quanteon](https://github.com/xylium117/quanteon)

---

## Integration with Quanteon Ecosystem

| Crate           | Purpose                                                       |
| --------------- | ------------------------------------------------------------- |
| **quantcore**   | RNG, distributions, Monte Carlo, pricing                      |
| **qdata**       | Market data providers, storage, validation                    |
| **qallocation** | Portfolio optimization, risk models                           |
| **qexec**       | Backtesting, execution models, transaction costs (this crate) |
| **qalibrate**   | Strategy parameter calibration                                |
| **qvizz**       | Visualization (charts, tearsheets, equity curves)             |
| **qnt**         | CLI for running backtests, experiments, reports               |

---

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Make your changes
4. Run tests: `cargo test --features "osqp serde"`
5. Run lints: `cargo clippy --features "osqp serde" -- -D warnings`
6. Format: `cargo fmt --check`
7. Submit a PR

### Code Style

- Follow Rust standard formatting (`cargo fmt`)
- All public API must be documented (`#![warn(missing_docs)]`)
- No warnings allowed (`#![deny(warnings)]` in CI)
- Run `cargo clippy` before committing

---

## License

Licensed under the **MIT License** — see [LICENSE](LICENSE) for details.

---

## Citation

If you use qexec in academic work, please cite:

```bibtex
@software{qexec,
  title = {qexec: Event-Driven Backtesting Engine with Execution Models and Transaction Costs},
  author = {Ayushman Sarkar},
  year = {2026},
  url = {https://github.com/xylium117/quanteon},
  version = {0.1.0}
}
```

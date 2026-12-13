# qexec

Deterministic, event-driven backtesting, market microstructure, transaction-cost modeling, multi-venue routing, and purged cross-validation engine for the Quanteon Rust ecosystem.

## Capabilities

- **Event Engine (`engine`)**: Virtual clock, deterministic bar/tick replay, portfolio state accounting, checkpointing, and parallel parameter sweeps.
- **Execution & Strategy (`execution`, `strategy`)**: Fill and slippage models, position sizing (Kelly, Fixed Fractional, Volatility Target, ATR), and risk controls.
- **Analytics (`analytics`)**: Performance attribution, drawdowns, trade statistics, rolling metrics, and tear-sheet reporting.
- **Microstructure & Validation (`microstructure`)**:
  - L2 FIFO price-time priority `OrderBook` (limit & market order matching).
  - Almgren–Chriss optimal execution trajectory (`almgren_chriss_schedule`) and log-log OLS Square-Root impact calibration (`calibrate_square_root_impact`).
  - Multi-Venue Smart Order Router (`route_buy_order` across `BestPrice`, `LowestCost`, `Fastest`, and `SplitLiquidity`).
  - Out-of-sample Walk-Forward (`walk_forward_splits`) and Purged K-Fold with embargo (`purged_kfold_splits`).

## Usage

```toml
[dependencies]
qexec = "0.1.1"
```

```rust
use qexec::microstructure::{almgren_chriss_schedule, BookSide, OrderBook};

let mut book = OrderBook::new();
book.submit_limit(1, BookSide::Sell, 100.0, 50.0);
let fills = book.submit_market(BookSide::Buy, 25.0);
assert_eq!(fills.len(), 1);

let schedule = almgren_chriss_schedule(10_000.0, 10, 1e-6, 0.02, 0.01, 1.0);
assert_eq!(schedule.len(), 10);
```

## Testing & Benchmarks

```bash
cargo test -p qexec
cargo bench -p qexec --bench microstructure_bench
```

## License

MIT — Copyright (c) 2026 Ayushman Sarkar.

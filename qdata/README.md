# qdata

[![Crates.io](https://img.shields.io/crates/v/qdata.svg)](https://crates.io/crates/qdata)
[![Documentation](https://docs.rs/qdata/badge.svg)](https://docs.rs/qdata)
[![License](https://img.shields.io/crates/l/qdata.svg)](https://opensource.org/licenses/MIT)
[![Rust Version](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)
[![Edition](https://img.shields.io/badge/edition-2024-blue.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![Dependencies](https://deps.rs/repo/github/xylium117/quanteon/status.svg)](https://deps.rs/repo/github/xylium117/quanteon)

> **qdata** — Async market data ingestion layer: 6 providers (Yahoo Finance/Binance/Coinbase free no key; Alpha Vantage/Polygon.io/Twelve Data free tier with key) with REST/WebSocket, 3 storage backends (Memory zero-deps default, Parquet columnar partitioned compressed, DuckDB embedded OLAP SQL), validation (OHLC consistency, gap detection, outlier IQR/Z-score/Modified-Z, duplicates, ordering, quality scoring), fixed-precision Price/Volume (i64 8dp), async trait-based architecture with rate limiting/retry, TOML config, mock provider for testing.

---

## Overview

**qdata** is the market data crate of the [Quanteon](https://github.com/xylium117/quanteon) quantitative finance ecosystem. It provides production-grade implementations of:

- **Market Data Providers** — Yahoo Finance, Binance, Coinbase (free, no API key), Alpha Vantage, Polygon.io, Twelve Data (free tier with API key)
- **Time-Series Storage** — In-memory (default, zero deps), Parquet (columnar files), DuckDB (embedded OLAP)
- **Data Validation** — OHLC consistency, gap detection, outlier detection (IQR, Z-score, Modified Z-score), duplicate detection, ordering checks
- **Fixed-Precision Types** — `Price` and `Volume` using i64 with 8 decimal places to avoid floating-point issues
- **Async-First Architecture** — Built on Tokio with async/await throughout, WebSocket support for real-time streaming

---

## Features

| Feature                  | Description                    | Default |
| ------------------------ | ------------------------------ | :-----: |
| `provider-yahoo`         | Yahoo Finance (free, no key)   |   ✅    |
| `provider-binance`       | Binance public (free, no key)  |   ✅    |
| `provider-coinbase`      | Coinbase public (free, no key) |   ✅    |
| `provider-alpha_vantage` | Alpha Vantage (5 req/min free) |         |
| `provider-polygon`       | Polygon.io (5 req/min free)    |         |
| `provider-twelve_data`   | Twelve Data (800 req/min free) |         |
| `mock`                   | Mock provider for testing      |         |
| `storage-memory`         | In-memory storage (default)    |   ✅    |
| `storage-parquet`        | Parquet file storage           |         |
| `storage-duckdb`         | DuckDB embedded OLAP           |         |

---

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
qdata = { version = "0.1", features = ["provider-yahoo", "storage-memory"] }
```

**Minimum Supported Rust Version (MSRV):** 1.75+

---

## Quick Start

### Basic Usage with Yahoo Finance (Free, No API Key)

```rust
use qdata::{DataConfigBuilder, ProviderConfigBuilder};
use qdata::types::Timeframe;
use qdata::providers::ProviderFactory;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create config with Yahoo Finance (free, no API key)
    let config = DataConfigBuilder::new()
        .with_provider("yahoo", ProviderConfigBuilder::new("yahoo").enabled(true))
        .build();

    // Create provider
    let provider = ProviderFactory::create("yahoo", config.get_provider("yahoo").unwrap())?;

    // Fetch daily bars for AAPL
    let bars = provider.get_bars(
        "AAPL",
        Timeframe::Day1,
        &qdata::types::TimeRange::last_days(30),
        Some(10),
    ).await?;

    println!("Got {} bars for AAPL", bars.len());
    for bar in &bars {
        println!("  {} O:{:.2} H:{:.2} L:{:.2} C:{:.2} V:{:.0}",
            bar.timestamp.format("%Y-%m-%d"),
            bar.open.to_f64(), bar.high.to_f64(),
            bar.low.to_f64(), bar.close.to_f64(),
            bar.volume.to_f64());
    }

    Ok(())
}
```

### With Alpha Vantage (Free Tier, Requires API Key)

```rust
use qdata::{DataConfigBuilder, ProviderConfigBuilder};
use qdata::types::Timeframe;
use qdata::providers::ProviderFactory;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = DataConfigBuilder::new()
        .with_provider(
            "alpha_vantage",
            ProviderConfigBuilder::new("alpha_vantage")
                .api_key("YOUR_API_KEY".to_string())
                .enabled(true)
        )
        .build();

    let provider = ProviderFactory::create("alpha_vantage", config.get_provider("alpha_vantage").unwrap())?;
    let bars = provider.get_bars("AAPL", Timeframe::Day1, &qdata::types::TimeRange::last_days(30), Some(10)).await?;
    Ok(())
}
```

### With Binance WebSocket (Real-Time Crypto)

```rust
use qdata::{DataConfigBuilder, ProviderConfigBuilder};
use qdata::providers::{ProviderFactory, DataProvider};
use futures::StreamExt;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = DataConfigBuilder::new()
        .with_provider("binance", ProviderConfigBuilder::new("binance").enabled(true))
        .build();

    let provider = ProviderFactory::create("binance", config.get_provider("binance").unwrap())?;

    // Subscribe to real-time 1-minute bars
    let mut stream = provider.subscribe_bars(vec!["BTCUSDT".to_string()], qdata::types::Timeframe::Minute1).await?;

    while let Some(result) = stream.next().await {
        match result {
            Ok(bar) => println!("BTCUSDT: {:.2} @ {}", bar.close.to_f64(), bar.timestamp),
            Err(e) => eprintln!("Error: {}", e),
        }
    }

    Ok(())
}
```

---

## Providers

| Provider      | API Key | Rate Limit | Asset Classes                                | WebSocket |
| ------------- | ------- | ---------- | -------------------------------------------- | --------- |
| Yahoo Finance | No      | Unlimited  | Equity, ETF, Crypto, Forex, Futures, Options | No        |
| Binance       | No      | 1200/min   | Crypto, Spot, Futures                        | Yes       |
| Coinbase      | No      | 10/sec     | Crypto, Spot                                 | Yes       |
| Alpha Vantage | Yes     | 5/min      | Equity, ETF, Forex, Crypto, Fundamentals     | No        |
| Polygon.io    | Yes     | 5/min      | Equity, Options, Forex, Crypto               | Yes       |
| Twelve Data   | Yes     | 800/min    | Equity, ETF, Forex, Crypto                   | Yes       |

### Provider Capabilities

```rust
use qdata::providers::{ProviderCapability, DataProvider};

let provider = ProviderFactory::create("yahoo", &config)?;

// Check capabilities
assert!(provider.capabilities().contains(&ProviderCapability::RestHistorical));
assert!(provider.capabilities().contains(&ProviderCapability::Equities));
assert!(provider.supports_symbol("AAPL"));
assert!(provider.supports_timeframe(qdata::types::Timeframe::Day1));
assert!(provider.supports_asset_class(qdata::types::AssetClass::Equity));
```

---

## Storage Backends

| Backend | Feature           | Use Case                                   |
| ------- | ----------------- | ------------------------------------------ |
| Memory  | `storage-memory`  | Development, caching, small datasets       |
| Parquet | `storage-parquet` | Columnar files, partitioned, analytics     |
| DuckDB  | `storage-duckdb`  | Embedded OLAP, SQL queries, large datasets |

### In-Memory Storage (Default, Zero Deps)

```rust
use qdata::storage::{StorageFactory, StorageBackend, StorageConfig};

let config = StorageConfig::default(); // Memory backend
let storage = StorageFactory::create(&config)?;

storage.write_bars(&bars).await?;
let read_bars = storage.read_bars("AAPL", Timeframe::Day1, &Default::default()).await?;
```

### Parquet Storage (Columnar, Partitioned, Compressed)

```rust
use qdata::storage::{StorageFactory, StorageBackend, StorageConfig, PartitionStrategy};
use std::path::PathBuf;

let config = StorageConfig {
    backend: StorageBackend::Parquet,
    path: Some("/data/market".to_string()),
    partition_by: PartitionStrategy::SymbolTimeframeDate,
    compression: Some("zstd".to_string()),
    max_rows_per_partition: 100_000,
    wal: false,
};

let storage = StorageFactory::create(&config)?;
storage.write_bars(&bars).await?;
```

### DuckDB Storage (Embedded OLAP, SQL Queries)

```rust
use qdata::storage::{StorageFactory, StorageBackend, StorageConfig};

let config = StorageConfig {
    backend: StorageBackend::DuckDB,
    path: Some("/data/market.duckdb".to_string()),
    ..Default::default()
};

let storage = StorageFactory::create(&config)?;
storage.write_bars(&bars).await?;

// Query with SQL
let conn = storage.get_connection()?;
let mut stmt = conn.prepare("SELECT * FROM bars WHERE symbol = ? AND timeframe = ?")?;
let rows = stmt.query_map(["AAPL", "1d"], |row| { /* ... */ })?;
```

---

## Data Validation

```rust
use qdata::validation::{DataValidator, ValidationConfig, OutlierMethod};
use qdata::types::Timeframe;

let validator = DataValidator::with_config(ValidationConfig {
    check_ohlc: true,           // High >= Open/Close, Low <= Open/Close
    check_gaps: true,           // Detect missing bars
    check_outliers: true,       // Statistical outlier detection
    check_duplicates: true,     // Detect duplicate timestamps
    check_ordering: true,       // Ensure chronological order
    outlier_method: OutlierMethod::IQR,  // IQR, ZScore, or ModifiedZScore
    iqr_multiplier: 1.5,
    zscore_threshold: 3.0,
    min_quality_score: 0.95,
    ..Default::default()
});

let quality = validator.validate_bars(&bars, "AAPL", Timeframe::Minute1)?;
println!("Quality: {:.1}% ({}/{} valid)",
    quality.quality_score * 100.0,
    quality.valid_records, quality.total_records);
```

### Validation Metrics

```rust
use qdata::types::DataQuality;

let quality = validator.validate_bars(&bars, "AAPL", Timeframe::Minute1)?;

println!("Total:      {}", quality.total_records);
println!("Valid:      {}", quality.valid_records);
println!("Invalid:    {}", quality.invalid_records);
println!("Gaps:       {}", quality.missing_records);
println!("Duplicates: {}", quality.duplicate_records);
println!("Out of order: {}", quality.out_of_order_records);
println!("Score:      {:.2}%", quality.quality_score * 100.0);
```

---

## Core Types

### Price & Volume (Fixed-Precision, 8 Decimal Places)

```rust
use qdata::types::{Price, Volume};

let price = Price::from_f64(123.45678901);
let volume = Volume::from_f64(1000.5);

println!("{}", price);  // "123.45678901"
println!("Raw: {}", price.raw());  // 12345678901

// Arithmetic
let mid = (bid + ask) / 2;
let notional = price * volume;
```

### Timeframes

```rust
use qdata::types::Timeframe;
use std::str::FromStr;

let tf = Timeframe::Minute1;
let tf = "1h".parse::<Timeframe>()?;  // From string

println!("Name: {}", tf.name());  // "1h"
println!("Seconds: {:?}", tf.as_seconds());  // Some(3600)
println!("Intraday: {}", tf.is_intraday());  // true
```

### Market Data Structures

```rust
use qdata::types::{Bar, Tick, Quote, OrderBook, MarketEvent, SymbolInfo, AssetClass, TimeRange};

// OHLCV Bar
let bar = Bar::new(symbol, exchange, timeframe, timestamp, open, high, low, close, volume);

// Tick/Trade
let tick = Tick::new(symbol, exchange, timestamp, price, volume, direction);

// Quote (Bid/Ask)
let quote = Quote::new(symbol, exchange, timestamp, bid_price, bid_vol, ask_price, ask_vol);

// Order Book
let order_book = OrderBook::new(symbol, exchange, timestamp, bids, asks);

// Unified streaming event
match event {
    MarketEvent::Bar(bar) => ...,
    MarketEvent::Tick(tick) => ...,
    MarketEvent::Quote(quote) => ...,
    MarketEvent::OrderBook(ob) => ...,
    MarketEvent::Heartbeat { provider, timestamp } => ...,
    MarketEvent::Error { provider, message, timestamp } => ...,
}
```

---

## Configuration File (TOML)

```toml
# config.toml
[providers.yahoo]
enabled = true
timeout_seconds = 30
max_retries = 3

[providers.alpha_vantage]
enabled = true
api_key = "YOUR_API_KEY"
timeout_seconds = 30
max_retries = 3
rate_limit = { max_requests = 5, window_seconds = 60 }

[storage]
backend = "parquet"
path = "/data/market"
partition_by = "symbol_timeframe_date"
compression = "zstd"
max_rows_per_partition = 100000

[validation]
check_ohlc = true
check_gaps = true
check_outliers = true
outlier_method = "iqr"
min_quality_score = 0.95
```

```rust
let config = qdata::config::load_config_from_file(&"config.toml".into())?;
```

---

## Module Structure

```
qdata/
├── config/                  # Configuration
│   ├── DataConfig           # Main configuration
│   ├── DataConfigBuilder    # Fluent builder
│   ├── ProviderConfig       # Provider settings
│   ├── StorageConfig        # Storage settings
│   └── ValidationConfig     # Validation settings
│
├── error/                   # Error types
│   ├── DataError            # Comprehensive error enum
│   └── Result               # Type alias
│
├── providers/               # Market data providers
│   ├── DataProvider         # Core trait
│   ├── ProviderRegistry     # Multi-provider management
│   ├── ProviderFactory      # Provider creation
│   ├── yahoo/               # Yahoo Finance (free)
│   ├── binance/             # Binance public (free)
│   ├── coinbase/            # Coinbase public (free)
│   ├── alpha_vantage/       # Alpha Vantage (5/min free)
│   ├── polygon/             # Polygon.io (5/min free)
│   ├── twelve_data/         # Twelve Data (800/min free)
│   └── mock/                # Mock provider for testing
│
├── storage/                 # Time-series storage
│   ├── TimeSeriesStorage    # Core trait
│   ├── StorageFactory       # Backend creation
│   ├── memory/              # In-memory (default)
│   ├── parquet/             # Parquet files
│   └── duckdb/              # DuckDB embedded
│
├── types/                   # Core data types
│   ├── Price / Volume       # Fixed-precision (i64, 8dp)
│   ├── Timeframe            # Tick to Month
│   ├── Bar / Tick / Quote   # Market data
│   ├── OrderBook            # Level 2 book
│   ├── MarketEvent          # Unified streaming
│   ├── SymbolInfo           # Symbol metadata
│   ├── TimeRange            # Query ranges
│   └── DataQuality          # Validation metrics
│
└── validation/              # Data validation
    ├── DataValidator        # Main validator
    ├── ValidationConfig     # Configuration
    └── OutlierMethod        # IQR, ZScore, ModifiedZScore
```

---

## Feature Flags

```toml
# Minimal (only std)
qdata = { version = "0.1", default-features = false }

# Default (Yahoo, Binance, Coinbase, Memory)
qdata = "0.1"

# Free providers only
qdata = { version = "0.1", features = ["provider-yahoo", "provider-binance", "provider-coinbase"] }

# With keyed providers
qdata = { version = "0.1", features = ["provider-alpha_vantage", "provider-polygon", "provider-twelve_data"] }

# With Parquet storage
qdata = { version = "0.1", features = ["storage-parquet"] }

# With DuckDB storage
qdata = { version = "0.1", features = ["storage-duckdb"] }

# Full features
qdata = { version = "0.1", features = [
    "provider-yahoo", "provider-binance", "provider-coinbase",
    "provider-alpha_vantage", "provider-polygon", "provider-twelve_data",
    "storage-parquet", "storage-duckdb", "mock"
]}
```

---

## Testing

```bash
# Run all tests
cargo test

# Run with specific features
cargo test --features "provider-alpha_vantage storage-parquet"

# Run property-based tests
cargo test --features proptest
```

---

## Documentation

- **API Documentation**: [docs.rs/qdata](https://docs.rs/qdata)
- **Crates.io**: [crates.io/crates/qdata](https://crates.io/crates/qdata)
- **Repository**: [github.com/xylium117/quanteon](https://github.com/xylium117/quanteon)

---

## Integration with Quanteon Ecosystem

| Crate           | Purpose                                                 |
| --------------- | ------------------------------------------------------- |
| **quantcore**   | RNG, distributions, stats, correlation                  |
| **qdata**       | Market data providers, storage, validation (this crate) |
| **qallocation** | Portfolio optimization, risk models                     |
| **qexec**       | Backtesting, execution models, transaction costs        |
| **qalibrate**   | Model calibration, parameter estimation                 |
| **qvizz**       | Visualization (charts, plots, dashboards)               |
| **qnt**         | CLI for all Quanteon functionality                      |

---

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Make your changes
4. Run tests: `cargo test`
5. Run lints: `cargo clippy -- -D warnings`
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

If you use qdata in academic work, please cite:

```bibtex
@software{qdata,
  title = {qdata: Market Data Providers, Time-Series Storage, and Validation},
  author = {Ayushman Sarkar},
  year = {2026},
  url = {https://github.com/xylium117/quanteon},
  version = {0.1.0}
}
```

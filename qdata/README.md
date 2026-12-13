# qdata

Market data ingestion, validation, storage, and point-in-time Data Fabric for the Quanteon Rust ecosystem.

## Capabilities

- **Providers (`providers`)**: Yahoo Finance, Binance, Coinbase, Alpha Vantage, Polygon.io, Twelve Data, and deterministic `MockProvider` (feature-gated).
- **Storage (`storage`)**: In-memory, Parquet, and DuckDB time-series storage backends.
- **Validation (`validation`)**: OHLC consistency, gap detection, duplicate checks, and statistical outlier detection.
- **Data Fabric (`fabric`)**:
  - Multi-source priority-ranked bar unification (`unify_bars_by_priority`).
  - Microstructure cleaning: Brownlees–Gallo tick outlier filter (`brownlees_gallo_filter`), Lee–Ready trade direction (`lee_ready_classify`), forward-fill missing bars (`forward_fill_bars`), and backward split adjustment (`backward_adjust_splits`).
  - Bitemporal alternative data store (`BitemporalAltStore`) preventing look-ahead bias via `as_of_time` queries.
  - Deterministic synthetic generators: GBM, Merton jump-diffusion, Hawkes self-exciting process, and Politis–Romano stationary block bootstrap.
  - Point-in-Time binary-search `FeatureStore` (`get_as_of`).

## Usage

```toml
[dependencies]
qdata = "0.1.3"
```

```rust
use qdata::fabric::{brownlees_gallo_filter, generate_synthetic_gbm, FeatureStore};

let prices = generate_synthetic_gbm(100.0, 0.06, 0.20, 1.0 / 252.0, 100, 42);
let clean_mask = brownlees_gallo_filter(&prices, 2, 1.0);
assert_eq!(clean_mask.len(), prices.len());

let mut fs = FeatureStore::new();
fs.put("AAPL", "mom20", 1000, 0.045);
assert_eq!(fs.get_as_of("AAPL", "mom20", 1500), Some(0.045));
```

## Testing

```bash
cargo test -p qdata
```

## License

MIT — Copyright (c) 2026 Ayushman Sarkar.

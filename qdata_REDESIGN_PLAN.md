# qdata Redesign Plan

## Context

The current qdata crate has grown complex with many providers, storage backends, and tight local dependencies. The goal is to rebuild from scratch with:

- **quantcore from crates.io** (not local path)
- **Only free-tier providers** (no paid APIs required)
- **Clean architecture** following boring-by-default principles
- **Minimal dependencies** - only what's needed
- **Independent crate** - no local path dependencies

## Design Decisions (6-Step Process)

### Step 1: Context Classification

**Component**: Market data ingestion library (library crate, not a service)

- **Latency budget**: Varies by provider (HTTP: 100-500ms, WS: <50ms)
- **Failure mode**: Provider errors, rate limits, network issues - all retryable with backoff
- **Concurrency**: Async, multiple providers can be used simultaneously
- **Load**: Low to moderate (typically <100 req/s per provider)

### Step 2: Data Model

**Core Entities**:

- `Bar` (OHLCV) - immutable once created
- `Tick` (trade) - immutable
- `Quote` (bid/ask) - immutable
- `OrderBook` - snapshot at point in time
- `SymbolInfo` - metadata about instruments

**Invariants** (enforced at type level):

- Price/Volume use fixed-point (i64 with 8 decimal places)
- OHLC consistency: high >= open,close and low <= open,close
- Timestamp ordering for time series
- Symbol format validated per provider

### Step 3: Failure Modes

| Failure                        | Detection         | Recovery                                    |
| ------------------------------ | ----------------- | ------------------------------------------- |
| Provider HTTP error (5xx, 429) | Status code       | Exponential backoff + jitter, max 3 retries |
| Provider HTTP error (4xx)      | Status code       | Non-retryable, return error immediately     |
| Network timeout                | Timeout error     | Retry with backoff                          |
| Rate limit exceeded            | 429 or header     | Respect retry-after, backoff                |
| Invalid symbol                 | Provider response | Validate client-side first                  |
| Data validation failure        | Validator         | Log warning, skip invalid bar               |
| WebSocket disconnect           | Connection close  | Auto-reconnect with backoff                 |

### Step 4: Authorization

- **Public providers** (Yahoo, Binance public, Coinbase public): No auth needed
- **Free-tier API keys** (Alpha Vantage, Polygon, Twelve Data): Optional API key in config
- **No user auth** - this is a data library, not a user-facing service
- **Multi-tenancy**: Not applicable (library crate)

### Step 5: Idempotence & Concurrency

- **Read operations**: Naturally idempotent
- **WebSocket subscriptions**: Reconnect logic handles duplicate messages via sequence numbers
- **Storage writes**: Upsert by (symbol, timeframe, timestamp) - natural idempotency key
- **Concurrent providers**: Each provider independent, no shared state

### Step 6: Observability

- **Logs**: Structured (tracing), provider name, operation, latency, errors
- **Metrics**: Request count, error rate, latency (p50/p95/p99) per provider
- **Health**: Provider health check endpoint (ping REST API)

## Architecture

```
qdata/
├── src/
│   ├── lib.rs              # Public API re-exports
│   ├── error.rs            # Error types
│   ├── types.rs            # Core types (Bar, Tick, Quote, OrderBook, etc.)
│   ├── validation.rs       # Data validation
│   ├── providers/
│   │   ├── mod.rs          # Provider trait, registry, factory
│   │   ├── yahoo.rs        # Yahoo Finance (free, no key)
│   │   ├── binance.rs      # Binance public (free, no key for market data)
│   │   ├── coinbase.rs     # Coinbase public (free, no key)
│   │   ├── alpha_vantage.rs # Alpha Vantage (free tier: 5 req/min)
│   │   ├── polygon.rs      # Polygon (free tier: 5 req/min, needs key)
│   │   ├── twelve_data.rs  # Twelve Data (free tier: 800 req/min, needs key)
│   │   └── mock.rs         # Mock provider for testing
│   ├── storage/
│   │   ├── mod.rs          # Storage trait + implementations
│   │   ├── memory.rs       # In-memory storage (default, no deps)
│   │   ├── parquet.rs      # Parquet file storage (optional feature)
│   │   └── duckdb.rs       # DuckDB storage (optional feature)
│   └── config.rs           # Configuration types
```

## Provider Selection (Free Only)

| Provider      | Free Tier   | Auth    | Data Types                             | WebSocket |
| ------------- | ----------- | ------- | -------------------------------------- | --------- |
| Yahoo Finance | Unlimited   | None    | Bars, Quotes, Search                   | No        |
| Binance       | Unlimited   | None    | Bars, Ticks, Quotes, OrderBook, Trades | Yes       |
| Coinbase      | Unlimited   | None    | Bars, Ticks, Quotes, OrderBook         | Yes       |
| Alpha Vantage | 5 req/min   | API Key | Bars, Quotes, Fundamentals             | No        |
| Polygon.io    | 5 req/min   | API Key | Bars, Ticks, Quotes, Trades            | Yes       |
| Twelve Data   | 800 req/min | API Key | Bars, Quotes, Fundamentals             | Yes       |

**Excluded**: IBKR (requires account), IEX (paid), Quandl (paid), paid tiers of above

## Storage Strategy (Boring by Default)

1. **Default**: In-memory (`HashMap` + `DashMap`) - zero deps, fast, good for backtesting
2. **Optional**: Parquet files (partitioned by symbol/date) - for persistence
3. **Optional**: DuckDB - for analytical queries on persisted data
4. **No**: TimescaleDB, InfluxDB, QuestDB, Redis - too heavy for a library

## Dependencies (Minimal)

**Required**:

- `quantcore` (from crates.io, feature `serde`)
- `async-trait`, `tokio`, `reqwest`, `serde`, `chrono`, `uuid`, `thiserror`, `anyhow`
- `tracing`, `url`, `tokio-tungstenite` (for WS providers)

**Optional features**:

- `parquet` → `arrow`, `parquet`, `object_store`
- `duckdb` → `duckdb`
- `provider-alpha_vantage`, `provider-polygon`, `provider-twelve_data` (need API keys)

## Breaking Changes from Current

1. **Remove local `quantcore` path dependency** → use crates.io
2. **Remove complex storage backends** (TimescaleDB, InfluxDB, QuestDB, Redis)
3. **Remove IBKR provider** (requires paid account)
4. **Simplify provider trait** - fewer methods, more focused
5. **Unify config** - single `DataConfig` with provider configs
6. **Remove `BaseProvider` boilerplate** - use composition instead

## Implementation Phases

### Phase 1: Core Types & Error Handling

- [ ] `types.rs` - Bar, Tick, Quote, OrderBook, SymbolInfo, Timeframe, Price, Volume
- [ ] `error.rs` - DataError with retryable classification
- [ ] `validation.rs` - DataValidator for OHLC, gaps, outliers

### Phase 2: Provider Infrastructure

- [ ] `providers/mod.rs` - DataProvider trait, Registry, Factory
- [ ] `providers/yahoo.rs` - Yahoo Finance implementation
- [ ] `providers/binance.rs` - Binance public implementation
- [ ] `providers/coinbase.rs` - Coinbase public implementation

### Phase 3: Free-Tier Keyed Providers

- [ ] `providers/alpha_vantage.rs` - Alpha Vantage (5 req/min free)
- [ ] `providers/polygon.rs` - Polygon.io (5 req/min free)
- [ ] `providers/twelve_data.rs` - Twelve Data (800 req/min free)

### Phase 4: Storage

- [ ] `storage/mod.rs` - TimeSeriesStorage trait
- [ ] `storage/memory.rs` - In-memory implementation
- [ ] `storage/parquet.rs` - Parquet files (feature-gated)
- [ ] `storage/duckdb.rs` - DuckDB (feature-gated)

### Phase 5: Config & Integration

- [ ] `config.rs` - Configuration with feature-gated providers
- [ ] `lib.rs` - Public API exports
- [ ] Tests for each provider (mock-based)
- [ ] Example usage

### Phase 6: Verification

- [ ] `cargo check --workspace`
- [ ] `cargo test -p qdata`
- [ ] Verify no local path dependencies

## Config Example

```toml
# Cargo.toml features
qdata = { version = "0.1", features = ["parquet", "duckdb", "provider-alpha_vantage", "provider-polygon"] }

# Runtime config (DataConfig)
providers:
  yahoo: {}
  binance: {}
  coinbase: {}
  alpha_vantage:
    api_key: "YOUR_KEY"
    premium: false
  polygon:
    api_key: "YOUR_KEY"
  twelve_data:
    api_key: "YOUR_KEY"
storage:
  type: "memory"  # or "parquet", "duckdb"
validation:
  enabled: true
  check_gaps: true
  check_ohlc: true
```

## Verification Criteria

1. ✅ `cargo check -p qdata` passes
2. ✅ No `path = "../quantcore"` in Cargo.toml
3. ✅ Only free providers included
4. ✅ Optional features for paid/heavy dependencies
5. ✅ In-memory storage works without external deps
6. ✅ Provider trait is clean and minimal
7. ✅ All types use fixed-point Price/Volume
8. ✅ Validation catches OHLC errors, gaps, outliers

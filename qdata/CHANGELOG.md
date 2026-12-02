# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.2] - 2026-12-02

### Fixed

- Cleaned up unused imports, unused loop variables, and dead-code warnings in `providers::mock`

## [0.1.1] - 2026-11-30

### Fixed

- Update quantcore dependency to 0.2.3 (fixes docs.rs build failure)
- Remove redundant `homepage` field from Cargo.toml (fixes docs.rs warning)

## [Unreleased]

### Added

- Initial release of qdata crate
- Market data providers: Yahoo Finance, Binance, Coinbase (free), Alpha Vantage, Polygon.io, Twelve Data (free tier)
- Time-series storage: Memory (default), Parquet, DuckDB
- Data validation: OHLC checks, gap detection, outlier detection (IQR, Z-score, Modified Z-score)
- Fixed-precision Price/Volume types (i64 with 8 decimal places)
- Async trait-based provider architecture with rate limiting and retry logic
- Configuration via builder patterns and TOML files
- Mock provider for testing

## [0.1.0] - 2026-11-30

### Added

- **Core Types**: Price, Volume, Timeframe, Bar, Tick, Quote, OrderBook, MarketEvent, SymbolInfo, TimeRange, DataQuality, PaginationParams
- **Providers**:
  - Yahoo Finance: REST API, free, no API key, equities/ETFs/crypto/forex/futures/options
  - Binance: REST + WebSocket, free public API, crypto spot/futures
  - Coinbase: REST + WebSocket, free public API, crypto spot
  - Alpha Vantage: REST, 5 req/min free tier, requires API key
  - Polygon.io: REST + WebSocket, 5 req/min free tier, requires API key
  - Twelve Data: REST + WebSocket, 800 req/min free tier, requires API key
  - Mock: Configurable mock provider for testing
- **Storage**:
  - Memory: In-memory DashMap + BTreeMap, zero dependencies (default)
  - Parquet: Columnar file storage with partitioning and compression
  - DuckDB: Embedded OLAP database with SQL support
- **Validation**:
  - OHLC consistency checks
  - Gap detection with configurable multipliers
  - Outlier detection: IQR, Z-score, Modified Z-score (median/MAD)
  - Duplicate timestamp detection
  - Timestamp ordering validation
  - Quality scoring (0.0-1.0)
- **Configuration**:
  - DataConfig with builder pattern
  - ProviderConfig with rate limiting
  - StorageConfig with partitioning strategies
  - ValidationConfig with all validation options
  - TOML file loading/saving
- **Error Handling**:
  - Comprehensive DataError enum with retryable classification
  - From implementations for reqwest, tungstenite, serde_json, io
- **Features**:
  - Feature-gated providers and storage backends
  - Default features: yahoo, binance, coinbase, memory storage
  - No local path dependencies (all from crates.io)

### Fixed

- DataProvider trait dyn compatibility via module structure
- PaginationParams Copy derive issue (Option<String> field)
- QueryOptions conflicting Default derive
- ValidationConfig Serialize/Deserialize bounds
- Memory storage DashMap entry lifetime issues
- Box::pin wrapping for WebSocket streams
- Timeframe Ord derive for sorting
- TimeRange validation logic
- Double-counting in validation checks (using HashSet for invalid indices)

### Dependencies

- quantcore 0.2.3 (from crates.io)
- async-trait, thiserror, anyhow
- serde, serde_json, serde_with
- tokio, tokio-stream, tokio-util, futures, bytes
- reqwest, tokio-tungstenite, tungstenite
- governor, dashmap, chrono, uuid, url
- config, figment, toml
- tracing, tracing-subscriber, metrics, metrics-exporter-prometheus
- parking_lot, arc-swap, once_cell, lru
- ring, base64, percent-encoding, hex, flate2, async-compression
- hmac, sha2
- Optional: arrow, parquet, object_store, duckdb, rand, rand_chacha

# Changelog — qdata

All notable changes to **qdata** are documented in this file.

## [Unreleased]

## [1.0.0] - 2026-12-13

- **v1.0.0 Release**: Unified workspace version bump to 1.0.0 across all Rust crates and TypeScript packages.


### Features

- feat(core): implement Phase 5 advanced computational methods and align workspace checks (`0b140fdc`)

### Bug Fixes

- fix: Remove unused TimeZone import after chrono 0.4 API fix; fix deny.toml unsound field (`96443956`)
- fix: Security workflow and chrono 0.4 API compatibility (`2b5555ac`)
- fix: CI workflow fixes for Windows builds (`5ab933c8`)
- fix: resolve cargo fmt issues and fix deny.toml configuration (`fa2644df`)
- fix: resolve clippy bind_instead_of_map in twelve_data.rs and field_reassign_with_default in duckdb.rs (`1a87452e`)
- fix: add TimeZone import for chrono timestamp_nanos in parquet.rs and polygon.rs (`5eb186a4`)
- fix: resolve clippy errors and workflow issues (`ba910ea5`)
- fix: address CI workflow failures (`8ffe7389`)
- fix: export RNG State types for serialization bench; remove unused imports; fix cargo deny --workspace flag (`4242cb48`)
- fix: add TimeZone import for chrono 0.4 timestamp_nanos API; add tempfile dev-dep for integration tests (`3a2dd5a2`)
- fix: use chrono 0.4 Utc::timestamp_nanos API (`9c588bcd`)
- fix: qdata chrono 0.4 DateTime API compatibility (`e206d304`)
- fix: polygon.rs unwrap_or -> unwrap_or_else for DateTime::from_timestamp_nanos (`8fa49e79`)
- fix: clippy fixes for qdata providers and parquet storage (`f4a5f5be`)
- fix: resolve CI errors for full build on Rust 1.82 (`94322863`)
- fix: resolve remaining CI build failures in qdata crate (`4facd24f`)
- fix: resolve remaining CI issues in qdata crate (`ba25a7af`)
- fix: resolve CI failures in qdata crate (`a4c288ec`)
- fix: use 1mo for month timeframe to avoid conflict with 1m minute (`6b5af791`)
- fix: move dev-dependency imports to test-only cfg in quantcore (`1bd7bf1a`)
- fix: convert let chains to nested ifs for Rust 2021 compatibility (`e30db351`)
- fix: change qdata edition to 2021 for Rust 1.80 compatibility (`dbce7d16`)
- fix: all CI issues - clippy, fmt, dependencies, security, workflows (`8bac7ef8`)
- fix: all CI issues (`9dcc52c6`)
- fix: syntax error in parquet.rs cfg attributes and formatting (`d2c9c244`)

### Documentation

- docs: publish to docs/quantcore and expand crate-level documentation (`add209c7`)

### Refactoring & Chores

- refactor(portfolio): remove OSQP dependency, use pure-Rust solvers (`fe874dd5`)

### Other

- qallocation: remove OSQP dependency, use pure-Rust solvers (`caa2038b`)
- fmt: format alpha_vantage.rs (`d0c83222`)
- fmt: apply cargo fmt (`90cac448`)
- fmt: apply cargo fmt to provider files (`a5c62c18`)
- fmt: apply cargo fmt (`20be8c0a`)

## [v0.5.0] - 2026-12-03

### Features

- feat(qdata): rewrite README in unified format; simplify Cargo.toml (`6b0cc3f8`)

### Refactoring & Chores

- chore(release): v0.5.0 — publish all crates to crates.io (`b3d56c1c`)

## [v0.4.0] - 2026-12-02

### Refactoring & Chores

- chore(release): v0.4.0 — add qnt CLI & qsim backtester, fix quantcore tests, bump versions (`c1dd99cb`)

## [v0.2.1] - 2026-11-30

### Bug Fixes

- fix: quantcore 0.2.3 - fix compilation errors in rng/seed.rs (`4cdb1b11`)

### Refactoring & Chores

- chore(qdata): release v0.1.1 with quantcore 0.2.3 (`470c9032`)
- chore: remove qdata_old, update quantcore LICENSE (`23a948e5`)

## [v0.2.0] - 2026-11-30

### Bug Fixes

- fix(release.yml): fix invalid ${{ ...#v }} syntax in expressions (`23d35523`)

### Refactoring & Chores

- refactor: rename quanteon-data to qdata (`40aa7864`)

### Other

- qdata v0.1.0: Initial release of market data ingestion layer (`aafe4726`)
- qdata: rebuild from scratch with quantcore from crates.io (`40f84586`)

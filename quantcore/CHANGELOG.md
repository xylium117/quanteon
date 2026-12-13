# Changelog — quantcore

All notable changes to **quantcore** are documented in this file.

## [Unreleased]

## [1.0.0] - 2026-12-13

- **v1.0.0 Release**: Unified workspace version bump to 1.0.0 across all Rust crates and TypeScript packages.


### Bug Fixes

- fix(quantcore): seed ks_test RNG and gate serde import behind feature (`d0962cea`)
- fix(quantcore): allow unknown_lints for clippy::chunks_exact_to_as_chunks on Rust 1.89 (`f1eb147d`)
- fix(quantcore): resolve clippy::needless_range_loop in chacha.rs (`a2e4b230`)
- fix: CI workflow fixes for Windows builds (`5ab933c8`)
- fix: remove unused serde_json optional dependency from quantcore (`2d4d7d86`)
- fix: export RNG State types for serialization bench; remove unused imports; fix cargo deny --workspace flag (`4242cb48`)
- fix: move dev-dependency imports to test-only cfg in quantcore (`1bd7bf1a`)
- fix: convert let chains to nested ifs for Rust 2021 compatibility (`e30db351`)
- fix: change quantcore edition to 2021 for Rust 1.80 compatibility (`f478c151`)
- fix: all CI issues - clippy, fmt, dependencies, security, workflows (`8bac7ef8`)
- fix: formatting after clippy fixes (`19bc3583`)
- fix: all CI issues (`9dcc52c6`)
- fix: syntax error in parquet.rs cfg attributes and formatting (`d2c9c244`)

### Documentation

- docs: publish to docs/quantcore and expand crate-level documentation (`add209c7`)

### Refactoring & Chores

- refactor(portfolio): remove OSQP dependency, use pure-Rust solvers (`fe874dd5`)

### Other

- qallocation: remove OSQP dependency, use pure-Rust solvers (`caa2038b`)

## [v0.5.0] - 2026-12-03

### Features

- feat(quantcore): rewrite README in unified format; fix test compilation; edition 2021 (`bb94b6a3`)

### Refactoring & Chores

- chore(release): v0.5.0 — publish all crates to crates.io (`b3d56c1c`)

## [v0.4.0] - 2026-12-02

### Refactoring & Chores

- chore(release): v0.4.0 — add qnt CLI & qsim backtester, fix quantcore tests, bump versions (`c1dd99cb`)

## [v0.2.1] - 2026-11-30

### Bug Fixes

- fix: quantcore 0.2.3 - fix compilation errors in rng/seed.rs (`4cdb1b11`)

### Refactoring & Chores

- chore: remove qdata_old, update quantcore LICENSE (`23a948e5`)

## [v0.2.0] - 2026-11-30

### Bug Fixes

- fix: reduce keywords to 5 for crates.io (`5add0938`)

### Documentation

- docs: add README, LICENSE, CHANGELOG for quantcore v0.2.0 (`f8b7290a`)

### Refactoring & Chores

- chore: release v0.2.2 - remove CI badge from README (`f2b3e2be`)
- chore: release v0.2.1 - add README, LICENSE, CHANGELOG (`49650e4a`)

## [v0.1.1] - 2026-11-29

### Features

- feat(quantcore): finalize v0.2.0 with benchmarks, docs, and warning fixes (`3e23a823`)

### Bug Fixes

- fix: use edition 2024 (2026 not yet available) (`346bb0d6`)

## [v0.1.0] - 2026-11-29

### Features

- feat: rename quanteon-core to quantcore and restructure test suite (`0176698f`)

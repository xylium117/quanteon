# Changelog — qallocation

All notable changes to **qallocation** are documented in this file.

## [Unreleased]

## [1.0.0] - 2026-12-13

- **v1.0.0 Release**: Unified workspace version bump to 1.0.0 across all Rust crates and TypeScript packages.


### Bug Fixes

- fix: suppress unused crate dependencies in parity_tests (`1dda12f4`)
- fix(clippy): replace useless vec! with arrays (`afb810c9`)
- fix: Pin transitive deps for Rust 1.75 MSRV; patch ar_archive_writer to edition 2021 (`b3b8c9f2`)
- fix: Use from_column_iter for upper triangular P matrix in OSQP (`2a07d464`)
- fix: Fix test workflow issues (`8a07d2f6`)
- fix: Fix clippy errors in qallocation/solvers.rs (`5e0ecf7f`)
- fix: Add allow(dead_code) to build_constraint_matrices in qallocation (`ad9d1b8a`)
- fix: Fix OSQP 1.0.1 API - lifetime and borrow issues for documentation build (`d932b46c`)
- fix: Fix OSQP 1.0.1 API for documentation build (`907c9fe6`)
- fix: OSQP 1.0.1 API compatibility for documentation build (`76bda9bb`)
- fix: OSQP API compatibility and Windows CI environment variables (`6222be87`)
- fix: CI workflow fixes for Windows builds (`5ab933c8`)
- fix: multiple CI fixes - ADMMSolver from_rows, Axum routes, WASM wasm-opt, cargo-audit ignore, Windows OpenBLAS (`d6a95f32`)
- fix: update OSQPSolver for osqp 1.0.1 API; fix Windows CI cmake generator (`430d8dff`)
- fix: update OSQPSolver for osqp 1.0.1 API (`60c677e6`)
- fix: resolve osqp CscMatrix API for full feature builds (`0da28689`)
- fix: resolve osqp feature compilation errors in ADMMSolver and OSQPSolver (`125caf3a`)
- fix: resolve type mismatch in ADMMSolver build_standard_constraints for osqp feature (`18b975e9`)
- fix: resolve duplicate method definitions in ADMMSolver for osqp feature (`67ef17d8`)
- fix: all CI issues - clippy, fmt, dependencies, security, workflows (`8bac7ef8`)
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

- feat(qallocation): rewrite README; fix solver warnings; edition 2021 (`8589425b`)

### Refactoring & Chores

- chore(release): v0.5.0 — publish all crates to crates.io (`b3d56c1c`)

## [v0.4.2] - 2026-12-02

### Refactoring & Chores

- chore(release): v0.4.2 - rename qsim to qexec and pin crate versions (`805bd8c5`)

## [v0.4.1] - 2026-12-02

### Documentation

- docs: update READMEs for qsim, qnt, qallocation (`cc2fdd45`)

## [v0.4.0] - 2026-12-02

### Bug Fixes

- fix: update categories for crates.io (`b9b7f1df`)

### Refactoring & Chores

- chore(release): v0.4.0 — add qnt CLI & qsim backtester, fix quantcore tests, bump versions (`c1dd99cb`)

## [v0.3.0] - 2026-12-01

### Features

- feat: add qallocation crate v0.1.0 (`a0777139`)

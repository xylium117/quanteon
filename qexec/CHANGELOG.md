# Changelog — qexec

All notable changes to **qexec** are documented in this file.

## [Unreleased]

## [1.0.0] - 2026-12-13

- **v1.0.0 Release**: Unified workspace version bump to 1.0.0 across all Rust crates and TypeScript packages.


### Bug Fixes

- fix(clippy): replace useless vec! with arrays (`afb810c9`)
- fix: all CI issues - clippy, fmt, dependencies, security, workflows (`8bac7ef8`)
- fix: all CI issues (`9dcc52c6`)
- fix: syntax error in parquet.rs cfg attributes and formatting (`d2c9c244`)

### Documentation

- docs: publish to docs/quantcore and expand crate-level documentation (`add209c7`)

### Refactoring & Chores

- ci: fix nextest JUnit XML generation, remove workflow comments (`30753d8c`)
- refactor(portfolio): remove OSQP dependency, use pure-Rust solvers (`fe874dd5`)

### Other

- qallocation: remove OSQP dependency, use pure-Rust solvers (`caa2038b`)

## [v0.5.0] - 2026-12-03

### Features

- feat(qexec): rewrite README; fix unused imports; simplify Cargo.toml (`df8909a8`)

### Refactoring & Chores

- chore(release): v0.5.0 — publish all crates to crates.io (`b3d56c1c`)

## [v0.4.2] - 2026-12-02

### Refactoring & Chores

- chore(release): v0.4.2 - rename qsim to qexec and pin crate versions (`805bd8c5`)

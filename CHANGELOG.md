# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.1] - 2026-11-30

### api

#### Fixed

- update MSRV to 1.80 for edition2024 support ([7e9aafb])

### qdata

#### Fixed

- update quantcore dependency to 0.2.3 (fixes docs.rs build failure) ([470c903])
- fix compilation errors in rng/seed.rs ([4cdb1b1])
- remove qdata_old, update quantcore LICENSE ([23a948e])

### distributions

#### Added

- add exponential distribution support ([bd6f67a] (distributions)) Closes [#11](https://github.com/quanteon/quanteon/issues/11)

## [0.1.0] - 2026-11-25

### api

#### Added

- add REST endpoints for portfolio optimization ([aa155e3] (api)) Closes [#7](https://github.com/quanteon/quanteon/issues/7)

### backtest

#### Added

- add event-driven backtest engine ([f6ef34f] (backtest)) Closes [#10](https://github.com/quanteon/quanteon/issues/10)

### calibration

#### Added

- add MLE estimation for Heston model ([525c371] (calibration)) Closes [#6](https://github.com/quanteon/quanteon/issues/6)

### cli

#### Added

- add portfolio optimize command ([ed57240] (cli)) Closes [#8](https://github.com/quanteon/quanteon/issues/8)

### compute

#### Changed

- optimize Monte Carlo simulation kernel ([983cb34] (compute))

### core

#### Internal

- initial commit ([e01766b])

### data

#### Added

- add Yahoo Finance provider ([29cb5d7] (data)) Closes [#4](https://github.com/quanteon/quanteon/issues/4)

### distributions

#### Added

- add normal distribution support ([75720c7] (distributions)) Closes [#1](https://github.com/quanteon/quanteon/issues/1)

### portfolio

#### Added

- implement HRP optimization ([23eada0] (portfolio)) Closes [#5](https://github.com/quanteon/quanteon/issues/5)

### rng

#### Fixed

- fix random number generator seed issue ([97e02e6] (rng)) Fixes [#2](https://github.com/quanteon/quanteon/issues/2)

### stats

#### Added

- add statistical test functions ([d9b452a] (stats)) Refs [#3](https://github.com/quanteon/quanteon/issues/3)

### viz

#### Added

- add distribution plot component ([1c3a1aa] (viz)) Closes [#9](https://github.com/quanteon/quanteon/issues/9)

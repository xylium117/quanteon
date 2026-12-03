# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added

- 33 chart types across 8 categories:
  - Distributions: Histogram, Density, ECDF, QQ Plot, Ridge
  - Scatter: Scatter, Hexbin, Marginal, Pairs
  - Time Series: Line, Area, Step, Candlestick, OHLC
  - Categorical: Bar, Grouped Bar, Stacked Bar, Diverging Bar
  - Statistical: Box, Violin, Boxen, Letter Value
  - Correlation: Heatmap, Correlogram, Network
  - 3D/Surface: Surface, Contour, Wireframe
  - Financial: Equity Curve, Drawdown, Greeks Surface, Payoff Diagram
  - Specialized: Sankey, Chord, Treemap, Sunburst, Parallel Coordinates
- `RenderSpec` builders for each chart type
- Chart type registry with automatic registration
- Data validation for chart-specific requirements

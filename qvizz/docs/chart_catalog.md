# QVizz Chart Catalog

QVizz provides **33 chart types** across **8 categories**, each with type-specific options and data requirements. All charts use the unified `ChartConfig` schema (see [Configuration Reference](backend_config_reference.md#configuration-reference)).

---

## Quick Reference

| Category                | Chart Types                                                                                                                 |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| **Statistical** (9)     | `histogram`, `density`, `box_plot`, `violin_plot`, `ridge_plot`, `qq_plot`, `pp_plot`, `ecdf`, `scatter_matrix`             |
| **Financial** (5)       | `payoff_diagram`, `greeks_surface`, `volatility_smile`, `volatility_surface`, `term_structure`                              |
| **Portfolio** (6)       | `correlation_heatmap`, `factor_exposure`, `risk_decomposition`, `attribution_waterfall`, `allocation`, `efficient_frontier` |
| **Time-Series** (6)     | `equity_curve`, `drawdown_underwater`, `rolling_metrics`, `regime_shading`, `multi_series_comparison`, `ohlcv`              |
| **General-Purpose** (7) | `line`, `area`, `scatter`, `bar`, `grouped_bar`, `stacked_bar`, `heatmap`                                                   |

---

## Statistical Charts (9)

### `histogram`

**Binned frequency or normalized density distribution**

**Data**: Single numeric array

```toml
[options]
bins = 50                 # Number of bins (default: auto Sturges)
normalized = true         # false = count, true = density (default: false)
range = [ -0.05, 0.05 ]   # Optional explicit range
missing_values = "drop"   # "drop" | "zero" | "interpolate"
```

### `density`

**Gaussian KDE curve (Silverman bandwidth or explicit)**

**Data**: Single numeric array

```toml
[options]
bandwidth = 0.005         # Explicit bandwidth (default: Silverman rule)
kernel = "gaussian"       # "gaussian" | "epanechnikov" | "triangular"
n_points = 200            # Evaluation grid points
normalized = true         # Area under curve = 1
missing_values = "drop"
```

### `box_plot`

**Five-number summary with 1.5x IQR whiskers and outliers**

**Data**: Single array or grouped by category

```toml
[options]
whisker_mult = 1.5        # IQR multiplier (default: 1.5)
notch = false             # Show notch for median CI
show_outliers = true      # Show outlier points
orientation = "vertical"  # "vertical" | "horizontal"
group_by = "category"     # Column name for grouping
```

### `violin_plot`

**Mirrored kernel density per group**

**Data**: Numeric values with categorical grouping

```toml
[options]
bandwidth = 0.01
scale = "area"            # "area" | "count" | "width"
show_box = true           # Overlay box plot
show_points = false       # Show raw data points
split_violins = false     # Split by hue (binary hue only)
```

### `ridge_plot`

**Vertically stacked density curves**

**Data**: Multiple series or grouped data

```toml
[options]
bandwidth = 0.01
overlap = 0.5             # Vertical overlap factor (0-1)
n_points = 200
fill_opacity = 0.7
sort_by = "mean"          # "mean" | "median" | "none"
```

### `qq_plot`

**Empirical vs theoretical normal quantiles**

**Data**: Single numeric array

```toml
[options]
distribution = "normal"   # "normal" | "t" | "gamma" | "beta"
fit_params = true         # Auto-fit distribution params
show_line = true          # Show reference line
confidence_band = 0.95    # Confidence envelope
```

### `pp_plot`

**Empirical vs theoretical normal CDF**

**Data**: Single numeric array

```toml
[options]
distribution = "normal"
fit_params = true
show_line = true
confidence_band = 0.95
```

### `ecdf`

**Empirical cumulative distribution function**

**Data**: Single numeric array

```toml
[options]
show_confidence = false
confidence_level = 0.95
complementary = false     # Show 1 - ECDF (survival function)
```

### `scatter_matrix`

**Pairwise scatter projection across numeric columns**

**Data**: Multi-column numeric data

```toml
[options]
diagonal = "density"      # "density" | "histogram" | "none"
upper = "scatter"         # "scatter" | "correlation" | "regression"
lower = "scatter"
max_vars = 10             # Max variables to plot
alpha = 0.5
```

---

## Financial Charts (5)

### `payoff_diagram`

**Option strategy payoff curves across spot prices**

**Data**: Strategy definition (JSON) or option chain

```toml
[options]
strategy = "bull_call_spread"  # See strategies below
spot_range = [ 80, 120 ]       # Spot price range
num_points = 200
show_breakevens = true
show_max_profit_loss = true
```

**Supported Strategies**:

- Single: `long_call`, `short_call`, `long_put`, `short_put`, `long_stock`, `short_stock`
- Spreads: `bull_call_spread`, `bear_call_spread`, `bull_put_spread`, `bear_put_spread`
- Complex: `straddle`, `strangle`, `butterfly`, `condor`, `collar`, `ratio_spread`
- Custom: Provide leg array with `{type, side, strike, quantity, premium}`

### `greeks_surface`

**Delta, Gamma, Vega, Theta, Rho across strike & expiry**

**Data**: Model parameters (Heston, Black-Scholes, etc.) or grid

```toml
[options]
greek = "delta"             # "delta" | "gamma" | "vega" | "theta" | "rho"
model = "heston"            # "black_scholes" | "heston" | "sabr"
strike_range = [ 80, 120 ]
expiry_range = [ 0.1, 2.0 ]
n_strikes = 30
n_expiries = 20
surface_type = "wireframe"  # "surface" | "wireframe" | "contour"
```

### `volatility_smile`

**Implied volatility across strikes per expiry**

**Data**: Option chain or calibrated model

```toml
[options]
expiries = [ 0.25, 0.5, 1.0 ]  # Years to expiry
model = "heston"                # "black_scholes" | "heston" | "sabr" | "market"
show_market = true              # Overlay market IV if available
moneyness_range = [ 0.8, 1.2 ]  # K/S range
```

### `volatility_surface`

**Implied volatility surface across strike & maturity**

**Data**: Option chain grid or calibrated model

```toml
[options]
model = "heston"
strike_range = [ 80, 120 ]
expiry_range = [ 0.1, 2.0 ]
n_strikes = 40
n_expiries = 25
surface_type = "surface"     # "surface" | "wireframe" | "contour"
interpolation = "bicubic"    # "bicubic" | "linear" | "nearest"
```

### `term_structure`

**Yield/volatility/forward curves across maturities**

**Data**: Term structure data (yields, forwards, vol)

```toml
[options]
curve_type = "yield"         # "yield" | "forward" | "volatility" | "discount"
interpolation = "cubic"      # "linear" | "cubic" | "monotone"
show_instruments = true      # Mark input instruments
extrapolation = "flat"       # "flat" | "linear" | "none"
```

---

## Portfolio Charts (6)

### `correlation_heatmap`

**Diverging correlation matrix (`rdbu`, `[-1, 1]`)**

**Data**: Multi-column returns or covariance matrix

```toml
[options]
method = "pearson"         # "pearson" | "spearman" | "kendall"
cluster = true             # Hierarchical clustering
annotate = true            # Show values in cells
min_max = [ -1, 1 ]        # Color scale range
dendrogram = true          # Show dendrogram
```

### `factor_exposure`

**Signed factor exposure bars**

**Data**: Factor model loadings (portfolio × factors)

```toml
[options]
factors = [ "Market", "Size", "Value", "Momentum", "Quality" ]
benchmark = "market"       # Normalize to benchmark
sort_by = "magnitude"      # "magnitude" | "alphabetical" | "none"
show_confidence = false
```

### `risk_decomposition`

**Asset risk contribution bars**

**Data**: Portfolio weights + covariance matrix

```toml
[options]
decomposition = "marginal" # "marginal" | "component" | "percentage"
sort_by = "contribution"   # "contribution" | "weight" | "alphabetical"
show_total = true
```

### `attribution_waterfall`

**Cumulative performance attribution waterfall**

**Data**: Attribution results (factor, selection, interaction, etc.)

```toml
[options]
start_value = 0
show_labels = true
connector_color = "#666"
positive_color = "#00d4aa"
negative_color = "#ff6b6b"
```

### `allocation`

**Portfolio weight bars / pie / treemap**

**Data**: Portfolio weights

```toml
[options]
chart_type = "bar"         # "bar" | "pie" | "treemap"
group_by = "sector"        # Optional grouping column
min_weight = 0.01          # Filter small weights
show_cash = true
```

### `efficient_frontier`

**Risk-return efficient frontier**

**Data**: Frontier points (risk, return, weights) from qallocation

```toml
[options]
show_assets = true         # Mark individual assets
show_cml = true            # Capital Market Line
show_tangency = true       # Tangency portfolio
risk_free_rate = 0.02
```

---

## Time-Series Charts (6)

### `equity_curve`

**Strategy & benchmark equity curves**

**Data**: Time series of equity values

```toml
[options]
benchmark = "SPY"          # Benchmark column name
log_scale = false
drawdown_overlay = true    # Show drawdown area
rebase = 100               # Rebase to 100 at start
rolling_window = 0         # Rolling Sharpe overlay (0 = off)
```

### `drawdown_underwater`

**Underwater drawdown percentage from peak**

**Data**: Equity curve or returns

```toml
[options]
show_recovery = true       # Mark recovery periods
min_drawdown = 0.05        # Filter small drawdowns
show_duration = true       # Annotate duration
```

### `rolling_metrics`

**Multi-series rolling Sharpe/volatility/beta**

**Data**: Returns series

```toml
[options]
metrics = [ "sharpe", "volatility", "beta" ]
window = 63                # Rolling window (days)
min_periods = 20
benchmark = "SPY"          # For beta
annualization = 252
```

### `regime_shading`

**Time series overlaid with shaded market regimes**

**Data**: Price/returns + regime labels

```toml
[options]
regime_column = "regime"   # Column with regime labels
regime_colors = { "bull": "#00d4aa", "bear": "#ff6b6b", "sideways": "#feca57" }
overlay_series = "price"   # Series to plot
alpha = 0.3
```

### `multi_series_comparison`

**Base-100 normalized multi-series comparison**

**Data**: Multiple price/return series

```toml
[options]
normalize = "base100"      # "base100" | "base1" | "returns" | "log"
series = [ "AAPL", "MSFT", "GOOGL" ]
log_scale = false
show_legend = true
```

### `ohlcv`

**Financial OHLCV candlestick chart**

**Data**: OHLCV bars (from qdata)

```toml
[options]
volume = true              # Show volume subplot
volume_overlay = false     # Overlay volume on price
ma_periods = [ 20, 50, 200 ]
ma_types = [ "sma", "ema" ]
show_volume_profile = false
```

---

## General-Purpose Charts (7)

### `line`

**Continuous line plot**

```toml
[options]
interpolation = "linear"   # "linear" | "step" | "spline" | "monotone"
stroke_width = 2
show_points = false
point_size = 4
```

### `area`

**Filled area under line**

```toml
[options]
interpolation = "linear"
opacity = 0.3
stacked = false
```

### `scatter`

**Scatter plot with optional marginal distributions**

```toml
[options]
size = 5
opacity = 0.6
color_by = null            # Column for color encoding
size_by = null             # Column for size encoding
marginal = "none"          # "none" | "histogram" | "density" | "rug"
trendline = "none"         # "none" | "linear" | "lowess"
```

### `bar`

**Simple bar chart**

```toml
[options]
orientation = "vertical"   # "vertical" | "horizontal"
grouped = false
bar_width = 0.8
```

### `grouped_bar`

**Grouped bar chart**

```toml
[options]
group_by = "category"
bar_width = 0.8
gap = 0.1
```

### `stacked_bar`

**Stacked bar chart**

```toml
[options]
group_by = "category"
stack_by = "series"
normalize = false          # "false" | "percent" | "proportion"
```

### `heatmap`

**2D heatmap for matrix data**

```toml
[options]
colorscale = "viridis"
annotate = false
x_labels = true
y_labels = true
```

---

## Chart-Type-Specific Data Requirements

| Chart                                                                                         | Data Format                   | Required Columns                                 |
| --------------------------------------------------------------------------------------------- | ----------------------------- | ------------------------------------------------ |
| `histogram`, `density`, `box_plot`, `violin_plot`, `ridge_plot`, `qq_plot`, `pp_plot`, `ecdf` | Numeric array                 | `value` (or first numeric column)                |
| `scatter_matrix`                                                                              | Multi-column numeric          | All numeric columns                              |
| `payoff_diagram`                                                                              | Strategy JSON or option chain | `strike`, `expiry`, `type`, `premium`            |
| `greeks_surface`, `volatility_smile`, `volatility_surface`                                    | Model params or grid          | Model-specific                                   |
| `term_structure`                                                                              | Term structure                | `maturity`, `rate`                               |
| `correlation_heatmap`                                                                         | Returns matrix                | Multi-column returns                             |
| `factor_exposure`                                                                             | Factor loadings               | `factor`, `loading`                              |
| `risk_decomposition`                                                                          | Weights + covariance          | `asset`, `weight`                                |
| `attribution_waterfall`                                                                       | Attribution results           | `component`, `value`                             |
| `allocation`                                                                                  | Weights                       | `asset`, `weight`                                |
| `efficient_frontier`                                                                          | Frontier points               | `risk`, `return`, `weights`                      |
| `equity_curve`, `drawdown_underwater`                                                         | Equity time series            | `date`, `equity`                                 |
| `rolling_metrics`                                                                             | Returns                       | `date`, `returns`                                |
| `regime_shading`                                                                              | Price + regimes               | `date`, `price`, `regime`                        |
| `multi_series_comparison`                                                                     | Multi-series prices           | `date`, `series_1`, `series_2`, ...              |
| `ohlcv`                                                                                       | OHLCV bars                    | `date`, `open`, `high`, `low`, `close`, `volume` |
| `line`, `area`, `scatter`                                                                     | X-Y pairs                     | `x`, `y`                                         |
| `bar`, `grouped_bar`, `stacked_bar`                                                           | Categorical + values          | `category`, `value`                              |
| `heatmap`                                                                                     | Matrix                        | Row/col indices + values                         |

---

## Using with Quanteon Adapters

Instead of manual data prep, use qvizz-adapters for direct integration:

```rust
use qvizz::adapters::qexec::EquityCurveAdapter;
use qvizz::{BackendKind, ChartConfig, ChartType};

// From qexec backtest result
let result = engine.run(&mut strategy)?;
let chart = EquityCurveAdapter::plot(&result)
    .title("Strategy Equity Curve")
    .theme(Theme::Dark)
    .render(BackendKind::PlotlyHtml)?;
```

See [Adapter Documentation](https://github.com/xylium117/quanteon/tree/main/qvizz/crates/qvizz-adapters) for all available adapters.

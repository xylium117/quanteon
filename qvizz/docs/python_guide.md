# QVizz Python Guide (`qvizz-python`)

The `qvizz-python` crate provides native Python bindings via **PyO3** and **maturin**. It exposes the full QVizz API as Python classes with NumPy array support and seamless integration with pandas, polars, and the Quanteon ecosystem.

---

## Installation

### From PyPI (when published)

```bash
pip install qvizz
```

### From Source

```bash
cd qvizz/crates/qvizz-python
maturin develop --release
```

### With Optional Features

```bash
# All backends
maturin develop --release --features "svg,plotly"

# Specific backends
maturin develop --release --features "svg"
maturin develop --release --features "plotly"
```

---

## Quick Start

```python
from qvizz import Chart, ChartConfig, ChartData, Theme, Palette, BackendKind

# Create configuration
config = ChartConfig(
    version="1.0",
    chart_type="histogram",
    theme=Theme.DARK,
    palette=Palette.VIRIDIS,
    options={"bins": 50, "normalized": True, "missing_values": "drop"}
)

# Create chart
chart = Chart(config)

# Render from NumPy array
import numpy as np
returns = np.random.normal(0.001, 0.02, 1000)
svg_output = chart.render(returns, BackendKind.SVG)

# Save to file
chart.save("returns.svg", returns, BackendKind.SVG)

# Render interactive Plotly HTML
html_output = chart.render(returns, BackendKind.PLOTLY_HTML)
with open("returns.html", "w") as f:
    f.write(html_output)
```

---

## API Reference

### Classes

#### `ChartConfig`

Main configuration dataclass.

```python
from qvizz import ChartConfig, Theme, Palette
from qvizz.config import LayoutConfig, AxisConfig, LegendConfig

config = ChartConfig(
    version="1.0",                    # Required
    chart_type="histogram",           # Required - one of 33 types
    theme=Theme.DARK,                 # Optional: LIGHT, DARK, AUTO, CUSTOM
    palette=Palette.VIRIDIS,          # Optional: DEFAULT, COLORBLIND, VIRIDIS, PLASMA, CIVIDIS, CATEGORY10, TABLEAU10
    layout=LayoutConfig(
        width=960,
        height=540,
        title="Daily Returns",
        subtitle="2023-01-01 to 2024-01-01"
    ),
    x_axis=AxisConfig(
        title="Daily Return",
        grid=True,
        scale="linear"
    ),
    y_axis=AxisConfig(
        title="Frequency",
        grid=True
    ),
    legend=LegendConfig(
        position="top_right",
        show=True
    ),
    options={                         # Chart-type-specific options
        "bins": 50,
        "normalized": True,
        "missing_values": "drop",
        "max_points": 50000
    }
)
```

**Theme/Palette Enums**:

```python
from qvizz import Theme, Palette

Theme.LIGHT   # Clean white background
Theme.DARK    # Dark mode (default)
Theme.AUTO    # Follows system preference
Theme.CUSTOM  # Requires custom_theme dict

Palette.DEFAULT        # Quanteon default
Palette.COLORBLIND     # Colorblind-safe (Okabe-Ito)
Palette.VIRIDIS        # Perceptually uniform sequential
Palette.PLASMA         # High-contrast sequential
Palette.CIVIDIS        # Colorblind + print-friendly
Palette.CATEGORY10     # 10 categorical colors
Palette.TABLEAU10      # Tableau 10 categorical
```

#### `ChartData`

Input data container with factory methods.

```python
from qvizz import ChartData
import numpy as np
import pandas as pd

# From NumPy array (univariate)
data = ChartData.from_values(np.array([0.01, -0.02, 0.015, 0.008]))

# From NumPy arrays (bivariate)
data = ChartData.from_xy(
    np.array([1, 2, 3, 4, 5]),
    np.array([2.1, 3.2, 2.8, 4.1, 3.9])
)

# From OHLCV arrays
data = ChartData.from_ohlc(
    opens=np.array([100, 101, 102]),
    highs=np.array([102, 103, 104]),
    lows=np.array([99, 100, 101]),
    closes=np.array([101, 102, 103]),
    volumes=np.array([1000, 1100, 950])  # Optional
)

# From categorical
data = ChartData.from_categories(
    categories=["AAPL", "MSFT", "GOOGL"],
    values=np.array([150, 200, 180])
)

# From matrix (correlation, heatmap)
data = ChartData.from_matrix(
    matrix=np.array([[1.0, 0.7], [0.7, 1.0]]),
    row_labels=["AAPL", "MSFT"],
    col_labels=["AAPL", "MSFT"]
)

# From pandas DataFrame
df = pd.DataFrame({"returns": [0.01, -0.02, 0.015]})
data = ChartData.from_dataframe(df, column="returns")

# From polars DataFrame
import polars as pl
df = pl.DataFrame({"returns": [0.01, -0.02, 0.015]})
data = ChartData.from_polars(df, column="returns")
```

#### `Chart`

Main chart class.

```python
from qvizz import Chart, ChartConfig, ChartData, BackendKind

chart = Chart(config)

# Render to string
svg = chart.render(data, BackendKind.SVG)
html = chart.render(data, BackendKind.PLOTLY_HTML)
json_str = chart.render(data, BackendKind.PLOTLY_JSON)

# Save directly to file
chart.save("output.svg", data, BackendKind.SVG)
chart.save("output.html", data, BackendKind.PLOTLY_HTML)

# Render to bytes (for web frameworks)
svg_bytes = chart.render_bytes(data, BackendKind.SVG)
```

#### `BackendKind`

```python
from qvizz import BackendKind

BackendKind.SVG           # Static SVG string
BackendKind.PLOTLY_JSON   # Plotly.js JSON dict
BackendKind.PLOTLY_HTML   # Standalone interactive HTML
BackendKind.CANVAS        # Canvas 2D commands (dict)
BackendKind.WEBGL         # WebGL2 buffers (dict)
```

---

## Backend Capabilities (Python)

| Backend       | Feature         | Output Type | Interactive   | 3D Surface    | Use Case             |
| ------------- | --------------- | ----------- | ------------- | ------------- | -------------------- |
| `SVG`         | `svg` (default) | `str`       | No            | 2D projection | Reports, docs, email |
| `PLOTLY_JSON` | `plotly`        | `dict`      | Via Plotly.js | No            | Web embedding        |
| `PLOTLY_HTML` | `plotly`        | `str`       | **Yes**       | **Yes**       | Standalone reports   |
| `CANVAS`      | `canvas`        | `dict`      | Yes           | No            | Custom rendering     |
| `WEBGL`       | `webgl`         | `dict`      | Yes           | **Yes**       | High-perf 3D         |

---

## Data Integration

### NumPy (Native)

```python
import numpy as np
from qvizz import Chart, ChartConfig, ChartData, BackendKind

# Univariate
returns = np.random.normal(0, 0.02, 10000)
data = ChartData.from_values(returns)

# Bivariate
x = np.linspace(0, 10, 100)
y = np.sin(x) + np.random.normal(0, 0.1, 100)
data = ChartData.from_xy(x, y)

# Matrix
corr_matrix = np.corrcoef(np.random.randn(10, 100))
data = ChartData.from_matrix(corr_matrix)
```

### Pandas

```python
import pandas as pd
from qvizz import ChartData

# Single column
df = pd.read_parquet("returns.parquet")
data = ChartData.from_dataframe(df, column="returns")

# Multi-column for correlation
returns_df = pd.read_parquet("asset_returns.parquet")
data = ChartData.from_dataframe(returns_df)  # Uses all numeric columns
```

### Polars

```python
import polars as pl
from qvizz import ChartData

df = pl.read_parquet("returns.parquet")
data = ChartData.from_polars(df, column="returns")

# Polars expressions
data = ChartData.from_polars(
    df.select(pl.col("returns").drop_nulls()),
    column="returns"
)
```

### Quanteon Integration

```python
# From qexec backtest result
from qexec import BacktestResult
from qvizz.adapters.qexec import EquityCurveAdapter

result = engine.run(strategy)
chart = EquityCurveAdapter.plot(result)
chart.theme(Theme.DARK).render(BackendKind.PLOTLY_HTML)

# From qdata market data
from qdata import YahooFinanceProvider
from qvizz.adapters.qdata import ReturnsAdapter

provider = YahooFinanceProvider()
bars = provider.get_bars("AAPL", "1d", "2023-01-01", "2024-01-01")
chart = ReturnsAdapter.plot(bars)
chart.render(BackendKind.SVG)
```

---

## Complete Examples

### Portfolio Correlation Heatmap

```python
import numpy as np
import pandas as pd
from qvizz import Chart, ChartConfig, ChartData, Theme, Palette, BackendKind

# Load returns
returns = pd.read_parquet("portfolio_returns.parquet")  # Columns: AAPL, MSFT, GOOGL, AMZN

config = ChartConfig(
    version="1.0",
    chart_type="correlation_heatmap",
    theme=Theme.LIGHT,
    palette=Palette.RDBU,
    layout=LayoutConfig(width=800, height=800, title="Asset Correlation Matrix"),
    options={
        "method": "pearson",
        "cluster": True,
        "annotate": True,
        "min_max": [-1, 1],
        "dendrogram": True
    }
)

chart = Chart(config)
data = ChartData.from_dataframe(returns)
html = chart.render(data, BackendKind.PLOTLY_HTML)

with open("correlation.html", "w") as f:
    f.write(html)
```

### Greeks Surface (Heston)

```python
from qvizz import Chart, ChartConfig, ChartData, Theme, Palette, BackendKind

config = ChartConfig(
    version="1.0",
    chart_type="greeks_surface",
    theme=Theme.DARK,
    palette=Palette.PLASMA,
    layout=LayoutConfig(width=900, height=700, title="Heston Delta Surface"),
    options={
        "greek": "delta",
        "model": "heston",
        "strike_range": [80, 120],
        "expiry_range": [0.1, 2.0],
        "n_strikes": 30,
        "n_expiries": 20,
        "surface_type": "surface"
    }
)

chart = Chart(config)

# Provide model parameters as JSON-like dict
import json
params = {
    "v0": 0.04, "kappa": 2.0, "theta": 0.04, "sigma": 0.3, "rho": -0.7,
    "r": 0.05, "spot": 100
}
data = ChartData.from_object(params)

html = chart.render(data, BackendKind.PLOTLY_HTML)
```

### Equity Curve with Drawdown

```python
import pandas as pd
from qvizz import Chart, ChartConfig, ChartData, Theme, BackendKind

equity = pd.read_parquet("equity_curve.parquet")  # Columns: date, equity, benchmark

config = ChartConfig(
    version="1.0",
    chart_type="equity_curve",
    theme=Theme.DARK,
    palette=Palette.VIRIDIS,
    layout=LayoutConfig(width=1000, height=600, title="Strategy Equity Curve"),
    x_axis=AxisConfig(title="Date", scale="time"),
    y_axis=AxisConfig(title="Equity ($)"),
    options={
        "benchmark": "benchmark",
        "drawdown_overlay": True,
        "rebase": 100,
        "rolling_window": 63
    }
)

chart = Chart(config)
data = ChartData.from_dataframe(equity)
svg = chart.render(data, BackendKind.SVG)
chart.save("equity_curve.svg", data, BackendKind.SVG)
```

---

## Jupyter Notebook Integration

```python
from qvizz import Chart, ChartConfig, ChartData, Theme, BackendKind
from IPython.display import HTML, SVG

# Inline SVG display
config = ChartConfig(version="1.0", chart_type="histogram", theme=Theme.LIGHT)
chart = Chart(config)
data = ChartData.from_values(np.random.normal(0, 1, 1000))
SVG(chart.render(data, BackendKind.SVG))

# Inline interactive Plotly
HTML(chart.render(data, BackendKind.PLOTLY_HTML))
```

---

## Performance Tips

1. **Reuse Chart instances** for multiple renders
2. **Use `max_points`** in options to auto-downsample
3. **Prefer NumPy arrays** over Python lists
4. **Use `SVG` for static output** — fastest
5. **Use `PLOTLY_HTML` for interactivity** — no JS dependencies
6. **Release memory**: `del chart` triggers cleanup

---

## Troubleshooting

| Issue                          | Solution                                              |
| ------------------------------ | ----------------------------------------------------- |
| `ModuleNotFoundError: qvizz`   | Run `maturin develop` or `pip install qvizz`          |
| `ImportError: DLL load failed` | Install Visual C++ Redistributable (Windows)          |
| Slow rendering large data      | Set `max_points=5000` in options                      |
| Plotly not showing             | Use `PLOTLY_HTML` (standalone) not `PLOTLY_JSON`      |
| Memory leak                    | Ensure `chart` goes out of scope; call `gc.collect()` |

---

## See Also

- [Chart Catalog](chart_catalog.md) — All 33 chart types with options
- [WASM Guide](wasm_guide.md) — JavaScript/TypeScript bindings
- [Configuration Reference](backend_config_reference.md) — Full `ChartConfig` schema
- [CLI Guide](cli_guide.md) — `qnt viz` and `qvizz-cli` usage

# QVizz WASM Guide (`qvizz-wasm`)

The `qvizz-wasm` crate provides WebAssembly bindings for browser-based chart rendering. Built with `wasm-bindgen`, it exposes the full QVizz API to JavaScript/TypeScript with zero-copy data transfer via `serde-wasm-bindgen`.

---

## Installation

### From npm (Recommended)

```bash
npm install @quanteon/qvizz
```

### From Source

```bash
cd qvizz/crates/qvizz-wasm
wasm-pack build --target web --release --out-dir ../../pkg
```

**Features** (enable via `Cargo.toml`):

```toml
[features]
default = ["svg", "plotly"]
svg = []
plotly = []
canvas = ["web-sys", "canvas"]
webgl = ["web-sys", "webgl"]
```

---

## Quick Start

### JavaScript (ES Modules)

```html
<script type="module">
  import init, {
    Chart,
    ChartConfig,
    ChartData,
    BackendKind,
    Theme,
    Palette,
  } from "./pkg/qvizz_wasm.js";

  await init();

  // Create chart config
  const config = new ChartConfig({
    version: "1.0",
    chart_type: "histogram",
    theme: "dark",
    palette: "viridis",
    options: { bins: 50, normalized: true },
  });

  // Create data
  const data = ChartData.fromValues([0.01, -0.02, 0.015, 0.008, -0.003]);

  // Render to SVG string
  const chart = new Chart(config);
  const svg = chart.render(data, "svg");
  document.getElementById("chart").innerHTML = svg;

  // Clean up
  chart.free();
</script>
```

### TypeScript

```typescript
import init, {
  Chart,
  ChartConfig,
  ChartData,
  BackendKind,
  Theme,
  Palette,
  ChartOutput,
} from "@quanteon/qvizz";

await init();

const config = new ChartConfig({
  version: "1.0",
  chart_type: "correlation_heatmap",
  theme: Theme.Light,
  palette: Palette.RdBu,
  layout: { width: 800, height: 800, title: "Asset Correlations" },
  options: { method: "pearson", cluster: true, annotate: true },
});

const data = ChartData.fromValues([/* matrix data */]);

const chart = new Chart(config);
const output: ChartOutput = chart.render(data, BackendKind.PlotlyHtml);

if (output.kind === "plotly_html") {
  document.getElementById("chart").innerHTML = output.value;
}

chart.free();
```

---

## API Reference

### Classes

#### `Chart`

Main chart rendering class.

```typescript
class Chart {
  constructor(config: ChartConfig);

  render(data: ChartData, backend: BackendKind): ChartOutput;
  renderToElement(
    data: ChartData,
    backend: BackendKind,
    element: HTMLElement,
  ): void;
  free(): void; // Must call to release WASM memory
}
```

**Methods**:

| Method                                    | Description                                   |
| ----------------------------------------- | --------------------------------------------- |
| `constructor(config)`                     | Create chart from `ChartConfig`               |
| `render(data, backend)`                   | Render to string/JSON (returns `ChartOutput`) |
| `renderToElement(data, backend, element)` | Render directly into DOM element              |
| `free()`                                  | **Required** — releases WASM linear memory    |

#### `ChartConfig`

Configuration object matching the TOML schema.

```typescript
interface ChartConfig {
  version: string; // "1.0"
  chart_type: string; // One of 33 chart types
  theme?: string; // "light" | "dark" | "auto" | "custom"
  palette?: string; // "default" | "colorblind" | "viridis" | ...
  layout?: LayoutConfig;
  x_axis?: AxisConfig;
  y_axis?: AxisConfig;
  legend?: LegendConfig;
  options?: Record<string, any>; // Chart-type-specific
  theme?: CustomThemeConfig; // Required if theme = "custom"
}
```

#### `ChartData`

Factory methods for creating chart data from JavaScript arrays.

```typescript
class ChartData {
  static fromValues(values: number[]): ChartData; // Univariate
  static fromXY(x: number[], y: number[]): ChartData; // Bivariate
  static fromOHLC(opens, highs, lows, closes, volumes?): ChartData; // OHLCV
  static fromCategories(categories: string[], values: number[]): ChartData; // Categorical
  static fromMatrix(matrix: number[][], rowLabels?, colLabels?): ChartData; // Matrix
  static fromObject(obj: Record<string, any>): ChartData; // Generic
}
```

#### `ChartOutput`

Discriminated union for render results.

```typescript
type ChartOutput =
  | { kind: "svg"; value: string }
  | { kind: "plotly_json"; value: any }
  | { kind: "plotly_html"; value: string }
  | { kind: "canvas_commands"; value: any }
  | { kind: "webgl_buffer"; value: any };
```

#### `BackendKind`

```typescript
enum BackendKind {
  Svg = "svg",
  PlotlyJson = "plotly",
  PlotlyHtml = "plotly_html",
  Canvas = "canvas",
  WebGl = "webgl",
}
```

#### `Theme` / `Palette`

```typescript
enum Theme {
  Light = "light",
  Dark = "dark",
  Auto = "auto",
  Custom = "custom",
}
enum Palette {
  Default = "default",
  Colorblind = "colorblind",
  Viridis = "viridis",
  Plasma = "plasma",
  Cividis = "cividis",
  Category10 = "category10",
  Tableau10 = "tableau10",
}
```

---

## Backend Capabilities (WASM)

| Backend       | Feature Flag    | Output             | Interactive   | 3D Surface    | Use Case                |
| ------------- | --------------- | ------------------ | ------------- | ------------- | ----------------------- |
| `svg`         | `svg` (default) | SVG string         | No            | 2D projection | Static docs, reports    |
| `plotly`      | `plotly`        | Plotly.js JSON     | Via Plotly.js | No            | Web embedding           |
| `plotly_html` | `plotly`        | Standalone HTML    | Yes           | Yes           | Interactive reports     |
| `canvas`      | `canvas`        | Canvas 2D commands | Yes           | No            | Custom canvas rendering |
| `webgl`       | `webgl`         | WebGL2 buffers     | Yes           | Yes           | High-performance 3D     |

---

## Data Format Examples

### Univariate (Histogram, Density, ECDF)

```javascript
const data = ChartData.fromValues([0.01, -0.02, 0.015, 0.008, -0.003, ...]);
```

### Bivariate (Scatter, Line, Area)

```javascript
const data = ChartData.fromXY(
  [1, 2, 3, 4, 5], // x
  [2.1, 3.2, 2.8, 4.1, 3.9], // y
);
```

### OHLCV (Candlestick)

```javascript
const data = ChartData.fromOHLC(
  [100, 101, 102, 103], // opens
  [102, 103, 104, 105], // highs
  [99, 100, 101, 102], // lows
  [101, 102, 103, 104], // closes
  [1000, 1100, 950, 1050], // volumes (optional)
);
```

### Categorical (Bar, Grouped/Stacked Bar)

```javascript
const data = ChartData.fromCategories(
  ["AAPL", "MSFT", "GOOGL", "AMZN"],
  [150, 200, 180, 170],
);
```

### Matrix (Correlation Heatmap, Greeks Surface)

```javascript
const data = ChartData.fromMatrix(
  [
    [1.0, 0.7, 0.3],
    [0.7, 1.0, 0.5],
    [0.3, 0.5, 1.0],
  ],
  ["AAPL", "MSFT", "GOOGL"],
  ["AAPL", "MSFT", "GOOGL"],
);
```

---

## Custom Themes

```javascript
const config = new ChartConfig({
  version: "1.0",
  chart_type: "histogram",
  theme: "custom",
  theme: {
    // Required when theme = "custom"
    background: "#1a1a2e",
    foreground: "#eaeaea",
    grid: "#333344",
    primary: "#00d4aa",
    secondary: "#ff6b6b",
    accent: "#feca57",
  },
  options: { bins: 50 },
});
```

---

## Memory Management

**Critical**: Always call `chart.free()` when done to avoid WASM memory leaks.

```javascript
const chart = new Chart(config);
try {
  const svg = chart.render(data, "svg");
  // Use svg...
} finally {
  chart.free(); // Always in finally block
}
```

For long-running apps with many charts:

```javascript
class ChartManager {
  constructor() {
    this.charts = new Map();
  }

  create(id, config) {
    this.charts.set(id, new Chart(config));
  }

  render(id, data, backend) {
    const chart = this.charts.get(id);
    return chart?.render(data, backend);
  }

  destroy(id) {
    const chart = this.charts.get(id);
    chart?.free();
    this.charts.delete(id);
  }

  destroyAll() {
    for (const chart of this.charts.values()) chart.free();
    this.charts.clear();
  }
}
```

---

## Integration Patterns

### React Hook

```typescript
import { useEffect, useRef, useState } from "react";
import { Chart, ChartConfig, ChartData, BackendKind } from "@quanteon/qvizz";

export function useQVizz(
  config: ChartConfig,
  backend: BackendKind = BackendKind.Svg,
) {
  const chartRef = useRef<Chart | null>(null);
  const [output, setOutput] = useState<string>("");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    let mounted = true;
    (async () => {
      await init();
      chartRef.current = new Chart(config);
    })();

    return () => {
      mounted = false;
      chartRef.current?.free();
    };
  }, [config]);

  const render = async (data: ChartData) => {
    if (!chartRef.current) return;
    setLoading(true);
    try {
      const result = chartRef.current.render(data, backend);
      if (result.kind === "svg" && mounted) setOutput(result.value);
      // Handle other output kinds...
    } finally {
      setLoading(false);
    }
  };

  return { output, loading, render };
}
```

### Vue 3 Composable

```typescript
// useQVizz.ts
import { ref, onUnmounted } from "vue";
import { Chart, ChartConfig, ChartData, BackendKind } from "@quanteon/qvizz";

export function useQVizz(config: ChartConfig) {
  const chart = ref<Chart | null>(null);
  const output = ref("");
  const loading = ref(false);

  const initChart = async () => {
    await init();
    chart.value = new Chart(config);
  };

  const render = async (
    data: ChartData,
    backend: BackendKind = BackendKind.Svg,
  ) => {
    if (!chart.value) return;
    loading.value = true;
    try {
      const result = chart.value.render(data, backend);
      if (result.kind === "svg") output.value = result.value;
    } finally {
      loading.value = false;
    }
  };

  onUnmounted(() => chart.value?.free());

  return { output, loading, render, initChart };
}
```

---

## Performance Tips

1. **Reuse Chart instances** — Create once, render many times
2. **Use `max_points`** in config to downsample large datasets
3. **Prefer `svg` for static charts** — Fastest, smallest output
4. **Use `plotly_html` for interactivity** — Self-contained, no Plotly.js dependency
5. **Batch data transfer** — Pass arrays directly, avoid per-point objects
6. **Enable `webgl` for 3D surfaces** — Hardware-accelerated

---

## Troubleshooting

| Issue                | Solution                                                                          |
| -------------------- | --------------------------------------------------------------------------------- |
| `init()` fails       | Ensure `.wasm` file is served with `application/wasm` MIME type                   |
| Memory grows         | Call `chart.free()`; check for forgotten instances                                |
| Large dataset slow   | Set `max_points` in config; use `webgl` backend                                   |
| TypeScript errors    | Install `@types/wasm-bindgen` or use `any` for `ChartOutput`                      |
| Plotly not rendering | Ensure Plotly.js is loaded for `plotly` backend; use `plotly_html` for standalone |

---

## Bundle Size

| Features                                 | Minified (gzipped) |
| ---------------------------------------- | ------------------ |
| `svg` only                               | ~180 KB            |
| `svg` + `plotly`                         | ~220 KB            |
| `svg` + `canvas`                         | ~210 KB            |
| All (`svg`, `plotly`, `canvas`, `webgl`) | ~280 KB            |

---

## See Also

- [Chart Catalog](chart_catalog.md) — All 33 chart types with options
- [Python Guide](python_guide.md) — Python bindings via PyO3/maturin
- [Configuration Reference](backend_config_reference.md) — Full `ChartConfig` schema
- [CLI Guide](cli_guide.md) — `qnt viz` and `qvizz-cli` usage

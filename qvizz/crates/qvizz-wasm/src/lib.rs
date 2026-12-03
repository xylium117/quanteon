//! WebAssembly bindings (`qvizz-wasm`) powered by `wasm-bindgen`.

use qvizz::{BackendKind, Chart as RustChart, ChartConfig, ChartData, ChartOutput, Theme};
use wasm_bindgen::prelude::*;

fn to_js_err(err: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&err.to_string())
}

/// JavaScript-facing QVizz Chart handle.
///
/// Remember to call `.free()` when done if not using FinalizationRegistry.
#[wasm_bindgen]
pub struct Chart {
    inner: RustChart,
}

#[wasm_bindgen]
impl Chart {
    /// Construct a `Chart` from a JSON configuration string or JS object.
    #[wasm_bindgen(constructor)]
    pub fn new(config: JsValue) -> Result<Chart, JsValue> {
        let cfg: ChartConfig = if let Some(s) = config.as_string() {
            ChartConfig::from_json(&s).map_err(to_js_err)?
        } else {
            let cfg: ChartConfig = serde_wasm_bindgen::from_value(config).map_err(to_js_err)?;
            cfg.validate().map_err(to_js_err)?;
            cfg
        };
        let inner = RustChart::new(cfg).map_err(to_js_err)?;
        Ok(Chart { inner })
    }

    /// Render `data` (`ChartData` JS object or JSON string) with `backend` (`"svg"` or `"plotly"`).
    pub fn render(
        &self,
        data: JsValue,
        backend: Option<String>,
        theme: Option<String>,
    ) -> Result<JsValue, JsValue> {
        let chart_data: ChartData = if let Some(s) = data.as_string() {
            serde_json::from_str(&s).map_err(to_js_err)?
        } else {
            serde_wasm_bindgen::from_value(data).map_err(to_js_err)?
        };

        let resolved_theme = match theme.as_deref() {
            Some(t) => Theme::by_name(t).map_err(to_js_err)?,
            None => self.inner.resolve_theme().map_err(to_js_err)?,
        };

        let backend_name = backend.as_deref().unwrap_or("svg");
        if backend_name.eq_ignore_ascii_case("html") {
            let spec = self
                .inner
                .build_spec(&chart_data, &resolved_theme)
                .map_err(to_js_err)?;
            let html = qvizz::backends::plotly::render_plotly_html(&spec, None);
            return Ok(JsValue::from_str(&html));
        }

        let kind = BackendKind::from_name(backend_name).map_err(to_js_err)?;
        let out = self
            .inner
            .render_with_theme(&chart_data, kind, &resolved_theme)
            .map_err(to_js_err)?;
        match out {
            ChartOutput::Svg(s) | ChartOutput::Html(s) => Ok(JsValue::from_str(&s)),
            ChartOutput::PlotlyJson(v) => serde_wasm_bindgen::to_value(&v).map_err(to_js_err),
            other => Ok(JsValue::from_str(&other.as_text().unwrap_or_default())),
        }
    }
}

/// Return QVizz WASM version.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

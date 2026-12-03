//! Visualization service delegating to `qvizz`.

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::validation::{OutputFormat, VizRenderRequest};
use qvizz::{BackendKind, Chart, ChartConfig, ChartData, ChartOutput, ChartType};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct VizRenderResult {
    pub output: serde_json::Value,
    pub content_type: String,
    pub format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ChartTemplate {
    pub name: String,
    pub chart_type: String,
    pub description: String,
}

#[derive(Clone, Default)]
pub struct VisualizationService;

impl VisualizationService {
    pub fn new() -> Self {
        Self
    }

    pub async fn render_chart(&self, request: VizRenderRequest) -> ApiResult<VizRenderResult> {
        let chart_type = match request.chart_type.to_lowercase().as_str() {
            "histogram" => ChartType::Histogram,
            "line" | "timeseries" | "time_series" => ChartType::Line,
            "scatter" => ChartType::Scatter,
            "bar" => ChartType::Bar,
            "heatmap" => ChartType::Heatmap,
            _ => ChartType::Line,
        };

        let mut cfg = ChartConfig::new(chart_type);
        if let Some(title) = request.options.get("title").and_then(|v| v.as_str()) {
            cfg.layout.title = Some(title.to_string());
        }
        if let Some(theme) = request.options.get("theme").and_then(|v| v.as_str()) {
            cfg.theme = Some(theme.to_string());
        }

        let values: Vec<f64> = request
            .data
            .get("values")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|x| x.as_f64()).collect())
            .unwrap_or_else(|| vec![0.0, 1.0]);

        let data = ChartData::from_values(values);
        let chart = Chart::new(cfg).map_err(|e| ApiError::BadRequest(e.to_string()))?;

        let backend = match request.format {
            OutputFormat::Svg => BackendKind::Svg,
            _ => BackendKind::Plotly,
        };

        let rendered = chart
            .render(&data, backend)
            .map_err(|e| ApiError::Internal(e.to_string()))?;

        let (output, content_type, fmt_str) = match rendered {
            ChartOutput::Svg(svg) => (serde_json::Value::String(svg), "image/svg+xml", "svg"),
            ChartOutput::PlotlyJson(val) => (val, "application/json", "plotly_json"),
            other => (
                serde_json::json!({"rendered": format!("{:?}", other)}),
                "application/json",
                "json",
            ),
        };

        Ok(VizRenderResult {
            output,
            content_type: content_type.to_string(),
            format: fmt_str.to_string(),
        })
    }

    pub async fn list_templates(&self) -> ApiResult<Vec<ChartTemplate>> {
        Ok(vec![
            ChartTemplate {
                name: "returns_histogram".to_string(),
                chart_type: "histogram".to_string(),
                description: "Empirical return distribution histogram".to_string(),
            },
            ChartTemplate {
                name: "equity_curve".to_string(),
                chart_type: "line".to_string(),
                description: "Portfolio cumulative equity curve".to_string(),
            },
            ChartTemplate {
                name: "ohlcv_candlestick".to_string(),
                chart_type: "candlestick".to_string(),
                description: "Market data OHLCV candlestick chart".to_string(),
            },
            ChartTemplate {
                name: "correlation_heatmap".to_string(),
                chart_type: "heatmap".to_string(),
                description: "Asset return correlation matrix".to_string(),
            },
        ])
    }
}

//! Canonical `Chart` trait, `RenderSpec` intermediate representation, and `ChartOutput`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::backend::BackendCapabilities;
use crate::config::{ChartConfig, ChartType, InteractionConfig, LegendPosition};
use crate::data::ChartData;
use crate::encoding::{LineStyle, ScaleKind, SymbolShape};
use crate::error::VizError;
use crate::layout::Tick;
use crate::theme::Theme;

/// Output formats produced by rendering backends.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum OutputFormat {
    Svg,
    Html,
    Png,
    PlotlyJson,
    CanvasCommands,
    WebGlBuffer,
}

/// Rendered output returned by `Backend::render`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "format", content = "data", rename_all = "snake_case")]
pub enum ChartOutput {
    Svg(String),
    Html(String),
    Png(Vec<u8>),
    PlotlyJson(serde_json::Value),
    CanvasCommands(serde_json::Value),
    WebGlBuffer(serde_json::Value),
}

impl ChartOutput {
    /// Return the `OutputFormat` of this output.
    pub fn format(&self) -> OutputFormat {
        match self {
            ChartOutput::Svg(_) => OutputFormat::Svg,
            ChartOutput::Html(_) => OutputFormat::Html,
            ChartOutput::Png(_) => OutputFormat::Png,
            ChartOutput::PlotlyJson(_) => OutputFormat::PlotlyJson,
            ChartOutput::CanvasCommands(_) => OutputFormat::CanvasCommands,
            ChartOutput::WebGlBuffer(_) => OutputFormat::WebGlBuffer,
        }
    }

    /// Return text representation when output is UTF-8 (`Svg`, `Html`, or JSON).
    pub fn as_text(&self) -> Option<String> {
        match self {
            ChartOutput::Svg(s) | ChartOutput::Html(s) => Some(s.clone()),
            ChartOutput::PlotlyJson(v)
            | ChartOutput::CanvasCommands(v)
            | ChartOutput::WebGlBuffer(v) => serde_json::to_string_pretty(v).ok(),
            ChartOutput::Png(_) => None,
        }
    }
}

/// Resolved axis specification inside `RenderSpec`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AxisSpec {
    pub title: Option<String>,
    pub unit: Option<String>,
    pub scale: ScaleKind,
    pub min: f64,
    pub max: f64,
    pub show_grid: bool,
    pub ticks: Vec<Tick>,
    pub categories: Vec<String>,
}

/// Legend item inside `RenderSpec`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LegendItem {
    pub label: String,
    pub color: String,
    pub shape: SymbolShape,
    pub line_style: LineStyle,
}

/// Legend specification.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LegendSpec {
    pub show: bool,
    pub position: LegendPosition,
    pub title: Option<String>,
    pub items: Vec<LegendItem>,
}

/// Annotation specification in data coordinates.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnnotationSpec {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub color: Option<String>,
}

/// Backend-agnostic geometric/semantic mark primitives inside `RenderSpec`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "primitive", rename_all = "snake_case")]
pub enum Primitive {
    /// Polyline / curve in data coordinates.
    Line {
        name: String,
        x: Vec<f64>,
        y: Vec<f64>,
        color: String,
        width: f64,
        style: LineStyle,
    },
    /// Filled area between `y` and `baseline` (or `y_lower`).
    Area {
        name: String,
        x: Vec<f64>,
        y: Vec<f64>,
        y_lower: Option<Vec<f64>>,
        baseline: f64,
        color: String,
        opacity: f64,
    },
    /// Scatter markers.
    Points {
        name: String,
        x: Vec<f64>,
        y: Vec<f64>,
        color: String,
        size: f64,
        shape: SymbolShape,
        opacity: f64,
    },
    /// Rectangular bars (`x0..x1`, `y0..y1` in data coordinates).
    Bars {
        name: String,
        x0: Vec<f64>,
        x1: Vec<f64>,
        y0: Vec<f64>,
        y1: Vec<f64>,
        colors: Vec<String>,
        opacity: f64,
    },
    /// OHLCV candlesticks.
    Candles {
        name: String,
        x: Vec<f64>,
        open: Vec<f64>,
        high: Vec<f64>,
        low: Vec<f64>,
        close: Vec<f64>,
        up_color: String,
        down_color: String,
    },
    /// 2D heatmap / matrix cells.
    Heatmap {
        row_labels: Vec<String>,
        col_labels: Vec<String>,
        values: Vec<f64>,
        colors: Vec<String>,
        min_val: f64,
        max_val: f64,
    },
    /// 3D surface grid (used by Plotly / WebGL).
    Surface {
        name: String,
        x: Vec<f64>,
        y: Vec<f64>,
        z: Vec<f64>,
        colorscale: Vec<String>,
    },
    /// Box-plot summary glyph(s).
    BoxGlyph {
        name: String,
        x: f64,
        width: f64,
        min: f64,
        q1: f64,
        median: f64,
        q3: f64,
        max: f64,
        outliers: Vec<f64>,
        color: String,
    },
    /// Shaded vertical background band (e.g. market regimes).
    VBand {
        label: String,
        x0: f64,
        x1: f64,
        color: String,
        opacity: f64,
    },
    /// Reference horizontal or vertical rule.
    Rule {
        orientation: RuleOrientation,
        value: f64,
        color: String,
        style: LineStyle,
    },
}

/// Orientation for `Primitive::Rule`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuleOrientation {
    Horizontal,
    Vertical,
}

/// Canonical backend-agnostic render specification produced by `qvizz-charts`
/// and consumed by `qvizz-backends`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RenderSpec {
    pub chart_type: ChartType,
    pub width: u32,
    pub height: u32,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub x_axis: AxisSpec,
    pub y_axis: AxisSpec,
    pub legend: LegendSpec,
    pub primitives: Vec<Primitive>,
    pub annotations: Vec<AnnotationSpec>,
    pub interaction: Option<InteractionConfig>,
    pub theme: Theme,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backend_overrides: Option<HashMap<String, serde_json::Value>>,
}

/// Metadata describing a registered chart type.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChartMetadata {
    pub chart_type: ChartType,
    pub name: String,
    pub category: String,
    pub description: String,
    pub requires_interactive: bool,
}

/// Canonical chart contract implemented by every chart in `qvizz-charts`.
pub trait Chart: Send + Sync {
    /// Chart type identifier.
    fn chart_type(&self) -> ChartType;

    /// Descriptive metadata.
    fn metadata(&self) -> ChartMetadata;

    /// Minimum backend capabilities required by this chart.
    fn required_capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::default()
    }

    /// Validate config and input data before building `RenderSpec`.
    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError>;

    /// Transform `ChartData` + `ChartConfig` + `Theme` into a canonical `RenderSpec`.
    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError>;
}

//! Declarative, backend-agnostic configuration types with JSON/TOML round-trip
//! and strict unknown-field rejection.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::data::MissingValuePolicy;
use crate::encoding::{LineStyle, OverflowPolicy, ScaleKind, SymbolShape};
use crate::error::ConfigError;
use crate::palette::StatusLevel;

/// Current configuration schema version.
pub const CONFIG_VERSION: &str = "1.0";

fn default_config_version() -> String {
    CONFIG_VERSION.to_string()
}

fn default_width() -> u32 {
    900
}

fn default_height() -> u32 {
    540
}

fn default_true() -> bool {
    true
}

fn default_opacity() -> f64 {
    0.85
}

fn default_stroke_width() -> f64 {
    2.0
}

fn default_max_points() -> usize {
    50_000
}

/// Canonical chart type identifiers across the QVizz catalog.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ChartType {
    // Statistical
    Histogram,
    Density,
    BoxPlot,
    ViolinPlot,
    RidgePlot,
    QqPlot,
    PpPlot,
    Ecdf,
    ScatterMatrix,

    // Financial
    PayoffDiagram,
    GreeksSurface,
    VolatilitySmile,
    VolatilitySurface,
    TermStructure,

    // Portfolio
    CorrelationHeatmap,
    FactorExposure,
    RiskDecomposition,
    AttributionWaterfall,
    Allocation,
    EfficientFrontier,

    // Time-series
    EquityCurve,
    DrawdownUnderwater,
    RollingMetrics,
    RegimeShading,
    MultiSeriesComparison,
    Ohlcv,

    // General-purpose
    Line,
    Area,
    Scatter,
    Bar,
    GroupedBar,
    StackedBar,
    Heatmap,
}

impl ChartType {
    /// Canonical snake_case identifier.
    pub fn as_str(self) -> &'static str {
        match self {
            ChartType::Histogram => "histogram",
            ChartType::Density => "density",
            ChartType::BoxPlot => "box_plot",
            ChartType::ViolinPlot => "violin_plot",
            ChartType::RidgePlot => "ridge_plot",
            ChartType::QqPlot => "qq_plot",
            ChartType::PpPlot => "pp_plot",
            ChartType::Ecdf => "ecdf",
            ChartType::ScatterMatrix => "scatter_matrix",
            ChartType::PayoffDiagram => "payoff_diagram",
            ChartType::GreeksSurface => "greeks_surface",
            ChartType::VolatilitySmile => "volatility_smile",
            ChartType::VolatilitySurface => "volatility_surface",
            ChartType::TermStructure => "term_structure",
            ChartType::CorrelationHeatmap => "correlation_heatmap",
            ChartType::FactorExposure => "factor_exposure",
            ChartType::RiskDecomposition => "risk_decomposition",
            ChartType::AttributionWaterfall => "attribution_waterfall",
            ChartType::Allocation => "allocation",
            ChartType::EfficientFrontier => "efficient_frontier",
            ChartType::EquityCurve => "equity_curve",
            ChartType::DrawdownUnderwater => "drawdown_underwater",
            ChartType::RollingMetrics => "rolling_metrics",
            ChartType::RegimeShading => "regime_shading",
            ChartType::MultiSeriesComparison => "multi_series_comparison",
            ChartType::Ohlcv => "ohlcv",
            ChartType::Line => "line",
            ChartType::Area => "area",
            ChartType::Scatter => "scatter",
            ChartType::Bar => "bar",
            ChartType::GroupedBar => "grouped_bar",
            ChartType::StackedBar => "stacked_bar",
            ChartType::Heatmap => "heatmap",
        }
    }
}

/// Option Greek selector for financial charts.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum GreekType {
    Delta,
    Gamma,
    Vega,
    Theta,
    Rho,
}

/// Data field mapping from `ChartData` to chart aesthetics.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum DataMapping {
    /// Automatic mapping inferred from `ChartData` variant.
    #[default]
    Auto,
    /// Single series: field -> aesthetic.
    Single {
        x: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        y: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<String>,
    },
    /// Grouped multi-series.
    Grouped { x: String, y: String, group: String },
    /// Matrix: rows x cols -> value.
    Matrix {
        rows: String,
        cols: String,
        value: String,
    },
    /// Distribution: single numeric field.
    Distribution { field: String },
    /// Financial derivatives mapping.
    Financial {
        underlying: String,
        strikes: String,
        expiries: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        greeks: Vec<GreekType>,
    },
}

/// Reference to a bundled or registered color palette.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum PaletteRef {
    Categorical {
        name: String,
    },
    Sequential {
        name: String,
        #[serde(default)]
        reverse: bool,
    },
    Diverging {
        name: String,
        #[serde(default)]
        reverse: bool,
    },
    Status {
        level: StatusLevel,
    },
}

impl Default for PaletteRef {
    fn default() -> Self {
        Self::Categorical {
            name: "okabe-ito".to_string(),
        }
    }
}

/// Color encoding configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ColorEncoding {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default)]
    pub palette: PaletteRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub na_color: Option<String>,
    #[serde(default)]
    pub overflow: OverflowPolicy,
}

/// Size encoding configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SizeEncoding {
    pub field: Option<String>,
    pub min_size: f64,
    pub max_size: f64,
}

/// Shape encoding configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ShapeEncoding {
    pub default_shape: SymbolShape,
    #[serde(default = "default_true")]
    pub vary_by_series: bool,
}

/// Opacity encoding configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct OpacityEncoding {
    #[serde(default = "default_opacity")]
    pub value: f64,
}

/// Stroke encoding configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StrokeEncoding {
    #[serde(default = "default_stroke_width")]
    pub width: f64,
    #[serde(default)]
    pub style: LineStyle,
    #[serde(default)]
    pub vary_by_series: bool,
}

/// Visual encoding configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EncodingConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<ColorEncoding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<SizeEncoding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<ShapeEncoding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<OpacityEncoding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<StrokeEncoding>,
}

/// Axis configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AxisConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default)]
    pub scale: ScaleKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default = "default_true")]
    pub show_grid: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tick_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

/// Legend placement.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LegendPosition {
    #[default]
    TopRight,
    TopLeft,
    BottomRight,
    BottomLeft,
    Right,
    Bottom,
    Hidden,
}

/// Legend configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LegendConfig {
    #[serde(default = "default_true")]
    pub show: bool,
    #[serde(default)]
    pub position: LegendPosition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

impl Default for LegendConfig {
    fn default() -> Self {
        Self {
            show: true,
            position: LegendPosition::default(),
            title: None,
        }
    }
}

/// Chart annotation configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AnnotationConfig {
    pub text: String,
    pub x: f64,
    pub y: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Chart margins in pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Margin {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

impl Default for Margin {
    fn default() -> Self {
        Self {
            top: 48.0,
            right: 28.0,
            bottom: 52.0,
            left: 64.0,
        }
    }
}

/// Layout configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LayoutConfig {
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub x_axis: AxisConfig,
    #[serde(default)]
    pub y_axis: AxisConfig,
    #[serde(default)]
    pub legend: LegendConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin: Option<Margin>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub annotations: Vec<AnnotationConfig>,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            width: default_width(),
            height: default_height(),
            title: None,
            subtitle: None,
            x_axis: AxisConfig::default(),
            y_axis: AxisConfig::default(),
            legend: LegendConfig::default(),
            margin: None,
            annotations: Vec::new(),
        }
    }
}

/// Interaction configuration for interactive backends (Plotly, Canvas, WebGL).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct InteractionConfig {
    #[serde(default = "default_true")]
    pub hover: bool,
    #[serde(default = "default_true")]
    pub zoom: bool,
    #[serde(default = "default_true")]
    pub pan: bool,
    #[serde(default)]
    pub crosshair: bool,
    #[serde(default)]
    pub selection: bool,
}

impl Default for InteractionConfig {
    fn default() -> Self {
        Self {
            hover: true,
            zoom: true,
            pan: true,
            crosshair: false,
            selection: false,
        }
    }
}

/// Chart-specific declarative parameters.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ChartOptions {
    /// Number of histogram bins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bins: Option<usize>,
    /// KDE bandwidth override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bandwidth: Option<f64>,
    /// Selected Greek for `GreeksSurface`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub greek: Option<GreekType>,
    /// Confidence level (e.g., 0.95) for fan charts / intervals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence_level: Option<f64>,
    /// Missing value handling policy.
    #[serde(default)]
    pub missing_values: MissingValuePolicy,
    /// Maximum rendered points before deterministic downsampling.
    #[serde(default = "default_max_points")]
    pub max_points: usize,
    /// Normalize values (e.g., density/probability or base-100 index).
    #[serde(default)]
    pub normalized: bool,
}

impl Default for ChartOptions {
    fn default() -> Self {
        Self {
            bins: None,
            bandwidth: None,
            greek: None,
            confidence_level: None,
            missing_values: MissingValuePolicy::default(),
            max_points: default_max_points(),
            normalized: false,
        }
    }
}

/// Canonical declarative chart configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ChartConfig {
    /// Schema version.
    #[serde(default = "default_config_version")]
    pub version: String,
    /// Chart type identifier.
    pub chart_type: ChartType,
    /// Data mapping.
    #[serde(default)]
    pub mapping: DataMapping,
    /// Visual encoding.
    #[serde(default)]
    pub encoding: EncodingConfig,
    /// Layout, axes, legends, annotations.
    #[serde(default)]
    pub layout: LayoutConfig,
    /// Interactive controls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction: Option<InteractionConfig>,
    /// Chart-specific options.
    #[serde(default)]
    pub options: ChartOptions,
    /// Theme name (`"light"` or `"dark"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// Backend-specific overrides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backend_overrides: Option<HashMap<String, serde_json::Value>>,
}

impl ChartConfig {
    /// Create a new configuration for a given `ChartType` with deterministic defaults.
    pub fn new(chart_type: ChartType) -> Self {
        Self {
            version: default_config_version(),
            chart_type,
            mapping: DataMapping::default(),
            encoding: EncodingConfig::default(),
            layout: LayoutConfig::default(),
            interaction: None,
            options: ChartOptions::default(),
            theme: None,
            backend_overrides: None,
        }
    }

    /// Parse a `ChartConfig` from JSON with strict unknown-field rejection.
    pub fn from_json(json: &str) -> Result<Self, ConfigError> {
        let cfg: Self =
            serde_json::from_str(json).map_err(|e| ConfigError::JsonParse(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Serialize to pretty JSON.
    pub fn to_json(&self) -> Result<String, ConfigError> {
        serde_json::to_string_pretty(self).map_err(|e| ConfigError::Serialize(e.to_string()))
    }

    /// Parse a `ChartConfig` from TOML with strict unknown-field rejection.
    pub fn from_toml(toml_str: &str) -> Result<Self, ConfigError> {
        let cfg: Self =
            toml::from_str(toml_str).map_err(|e| ConfigError::TomlParse(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Serialize to TOML.
    pub fn to_toml(&self) -> Result<String, ConfigError> {
        toml::to_string_pretty(self).map_err(|e| ConfigError::Serialize(e.to_string()))
    }

    /// Validate configuration invariants.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.version != CONFIG_VERSION {
            return Err(ConfigError::UnsupportedVersion {
                expected: CONFIG_VERSION.to_string(),
                found: self.version.clone(),
            });
        }
        if self.layout.width == 0 || self.layout.height == 0 {
            return Err(ConfigError::InvalidField {
                field: "layout.width/height".to_string(),
                message: "Dimensions must be greater than zero".to_string(),
            });
        }
        if let (Some(min), Some(max)) = (self.layout.x_axis.min, self.layout.x_axis.max) {
            if min >= max {
                return Err(ConfigError::InvalidField {
                    field: "layout.x_axis.min/max".to_string(),
                    message: "min must be strictly less than max".to_string(),
                });
            }
        }
        if let (Some(min), Some(max)) = (self.layout.y_axis.min, self.layout.y_axis.max) {
            if min >= max {
                return Err(ConfigError::InvalidField {
                    field: "layout.y_axis.min/max".to_string(),
                    message: "min must be strictly less than max".to_string(),
                });
            }
        }
        if let Some(bins) = self.options.bins {
            if bins == 0 {
                return Err(ConfigError::InvalidField {
                    field: "options.bins".to_string(),
                    message: "bins must be >= 1".to_string(),
                });
            }
        }
        if let Some(bw) = self.options.bandwidth {
            if !bw.is_finite() || bw <= 0.0 {
                return Err(ConfigError::InvalidField {
                    field: "options.bandwidth".to_string(),
                    message: "bandwidth must be finite and > 0".to_string(),
                });
            }
        }
        if let Some(cl) = self.options.confidence_level {
            if !cl.is_finite() || cl <= 0.0 || cl >= 1.0 {
                return Err(ConfigError::InvalidField {
                    field: "options.confidence_level".to_string(),
                    message: "confidence_level must be in (0, 1)".to_string(),
                });
            }
        }
        Ok(())
    }
}

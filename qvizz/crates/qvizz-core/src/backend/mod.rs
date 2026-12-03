//! Canonical backend contract, capabilities, and explicit fallback policy.

use serde::{Deserialize, Serialize};

use crate::chart::{ChartOutput, OutputFormat, RenderSpec};
use crate::config::ChartType;
use crate::error::{BackendError, VizError};

/// Supported rendering backend identifiers.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum BackendKind {
    Svg,
    Plotly,
    Canvas,
    WebGl,
}

impl BackendKind {
    /// Canonical lowercase name.
    pub fn as_str(self) -> &'static str {
        match self {
            BackendKind::Svg => "svg",
            BackendKind::Plotly => "plotly",
            BackendKind::Canvas => "canvas",
            BackendKind::WebGl => "webgl",
        }
    }

    /// Parse backend name case-insensitively.
    pub fn from_name(name: &str) -> Result<Self, BackendError> {
        match name.to_ascii_lowercase().as_str() {
            "svg" => Ok(BackendKind::Svg),
            "plotly" => Ok(BackendKind::Plotly),
            "canvas" => Ok(BackendKind::Canvas),
            "webgl" => Ok(BackendKind::WebGl),
            _ => Err(BackendError::Unavailable(name.to_string())),
        }
    }
}

/// Capabilities exposed by a rendering backend.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackendCapabilities {
    pub kind: BackendKind,
    pub formats: Vec<OutputFormat>,
    pub interactive: bool,
    pub streaming: bool,
    pub supports_3d_surface: bool,
    pub max_tested_points: usize,
    pub runtime_requirements: Vec<String>,
    pub unsupported_charts: Vec<ChartType>,
}

impl Default for BackendCapabilities {
    fn default() -> Self {
        Self {
            kind: BackendKind::Svg,
            formats: vec![OutputFormat::Svg],
            interactive: false,
            streaming: false,
            supports_3d_surface: false,
            max_tested_points: 100_000,
            runtime_requirements: Vec::new(),
            unsupported_charts: Vec::new(),
        }
    }
}

/// Explicit fallback policy when a requested backend is unavailable or incompatible.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum FallbackPolicy {
    /// Never fall back; return `BackendError` immediately.
    #[default]
    Strict,
    /// Try fallback backends in order and report the reason.
    FallbackChain(Vec<BackendKind>),
}

/// Result of resolving a backend with optional fallback.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackendSelection {
    pub requested: BackendKind,
    pub selected: BackendKind,
    pub fallback_reason: Option<String>,
}

/// Canonical backend trait implemented by every renderer in `qvizz-backends`.
pub trait Backend: Send + Sync {
    /// Backend kind identifier.
    fn kind(&self) -> BackendKind;

    /// Human-readable backend name.
    fn name(&self) -> &'static str {
        self.kind().as_str()
    }

    /// Declared capabilities and limits.
    fn capabilities(&self) -> BackendCapabilities;

    /// Validate that `spec` can be rendered by this backend without changing semantics.
    fn validate_spec(&self, spec: &RenderSpec) -> Result<(), BackendError> {
        let caps = self.capabilities();
        if caps.unsupported_charts.contains(&spec.chart_type) {
            return Err(BackendError::UnsupportedFeature {
                backend: self.name().to_string(),
                feature: spec.chart_type.as_str().to_string(),
            });
        }
        Ok(())
    }

    /// Render a `RenderSpec` into a `ChartOutput`.
    fn render(&self, spec: &RenderSpec) -> Result<ChartOutput, VizError>;
}

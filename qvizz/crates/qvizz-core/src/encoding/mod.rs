//! Visual encoding types and scale/overflow abstractions.

use serde::{Deserialize, Serialize};

/// Kind of scale used for a continuous or discrete axis/channel.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScaleKind {
    #[default]
    Linear,
    Log10,
    Time,
    Category,
}

/// Marker symbol shapes for color-independent accessibility encoding.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SymbolShape {
    #[default]
    Circle,
    Square,
    Diamond,
    TriangleUp,
    TriangleDown,
    Cross,
    Plus,
}

impl SymbolShape {
    /// Deterministic cycle of accessible shapes.
    pub const ALL: [SymbolShape; 7] = [
        SymbolShape::Circle,
        SymbolShape::Square,
        SymbolShape::Diamond,
        SymbolShape::TriangleUp,
        SymbolShape::TriangleDown,
        SymbolShape::Cross,
        SymbolShape::Plus,
    ];

    /// Pick a shape for a given series index.
    pub fn for_index(index: usize) -> Self {
        Self::ALL[index % Self::ALL.len()]
    }
}

/// Line stroke dash style for color-independent series differentiation.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LineStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
}

impl LineStyle {
    /// Deterministic cycle of line styles.
    pub const ALL: [LineStyle; 4] = [
        LineStyle::Solid,
        LineStyle::Dashed,
        LineStyle::Dotted,
        LineStyle::DashDot,
    ];

    /// Pick a line style for a given series index.
    pub fn for_index(index: usize) -> Self {
        Self::ALL[index % Self::ALL.len()]
    }

    /// SVG `stroke-dasharray` value, if any.
    pub fn svg_dash_array(self) -> Option<&'static str> {
        match self {
            LineStyle::Solid => None,
            LineStyle::Dashed => Some("6,4"),
            LineStyle::Dotted => Some("2,3"),
            LineStyle::DashDot => Some("6,3,2,3"),
        }
    }
}

/// Policy when the number of discrete categories exceeds the palette capacity.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OverflowPolicy {
    /// Collapse excess categories into a neutral `"Other"` bucket/color.
    #[default]
    GroupIntoOther,
    /// Return a `PaletteError::CategoryOverflow` error.
    Error,
}

/// Resolved visual encoding for a single series or mark.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedSeriesStyle {
    /// Resolved CSS hex color (`#RRGGBB`).
    pub color: String,
    /// Marker shape.
    pub shape: SymbolShape,
    /// Stroke line style.
    pub line_style: LineStyle,
    /// Stroke width in pixels.
    pub stroke_width: f64,
    /// Fill/stroke opacity in `[0.0, 1.0]`.
    pub opacity: f64,
}

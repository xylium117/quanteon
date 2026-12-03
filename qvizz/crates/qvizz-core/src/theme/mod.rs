//! Visual theme engine for QVizz (explicit Light and Dark themes).

use serde::{Deserialize, Serialize};

use crate::config::Margin;
use crate::error::ThemeError;
use crate::palette::Palette;

/// Explicit theme variant.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemeKind {
    #[default]
    Light,
    Dark,
}

/// Typography design tokens.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TypographyTokens {
    pub font_family: String,
    pub title_size: f64,
    pub subtitle_size: f64,
    pub axis_title_size: f64,
    pub tick_label_size: f64,
    pub legend_size: f64,
    pub annotation_size: f64,
}

/// Spacing design tokens.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct SpacingTokens {
    pub default_margin: Margin,
    pub title_gap: f64,
    pub legend_padding: f64,
    pub tick_length: f64,
    pub tick_label_gap: f64,
}

/// Surface and foreground colors.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SurfaceColors {
    pub background: String,
    pub plot_background: String,
    pub foreground: String,
    pub muted_foreground: String,
    pub border: String,
}

/// Axis colors.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AxisColors {
    pub line: String,
    pub tick: String,
    pub label: String,
    pub title: String,
}

/// Gridline colors.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GridColors {
    pub major: String,
    pub minor: String,
    pub zero_line: String,
}

/// Legend visual styling.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LegendStyle {
    pub background: String,
    pub border: String,
    pub text: String,
    pub opacity: f64,
}

/// Annotation visual styling.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnnotationStyle {
    pub background: String,
    pub border: String,
    pub text: String,
    pub accent: String,
}

/// Complete serializable theme definition.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Theme {
    pub name: String,
    pub kind: ThemeKind,
    pub typography: TypographyTokens,
    pub spacing: SpacingTokens,
    pub surface: SurfaceColors,
    pub axis: AxisColors,
    pub grid: GridColors,
    pub legend: LegendStyle,
    pub annotation: AnnotationStyle,
    pub default_palette: String,
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

impl Theme {
    /// Canonical light theme (publication-ready, WCAG AA contrast >= 4.5:1).
    pub fn light() -> Self {
        Self {
            name: "light".to_string(),
            kind: ThemeKind::Light,
            typography: TypographyTokens {
                font_family:
                    "Inter, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif"
                        .to_string(),
                title_size: 16.0,
                subtitle_size: 12.0,
                axis_title_size: 12.0,
                tick_label_size: 11.0,
                legend_size: 11.0,
                annotation_size: 11.0,
            },
            spacing: SpacingTokens {
                default_margin: Margin::default(),
                title_gap: 8.0,
                legend_padding: 8.0,
                tick_length: 5.0,
                tick_label_gap: 6.0,
            },
            surface: SurfaceColors {
                background: "#FFFFFF".to_string(),
                plot_background: "#FAFAFA".to_string(),
                foreground: "#111827".to_string(),
                muted_foreground: "#4B5563".to_string(),
                border: "#E5E7EB".to_string(),
            },
            axis: AxisColors {
                line: "#374151".to_string(),
                tick: "#6B7280".to_string(),
                label: "#374151".to_string(),
                title: "#111827".to_string(),
            },
            grid: GridColors {
                major: "#E5E7EB".to_string(),
                minor: "#F3F4F6".to_string(),
                zero_line: "#9CA3AF".to_string(),
            },
            legend: LegendStyle {
                background: "#FFFFFF".to_string(),
                border: "#D1D5DB".to_string(),
                text: "#1F2937".to_string(),
                opacity: 0.92,
            },
            annotation: AnnotationStyle {
                background: "#F9FAFB".to_string(),
                border: "#9CA3AF".to_string(),
                text: "#111827".to_string(),
                accent: "#0072B2".to_string(),
            },
            default_palette: "okabe-ito".to_string(),
        }
    }

    /// Canonical dark theme (high-contrast dark surface).
    pub fn dark() -> Self {
        Self {
            name: "dark".to_string(),
            kind: ThemeKind::Dark,
            typography: TypographyTokens {
                font_family:
                    "Inter, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif"
                        .to_string(),
                title_size: 16.0,
                subtitle_size: 12.0,
                axis_title_size: 12.0,
                tick_label_size: 11.0,
                legend_size: 11.0,
                annotation_size: 11.0,
            },
            spacing: SpacingTokens {
                default_margin: Margin::default(),
                title_gap: 8.0,
                legend_padding: 8.0,
                tick_length: 5.0,
                tick_label_gap: 6.0,
            },
            surface: SurfaceColors {
                background: "#0F172A".to_string(),
                plot_background: "#1E293B".to_string(),
                foreground: "#F8FAFC".to_string(),
                muted_foreground: "#CBD5E1".to_string(),
                border: "#334155".to_string(),
            },
            axis: AxisColors {
                line: "#94A3B8".to_string(),
                tick: "#94A3B8".to_string(),
                label: "#E2E8F0".to_string(),
                title: "#F8FAFC".to_string(),
            },
            grid: GridColors {
                major: "#334155".to_string(),
                minor: "#1E293B".to_string(),
                zero_line: "#64748B".to_string(),
            },
            legend: LegendStyle {
                background: "#0F172A".to_string(),
                border: "#475569".to_string(),
                text: "#F1F5F9".to_string(),
                opacity: 0.92,
            },
            annotation: AnnotationStyle {
                background: "#1E293B".to_string(),
                border: "#64748B".to_string(),
                text: "#F8FAFC".to_string(),
                accent: "#56B4E9".to_string(),
            },
            default_palette: "okabe-ito".to_string(),
        }
    }

    /// Resolve a theme explicitly by name (`"light"` or `"dark"`).
    pub fn by_name(name: &str) -> Result<Self, ThemeError> {
        match name.to_ascii_lowercase().as_str() {
            "light" => Ok(Self::light()),
            "dark" => Ok(Self::dark()),
            _ => Err(ThemeError::UnknownTheme(name.to_string())),
        }
    }

    /// Return the default categorical palette for this theme.
    pub fn palette(&self) -> Palette {
        Palette::builtin(&self.default_palette).unwrap_or_else(|_| {
            Palette::builtin("okabe-ito").expect("built-in okabe-ito palette must exist")
        })
    }
}

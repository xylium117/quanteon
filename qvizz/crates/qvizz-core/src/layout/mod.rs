//! Shared layout computation, nice tick generation, and numeric formatting.
//!
//! All charts and backends reuse this module rather than reimplementing
//! axis bounds, tick spacing, or number formatting independently.

use serde::{Deserialize, Serialize};

use crate::config::{AxisConfig, LayoutConfig, Margin};
use crate::theme::Theme;

/// Computed plot rectangle in pixel coordinates.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct PlotRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl PlotRect {
    /// Compute plot rectangle from `LayoutConfig` and `Theme`.
    pub fn from_layout(layout: &LayoutConfig, theme: &Theme) -> Self {
        let mut margin = layout.margin.unwrap_or(theme.spacing.default_margin);
        if layout.title.is_some() {
            margin.top = margin.top.max(48.0);
        }
        if layout.subtitle.is_some() {
            margin.top = margin.top.max(64.0);
        }
        let width = (layout.width as f64 - margin.left - margin.right).max(10.0);
        let height = (layout.height as f64 - margin.top - margin.bottom).max(10.0);
        Self {
            x: margin.left,
            y: margin.top,
            width,
            height,
        }
    }

    /// Map a data X value in `[domain_min, domain_max]` to pixel X.
    pub fn map_x(&self, val: f64, domain_min: f64, domain_max: f64) -> f64 {
        let span = domain_max - domain_min;
        if !span.is_finite() || span.abs() < f64::EPSILON {
            return self.x + self.width * 0.5;
        }
        self.x + ((val - domain_min) / span) * self.width
    }

    /// Map a data Y value in `[domain_min, domain_max]` to pixel Y (inverted SVG Y).
    pub fn map_y(&self, val: f64, domain_min: f64, domain_max: f64) -> f64 {
        let span = domain_max - domain_min;
        if !span.is_finite() || span.abs() < f64::EPSILON {
            return self.y + self.height * 0.5;
        }
        self.y + self.height - ((val - domain_min) / span) * self.height
    }
}

/// A single axis tick mark.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Tick {
    pub value: f64,
    pub label: String,
}

/// Compute nice axis bounds from raw data min/max and optional `AxisConfig` overrides.
pub fn compute_bounds(raw_min: f64, raw_max: f64, axis: &AxisConfig) -> (f64, f64) {
    let mut min = if raw_min.is_finite() { raw_min } else { 0.0 };
    let mut max = if raw_max.is_finite() { raw_max } else { 1.0 };

    if let Some(cfg_min) = axis.min {
        min = cfg_min;
    }
    if let Some(cfg_max) = axis.max {
        max = cfg_max;
    }

    if (max - min).abs() < f64::EPSILON {
        let pad = if min.abs() > f64::EPSILON {
            min.abs() * 0.1
        } else {
            1.0
        };
        if axis.min.is_none() {
            min -= pad;
        }
        if axis.max.is_none() {
            max += pad;
        }
    }

    (min, max)
}

/// Heckbert's "nice numbers" algorithm for human-readable axis ticks.
fn nice_num(range: f64, round: bool) -> f64 {
    let exp = range.log10().floor();
    let frac = range / 10.0_f64.powf(exp);
    let nice_frac = if round {
        if frac < 1.5 {
            1.0
        } else if frac < 3.0 {
            2.0
        } else if frac < 7.0 {
            5.0
        } else {
            10.0
        }
    } else if frac <= 1.0 {
        1.0
    } else if frac <= 2.0 {
        2.0
    } else if frac <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice_frac * 10.0_f64.powf(exp)
}

/// Generate nice ticks within `[min, max]`.
pub fn generate_ticks(
    min: f64,
    max: f64,
    desired_count: usize,
    format_hint: Option<&str>,
) -> Vec<Tick> {
    if !min.is_finite() || !max.is_finite() || min >= max {
        return vec![Tick {
            value: if min.is_finite() { min } else { 0.0 },
            label: format_number(if min.is_finite() { min } else { 0.0 }, format_hint),
        }];
    }
    let count = desired_count.clamp(2, 20);
    let range = nice_num(max - min, false);
    let step = nice_num(range / (count - 1) as f64, true);
    if !step.is_finite() || step <= 0.0 {
        return Vec::new();
    }

    let start = (min / step).ceil() * step;
    let mut ticks = Vec::new();
    let mut val = start;
    let mut guard = 0usize;
    while val <= max + step * 1e-6 && guard < 100 {
        let cleaned = if val.abs() < step * 1e-9 { 0.0 } else { val };
        ticks.push(Tick {
            value: cleaned,
            label: format_number(cleaned, format_hint),
        });
        val += step;
        guard += 1;
    }
    ticks
}

/// Format a numeric value concisely for axis ticks and labels.
pub fn format_number(value: f64, format_hint: Option<&str>) -> String {
    if !value.is_finite() {
        return "NaN".to_string();
    }
    if let Some(hint) = format_hint {
        if hint == "%" || hint == "percent" {
            return format!("{:.1}%", value * 100.0);
        }
        if hint == "currency" || hint == "$" {
            return format!("${:.2}", value);
        }
        if hint == "int" {
            return format!("{}", value.round() as i64);
        }
    }
    let abs = value.abs();
    if abs == 0.0 {
        "0".to_string()
    } else if !(1e-3..1_000_000.0).contains(&abs) {
        format!("{:.2e}", value)
    } else if (value - value.round()).abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else if abs >= 100.0 {
        format!("{:.1}", value)
    } else if abs >= 1.0 {
        format!("{:.2}", value)
    } else {
        format!("{:.3}", value)
    }
}

/// Compute effective margins from layout + theme.
pub fn effective_margin(layout: &LayoutConfig, theme: &Theme) -> Margin {
    layout.margin.unwrap_or(theme.spacing.default_margin)
}

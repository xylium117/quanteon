//! Portfolio charts: CorrelationHeatmap, FactorExposure, RiskDecomposition,
//! AttributionWaterfall, Allocation, EfficientFrontier.

use qvizz_core::chart::{Chart, ChartMetadata, LegendItem, Primitive, RenderSpec};
use qvizz_core::config::{ChartConfig, ChartType, PaletteRef};
use qvizz_core::data::{ChartData, ColumnData};
use qvizz_core::encoding::{LineStyle, SymbolShape};
use qvizz_core::error::{ValidationError, VizError};
use qvizz_core::palette::{Palette, StatusLevel};
use qvizz_core::theme::Theme;

use crate::common::{
    assemble_spec, clean_xy, extract_matrix, extract_xy_series, min_max_finite,
    resolve_continuous_palette, resolve_series_style,
};

fn extract_labeled_bars(data: &ChartData) -> Result<(Vec<String>, Vec<f64>), VizError> {
    match data {
        ChartData::Table(t) if t.columns.len() >= 2 => {
            let labels = match &t.columns[0].data {
                ColumnData::Category(v) => v.clone(),
                _ => (0..t.row_count())
                    .map(|i| format!("Item {}", i + 1))
                    .collect(),
            };
            let vals =
                t.columns[1]
                    .data
                    .as_f64()
                    .ok_or_else(|| ValidationError::InvalidNumeric {
                        field: t.columns[1].name.clone(),
                        message: "Expected numeric values".to_string(),
                    })?;
            Ok((labels, vals))
        }
        ChartData::Series(s) if !s.is_empty() => {
            let first = &s[0];
            let labels = (0..first.y.len())
                .map(|i| format!("Asset {}", i + 1))
                .collect();
            Ok((labels, first.y.clone()))
        }
        _ => Err(ValidationError::EmptyData(
            "Expected Table(category, float) or Series".to_string(),
        )
        .into()),
    }
}

/// Correlation matrix heatmap (diverging palette centered at 0).
pub struct CorrelationHeatmapChart;

impl Chart for CorrelationHeatmapChart {
    fn chart_type(&self) -> ChartType {
        ChartType::CorrelationHeatmap
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::CorrelationHeatmap,
            name: "Correlation Heatmap".to_string(),
            category: "portfolio".to_string(),
            description: "Symmetric asset correlation heatmap".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, _config: &ChartConfig) -> Result<(), VizError> {
        let _ = extract_matrix(data)?;
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let mat = extract_matrix(data)?;
        let palette = resolve_continuous_palette(
            config,
            PaletteRef::Diverging {
                name: "rdbu".to_string(),
                reverse: false,
            },
        )?;
        let mut colors = Vec::with_capacity(mat.values.len());
        for &v in &mat.values {
            let t = if v.is_finite() {
                ((v + 1.0) * 0.5).clamp(0.0, 1.0)
            } else {
                0.5
            };
            colors.push(palette.sample_continuous(t)?);
        }

        Ok(assemble_spec(
            ChartType::CorrelationHeatmap,
            config,
            theme,
            (0.0, mat.col_labels.len() as f64),
            (0.0, mat.row_labels.len() as f64),
            mat.col_labels.clone(),
            mat.row_labels.clone(),
            vec![Primitive::Heatmap {
                row_labels: mat.row_labels.clone(),
                col_labels: mat.col_labels.clone(),
                values: mat.values.clone(),
                colors,
                min_val: -1.0,
                max_val: 1.0,
            }],
            Vec::new(),
        ))
    }
}

/// Signed bar chart for Factor Exposure, Risk Decomposition, and Allocation.
pub struct PortfolioBarChart {
    pub kind: ChartType,
}

impl Chart for PortfolioBarChart {
    fn chart_type(&self) -> ChartType {
        self.kind
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: self.kind,
            name: self.kind.as_str().to_string(),
            category: "portfolio".to_string(),
            description: format!("Portfolio {} chart", self.kind.as_str()),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, _config: &ChartConfig) -> Result<(), VizError> {
        let (labels, vals) = extract_labeled_bars(data)?;
        if labels.is_empty() || vals.is_empty() {
            return Err(ValidationError::EmptyData("No portfolio items".to_string()).into());
        }
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let (labels, vals) = extract_labeled_bars(data)?;
        let pos_style = resolve_series_style(0, config, theme)?;
        let neg_color = Palette::status_color(StatusLevel::Critical).to_string();

        let n = labels.len();
        let mut x0 = Vec::with_capacity(n);
        let mut x1 = Vec::with_capacity(n);
        let mut y0 = Vec::with_capacity(n);
        let mut y1 = Vec::with_capacity(n);
        let mut colors = Vec::with_capacity(n);
        let mut ymin = 0.0_f64;
        let mut ymax = 0.0_f64;

        for (i, &v) in vals.iter().enumerate() {
            let val = if v.is_finite() { v } else { 0.0 };
            x0.push(i as f64 + 0.15);
            x1.push(i as f64 + 0.85);
            y0.push(0.0_f64.min(val));
            y1.push(0.0_f64.max(val));
            ymin = ymin.min(val);
            ymax = ymax.max(val);
            colors.push(if val >= 0.0 {
                pos_style.color.clone()
            } else {
                neg_color.clone()
            });
        }

        Ok(assemble_spec(
            self.kind,
            config,
            theme,
            (0.0, n as f64),
            (ymin, ymax * 1.08),
            labels,
            Vec::new(),
            vec![Primitive::Bars {
                name: self.kind.as_str().to_string(),
                x0,
                x1,
                y0,
                y1,
                colors,
                opacity: pos_style.opacity,
            }],
            Vec::new(),
        ))
    }
}

/// Attribution waterfall chart.
pub struct AttributionWaterfallChart;

impl Chart for AttributionWaterfallChart {
    fn chart_type(&self) -> ChartType {
        ChartType::AttributionWaterfall
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::AttributionWaterfall,
            name: "Attribution Waterfall".to_string(),
            category: "portfolio".to_string(),
            description: "Cumulative performance attribution waterfall".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, _config: &ChartConfig) -> Result<(), VizError> {
        let (labels, _) = extract_labeled_bars(data)?;
        if labels.is_empty() {
            return Err(ValidationError::EmptyData("Empty attribution data".to_string()).into());
        }
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let (mut labels, vals) = extract_labeled_bars(data)?;
        let pos_color = Palette::status_color(StatusLevel::Good).to_string();
        let neg_color = Palette::status_color(StatusLevel::Critical).to_string();
        let total_color = resolve_series_style(0, config, theme)?.color;

        let mut running = 0.0_f64;
        let mut x0 = Vec::with_capacity(vals.len() + 1);
        let mut x1 = Vec::with_capacity(vals.len() + 1);
        let mut y0 = Vec::with_capacity(vals.len() + 1);
        let mut y1 = Vec::with_capacity(vals.len() + 1);
        let mut colors = Vec::with_capacity(vals.len() + 1);
        let mut ymin = 0.0_f64;
        let mut ymax = 0.0_f64;

        for (i, &v) in vals.iter().enumerate() {
            let delta = if v.is_finite() { v } else { 0.0 };
            let next = running + delta;
            x0.push(i as f64 + 0.15);
            x1.push(i as f64 + 0.85);
            y0.push(running.min(next));
            y1.push(running.max(next));
            ymin = ymin.min(running).min(next);
            ymax = ymax.max(running).max(next);
            colors.push(if delta >= 0.0 {
                pos_color.clone()
            } else {
                neg_color.clone()
            });
            running = next;
        }

        let total_idx = vals.len();
        labels.push("Total".to_string());
        x0.push(total_idx as f64 + 0.15);
        x1.push(total_idx as f64 + 0.85);
        y0.push(0.0_f64.min(running));
        y1.push(0.0_f64.max(running));
        colors.push(total_color);

        Ok(assemble_spec(
            ChartType::AttributionWaterfall,
            config,
            theme,
            (0.0, labels.len() as f64),
            (ymin, ymax * 1.08),
            labels,
            Vec::new(),
            vec![Primitive::Bars {
                name: "Attribution".to_string(),
                x0,
                x1,
                y0,
                y1,
                colors,
                opacity: 0.9,
            }],
            Vec::new(),
        ))
    }
}

/// Efficient frontier chart (volatility vs expected return).
pub struct EfficientFrontierChart;

impl Chart for EfficientFrontierChart {
    fn chart_type(&self) -> ChartType {
        ChartType::EfficientFrontier
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::EfficientFrontier,
            name: "Efficient Frontier".to_string(),
            category: "portfolio".to_string(),
            description: "Risk-return efficient frontier curve".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        let _ = extract_xy_series(data, config)?;
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let series = extract_xy_series(data, config)?;
        let mut primitives = Vec::new();
        let mut legend = Vec::new();
        let mut xmin = f64::INFINITY;
        let mut xmax = f64::NEG_INFINITY;
        let mut ymin = f64::INFINITY;
        let mut ymax = f64::NEG_INFINITY;

        for (idx, s) in series.into_iter().enumerate() {
            let (cx, cy) = clean_xy(&s.x, &s.y, config.options.missing_values)?;
            let style = resolve_series_style(idx, config, theme)?;
            let (lx, hx) = min_max_finite(&cx);
            let (ly, hy) = min_max_finite(&cy);
            xmin = xmin.min(lx);
            xmax = xmax.max(hx);
            ymin = ymin.min(ly);
            ymax = ymax.max(hy);
            primitives.push(Primitive::Line {
                name: s.name.clone(),
                x: cx.clone(),
                y: cy.clone(),
                color: style.color.clone(),
                width: style.stroke_width,
                style: style.line_style,
            });
            primitives.push(Primitive::Points {
                name: s.name.clone(),
                x: cx,
                y: cy,
                color: style.color.clone(),
                size: 4.5,
                shape: SymbolShape::Circle,
                opacity: style.opacity,
            });
            legend.push(LegendItem {
                label: s.name,
                color: style.color,
                shape: SymbolShape::Circle,
                line_style: LineStyle::Solid,
            });
        }

        Ok(assemble_spec(
            ChartType::EfficientFrontier,
            config,
            theme,
            (xmin, xmax),
            (ymin, ymax),
            Vec::new(),
            Vec::new(),
            primitives,
            legend,
        ))
    }
}

//! General-purpose charts: Line, Area, Scatter, Bar, GroupedBar, StackedBar, Heatmap.

use qvizz_core::chart::{Chart, ChartMetadata, LegendItem, Primitive, RenderSpec};
use qvizz_core::config::{ChartConfig, ChartType, PaletteRef};
use qvizz_core::data::ChartData;
use qvizz_core::encoding::{LineStyle, SymbolShape};
use qvizz_core::error::{ValidationError, VizError};
use qvizz_core::theme::Theme;

use crate::common::{
    assemble_spec, clean_xy, downsample_lttb, extract_matrix, extract_xy_series, min_max_finite,
    resolve_continuous_palette, resolve_series_style,
};

/// Generic XY chart supporting Line, Area, and Scatter.
pub struct XyChart {
    pub kind: ChartType,
}

impl Chart for XyChart {
    fn chart_type(&self) -> ChartType {
        self.kind
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: self.kind,
            name: self.kind.as_str().to_string(),
            category: "general".to_string(),
            description: format!("General-purpose {} chart", self.kind.as_str()),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        let series = extract_xy_series(data, config)?;
        if series.is_empty() {
            return Err(ValidationError::EmptyData("No series provided".to_string()).into());
        }
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let series_list = extract_xy_series(data, config)?;
        let mut primitives = Vec::new();
        let mut legend = Vec::new();
        let mut xmin = f64::INFINITY;
        let mut xmax = f64::NEG_INFINITY;
        let mut ymin = f64::INFINITY;
        let mut ymax = f64::NEG_INFINITY;

        for (idx, s) in series_list.into_iter().enumerate() {
            let (cx, cy) = clean_xy(&s.x, &s.y, config.options.missing_values)?;
            if cx.is_empty() {
                continue;
            }
            let (sx, sy) = downsample_lttb(&cx, &cy, config.options.max_points);
            let style = resolve_series_style(idx, config, theme)?;
            let (lx, hx) = min_max_finite(&sx);
            let (ly, hy) = min_max_finite(&sy);
            xmin = xmin.min(lx);
            xmax = xmax.max(hx);
            ymin = ymin.min(ly);
            ymax = ymax.max(hy);

            match self.kind {
                ChartType::Line => {
                    primitives.push(Primitive::Line {
                        name: s.name.clone(),
                        x: sx,
                        y: sy,
                        color: style.color.clone(),
                        width: style.stroke_width,
                        style: style.line_style,
                    });
                }
                ChartType::Area => {
                    primitives.push(Primitive::Area {
                        name: s.name.clone(),
                        x: sx.clone(),
                        y: sy.clone(),
                        y_lower: s.lower,
                        baseline: ymin.min(0.0),
                        color: style.color.clone(),
                        opacity: 0.30,
                    });
                    primitives.push(Primitive::Line {
                        name: s.name.clone(),
                        x: sx,
                        y: sy,
                        color: style.color.clone(),
                        width: style.stroke_width,
                        style: style.line_style,
                    });
                }
                ChartType::Scatter => {
                    primitives.push(Primitive::Points {
                        name: s.name.clone(),
                        x: sx,
                        y: sy,
                        color: style.color.clone(),
                        size: 5.0,
                        shape: style.shape,
                        opacity: style.opacity,
                    });
                }
                _ => unreachable!(),
            }

            legend.push(LegendItem {
                label: s.name,
                color: style.color,
                shape: style.shape,
                line_style: style.line_style,
            });
        }

        if primitives.is_empty() {
            return Err(ValidationError::EmptyData("No finite points to plot".to_string()).into());
        }

        Ok(assemble_spec(
            self.kind,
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

/// Bar chart family (Bar, GroupedBar, StackedBar).
pub struct BarChart {
    pub kind: ChartType,
}

impl Chart for BarChart {
    fn chart_type(&self) -> ChartType {
        self.kind
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: self.kind,
            name: self.kind.as_str().to_string(),
            category: "general".to_string(),
            description: format!("{} categorical bar chart", self.kind.as_str()),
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
        let series_list = extract_xy_series(data, config)?;
        let n_series = series_list.len().max(1);
        let n_cats = series_list.iter().map(|s| s.y.len()).max().unwrap_or(0);
        if n_cats == 0 {
            return Err(ValidationError::EmptyData("No bar values".to_string()).into());
        }

        let categories: Vec<String> = match data {
            ChartData::Table(t) => t
                .columns
                .first()
                .and_then(|c| match &c.data {
                    qvizz_core::data::ColumnData::Category(cats) => Some(cats.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| (0..n_cats).map(|i| format!("Cat {}", i + 1)).collect()),
            _ => (0..n_cats).map(|i| format!("Cat {}", i + 1)).collect(),
        };

        let mut primitives = Vec::new();
        let mut legend = Vec::new();
        let mut ymin = 0.0_f64;
        let mut ymax = 0.0_f64;
        let mut cumulative_pos = vec![0.0_f64; n_cats];
        let mut cumulative_neg = vec![0.0_f64; n_cats];

        for (s_idx, s) in series_list.into_iter().enumerate() {
            let style = resolve_series_style(s_idx, config, theme)?;
            let mut x0 = Vec::with_capacity(s.y.len());
            let mut x1 = Vec::with_capacity(s.y.len());
            let mut y0 = Vec::with_capacity(s.y.len());
            let mut y1 = Vec::with_capacity(s.y.len());
            let mut colors = Vec::with_capacity(s.y.len());

            let group_w = 0.8 / n_series as f64;
            for (c_idx, &val) in s.y.iter().enumerate() {
                let v = if val.is_finite() { val } else { 0.0 };
                let (bx0, bx1) = match self.kind {
                    ChartType::GroupedBar => {
                        let start = c_idx as f64 + 0.1 + s_idx as f64 * group_w;
                        (start, start + group_w * 0.92)
                    }
                    _ => (c_idx as f64 + 0.15, c_idx as f64 + 0.85),
                };

                let (by0, by1) = match self.kind {
                    ChartType::StackedBar => {
                        if v >= 0.0 {
                            let base = cumulative_pos[c_idx];
                            cumulative_pos[c_idx] += v;
                            (base, base + v)
                        } else {
                            let base = cumulative_neg[c_idx];
                            cumulative_neg[c_idx] += v;
                            (base + v, base)
                        }
                    }
                    _ => (0.0_f64.min(v), 0.0_f64.max(v)),
                };
                ymin = ymin.min(by0);
                ymax = ymax.max(by1);
                x0.push(bx0);
                x1.push(bx1);
                y0.push(by0);
                y1.push(by1);
                colors.push(style.color.clone());
            }

            primitives.push(Primitive::Bars {
                name: s.name.clone(),
                x0,
                x1,
                y0,
                y1,
                colors,
                opacity: style.opacity,
            });
            legend.push(LegendItem {
                label: s.name,
                color: style.color,
                shape: SymbolShape::Square,
                line_style: LineStyle::Solid,
            });
        }

        Ok(assemble_spec(
            self.kind,
            config,
            theme,
            (0.0, n_cats as f64),
            (ymin, ymax * 1.05),
            categories,
            Vec::new(),
            primitives,
            legend,
        ))
    }
}

/// 2D Heatmap chart.
pub struct HeatmapChart;

impl Chart for HeatmapChart {
    fn chart_type(&self) -> ChartType {
        ChartType::Heatmap
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::Heatmap,
            name: "Heatmap".to_string(),
            category: "general".to_string(),
            description: "2D color-encoded matrix heatmap".to_string(),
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
            PaletteRef::Sequential {
                name: "viridis".to_string(),
                reverse: false,
            },
        )?;
        let (min_v, max_v) = min_max_finite(&mat.values);
        let span = (max_v - min_v).max(1e-12);
        let mut colors = Vec::with_capacity(mat.values.len());
        for &v in &mat.values {
            let t = if v.is_finite() {
                (v - min_v) / span
            } else {
                0.0
            };
            colors.push(palette.sample_continuous(t)?);
        }

        Ok(assemble_spec(
            ChartType::Heatmap,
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
                min_val: min_v,
                max_val: max_v,
            }],
            Vec::new(),
        ))
    }
}

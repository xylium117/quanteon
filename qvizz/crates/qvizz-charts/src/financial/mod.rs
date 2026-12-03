//! Financial charts: PayoffDiagram, GreeksSurface, VolatilitySmile, VolatilitySurface, TermStructure.

use qvizz_core::backend::BackendCapabilities;
use qvizz_core::chart::{Chart, ChartMetadata, LegendItem, Primitive, RenderSpec, RuleOrientation};
use qvizz_core::config::{ChartConfig, ChartType, GreekType, PaletteRef};
use qvizz_core::data::ChartData;
use qvizz_core::encoding::LineStyle;
use qvizz_core::error::{ValidationError, VizError};
use qvizz_core::theme::Theme;

use crate::common::{
    assemble_spec, clean_xy, downsample_lttb, extract_xy_series, min_max_finite,
    resolve_continuous_palette, resolve_series_style,
};

fn greek_key(greek: GreekType) -> &'static str {
    match greek {
        GreekType::Delta => "delta",
        GreekType::Gamma => "gamma",
        GreekType::Vega => "vega",
        GreekType::Theta => "theta",
        GreekType::Rho => "rho",
    }
}

/// Option payoff diagram.
pub struct PayoffDiagramChart;

impl Chart for PayoffDiagramChart {
    fn chart_type(&self) -> ChartType {
        ChartType::PayoffDiagram
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::PayoffDiagram,
            name: "Payoff Diagram".to_string(),
            category: "financial".to_string(),
            description: "Option strategy payoff profile across underlying spot prices".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        let s = extract_xy_series(data, config)?;
        if s.is_empty() {
            return Err(ValidationError::EmptyData("No payoff legs provided".to_string()).into());
        }
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let legs = extract_xy_series(data, config)?;
        let mut primitives = vec![Primitive::Rule {
            orientation: RuleOrientation::Horizontal,
            value: 0.0,
            color: theme.grid.zero_line.clone(),
            style: LineStyle::Dashed,
        }];
        let mut legend = Vec::new();
        let mut xmin = f64::INFINITY;
        let mut xmax = f64::NEG_INFINITY;
        let mut ymin = 0.0_f64;
        let mut ymax = 0.0_f64;

        for (idx, leg) in legs.into_iter().enumerate() {
            let (cx, cy) = clean_xy(&leg.x, &leg.y, config.options.missing_values)?;
            let (sx, sy) = downsample_lttb(&cx, &cy, config.options.max_points);
            let style = resolve_series_style(idx, config, theme)?;
            let (lx, hx) = min_max_finite(&sx);
            let (ly, hy) = min_max_finite(&sy);
            xmin = xmin.min(lx);
            xmax = xmax.max(hx);
            ymin = ymin.min(ly);
            ymax = ymax.max(hy);

            primitives.push(Primitive::Line {
                name: leg.name.clone(),
                x: sx,
                y: sy,
                color: style.color.clone(),
                width: style.stroke_width,
                style: style.line_style,
            });
            legend.push(LegendItem {
                label: leg.name,
                color: style.color,
                shape: style.shape,
                line_style: style.line_style,
            });
        }

        Ok(assemble_spec(
            ChartType::PayoffDiagram,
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

/// Greeks surface (Delta, Gamma, Vega, Theta, Rho).
pub struct GreeksSurfaceChart;

impl Chart for GreeksSurfaceChart {
    fn chart_type(&self) -> ChartType {
        ChartType::GreeksSurface
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::GreeksSurface,
            name: "Greeks Surface".to_string(),
            category: "financial".to_string(),
            description: "Option sensitivity surface across strike and expiry".to_string(),
            requires_interactive: false,
        }
    }

    fn required_capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::default()
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        match data {
            ChartData::Financial(f) => {
                let key = greek_key(config.options.greek.unwrap_or(GreekType::Delta));
                let mat = f
                    .greeks
                    .get(key)
                    .or_else(|| f.greeks.values().next())
                    .ok_or_else(|| {
                        ValidationError::EmptyData(format!("No Greek matrix found for '{key}'"))
                    })?;
                mat.validate()?;
                Ok(())
            }
            ChartData::Matrix(m) => {
                m.validate()?;
                Ok(())
            }
            _ => Err(ValidationError::EmptyData(
                "Expected FinancialData or MatrixData".to_string(),
            )
            .into()),
        }
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let mat = match data {
            ChartData::Financial(f) => {
                let key = greek_key(config.options.greek.unwrap_or(GreekType::Delta));
                f.greeks
                    .get(key)
                    .or_else(|| f.greeks.values().next())
                    .ok_or_else(|| {
                        ValidationError::EmptyData(format!("No Greek matrix found for '{key}'"))
                    })?
            }
            ChartData::Matrix(m) => m,
            _ => unreachable!(),
        };

        let palette = resolve_continuous_palette(
            config,
            PaletteRef::Diverging {
                name: "rdbu".to_string(),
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
                0.5
            };
            colors.push(palette.sample_continuous(t)?);
        }

        let mut primitives = vec![Primitive::Heatmap {
            row_labels: mat.row_labels.clone(),
            col_labels: mat.col_labels.clone(),
            values: mat.values.clone(),
            colors,
            min_val: min_v,
            max_val: max_v,
        }];

        if let (Some(xc), Some(yc)) = (&mat.x_coords, &mat.y_coords) {
            primitives.push(Primitive::Surface {
                name: mat
                    .value_meta
                    .label
                    .clone()
                    .unwrap_or_else(|| "Greek".to_string()),
                x: xc.clone(),
                y: yc.clone(),
                z: mat.values.clone(),
                colorscale: palette.colors.clone(),
            });
        }

        Ok(assemble_spec(
            ChartType::GreeksSurface,
            config,
            theme,
            (0.0, mat.col_labels.len() as f64),
            (0.0, mat.row_labels.len() as f64),
            mat.col_labels.clone(),
            mat.row_labels.clone(),
            primitives,
            Vec::new(),
        ))
    }
}

/// Volatility smile (strike vs implied volatility per expiry).
pub struct VolatilitySmileChart;

impl Chart for VolatilitySmileChart {
    fn chart_type(&self) -> ChartType {
        ChartType::VolatilitySmile
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::VolatilitySmile,
            name: "Volatility Smile".to_string(),
            category: "financial".to_string(),
            description: "Implied volatility across strikes for one or more expiries".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        match data {
            ChartData::Financial(f) if f.implied_vol.is_some() => Ok(()),
            _ => {
                let _ = extract_xy_series(data, config)?;
                Ok(())
            }
        }
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let mut primitives = Vec::new();
        let mut legend = Vec::new();
        let mut xmin = f64::INFINITY;
        let mut xmax = f64::NEG_INFINITY;
        let mut ymin = f64::INFINITY;
        let mut ymax = f64::NEG_INFINITY;

        if let ChartData::Financial(f) = data {
            if let Some(ref iv) = f.implied_vol {
                iv.validate()?;
                let n_cols = iv.col_labels.len();
                let x_vals: Vec<f64> = iv
                    .x_coords
                    .clone()
                    .unwrap_or_else(|| (0..n_cols).map(|i| i as f64).collect());
                for (r_idx, row_label) in iv.row_labels.iter().enumerate() {
                    let start = r_idx * n_cols;
                    let y_vals = iv.values[start..start + n_cols].to_vec();
                    let style = resolve_series_style(r_idx, config, theme)?;
                    let (lx, hx) = min_max_finite(&x_vals);
                    let (ly, hy) = min_max_finite(&y_vals);
                    xmin = xmin.min(lx);
                    xmax = xmax.max(hx);
                    ymin = ymin.min(ly);
                    ymax = ymax.max(hy);
                    primitives.push(Primitive::Line {
                        name: row_label.clone(),
                        x: x_vals.clone(),
                        y: y_vals,
                        color: style.color.clone(),
                        width: style.stroke_width,
                        style: style.line_style,
                    });
                    legend.push(LegendItem {
                        label: row_label.clone(),
                        color: style.color,
                        shape: style.shape,
                        line_style: style.line_style,
                    });
                }
                return Ok(assemble_spec(
                    ChartType::VolatilitySmile,
                    config,
                    theme,
                    (xmin, xmax),
                    (ymin, ymax),
                    Vec::new(),
                    Vec::new(),
                    primitives,
                    legend,
                ));
            }
        }

        let series = extract_xy_series(data, config)?;
        for (idx, s) in series.into_iter().enumerate() {
            let style = resolve_series_style(idx, config, theme)?;
            let (lx, hx) = min_max_finite(&s.x);
            let (ly, hy) = min_max_finite(&s.y);
            xmin = xmin.min(lx);
            xmax = xmax.max(hx);
            ymin = ymin.min(ly);
            ymax = ymax.max(hy);
            primitives.push(Primitive::Line {
                name: s.name.clone(),
                x: s.x,
                y: s.y,
                color: style.color.clone(),
                width: style.stroke_width,
                style: style.line_style,
            });
            legend.push(LegendItem {
                label: s.name,
                color: style.color,
                shape: style.shape,
                line_style: style.line_style,
            });
        }

        Ok(assemble_spec(
            ChartType::VolatilitySmile,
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

/// Implied volatility surface.
pub struct VolatilitySurfaceChart;

impl Chart for VolatilitySurfaceChart {
    fn chart_type(&self) -> ChartType {
        ChartType::VolatilitySurface
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::VolatilitySurface,
            name: "Volatility Surface".to_string(),
            category: "financial".to_string(),
            description: "Implied volatility across strike and maturity".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, _config: &ChartConfig) -> Result<(), VizError> {
        match data {
            ChartData::Financial(f) if f.implied_vol.is_some() => {
                f.implied_vol.as_ref().unwrap().validate()?;
                Ok(())
            }
            ChartData::Matrix(m) => {
                m.validate()?;
                Ok(())
            }
            _ => Err(
                ValidationError::EmptyData("Expected implied_vol MatrixData".to_string()).into(),
            ),
        }
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let mat = match data {
            ChartData::Financial(f) => f.implied_vol.as_ref().unwrap(),
            ChartData::Matrix(m) => m,
            _ => unreachable!(),
        };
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

        let mut primitives = vec![Primitive::Heatmap {
            row_labels: mat.row_labels.clone(),
            col_labels: mat.col_labels.clone(),
            values: mat.values.clone(),
            colors,
            min_val: min_v,
            max_val: max_v,
        }];
        if let (Some(xc), Some(yc)) = (&mat.x_coords, &mat.y_coords) {
            primitives.push(Primitive::Surface {
                name: "Implied Volatility".to_string(),
                x: xc.clone(),
                y: yc.clone(),
                z: mat.values.clone(),
                colorscale: palette.colors.clone(),
            });
        }

        Ok(assemble_spec(
            ChartType::VolatilitySurface,
            config,
            theme,
            (0.0, mat.col_labels.len() as f64),
            (0.0, mat.row_labels.len() as f64),
            mat.col_labels.clone(),
            mat.row_labels.clone(),
            primitives,
            Vec::new(),
        ))
    }
}

/// Term structure curve (yield, forward, or ATM vol vs maturity).
pub struct TermStructureChart;

impl Chart for TermStructureChart {
    fn chart_type(&self) -> ChartType {
        ChartType::TermStructure
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::TermStructure,
            name: "Term Structure".to_string(),
            category: "financial".to_string(),
            description: "Term structure across maturities".to_string(),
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
            let style = resolve_series_style(idx, config, theme)?;
            let (lx, hx) = min_max_finite(&s.x);
            let (ly, hy) = min_max_finite(&s.y);
            xmin = xmin.min(lx);
            xmax = xmax.max(hx);
            ymin = ymin.min(ly);
            ymax = ymax.max(hy);
            primitives.push(Primitive::Line {
                name: s.name.clone(),
                x: s.x.clone(),
                y: s.y.clone(),
                color: style.color.clone(),
                width: style.stroke_width,
                style: style.line_style,
            });
            primitives.push(Primitive::Points {
                name: s.name.clone(),
                x: s.x,
                y: s.y,
                color: style.color.clone(),
                size: 5.0,
                shape: style.shape,
                opacity: style.opacity,
            });
            legend.push(LegendItem {
                label: s.name,
                color: style.color,
                shape: style.shape,
                line_style: style.line_style,
            });
        }

        Ok(assemble_spec(
            ChartType::TermStructure,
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

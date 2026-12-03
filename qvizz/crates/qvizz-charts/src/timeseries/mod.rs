//! Time-series charts: EquityCurve, DrawdownUnderwater, RollingMetrics,
//! RegimeShading, MultiSeriesComparison, Ohlcv.

use qvizz_core::chart::{Chart, ChartMetadata, LegendItem, Primitive, RenderSpec, RuleOrientation};
use qvizz_core::config::{ChartConfig, ChartType};
use qvizz_core::data::ChartData;
use qvizz_core::encoding::LineStyle;
use qvizz_core::error::{ValidationError, VizError};
use qvizz_core::palette::{Palette, StatusLevel};
use qvizz_core::theme::Theme;

use crate::common::{
    assemble_spec, clean_xy, downsample_lttb, extract_timeseries, extract_xy_series,
    min_max_finite, resolve_series_style,
};

/// Time-series line/area chart family for EquityCurve, RollingMetrics, MultiSeriesComparison.
pub struct TimeSeriesLineChart {
    pub kind: ChartType,
}

impl Chart for TimeSeriesLineChart {
    fn chart_type(&self) -> ChartType {
        self.kind
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: self.kind,
            name: self.kind.as_str().to_string(),
            category: "timeseries".to_string(),
            description: format!("Time-series {} chart", self.kind.as_str()),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        let s = extract_xy_series(data, config)?;
        if s.is_empty() {
            return Err(ValidationError::EmptyData("Empty time series".to_string()).into());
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
            let (cx, mut cy) = clean_xy(&s.x, &s.y, config.options.missing_values)?;
            if cx.is_empty() {
                continue;
            }
            if (self.kind == ChartType::MultiSeriesComparison || config.options.normalized)
                && cy[0].abs() > f64::EPSILON
            {
                let base = cy[0];
                cy = cy.iter().map(|&v| (v / base) * 100.0).collect();
            }
            let (sx, sy) = downsample_lttb(&cx, &cy, config.options.max_points);
            let style = resolve_series_style(idx, config, theme)?;
            let (lx, hx) = min_max_finite(&sx);
            let (ly, hy) = min_max_finite(&sy);
            xmin = xmin.min(lx);
            xmax = xmax.max(hx);
            ymin = ymin.min(ly);
            ymax = ymax.max(hy);

            if self.kind == ChartType::EquityCurve && idx == 0 {
                primitives.push(Primitive::Area {
                    name: s.name.clone(),
                    x: sx.clone(),
                    y: sy.clone(),
                    y_lower: None,
                    baseline: ymin,
                    color: style.color.clone(),
                    opacity: 0.18,
                });
            }
            primitives.push(Primitive::Line {
                name: s.name.clone(),
                x: sx,
                y: sy,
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

/// Drawdown underwater chart.
pub struct DrawdownUnderwaterChart;

impl Chart for DrawdownUnderwaterChart {
    fn chart_type(&self) -> ChartType {
        ChartType::DrawdownUnderwater
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::DrawdownUnderwater,
            name: "Drawdown Underwater".to_string(),
            category: "timeseries".to_string(),
            description: "Underwater drawdown percentage from peak".to_string(),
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
        let crit = Palette::status_color(StatusLevel::Critical).to_string();
        let mut primitives = vec![Primitive::Rule {
            orientation: RuleOrientation::Horizontal,
            value: 0.0,
            color: theme.grid.zero_line.clone(),
            style: LineStyle::Solid,
        }];
        let mut legend = Vec::new();
        let mut xmin = f64::INFINITY;
        let mut xmax = f64::NEG_INFINITY;
        let mut ymin = 0.0_f64;

        for (idx, s) in series.into_iter().enumerate() {
            let (cx, cy) = clean_xy(&s.x, &s.y, config.options.missing_values)?;
            let (sx, sy) = downsample_lttb(&cx, &cy, config.options.max_points);
            let color = if idx == 0 {
                crit.clone()
            } else {
                resolve_series_style(idx, config, theme)?.color
            };
            let (lx, hx) = min_max_finite(&sx);
            let (ly, _) = min_max_finite(&sy);
            xmin = xmin.min(lx);
            xmax = xmax.max(hx);
            ymin = ymin.min(ly);

            primitives.push(Primitive::Area {
                name: s.name.clone(),
                x: sx.clone(),
                y: sy.clone(),
                y_lower: None,
                baseline: 0.0,
                color: color.clone(),
                opacity: 0.35,
            });
            primitives.push(Primitive::Line {
                name: s.name.clone(),
                x: sx,
                y: sy,
                color: color.clone(),
                width: 1.8,
                style: LineStyle::Solid,
            });
            legend.push(LegendItem {
                label: s.name,
                color,
                shape: qvizz_core::encoding::SymbolShape::Circle,
                line_style: LineStyle::Solid,
            });
        }

        Ok(assemble_spec(
            ChartType::DrawdownUnderwater,
            config,
            theme,
            (xmin, xmax),
            (ymin, 0.0),
            Vec::new(),
            Vec::new(),
            primitives,
            legend,
        ))
    }
}

/// Regime shading chart (time series overlaid on vertical regime bands).
pub struct RegimeShadingChart;

impl Chart for RegimeShadingChart {
    fn chart_type(&self) -> ChartType {
        ChartType::RegimeShading
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::RegimeShading,
            name: "Regime Shading".to_string(),
            category: "timeseries".to_string(),
            description: "Time series with shaded market regime intervals".to_string(),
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
        let mut primitives = Vec::new();
        if let Ok(ts) = extract_timeseries(data) {
            for (i, (start, end, label)) in ts.regimes.iter().enumerate() {
                let style = resolve_series_style(i + 1, config, theme)?;
                primitives.push(Primitive::VBand {
                    label: label.clone(),
                    x0: *start as f64,
                    x1: *end as f64,
                    color: style.color,
                    opacity: 0.16,
                });
            }
        }

        let series_list = extract_xy_series(data, config)?;
        let mut legend = Vec::new();
        let mut xmin = f64::INFINITY;
        let mut xmax = f64::NEG_INFINITY;
        let mut ymin = f64::INFINITY;
        let mut ymax = f64::NEG_INFINITY;

        for (idx, s) in series_list.into_iter().enumerate() {
            let (cx, cy) = clean_xy(&s.x, &s.y, config.options.missing_values)?;
            let (sx, sy) = downsample_lttb(&cx, &cy, config.options.max_points);
            let style = resolve_series_style(idx, config, theme)?;
            let (lx, hx) = min_max_finite(&sx);
            let (ly, hy) = min_max_finite(&sy);
            xmin = xmin.min(lx);
            xmax = xmax.max(hx);
            ymin = ymin.min(ly);
            ymax = ymax.max(hy);
            primitives.push(Primitive::Line {
                name: s.name.clone(),
                x: sx,
                y: sy,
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
            ChartType::RegimeShading,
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

/// OHLCV candlestick chart.
pub struct OhlcvChart;

impl Chart for OhlcvChart {
    fn chart_type(&self) -> ChartType {
        ChartType::Ohlcv
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::Ohlcv,
            name: "OHLCV Candlestick".to_string(),
            category: "timeseries".to_string(),
            description: "Financial OHLCV candlestick chart".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, _config: &ChartConfig) -> Result<(), VizError> {
        let ts = extract_timeseries(data)?;
        if ts.ohlcv.is_empty() {
            return Err(ValidationError::EmptyData("OHLCV bars are empty".to_string()).into());
        }
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let ts = extract_timeseries(data)?;
        let step = (ts.ohlcv.len() / config.options.max_points.max(1)).max(1);
        let mut x = Vec::new();
        let mut open = Vec::new();
        let mut high = Vec::new();
        let mut low = Vec::new();
        let mut close = Vec::new();
        let mut ymin = f64::INFINITY;
        let mut ymax = f64::NEG_INFINITY;

        for (i, bar) in ts.ohlcv.iter().step_by(step).enumerate() {
            if !bar.open.is_finite()
                || !bar.high.is_finite()
                || !bar.low.is_finite()
                || !bar.close.is_finite()
            {
                continue;
            }
            x.push(i as f64);
            open.push(bar.open);
            high.push(bar.high);
            low.push(bar.low);
            close.push(bar.close);
            ymin = ymin.min(bar.low);
            ymax = ymax.max(bar.high);
        }

        let up_color = Palette::status_color(StatusLevel::Good).to_string();
        let down_color = Palette::status_color(StatusLevel::Critical).to_string();
        let xmax = (x.len().saturating_sub(1) as f64).max(1.0);
        let name = ts
            .metadata
            .get("symbol")
            .cloned()
            .unwrap_or_else(|| "OHLCV".to_string());

        Ok(assemble_spec(
            ChartType::Ohlcv,
            config,
            theme,
            (-0.5, xmax + 0.5),
            (ymin, ymax),
            Vec::new(),
            Vec::new(),
            vec![Primitive::Candles {
                name: name.clone(),
                x,
                open,
                high,
                low,
                close,
                up_color: up_color.clone(),
                down_color,
            }],
            vec![LegendItem {
                label: name,
                color: up_color,
                shape: qvizz_core::encoding::SymbolShape::Square,
                line_style: LineStyle::Solid,
            }],
        ))
    }
}

//! Shared chart specification helpers: data extraction, cleaning, LTTB downsampling,
//! encoding resolution, and `RenderSpec` assembly.

use qvizz_core::chart::{AnnotationSpec, AxisSpec, LegendItem, LegendSpec, Primitive, RenderSpec};
use qvizz_core::config::{ChartConfig, ChartType, PaletteRef};
use qvizz_core::data::{
    ChartData, DistributionData, FinancialData, MatrixData, MissingValuePolicy, SeriesData,
    TimeSeriesData,
};
use qvizz_core::encoding::{
    LineStyle, OverflowPolicy, ResolvedSeriesStyle, ScaleKind, SymbolShape,
};
use qvizz_core::error::{ValidationError, VizError};
use qvizz_core::layout::{compute_bounds, generate_ticks};
use qvizz_core::palette::Palette;
use qvizz_core::theme::Theme;

/// Clean a numeric slice according to [`MissingValuePolicy`].
pub fn clean_f64(values: &[f64], policy: MissingValuePolicy) -> Result<Vec<f64>, VizError> {
    match policy {
        MissingValuePolicy::Drop => Ok(values.iter().copied().filter(|v| v.is_finite()).collect()),
        MissingValuePolicy::Gap => Ok(values.to_vec()),
        MissingValuePolicy::Error => {
            if let Some(idx) = values.iter().position(|v| !v.is_finite()) {
                return Err(ValidationError::InvalidNumeric {
                    field: format!("values[{idx}]"),
                    message: "Non-finite value encountered under MissingValuePolicy::Error"
                        .to_string(),
                }
                .into());
            }
            Ok(values.to_vec())
        }
    }
}

/// Clean paired `(x, y)` series according to [`MissingValuePolicy`].
pub fn clean_xy(
    x: &[f64],
    y: &[f64],
    policy: MissingValuePolicy,
) -> Result<(Vec<f64>, Vec<f64>), VizError> {
    if x.len() != y.len() {
        return Err(ValidationError::DimensionMismatch(format!(
            "x length ({}) != y length ({})",
            x.len(),
            y.len()
        ))
        .into());
    }
    match policy {
        MissingValuePolicy::Drop => {
            let mut out_x = Vec::with_capacity(x.len());
            let mut out_y = Vec::with_capacity(y.len());
            for (&xv, &yv) in x.iter().zip(y.iter()) {
                if xv.is_finite() && yv.is_finite() {
                    out_x.push(xv);
                    out_y.push(yv);
                }
            }
            Ok((out_x, out_y))
        }
        MissingValuePolicy::Gap => Ok((x.to_vec(), y.to_vec())),
        MissingValuePolicy::Error => {
            if let Some(idx) = x
                .iter()
                .zip(y.iter())
                .position(|(xv, yv)| !xv.is_finite() || !yv.is_finite())
            {
                return Err(ValidationError::InvalidNumeric {
                    field: format!("point[{idx}]"),
                    message: "Non-finite coordinate encountered".to_string(),
                }
                .into());
            }
            Ok((x.to_vec(), y.to_vec()))
        }
    }
}

/// Deterministic Largest-Triangle-Three-Buckets (LTTB) downsampling for large XY series.
pub fn downsample_lttb(x: &[f64], y: &[f64], threshold: usize) -> (Vec<f64>, Vec<f64>) {
    let n = x.len().min(y.len());
    if threshold < 3 || n <= threshold {
        return (x[..n].to_vec(), y[..n].to_vec());
    }

    let mut sampled_x = Vec::with_capacity(threshold);
    let mut sampled_y = Vec::with_capacity(threshold);

    sampled_x.push(x[0]);
    sampled_y.push(y[0]);

    let every = (n - 2) as f64 / (threshold - 2) as f64;
    let mut a = 0usize;

    for i in 0..(threshold - 2) {
        let avg_start = (((i + 1) as f64 * every).floor() as usize + 1).min(n - 1);
        let avg_end = (((i + 2) as f64 * every).floor() as usize + 1).min(n);
        let mut avg_x = 0.0;
        let mut avg_y = 0.0;
        let avg_len = (avg_end.saturating_sub(avg_start)).max(1) as f64;
        for j in avg_start..avg_end {
            avg_x += x[j];
            avg_y += y[j];
        }
        avg_x /= avg_len;
        avg_y /= avg_len;

        let range_offs = ((i as f64 * every).floor() as usize + 1).min(n - 1);
        let range_to = (((i + 1) as f64 * every).floor() as usize + 1).min(n);

        let point_a_x = x[a];
        let point_a_y = y[a];

        let mut max_area = -1.0_f64;
        let mut next_a = range_offs;
        for j in range_offs..range_to {
            let area = ((point_a_x - avg_x) * (y[j] - point_a_y)
                - (point_a_x - x[j]) * (avg_y - point_a_y))
                .abs()
                * 0.5;
            if area > max_area {
                max_area = area;
                next_a = j;
            }
        }
        sampled_x.push(x[next_a]);
        sampled_y.push(y[next_a]);
        a = next_a;
    }

    sampled_x.push(x[n - 1]);
    sampled_y.push(y[n - 1]);
    (sampled_x, sampled_y)
}

/// Resolve series style from `ChartConfig` + `Theme` without cycling colors indefinitely.
pub fn resolve_series_style(
    index: usize,
    config: &ChartConfig,
    theme: &Theme,
) -> Result<ResolvedSeriesStyle, VizError> {
    let (palette, overflow) = if let Some(ref color_cfg) = config.encoding.color {
        (Palette::from_ref(&color_cfg.palette)?, color_cfg.overflow)
    } else {
        (theme.palette(), OverflowPolicy::GroupIntoOther)
    };

    let color = match palette.kind {
        qvizz_core::palette::PaletteKind::Categorical => {
            palette.categorical_color(index, overflow)?
        }
        _ => {
            let t = if index == 0 {
                0.2
            } else {
                ((index as f64) * 0.25).min(1.0)
            };
            palette.sample_continuous(t)?
        }
    };

    let shape = config
        .encoding
        .shape
        .as_ref()
        .map(|s| {
            if s.vary_by_series {
                SymbolShape::for_index(index)
            } else {
                s.default_shape
            }
        })
        .unwrap_or_else(|| SymbolShape::for_index(index));

    let (stroke_width, line_style) = config
        .encoding
        .stroke
        .as_ref()
        .map(|s| {
            let style = if s.vary_by_series {
                LineStyle::for_index(index)
            } else {
                s.style
            };
            (s.width, style)
        })
        .unwrap_or((2.0, LineStyle::Solid));

    let opacity = config
        .encoding
        .opacity
        .as_ref()
        .map(|o| o.value.clamp(0.0, 1.0))
        .unwrap_or(0.85);

    Ok(ResolvedSeriesStyle {
        color,
        shape,
        line_style,
        stroke_width,
        opacity,
    })
}

/// Resolve a continuous palette (sequential or diverging) from config or fallback name.
pub fn resolve_continuous_palette(
    config: &ChartConfig,
    fallback: PaletteRef,
) -> Result<Palette, VizError> {
    if let Some(ref color_cfg) = config.encoding.color {
        Ok(Palette::from_ref(&color_cfg.palette)?)
    } else {
        Ok(Palette::from_ref(&fallback)?)
    }
}

/// Extract 1D numeric samples from `ChartData`.
pub fn extract_samples(data: &ChartData, config: &ChartConfig) -> Result<Vec<f64>, VizError> {
    let raw: Vec<f64> = match data {
        ChartData::NumericArray { values, .. } => values.clone(),
        ChartData::Distribution(DistributionData { samples, .. }) => samples.clone(),
        ChartData::Series(series) => {
            let first = series
                .first()
                .ok_or_else(|| ValidationError::EmptyData("Series list is empty".to_string()))?;
            first.y.clone()
        }
        ChartData::Table(table) => {
            let col = match &config.mapping {
                qvizz_core::config::DataMapping::Distribution { field } => table
                    .column(field)
                    .ok_or_else(|| ValidationError::MissingColumn {
                        name: field.clone(),
                    })?,
                qvizz_core::config::DataMapping::Single { x, .. } => table
                    .column(x)
                    .ok_or_else(|| ValidationError::MissingColumn { name: x.clone() })?,
                _ => table.columns.first().ok_or_else(|| {
                    ValidationError::EmptyData("Table has no columns".to_string())
                })?,
            };
            col.data
                .as_f64()
                .ok_or_else(|| ValidationError::InvalidNumeric {
                    field: col.name.clone(),
                    message: "Column is not numeric".to_string(),
                })?
        }
        _ => {
            return Err(ValidationError::InvalidNumeric {
                field: "data".to_string(),
                message: "Expected NumericArray, Distribution, Series, or Table".to_string(),
            }
            .into());
        }
    };
    let cleaned = clean_f64(&raw, config.options.missing_values)?;
    if cleaned.is_empty() {
        return Err(
            ValidationError::EmptyData("No finite observations available".to_string()).into(),
        );
    }
    Ok(cleaned)
}

/// Extract XY series from `ChartData`.
pub fn extract_xy_series(
    data: &ChartData,
    config: &ChartConfig,
) -> Result<Vec<SeriesData>, VizError> {
    match data {
        ChartData::Series(s) => {
            if s.is_empty() {
                return Err(ValidationError::EmptyData("Series list is empty".to_string()).into());
            }
            Ok(s.clone())
        }
        ChartData::TimeSeries(ts) => {
            if !ts.series.is_empty() {
                return Ok(ts.series.clone());
            }
            if !ts.ohlcv.is_empty() {
                let x: Vec<f64> = ts.ohlcv.iter().map(|b| b.timestamp_ms as f64).collect();
                let y: Vec<f64> = ts.ohlcv.iter().map(|b| b.close).collect();
                return Ok(vec![SeriesData {
                    name: ts
                        .metadata
                        .get("symbol")
                        .cloned()
                        .unwrap_or_else(|| "Close".to_string()),
                    x,
                    y,
                    group: None,
                    lower: None,
                    upper: None,
                }]);
            }
            Err(
                ValidationError::EmptyData("TimeSeries has no series or OHLCV bars".to_string())
                    .into(),
            )
        }
        ChartData::NumericArray { values, meta } => {
            let x: Vec<f64> = (0..values.len()).map(|i| i as f64).collect();
            Ok(vec![SeriesData {
                name: meta.label.clone().unwrap_or_else(|| "Series".to_string()),
                x,
                y: values.clone(),
                group: None,
                lower: None,
                upper: None,
            }])
        }
        ChartData::Table(table) => {
            if table.columns.is_empty() {
                return Err(ValidationError::EmptyData("Table has no columns".to_string()).into());
            }
            let (x_col, y_col) = match &config.mapping {
                qvizz_core::config::DataMapping::Single { x, y, .. } => {
                    let xc = table
                        .column(x)
                        .ok_or_else(|| ValidationError::MissingColumn { name: x.clone() })?;
                    let yc = if let Some(y_name) = y {
                        table
                            .column(y_name)
                            .ok_or_else(|| ValidationError::MissingColumn {
                                name: y_name.clone(),
                            })?
                    } else {
                        xc
                    };
                    (xc, yc)
                }
                _ => {
                    let xc = &table.columns[0];
                    let yc = table.columns.get(1).unwrap_or(xc);
                    (xc, yc)
                }
            };
            let x_vals = x_col
                .data
                .as_f64()
                .unwrap_or_else(|| (0..x_col.data.len()).map(|i| i as f64).collect());
            let y_vals = y_col
                .data
                .as_f64()
                .ok_or_else(|| ValidationError::InvalidNumeric {
                    field: y_col.name.clone(),
                    message: "Y column must be numeric".to_string(),
                })?;
            Ok(vec![SeriesData {
                name: y_col.name.clone(),
                x: x_vals,
                y: y_vals,
                group: None,
                lower: None,
                upper: None,
            }])
        }
        ChartData::Financial(FinancialData { payoffs, .. }) if !payoffs.is_empty() => {
            Ok(payoffs.clone())
        }
        _ => Err(
            ValidationError::EmptyData("Unsupported data kind for XY series".to_string()).into(),
        ),
    }
}

/// Extract matrix from `ChartData`.
pub fn extract_matrix(data: &ChartData) -> Result<&MatrixData, VizError> {
    match data {
        ChartData::Matrix(m) => {
            m.validate()?;
            Ok(m)
        }
        ChartData::Financial(f) => {
            if let Some(ref iv) = f.implied_vol {
                iv.validate()?;
                return Ok(iv);
            }
            if let Some(first) = f.greeks.values().next() {
                first.validate()?;
                return Ok(first);
            }
            Err(ValidationError::EmptyData("FinancialData contains no matrix".to_string()).into())
        }
        _ => Err(ValidationError::EmptyData("Expected MatrixData".to_string()).into()),
    }
}

/// Extract `TimeSeriesData` from `ChartData`.
pub fn extract_timeseries(data: &ChartData) -> Result<&TimeSeriesData, VizError> {
    match data {
        ChartData::TimeSeries(ts) => Ok(ts),
        _ => Err(ValidationError::EmptyData("Expected TimeSeriesData".to_string()).into()),
    }
}

/// Assemble a canonical [`RenderSpec`] using shared `qvizz_core::layout` bounds and ticks.
#[allow(clippy::too_many_arguments)]
pub fn assemble_spec(
    chart_type: ChartType,
    config: &ChartConfig,
    theme: &Theme,
    raw_x_bounds: (f64, f64),
    raw_y_bounds: (f64, f64),
    x_categories: Vec<String>,
    y_categories: Vec<String>,
    primitives: Vec<Primitive>,
    legend_items: Vec<LegendItem>,
) -> RenderSpec {
    let (xmin, xmax) = compute_bounds(raw_x_bounds.0, raw_x_bounds.1, &config.layout.x_axis);
    let (ymin, ymax) = compute_bounds(raw_y_bounds.0, raw_y_bounds.1, &config.layout.y_axis);

    let x_tick_count = config.layout.x_axis.tick_count.unwrap_or(6);
    let y_tick_count = config.layout.y_axis.tick_count.unwrap_or(6);

    let x_ticks = if x_categories.is_empty() {
        generate_ticks(
            xmin,
            xmax,
            x_tick_count,
            config.layout.x_axis.format.as_deref(),
        )
    } else {
        x_categories
            .iter()
            .enumerate()
            .map(|(i, c)| qvizz_core::layout::Tick {
                value: i as f64 + 0.5,
                label: c.clone(),
            })
            .collect()
    };

    let y_ticks = if y_categories.is_empty() {
        generate_ticks(
            ymin,
            ymax,
            y_tick_count,
            config.layout.y_axis.format.as_deref(),
        )
    } else {
        y_categories
            .iter()
            .enumerate()
            .map(|(i, c)| qvizz_core::layout::Tick {
                value: i as f64 + 0.5,
                label: c.clone(),
            })
            .collect()
    };

    let x_scale = if !x_categories.is_empty() {
        ScaleKind::Category
    } else {
        config.layout.x_axis.scale
    };
    let y_scale = if !y_categories.is_empty() {
        ScaleKind::Category
    } else {
        config.layout.y_axis.scale
    };

    RenderSpec {
        chart_type,
        width: config.layout.width,
        height: config.layout.height,
        title: config.layout.title.clone(),
        subtitle: config.layout.subtitle.clone(),
        x_axis: AxisSpec {
            title: config.layout.x_axis.title.clone(),
            unit: config.layout.x_axis.unit.clone(),
            scale: x_scale,
            min: xmin,
            max: xmax,
            show_grid: config.layout.x_axis.show_grid,
            ticks: x_ticks,
            categories: x_categories,
        },
        y_axis: AxisSpec {
            title: config.layout.y_axis.title.clone(),
            unit: config.layout.y_axis.unit.clone(),
            scale: y_scale,
            min: ymin,
            max: ymax,
            show_grid: config.layout.y_axis.show_grid,
            ticks: y_ticks,
            categories: y_categories,
        },
        legend: LegendSpec {
            show: config.layout.legend.show && !legend_items.is_empty(),
            position: config.layout.legend.position,
            title: config.layout.legend.title.clone(),
            items: legend_items,
        },
        primitives,
        annotations: config
            .layout
            .annotations
            .iter()
            .map(|a| AnnotationSpec {
                text: a.text.clone(),
                x: a.x,
                y: a.y,
                color: a.color.clone(),
            })
            .collect(),
        interaction: config.interaction.clone(),
        theme: theme.clone(),
        backend_overrides: config.backend_overrides.clone(),
    }
}

/// Compute `(min, max)` of a finite slice, returning `(0.0, 1.0)` if empty.
pub fn min_max_finite(vals: &[f64]) -> (f64, f64) {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for &v in vals {
        if v.is_finite() {
            if v < min {
                min = v;
            }
            if v > max {
                max = v;
            }
        }
    }
    if min.is_finite() && max.is_finite() {
        (min, max)
    } else {
        (0.0, 1.0)
    }
}

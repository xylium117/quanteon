//! Statistical charts: Histogram, Density (KDE), Box, Violin, Ridge, Q-Q, P-P, ECDF, Scatter Matrix.

use qvizz_core::chart::{Chart, ChartMetadata, LegendItem, Primitive, RenderSpec};
use qvizz_core::config::{ChartConfig, ChartType};
use qvizz_core::data::ChartData;
use qvizz_core::encoding::{LineStyle, SymbolShape};
use qvizz_core::error::{ValidationError, VizError};
use qvizz_core::theme::Theme;

use crate::common::{
    assemble_spec, clean_f64, downsample_lttb, extract_samples, min_max_finite,
    resolve_series_style,
};

fn normal_cdf(x: f64) -> f64 {
    0.5 * (1.0 + erf_approx(x / std::f64::consts::SQRT_2))
}

fn erf_approx(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-x * x).exp();
    sign * y
}

/// Acklam's rational approximation for inverse standard normal CDF.
fn normal_quantile(p: f64) -> f64 {
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    const A: [f64; 6] = [
        -3.969683028665376e+01,
        2.209460984245205e+02,
        -2.759285104469687e+02,
        1.383_577_518_672_69e2,
        -3.066479806614716e+01,
        2.506628277459239e+00,
    ];
    const B: [f64; 5] = [
        -5.447609879822406e+01,
        1.615858368580409e+02,
        -1.556989798598866e+02,
        6.680131188771972e+01,
        -1.328068155288572e+01,
    ];
    const C: [f64; 6] = [
        -7.784894002430293e-03,
        -3.223964580411365e-01,
        -2.400758277161838e+00,
        -2.549732539343734e+00,
        4.374664141464968e+00,
        2.938163982698783e+00,
    ];
    const D: [f64; 4] = [
        7.784695709041462e-03,
        3.224671290700398e-01,
        2.445134137142996e+00,
        3.754408661907416e+00,
    ];
    let plow = 0.02425;
    let phigh = 1.0 - plow;
    if p < plow {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if p <= phigh {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    }
}

fn mean_std(samples: &[f64]) -> (f64, f64) {
    let n = samples.len() as f64;
    let mean = samples.iter().sum::<f64>() / n;
    let var = samples.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (mean, var.sqrt().max(1e-9))
}

fn gaussian_kde(
    samples: &[f64],
    grid_points: usize,
    bandwidth: Option<f64>,
) -> (Vec<f64>, Vec<f64>) {
    let (min_v, max_v) = min_max_finite(samples);
    let (_, std_dev) = mean_std(samples);
    let n = samples.len() as f64;
    let h = bandwidth.unwrap_or_else(|| (1.06 * std_dev * n.powf(-0.2)).max(1e-6));

    let pad = 3.0 * h;
    let lo = min_v - pad;
    let hi = max_v + pad;
    let pts = grid_points.max(16);
    let step = (hi - lo) / (pts - 1) as f64;
    let norm = 1.0 / (n * h * (2.0 * std::f64::consts::PI).sqrt());

    let mut gx = Vec::with_capacity(pts);
    let mut gy = Vec::with_capacity(pts);
    for i in 0..pts {
        let x = lo + i as f64 * step;
        let density: f64 = samples
            .iter()
            .map(|&s| {
                let u = (x - s) / h;
                (-0.5 * u * u).exp()
            })
            .sum::<f64>()
            * norm;
        gx.push(x);
        gy.push(density);
    }
    (gx, gy)
}

fn quantile_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

fn extract_groups(
    data: &ChartData,
    config: &ChartConfig,
) -> Result<Vec<(String, Vec<f64>)>, VizError> {
    if let ChartData::Distribution(d) = data {
        if !d.groups.is_empty() {
            let mut out = Vec::with_capacity(d.groups.len());
            for (name, vals) in &d.groups {
                let cleaned = clean_f64(vals, config.options.missing_values)?;
                if !cleaned.is_empty() {
                    out.push((name.clone(), cleaned));
                }
            }
            if !out.is_empty() {
                return Ok(out);
            }
        }
    }
    let samples = extract_samples(data, config)?;
    Ok(vec![("Sample".to_string(), samples)])
}

/// Histogram chart.
pub struct HistogramChart;

impl Chart for HistogramChart {
    fn chart_type(&self) -> ChartType {
        ChartType::Histogram
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::Histogram,
            name: "Histogram".to_string(),
            category: "statistical".to_string(),
            description: "Binned frequency or density distribution".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        let _ = extract_samples(data, config)?;
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let samples = extract_samples(data, config)?;
        let style = resolve_series_style(0, config, theme)?;
        let (mut min_v, mut max_v) = min_max_finite(&samples);
        if (max_v - min_v).abs() < f64::EPSILON {
            min_v -= 0.5;
            max_v += 0.5;
        }
        let bins = config.options.bins.unwrap_or_else(|| {
            let sturges = (samples.len() as f64).log2().ceil() as usize + 1;
            sturges.clamp(5, 60)
        });
        let bin_width = (max_v - min_v) / bins as f64;
        let mut counts = vec![0usize; bins];
        for &v in &samples {
            let idx = (((v - min_v) / bin_width).floor() as usize).min(bins - 1);
            counts[idx] += 1;
        }

        let n = samples.len() as f64;
        let mut x0 = Vec::with_capacity(bins);
        let mut x1 = Vec::with_capacity(bins);
        let mut y0 = Vec::with_capacity(bins);
        let mut y1 = Vec::with_capacity(bins);
        let mut colors = Vec::with_capacity(bins);
        let mut max_y = 0.0_f64;

        for (i, &c) in counts.iter().enumerate() {
            let left = min_v + i as f64 * bin_width;
            let val = if config.options.normalized {
                (c as f64) / (n * bin_width)
            } else {
                c as f64
            };
            max_y = max_y.max(val);
            x0.push(left);
            x1.push(left + bin_width);
            y0.push(0.0);
            y1.push(val);
            colors.push(style.color.clone());
        }

        Ok(assemble_spec(
            ChartType::Histogram,
            config,
            theme,
            (min_v, max_v),
            (0.0, max_y * 1.05),
            Vec::new(),
            Vec::new(),
            vec![Primitive::Bars {
                name: "Histogram".to_string(),
                x0,
                x1,
                y0,
                y1,
                colors,
                opacity: style.opacity,
            }],
            vec![LegendItem {
                label: "Frequency".to_string(),
                color: style.color,
                shape: SymbolShape::Square,
                line_style: LineStyle::Solid,
            }],
        ))
    }
}

/// Kernel Density Estimation (KDE) chart.
pub struct DensityChart;

impl Chart for DensityChart {
    fn chart_type(&self) -> ChartType {
        ChartType::Density
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::Density,
            name: "Density (KDE)".to_string(),
            category: "statistical".to_string(),
            description: "Smooth kernel density estimate".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        if let ChartData::Distribution(d) = data {
            if d.grid_x.is_some() && d.density.is_some() {
                return Ok(());
            }
        }
        let _ = extract_samples(data, config)?;
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let style = resolve_series_style(0, config, theme)?;
        let (gx, gy) = if let ChartData::Distribution(d) = data {
            if let (Some(x), Some(y)) = (&d.grid_x, &d.density) {
                (x.clone(), y.clone())
            } else {
                let samples = extract_samples(data, config)?;
                gaussian_kde(&samples, 128, config.options.bandwidth)
            }
        } else {
            let samples = extract_samples(data, config)?;
            gaussian_kde(&samples, 128, config.options.bandwidth)
        };

        let x_bounds = min_max_finite(&gx);
        let (_, y_max) = min_max_finite(&gy);

        Ok(assemble_spec(
            ChartType::Density,
            config,
            theme,
            x_bounds,
            (0.0, y_max * 1.08),
            Vec::new(),
            Vec::new(),
            vec![
                Primitive::Area {
                    name: "Density".to_string(),
                    x: gx.clone(),
                    y: gy.clone(),
                    y_lower: None,
                    baseline: 0.0,
                    color: style.color.clone(),
                    opacity: 0.25,
                },
                Primitive::Line {
                    name: "Density".to_string(),
                    x: gx,
                    y: gy,
                    color: style.color.clone(),
                    width: style.stroke_width,
                    style: style.line_style,
                },
            ],
            vec![LegendItem {
                label: "Density".to_string(),
                color: style.color,
                shape: style.shape,
                line_style: style.line_style,
            }],
        ))
    }
}

/// Box plot chart.
pub struct BoxPlotChart;

impl Chart for BoxPlotChart {
    fn chart_type(&self) -> ChartType {
        ChartType::BoxPlot
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::BoxPlot,
            name: "Box Plot".to_string(),
            category: "statistical".to_string(),
            description: "Five-number summary with IQR whiskers and outliers".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        let _ = extract_groups(data, config)?;
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let groups = extract_groups(data, config)?;
        let mut categories = Vec::with_capacity(groups.len());
        let mut primitives = Vec::with_capacity(groups.len());
        let mut legend = Vec::with_capacity(groups.len());
        let mut global_min = f64::INFINITY;
        let mut global_max = f64::NEG_INFINITY;

        for (i, (name, mut vals)) in groups.into_iter().enumerate() {
            vals.sort_by(|a, b| a.total_cmp(b));
            let style = resolve_series_style(i, config, theme)?;
            let q1 = quantile_sorted(&vals, 0.25);
            let median = quantile_sorted(&vals, 0.50);
            let q3 = quantile_sorted(&vals, 0.75);
            let iqr = q3 - q1;
            let lo_fence = q1 - 1.5 * iqr;
            let hi_fence = q3 + 1.5 * iqr;

            let mut whisker_min = q1;
            let mut whisker_max = q3;
            let mut outliers = Vec::new();
            for &v in &vals {
                global_min = global_min.min(v);
                global_max = global_max.max(v);
                if v < lo_fence || v > hi_fence {
                    outliers.push(v);
                } else {
                    whisker_min = whisker_min.min(v);
                    whisker_max = whisker_max.max(v);
                }
            }

            categories.push(name.clone());
            primitives.push(Primitive::BoxGlyph {
                name: name.clone(),
                x: i as f64 + 0.5,
                width: 0.45,
                min: whisker_min,
                q1,
                median,
                q3,
                max: whisker_max,
                outliers,
                color: style.color.clone(),
            });
            legend.push(LegendItem {
                label: name,
                color: style.color,
                shape: SymbolShape::Square,
                line_style: LineStyle::Solid,
            });
        }

        let n_groups = categories.len() as f64;
        Ok(assemble_spec(
            ChartType::BoxPlot,
            config,
            theme,
            (0.0, n_groups),
            (global_min, global_max),
            categories,
            Vec::new(),
            primitives,
            legend,
        ))
    }
}

/// Violin plot chart (mirrored KDE per group).
pub struct ViolinPlotChart;

impl Chart for ViolinPlotChart {
    fn chart_type(&self) -> ChartType {
        ChartType::ViolinPlot
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::ViolinPlot,
            name: "Violin Plot".to_string(),
            category: "statistical".to_string(),
            description: "Mirrored kernel density distribution per group".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        let _ = extract_groups(data, config)?;
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let groups = extract_groups(data, config)?;
        let mut categories = Vec::with_capacity(groups.len());
        let mut primitives = Vec::new();
        let mut legend = Vec::new();
        let mut global_min = f64::INFINITY;
        let mut global_max = f64::NEG_INFINITY;

        for (i, (name, vals)) in groups.into_iter().enumerate() {
            let style = resolve_series_style(i, config, theme)?;
            let (gy, gd) = gaussian_kde(&vals, 64, config.options.bandwidth);
            let max_d = gd.iter().copied().fold(0.0_f64, f64::max).max(1e-9);
            let center = i as f64 + 0.5;
            let half_w = 0.38;

            let mut poly_x = Vec::with_capacity(gy.len() * 2 + 1);
            let mut poly_y = Vec::with_capacity(gy.len() * 2 + 1);
            for (&y_val, &d_val) in gy.iter().zip(gd.iter()) {
                global_min = global_min.min(y_val);
                global_max = global_max.max(y_val);
                poly_x.push(center + (d_val / max_d) * half_w);
                poly_y.push(y_val);
            }
            for (&y_val, &d_val) in gy.iter().zip(gd.iter()).rev() {
                poly_x.push(center - (d_val / max_d) * half_w);
                poly_y.push(y_val);
            }
            if let (Some(&fx), Some(&fy)) = (poly_x.first(), poly_y.first()) {
                poly_x.push(fx);
                poly_y.push(fy);
            }

            categories.push(name.clone());
            primitives.push(Primitive::Line {
                name: name.clone(),
                x: poly_x,
                y: poly_y,
                color: style.color.clone(),
                width: style.stroke_width,
                style: LineStyle::Solid,
            });
            legend.push(LegendItem {
                label: name,
                color: style.color,
                shape: SymbolShape::Diamond,
                line_style: LineStyle::Solid,
            });
        }

        let n_groups = categories.len() as f64;
        Ok(assemble_spec(
            ChartType::ViolinPlot,
            config,
            theme,
            (0.0, n_groups),
            (global_min, global_max),
            categories,
            Vec::new(),
            primitives,
            legend,
        ))
    }
}

/// Ridge plot (stacked vertically offset KDE curves).
pub struct RidgePlotChart;

impl Chart for RidgePlotChart {
    fn chart_type(&self) -> ChartType {
        ChartType::RidgePlot
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::RidgePlot,
            name: "Ridge Plot".to_string(),
            category: "statistical".to_string(),
            description: "Vertically stacked density curves for comparing groups".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        let _ = extract_groups(data, config)?;
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let groups = extract_groups(data, config)?;
        let mut y_categories = Vec::with_capacity(groups.len());
        let mut primitives = Vec::new();
        let mut legend = Vec::new();
        let mut xmin = f64::INFINITY;
        let mut xmax = f64::NEG_INFINITY;

        for (i, (name, vals)) in groups.into_iter().enumerate() {
            let style = resolve_series_style(i, config, theme)?;
            let (gx, gd) = gaussian_kde(&vals, 80, config.options.bandwidth);
            let max_d = gd.iter().copied().fold(0.0_f64, f64::max).max(1e-9);
            let baseline = i as f64;
            let scaled_y: Vec<f64> = gd.iter().map(|&d| baseline + (d / max_d) * 0.85).collect();
            let (lx, hx) = min_max_finite(&gx);
            xmin = xmin.min(lx);
            xmax = xmax.max(hx);

            y_categories.push(name.clone());
            primitives.push(Primitive::Area {
                name: name.clone(),
                x: gx.clone(),
                y: scaled_y.clone(),
                y_lower: None,
                baseline,
                color: style.color.clone(),
                opacity: 0.45,
            });
            primitives.push(Primitive::Line {
                name: name.clone(),
                x: gx,
                y: scaled_y,
                color: style.color.clone(),
                width: style.stroke_width,
                style: LineStyle::Solid,
            });
            legend.push(LegendItem {
                label: name,
                color: style.color,
                shape: style.shape,
                line_style: LineStyle::Solid,
            });
        }

        let ny = y_categories.len() as f64;
        Ok(assemble_spec(
            ChartType::RidgePlot,
            config,
            theme,
            (xmin, xmax),
            (0.0, ny),
            Vec::new(),
            y_categories,
            primitives,
            legend,
        ))
    }
}

/// Normal Q-Q Plot.
pub struct QqPlotChart;

impl Chart for QqPlotChart {
    fn chart_type(&self) -> ChartType {
        ChartType::QqPlot
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::QqPlot,
            name: "Q-Q Plot".to_string(),
            category: "statistical".to_string(),
            description: "Empirical quantiles vs theoretical normal quantiles".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        let _ = extract_samples(data, config)?;
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let mut samples = extract_samples(data, config)?;
        samples.sort_by(|a, b| a.total_cmp(b));
        let (mean, std_dev) = mean_std(&samples);
        let n = samples.len();
        let theo: Vec<f64> = (0..n)
            .map(|i| normal_quantile((i as f64 + 0.5) / n as f64))
            .collect();

        let (sx, sy) = downsample_lttb(&theo, &samples, config.options.max_points);
        let style = resolve_series_style(0, config, theme)?;
        let ref_style = resolve_series_style(1, config, theme)?;
        let (xmin, xmax) = min_max_finite(&sx);
        let (ymin, ymax) = min_max_finite(&sy);

        let ref_y0 = mean + std_dev * xmin;
        let ref_y1 = mean + std_dev * xmax;

        Ok(assemble_spec(
            ChartType::QqPlot,
            config,
            theme,
            (xmin, xmax),
            (ymin.min(ref_y0), ymax.max(ref_y1)),
            Vec::new(),
            Vec::new(),
            vec![
                Primitive::Points {
                    name: "Quantiles".to_string(),
                    x: sx,
                    y: sy,
                    color: style.color.clone(),
                    size: 4.0,
                    shape: style.shape,
                    opacity: style.opacity,
                },
                Primitive::Line {
                    name: "Normal Reference".to_string(),
                    x: vec![xmin, xmax],
                    y: vec![ref_y0, ref_y1],
                    color: ref_style.color.clone(),
                    width: 1.5,
                    style: LineStyle::Dashed,
                },
            ],
            vec![
                LegendItem {
                    label: "Sample Quantiles".to_string(),
                    color: style.color,
                    shape: style.shape,
                    line_style: LineStyle::Solid,
                },
                LegendItem {
                    label: "Normal Reference".to_string(),
                    color: ref_style.color,
                    shape: SymbolShape::Circle,
                    line_style: LineStyle::Dashed,
                },
            ],
        ))
    }
}

/// Normal P-P Plot.
pub struct PpPlotChart;

impl Chart for PpPlotChart {
    fn chart_type(&self) -> ChartType {
        ChartType::PpPlot
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::PpPlot,
            name: "P-P Plot".to_string(),
            category: "statistical".to_string(),
            description: "Empirical CDF vs theoretical normal CDF".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        let _ = extract_samples(data, config)?;
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let mut samples = extract_samples(data, config)?;
        samples.sort_by(|a, b| a.total_cmp(b));
        let (mean, std_dev) = mean_std(&samples);
        let n = samples.len();
        let emp_p: Vec<f64> = (0..n).map(|i| (i as f64 + 0.5) / n as f64).collect();
        let theo_p: Vec<f64> = samples
            .iter()
            .map(|&v| normal_cdf((v - mean) / std_dev))
            .collect();

        let (sx, sy) = downsample_lttb(&theo_p, &emp_p, config.options.max_points);
        let style = resolve_series_style(0, config, theme)?;
        let ref_style = resolve_series_style(1, config, theme)?;

        Ok(assemble_spec(
            ChartType::PpPlot,
            config,
            theme,
            (0.0, 1.0),
            (0.0, 1.0),
            Vec::new(),
            Vec::new(),
            vec![
                Primitive::Points {
                    name: "P-P".to_string(),
                    x: sx,
                    y: sy,
                    color: style.color.clone(),
                    size: 4.0,
                    shape: style.shape,
                    opacity: style.opacity,
                },
                Primitive::Line {
                    name: "45° Reference".to_string(),
                    x: vec![0.0, 1.0],
                    y: vec![0.0, 1.0],
                    color: ref_style.color,
                    width: 1.5,
                    style: LineStyle::Dashed,
                },
            ],
            vec![LegendItem {
                label: "Empirical vs Theoretical".to_string(),
                color: style.color,
                shape: style.shape,
                line_style: LineStyle::Solid,
            }],
        ))
    }
}

/// Empirical Cumulative Distribution Function (ECDF) chart.
pub struct EcdfChart;

impl Chart for EcdfChart {
    fn chart_type(&self) -> ChartType {
        ChartType::Ecdf
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::Ecdf,
            name: "ECDF".to_string(),
            category: "statistical".to_string(),
            description: "Empirical cumulative distribution function".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, config: &ChartConfig) -> Result<(), VizError> {
        let _ = extract_samples(data, config)?;
        Ok(())
    }

    fn build_spec(
        &self,
        data: &ChartData,
        config: &ChartConfig,
        theme: &Theme,
    ) -> Result<RenderSpec, VizError> {
        let mut samples = extract_samples(data, config)?;
        samples.sort_by(|a, b| a.total_cmp(b));
        let n = samples.len();
        let probs: Vec<f64> = (1..=n).map(|i| i as f64 / n as f64).collect();
        let (sx, sy) = downsample_lttb(&samples, &probs, config.options.max_points);
        let style = resolve_series_style(0, config, theme)?;
        let x_bounds = min_max_finite(&sx);

        Ok(assemble_spec(
            ChartType::Ecdf,
            config,
            theme,
            x_bounds,
            (0.0, 1.0),
            Vec::new(),
            Vec::new(),
            vec![Primitive::Line {
                name: "ECDF".to_string(),
                x: sx,
                y: sy,
                color: style.color.clone(),
                width: style.stroke_width,
                style: style.line_style,
            }],
            vec![LegendItem {
                label: "ECDF".to_string(),
                color: style.color,
                shape: style.shape,
                line_style: style.line_style,
            }],
        ))
    }
}

/// Scatter matrix (pairwise scatter projection across numeric table columns).
pub struct ScatterMatrixChart;

impl Chart for ScatterMatrixChart {
    fn chart_type(&self) -> ChartType {
        ChartType::ScatterMatrix
    }

    fn metadata(&self) -> ChartMetadata {
        ChartMetadata {
            chart_type: ChartType::ScatterMatrix,
            name: "Scatter Matrix".to_string(),
            category: "statistical".to_string(),
            description: "Pairwise scatter comparison across numeric variables".to_string(),
            requires_interactive: false,
        }
    }

    fn validate(&self, data: &ChartData, _config: &ChartConfig) -> Result<(), VizError> {
        match data {
            ChartData::Table(t) if t.columns.len() >= 2 => Ok(()),
            ChartData::Series(s) if !s.is_empty() => Ok(()),
            _ => Err(ValidationError::EmptyData(
                "ScatterMatrix requires a Table with >= 2 numeric columns or Series".to_string(),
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
        let mut primitives = Vec::new();
        let mut legend = Vec::new();
        let mut xmin = f64::INFINITY;
        let mut xmax = f64::NEG_INFINITY;
        let mut ymin = f64::INFINITY;
        let mut ymax = f64::NEG_INFINITY;

        match data {
            ChartData::Table(t) => {
                let numeric_cols: Vec<(&str, Vec<f64>)> = t
                    .columns
                    .iter()
                    .filter_map(|c| c.data.as_f64().map(|v| (c.name.as_str(), v)))
                    .collect();
                if numeric_cols.len() < 2 {
                    return Err(ValidationError::EmptyData(
                        "ScatterMatrix requires >= 2 numeric columns".to_string(),
                    )
                    .into());
                }
                let base_x = &numeric_cols[0].1;
                for (idx, (name, y_vals)) in numeric_cols.iter().skip(1).enumerate() {
                    let style = resolve_series_style(idx, config, theme)?;
                    let (sx, sy) = downsample_lttb(base_x, y_vals, config.options.max_points);
                    let (lx, hx) = min_max_finite(&sx);
                    let (ly, hy) = min_max_finite(&sy);
                    xmin = xmin.min(lx);
                    xmax = xmax.max(hx);
                    ymin = ymin.min(ly);
                    ymax = ymax.max(hy);
                    let pair_name = format!("{} vs {}", numeric_cols[0].0, name);
                    primitives.push(Primitive::Points {
                        name: pair_name.clone(),
                        x: sx,
                        y: sy,
                        color: style.color.clone(),
                        size: 4.0,
                        shape: style.shape,
                        opacity: style.opacity,
                    });
                    legend.push(LegendItem {
                        label: pair_name,
                        color: style.color,
                        shape: style.shape,
                        line_style: LineStyle::Solid,
                    });
                }
            }
            ChartData::Series(series) => {
                for (idx, s) in series.iter().enumerate() {
                    let style = resolve_series_style(idx, config, theme)?;
                    let (sx, sy) = downsample_lttb(&s.x, &s.y, config.options.max_points);
                    let (lx, hx) = min_max_finite(&sx);
                    let (ly, hy) = min_max_finite(&sy);
                    xmin = xmin.min(lx);
                    xmax = xmax.max(hx);
                    ymin = ymin.min(ly);
                    ymax = ymax.max(hy);
                    primitives.push(Primitive::Points {
                        name: s.name.clone(),
                        x: sx,
                        y: sy,
                        color: style.color.clone(),
                        size: 4.0,
                        shape: style.shape,
                        opacity: style.opacity,
                    });
                    legend.push(LegendItem {
                        label: s.name.clone(),
                        color: style.color,
                        shape: style.shape,
                        line_style: LineStyle::Solid,
                    });
                }
            }
            _ => unreachable!(),
        }

        Ok(assemble_spec(
            ChartType::ScatterMatrix,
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

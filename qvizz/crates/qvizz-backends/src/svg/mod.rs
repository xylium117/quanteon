//! Publication-quality, deterministic SVG 1.1 backend.

use std::fmt::Write as _;

use qvizz_core::backend::{Backend, BackendCapabilities, BackendKind};
use qvizz_core::chart::{ChartOutput, OutputFormat, Primitive, RenderSpec, RuleOrientation};
use qvizz_core::config::{LayoutConfig, LegendPosition};
use qvizz_core::encoding::{LineStyle, SymbolShape};
use qvizz_core::error::VizError;
use qvizz_core::layout::PlotRect;

use crate::common::escape_xml;

/// Deterministic SVG vector renderer.
#[derive(Debug, Default)]
pub struct SvgBackend;

impl Backend for SvgBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Svg
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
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

    fn render(&self, spec: &RenderSpec) -> Result<ChartOutput, VizError> {
        self.validate_spec(spec)?;
        let svg = render_svg(spec);
        Ok(ChartOutput::Svg(svg))
    }
}

fn dash_attr(style: LineStyle) -> &'static str {
    match style.svg_dash_array() {
        Some("6,4") => " stroke-dasharray=\"6,4\"",
        Some("2,3") => " stroke-dasharray=\"2,3\"",
        Some("6,3,2,3") => " stroke-dasharray=\"6,3,2,3\"",
        _ => "",
    }
}

fn draw_marker(
    svg: &mut String,
    cx: f64,
    cy: f64,
    size: f64,
    shape: SymbolShape,
    color: &str,
    opacity: f64,
) {
    let r = (size * 0.5).max(2.0);
    match shape {
        SymbolShape::Circle => {
            let _ = writeln!(
                svg,
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{r:.2}\" fill=\"{color}\" fill-opacity=\"{opacity:.2}\" />"
            );
        }
        SymbolShape::Square => {
            let d = r * 2.0;
            let _ = writeln!(
                svg,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{d:.2}\" height=\"{d:.2}\" fill=\"{color}\" fill-opacity=\"{opacity:.2}\" />",
                cx - r,
                cy - r
            );
        }
        SymbolShape::Diamond => {
            let _ = writeln!(
                svg,
                "<polygon points=\"{cx:.2},{:.2} {:.2},{cy:.2} {cx:.2},{:.2} {:.2},{cy:.2}\" fill=\"{color}\" fill-opacity=\"{opacity:.2}\" />",
                cy - r,
                cx + r,
                cy + r,
                cx - r
            );
        }
        SymbolShape::TriangleUp => {
            let _ = writeln!(
                svg,
                "<polygon points=\"{cx:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{color}\" fill-opacity=\"{opacity:.2}\" />",
                cy - r,
                cx + r,
                cy + r,
                cx - r,
                cy + r
            );
        }
        SymbolShape::TriangleDown => {
            let _ = writeln!(
                svg,
                "<polygon points=\"{:.2},{:.2} {:.2},{:.2} {cx:.2},{:.2}\" fill=\"{color}\" fill-opacity=\"{opacity:.2}\" />",
                cx - r,
                cy - r,
                cx + r,
                cy - r,
                cy + r
            );
        }
        SymbolShape::Cross | SymbolShape::Plus => {
            let _ = writeln!(
                svg,
                "<path d=\"M{:.2},{:.2} L{:.2},{:.2} M{:.2},{:.2} L{:.2},{:.2}\" stroke=\"{color}\" stroke-width=\"1.6\" stroke-opacity=\"{opacity:.2}\" />",
                cx - r,
                cy,
                cx + r,
                cy,
                cx,
                cy - r,
                cx,
                cy + r
            );
        }
    }
}

/// Render a [`RenderSpec`] into a deterministic SVG 1.1 string.
pub fn render_svg(spec: &RenderSpec) -> String {
    let w = spec.width as f64;
    let h = spec.height as f64;
    let theme = &spec.theme;

    let layout_cfg = LayoutConfig {
        width: spec.width,
        height: spec.height,
        title: spec.title.clone(),
        subtitle: spec.subtitle.clone(),
        ..Default::default()
    };
    let plot = PlotRect::from_layout(&layout_cfg, theme);

    let mut svg = String::with_capacity(8192);
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" role=\"img\" aria-label=\"{}\">",
        spec.width,
        spec.height,
        spec.width,
        spec.height,
        escape_xml(spec.title.as_deref().unwrap_or(spec.chart_type.as_str()))
    );

    // Clip path for plot area
    let _ = writeln!(
        svg,
        "<defs><clipPath id=\"qvizz-plot-clip\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" /></clipPath></defs>",
        plot.x, plot.y, plot.width, plot.height
    );

    // Background
    let _ = writeln!(
        svg,
        "<rect x=\"0\" y=\"0\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{}\" />",
        theme.surface.background
    );
    let _ = writeln!(
        svg,
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\" />",
        plot.x, plot.y, plot.width, plot.height, theme.surface.plot_background, theme.surface.border
    );

    // Gridlines
    if spec.x_axis.show_grid {
        for tick in &spec.x_axis.ticks {
            let px = plot.map_x(tick.value, spec.x_axis.min, spec.x_axis.max);
            let _ = writeln!(
                svg,
                "<line x1=\"{px:.2}\" y1=\"{:.2}\" x2=\"{px:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\" />",
                plot.y,
                plot.y + plot.height,
                theme.grid.major
            );
        }
    }
    if spec.y_axis.show_grid {
        for tick in &spec.y_axis.ticks {
            let py = plot.map_y(tick.value, spec.y_axis.min, spec.y_axis.max);
            let _ = writeln!(
                svg,
                "<line x1=\"{:.2}\" y1=\"{py:.2}\" x2=\"{:.2}\" y2=\"{py:.2}\" stroke=\"{}\" stroke-width=\"1\" />",
                plot.x,
                plot.x + plot.width,
                theme.grid.major
            );
        }
    }

    // Clipped plot primitives
    let _ = writeln!(svg, "<g clip-path=\"url(#qvizz-plot-clip)\">");
    for prim in &spec.primitives {
        match prim {
            Primitive::VBand {
                x0,
                x1,
                color,
                opacity,
                ..
            } => {
                let px0 = plot.map_x(*x0, spec.x_axis.min, spec.x_axis.max);
                let px1 = plot.map_x(*x1, spec.x_axis.min, spec.x_axis.max);
                let left = px0.min(px1);
                let bw = (px1 - px0).abs().max(1.0);
                let _ = writeln!(
                    svg,
                    "<rect x=\"{left:.2}\" y=\"{:.2}\" width=\"{bw:.2}\" height=\"{:.2}\" fill=\"{color}\" fill-opacity=\"{opacity:.2}\" />",
                    plot.y, plot.height
                );
            }
            Primitive::Rule {
                orientation,
                value,
                color,
                style,
            } => {
                let dash = dash_attr(*style);
                match orientation {
                    RuleOrientation::Horizontal => {
                        let py = plot.map_y(*value, spec.y_axis.min, spec.y_axis.max);
                        let _ = writeln!(
                            svg,
                            "<line x1=\"{:.2}\" y1=\"{py:.2}\" x2=\"{:.2}\" y2=\"{py:.2}\" stroke=\"{color}\" stroke-width=\"1.2\"{dash} />",
                            plot.x,
                            plot.x + plot.width
                        );
                    }
                    RuleOrientation::Vertical => {
                        let px = plot.map_x(*value, spec.x_axis.min, spec.x_axis.max);
                        let _ = writeln!(
                            svg,
                            "<line x1=\"{px:.2}\" y1=\"{:.2}\" x2=\"{px:.2}\" y2=\"{:.2}\" stroke=\"{color}\" stroke-width=\"1.2\"{dash} />",
                            plot.y,
                            plot.y + plot.height
                        );
                    }
                }
            }
            Primitive::Area {
                x,
                y,
                y_lower,
                baseline,
                color,
                opacity,
                ..
            } => {
                if !x.is_empty() && x.len() == y.len() {
                    let mut pts = String::new();
                    for (&xv, &yv) in x.iter().zip(y.iter()) {
                        if xv.is_finite() && yv.is_finite() {
                            let px = plot.map_x(xv, spec.x_axis.min, spec.x_axis.max);
                            let py = plot.map_y(yv, spec.y_axis.min, spec.y_axis.max);
                            let _ = write!(pts, "{px:.2},{py:.2} ");
                        }
                    }
                    if let Some(lower) = y_lower {
                        for (&xv, &yv) in x.iter().zip(lower.iter()).rev() {
                            if xv.is_finite() && yv.is_finite() {
                                let px = plot.map_x(xv, spec.x_axis.min, spec.x_axis.max);
                                let py = plot.map_y(yv, spec.y_axis.min, spec.y_axis.max);
                                let _ = write!(pts, "{px:.2},{py:.2} ");
                            }
                        }
                    } else if let (Some(&fx), Some(&lx)) = (x.first(), x.last()) {
                        let base_y = plot.map_y(*baseline, spec.y_axis.min, spec.y_axis.max);
                        let p_last = plot.map_x(lx, spec.x_axis.min, spec.x_axis.max);
                        let p_first = plot.map_x(fx, spec.x_axis.min, spec.x_axis.max);
                        let _ = write!(pts, "{p_last:.2},{base_y:.2} {p_first:.2},{base_y:.2}");
                    }
                    let _ = writeln!(
                        svg,
                        "<polygon points=\"{pts}\" fill=\"{color}\" fill-opacity=\"{opacity:.2}\" stroke=\"none\" />"
                    );
                }
            }
            Primitive::Line {
                x,
                y,
                color,
                width,
                style,
                ..
            } => {
                let mut d = String::new();
                let mut pen_down = false;
                for (&xv, &yv) in x.iter().zip(y.iter()) {
                    if xv.is_finite() && yv.is_finite() {
                        let px = plot.map_x(xv, spec.x_axis.min, spec.x_axis.max);
                        let py = plot.map_y(yv, spec.y_axis.min, spec.y_axis.max);
                        if !pen_down {
                            let _ = write!(d, "M{px:.2},{py:.2}");
                            pen_down = true;
                        } else {
                            let _ = write!(d, " L{px:.2},{py:.2}");
                        }
                    } else {
                        pen_down = false;
                    }
                }
                if !d.is_empty() {
                    let _ = writeln!(
                        svg,
                        "<path d=\"{d}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{width:.2}\"{} stroke-linecap=\"round\" stroke-linejoin=\"round\" />",
                        dash_attr(*style)
                    );
                }
            }
            Primitive::Points {
                x,
                y,
                color,
                size,
                shape,
                opacity,
                ..
            } => {
                for (&xv, &yv) in x.iter().zip(y.iter()) {
                    if xv.is_finite() && yv.is_finite() {
                        let px = plot.map_x(xv, spec.x_axis.min, spec.x_axis.max);
                        let py = plot.map_y(yv, spec.y_axis.min, spec.y_axis.max);
                        draw_marker(&mut svg, px, py, *size, *shape, color, *opacity);
                    }
                }
            }
            Primitive::Bars {
                x0,
                x1,
                y0,
                y1,
                colors,
                opacity,
                ..
            } => {
                for i in 0..x0.len() {
                    let px0 = plot.map_x(x0[i], spec.x_axis.min, spec.x_axis.max);
                    let px1 = plot.map_x(x1[i], spec.x_axis.min, spec.x_axis.max);
                    let py0 = plot.map_y(y0[i], spec.y_axis.min, spec.y_axis.max);
                    let py1 = plot.map_y(y1[i], spec.y_axis.min, spec.y_axis.max);
                    let rx = px0.min(px1);
                    let ry = py0.min(py1);
                    let rw = (px1 - px0).abs().max(1.0);
                    let rh = (py1 - py0).abs().max(1.0);
                    let c = colors.get(i).map(String::as_str).unwrap_or("#0072B2");
                    let _ = writeln!(
                        svg,
                        "<rect x=\"{rx:.2}\" y=\"{ry:.2}\" width=\"{rw:.2}\" height=\"{rh:.2}\" fill=\"{c}\" fill-opacity=\"{opacity:.2}\" />"
                    );
                }
            }
            Primitive::Candles {
                x,
                open,
                high,
                low,
                close,
                up_color,
                down_color,
                ..
            } => {
                let body_w = (plot.width / (x.len().max(1) as f64) * 0.6).clamp(2.0, 14.0);
                for i in 0..x.len() {
                    let cx = plot.map_x(x[i], spec.x_axis.min, spec.x_axis.max);
                    let po = plot.map_y(open[i], spec.y_axis.min, spec.y_axis.max);
                    let ph = plot.map_y(high[i], spec.y_axis.min, spec.y_axis.max);
                    let pl = plot.map_y(low[i], spec.y_axis.min, spec.y_axis.max);
                    let pc = plot.map_y(close[i], spec.y_axis.min, spec.y_axis.max);
                    let c = if close[i] >= open[i] {
                        up_color
                    } else {
                        down_color
                    };
                    let top = po.min(pc);
                    let bh = (po - pc).abs().max(1.0);
                    let _ = writeln!(
                        svg,
                        "<line x1=\"{cx:.2}\" y1=\"{ph:.2}\" x2=\"{cx:.2}\" y2=\"{pl:.2}\" stroke=\"{c}\" stroke-width=\"1.2\" />"
                    );
                    let _ = writeln!(
                        svg,
                        "<rect x=\"{:.2}\" y=\"{top:.2}\" width=\"{body_w:.2}\" height=\"{bh:.2}\" fill=\"{c}\" />",
                        cx - body_w * 0.5
                    );
                }
            }
            Primitive::Heatmap {
                row_labels,
                col_labels,
                colors,
                ..
            } => {
                let nr = row_labels.len().max(1);
                let nc = col_labels.len().max(1);
                let cw = plot.width / nc as f64;
                let ch = plot.height / nr as f64;
                for r in 0..nr {
                    for c in 0..nc {
                        let idx = r * nc + c;
                        let fill = colors.get(idx).map(String::as_str).unwrap_or("#CCCCCC");
                        let rx = plot.x + c as f64 * cw;
                        let ry = plot.y + (nr - 1 - r) as f64 * ch;
                        let _ = writeln!(
                            svg,
                            "<rect x=\"{rx:.2}\" y=\"{ry:.2}\" width=\"{cw:.2}\" height=\"{ch:.2}\" fill=\"{fill}\" stroke=\"{}\" stroke-width=\"0.5\" />",
                            theme.surface.background
                        );
                    }
                }
            }
            Primitive::BoxGlyph {
                x,
                width,
                min,
                q1,
                median,
                q3,
                max,
                outliers,
                color,
                ..
            } => {
                let px_left = plot.map_x(x - width * 0.5, spec.x_axis.min, spec.x_axis.max);
                let px_right = plot.map_x(x + width * 0.5, spec.x_axis.min, spec.x_axis.max);
                let px_mid = plot.map_x(*x, spec.x_axis.min, spec.x_axis.max);
                let py_min = plot.map_y(*min, spec.y_axis.min, spec.y_axis.max);
                let py_q1 = plot.map_y(*q1, spec.y_axis.min, spec.y_axis.max);
                let py_med = plot.map_y(*median, spec.y_axis.min, spec.y_axis.max);
                let py_q3 = plot.map_y(*q3, spec.y_axis.min, spec.y_axis.max);
                let py_max = plot.map_y(*max, spec.y_axis.min, spec.y_axis.max);

                let _ = writeln!(
                    svg,
                    "<line x1=\"{px_mid:.2}\" y1=\"{py_max:.2}\" x2=\"{px_mid:.2}\" y2=\"{py_min:.2}\" stroke=\"{color}\" stroke-width=\"1.5\" />"
                );
                let _ = writeln!(
                    svg,
                    "<rect x=\"{px_left:.2}\" y=\"{py_q3:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{color}\" fill-opacity=\"0.35\" stroke=\"{color}\" stroke-width=\"1.5\" />",
                    (px_right - px_left).abs(),
                    (py_q1 - py_q3).abs().max(1.0)
                );
                let _ = writeln!(
                    svg,
                    "<line x1=\"{px_left:.2}\" y1=\"{py_med:.2}\" x2=\"{px_right:.2}\" y2=\"{py_med:.2}\" stroke=\"{color}\" stroke-width=\"2.2\" />"
                );
                for &out in outliers {
                    let py_o = plot.map_y(out, spec.y_axis.min, spec.y_axis.max);
                    draw_marker(
                        &mut svg,
                        px_mid,
                        py_o,
                        4.0,
                        SymbolShape::Circle,
                        color,
                        0.85,
                    );
                }
            }
            Primitive::Surface { .. } => {
                // 3D surfaces are represented via paired Heatmap in SVG 2D projection.
            }
        }
    }
    let _ = writeln!(svg, "</g>");

    // Axes & Ticks
    let _ = writeln!(
        svg,
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1.2\" />",
        plot.x,
        plot.y + plot.height,
        plot.x + plot.width,
        plot.y + plot.height,
        theme.axis.line
    );
    let _ = writeln!(
        svg,
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1.2\" />",
        plot.x,
        plot.y,
        plot.x,
        plot.y + plot.height,
        theme.axis.line
    );

    let tick_font = theme.typography.tick_label_size;
    let font_fam = escape_xml(&theme.typography.font_family);

    for tick in &spec.x_axis.ticks {
        let px = plot.map_x(tick.value, spec.x_axis.min, spec.x_axis.max);
        let py_base = plot.y + plot.height;
        let _ = writeln!(
            svg,
            "<line x1=\"{px:.2}\" y1=\"{py_base:.2}\" x2=\"{px:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\" />",
            py_base + theme.spacing.tick_length,
            theme.axis.tick
        );
        let _ = writeln!(
            svg,
            "<text x=\"{px:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{font_fam}\" font-size=\"{tick_font}\" fill=\"{}\">{}</text>",
            py_base + theme.spacing.tick_length + tick_font + 2.0,
            theme.axis.label,
            escape_xml(&tick.label)
        );
    }

    for tick in &spec.y_axis.ticks {
        let py = plot.map_y(tick.value, spec.y_axis.min, spec.y_axis.max);
        let _ = writeln!(
            svg,
            "<line x1=\"{:.2}\" y1=\"{py:.2}\" x2=\"{:.2}\" y2=\"{py:.2}\" stroke=\"{}\" stroke-width=\"1\" />",
            plot.x - theme.spacing.tick_length,
            plot.x,
            theme.axis.tick
        );
        let _ = writeln!(
            svg,
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" dominant-baseline=\"middle\" font-family=\"{font_fam}\" font-size=\"{tick_font}\" fill=\"{}\">{}</text>",
            plot.x - theme.spacing.tick_length - theme.spacing.tick_label_gap,
            py,
            theme.axis.label,
            escape_xml(&tick.label)
        );
    }

    // Titles & Axis Labels
    if let Some(ref title) = spec.title {
        let _ = writeln!(
            svg,
            "<text x=\"{:.2}\" y=\"24\" text-anchor=\"middle\" font-family=\"{font_fam}\" font-size=\"{}\" font-weight=\"600\" fill=\"{}\">{}</text>",
            w * 0.5,
            theme.typography.title_size,
            theme.surface.foreground,
            escape_xml(title)
        );
    }
    if let Some(ref sub) = spec.subtitle {
        let _ = writeln!(
            svg,
            "<text x=\"{:.2}\" y=\"42\" text-anchor=\"middle\" font-family=\"{font_fam}\" font-size=\"{}\" fill=\"{}\">{}</text>",
            w * 0.5,
            theme.typography.subtitle_size,
            theme.surface.muted_foreground,
            escape_xml(sub)
        );
    }
    if let Some(ref xt) = spec.x_axis.title {
        let label = match &spec.x_axis.unit {
            Some(u) => format!("{xt} ({u})"),
            None => xt.clone(),
        };
        let _ = writeln!(
            svg,
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{font_fam}\" font-size=\"{}\" fill=\"{}\">{}</text>",
            plot.x + plot.width * 0.5,
            h - 10.0,
            theme.typography.axis_title_size,
            theme.axis.title,
            escape_xml(&label)
        );
    }
    if let Some(ref yt) = spec.y_axis.title {
        let label = match &spec.y_axis.unit {
            Some(u) => format!("{yt} ({u})"),
            None => yt.clone(),
        };
        let cy = plot.y + plot.height * 0.5;
        let _ = writeln!(
            svg,
            "<text x=\"16\" y=\"{cy:.2}\" text-anchor=\"middle\" transform=\"rotate(-90 16 {cy:.2})\" font-family=\"{font_fam}\" font-size=\"{}\" fill=\"{}\">{}</text>",
            theme.typography.axis_title_size,
            theme.axis.title,
            escape_xml(&label)
        );
    }

    // Legend
    if spec.legend.show && !spec.legend.items.is_empty() {
        let item_h = 18.0;
        let box_w = 150.0;
        let box_h = spec.legend.items.len() as f64 * item_h + 14.0;
        let (lx, ly) = match spec.legend.position {
            LegendPosition::TopLeft => (plot.x + 10.0, plot.y + 10.0),
            LegendPosition::BottomLeft => (plot.x + 10.0, plot.y + plot.height - box_h - 10.0),
            LegendPosition::BottomRight => (
                plot.x + plot.width - box_w - 10.0,
                plot.y + plot.height - box_h - 10.0,
            ),
            _ => (plot.x + plot.width - box_w - 10.0, plot.y + 10.0),
        };
        let _ = writeln!(
            svg,
            "<rect x=\"{lx:.2}\" y=\"{ly:.2}\" width=\"{box_w:.2}\" height=\"{box_h:.2}\" rx=\"4\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\" />",
            theme.legend.background, theme.legend.opacity, theme.legend.border
        );
        for (i, item) in spec.legend.items.iter().enumerate() {
            let iy = ly + 16.0 + i as f64 * item_h;
            let _ = writeln!(
                svg,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"10\" height=\"10\" rx=\"2\" fill=\"{}\" />",
                lx + 10.0,
                iy - 8.0,
                item.color
            );
            let _ = writeln!(
                svg,
                "<text x=\"{:.2}\" y=\"{iy:.2}\" font-family=\"{font_fam}\" font-size=\"{}\" fill=\"{}\">{}</text>",
                lx + 26.0,
                theme.typography.legend_size,
                theme.legend.text,
                escape_xml(&item.label)
            );
        }
    }

    // Annotations
    for ann in &spec.annotations {
        let px = plot.map_x(ann.x, spec.x_axis.min, spec.x_axis.max);
        let py = plot.map_y(ann.y, spec.y_axis.min, spec.y_axis.max);
        let color = ann.color.as_deref().unwrap_or(&theme.annotation.text);
        let _ = writeln!(
            svg,
            "<text x=\"{px:.2}\" y=\"{py:.2}\" font-family=\"{font_fam}\" font-size=\"{}\" fill=\"{color}\">{}</text>",
            theme.typography.annotation_size,
            escape_xml(&ann.text)
        );
    }

    let _ = writeln!(svg, "</svg>");
    svg
}

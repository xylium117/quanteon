//! Plotly JSON & self-contained HTML backend.

use qvizz_core::backend::{Backend, BackendCapabilities, BackendKind};
use qvizz_core::chart::{ChartOutput, OutputFormat, Primitive, RenderSpec, RuleOrientation};
use qvizz_core::encoding::LineStyle;
use qvizz_core::error::VizError;
use serde_json::{json, Value};

use crate::common::escape_xml;

/// Default Plotly.js CDN URL used in HTML export when no local bundle is injected.
pub const PLOTLY_CDN_URL: &str = "https://cdn.plot.ly/plotly-2.35.2.min.js";

/// Interactive Plotly JSON / HTML renderer.
#[derive(Debug, Default)]
pub struct PlotlyBackend;

impl Backend for PlotlyBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Plotly
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            kind: BackendKind::Plotly,
            formats: vec![OutputFormat::PlotlyJson, OutputFormat::Html],
            interactive: true,
            streaming: false,
            supports_3d_surface: true,
            max_tested_points: 500_000,
            runtime_requirements: vec!["plotly.js >= 2.x (browser)".to_string()],
            unsupported_charts: Vec::new(),
        }
    }

    fn render(&self, spec: &RenderSpec) -> Result<ChartOutput, VizError> {
        self.validate_spec(spec)?;
        Ok(ChartOutput::PlotlyJson(build_plotly_json(spec)))
    }
}

fn plotly_dash(style: LineStyle) -> &'static str {
    match style {
        LineStyle::Solid => "solid",
        LineStyle::Dashed => "dash",
        LineStyle::Dotted => "dot",
        LineStyle::DashDot => "dashdot",
    }
}

/// Build a valid Plotly.js `{ data, layout, config }` JSON document from [`RenderSpec`].
pub fn build_plotly_json(spec: &RenderSpec) -> Value {
    let mut traces: Vec<Value> = Vec::new();
    let mut shapes: Vec<Value> = Vec::new();

    for prim in &spec.primitives {
        match prim {
            Primitive::Line {
                name,
                x,
                y,
                color,
                width,
                style,
            } => {
                let trace_type = if x.len() > 10_000 {
                    "scattergl"
                } else {
                    "scatter"
                };
                traces.push(json!({
                    "type": trace_type,
                    "mode": "lines",
                    "name": name,
                    "x": x,
                    "y": y,
                    "line": {
                        "color": color,
                        "width": width,
                        "dash": plotly_dash(*style),
                    }
                }));
            }
            Primitive::Area {
                name,
                x,
                y,
                color,
                opacity,
                ..
            } => {
                traces.push(json!({
                    "type": "scatter",
                    "mode": "lines",
                    "name": name,
                    "x": x,
                    "y": y,
                    "fill": "tozeroy",
                    "line": { "color": color, "width": 1.5 },
                    "opacity": opacity,
                }));
            }
            Primitive::Points {
                name,
                x,
                y,
                color,
                size,
                opacity,
                ..
            } => {
                let trace_type = if x.len() > 10_000 {
                    "scattergl"
                } else {
                    "scatter"
                };
                traces.push(json!({
                    "type": trace_type,
                    "mode": "markers",
                    "name": name,
                    "x": x,
                    "y": y,
                    "marker": {
                        "color": color,
                        "size": size,
                        "opacity": opacity,
                    }
                }));
            }
            Primitive::Bars {
                name,
                x0,
                x1,
                y0,
                y1,
                colors,
                opacity,
            } => {
                let x_mid: Vec<f64> = x0
                    .iter()
                    .zip(x1.iter())
                    .map(|(a, b)| (a + b) * 0.5)
                    .collect();
                let heights: Vec<f64> = y0.iter().zip(y1.iter()).map(|(a, b)| b - a).collect();
                traces.push(json!({
                    "type": "bar",
                    "name": name,
                    "x": x_mid,
                    "y": heights,
                    "base": y0,
                    "marker": {
                        "color": colors,
                        "opacity": opacity,
                    }
                }));
            }
            Primitive::Candles {
                name,
                x,
                open,
                high,
                low,
                close,
                up_color,
                down_color,
            } => {
                traces.push(json!({
                    "type": "candlestick",
                    "name": name,
                    "x": x,
                    "open": open,
                    "high": high,
                    "low": low,
                    "close": close,
                    "increasing": { "line": { "color": up_color } },
                    "decreasing": { "line": { "color": down_color } },
                }));
            }
            Primitive::Heatmap {
                row_labels,
                col_labels,
                values,
                ..
            } => {
                let nc = col_labels.len().max(1);
                let z: Vec<Vec<f64>> = values.chunks(nc).map(|row| row.to_vec()).collect();
                traces.push(json!({
                    "type": "heatmap",
                    "x": col_labels,
                    "y": row_labels,
                    "z": z,
                    "colorscale": "Viridis",
                }));
            }
            Primitive::Surface { name, x, y, z, .. } => {
                let nc = x.len().max(1);
                let z_grid: Vec<Vec<f64>> = z.chunks(nc).map(|row| row.to_vec()).collect();
                traces.push(json!({
                    "type": "surface",
                    "name": name,
                    "x": x,
                    "y": y,
                    "z": z_grid,
                }));
            }
            Primitive::BoxGlyph {
                name,
                min,
                q1,
                median,
                q3,
                max,
                color,
                ..
            } => {
                traces.push(json!({
                    "type": "box",
                    "name": name,
                    "q1": [q1],
                    "median": [median],
                    "q3": [q3],
                    "lowerfence": [min],
                    "upperfence": [max],
                    "marker": { "color": color },
                }));
            }
            Primitive::VBand {
                x0,
                x1,
                color,
                opacity,
                ..
            } => {
                shapes.push(json!({
                    "type": "rect",
                    "xref": "x",
                    "yref": "paper",
                    "x0": x0,
                    "x1": x1,
                    "y0": 0,
                    "y1": 1,
                    "fillcolor": color,
                    "opacity": opacity,
                    "line": { "width": 0 }
                }));
            }
            Primitive::Rule {
                orientation,
                value,
                color,
                style,
            } => {
                let shape = match orientation {
                    RuleOrientation::Horizontal => json!({
                        "type": "line",
                        "xref": "paper",
                        "yref": "y",
                        "x0": 0,
                        "x1": 1,
                        "y0": value,
                        "y1": value,
                        "line": { "color": color, "width": 1.2, "dash": plotly_dash(*style) }
                    }),
                    RuleOrientation::Vertical => json!({
                        "type": "line",
                        "xref": "x",
                        "yref": "paper",
                        "x0": value,
                        "x1": value,
                        "y0": 0,
                        "y1": 1,
                        "line": { "color": color, "width": 1.2, "dash": plotly_dash(*style) }
                    }),
                };
                shapes.push(shape);
            }
        }
    }

    let hovermode = spec
        .interaction
        .as_ref()
        .map(|i| if i.crosshair { "x unified" } else { "closest" })
        .unwrap_or("closest");

    let annotations: Vec<Value> = spec
        .annotations
        .iter()
        .map(|a| {
            json!({
                "text": a.text,
                "x": a.x,
                "y": a.y,
                "showarrow": true,
                "font": { "color": a.color.as_deref().unwrap_or(&spec.theme.annotation.text) }
            })
        })
        .collect();

    json!({
        "data": traces,
        "layout": {
            "width": spec.width,
            "height": spec.height,
            "title": spec.title.as_deref().unwrap_or(""),
            "paper_bgcolor": spec.theme.surface.background,
            "plot_bgcolor": spec.theme.surface.plot_background,
            "font": {
                "family": spec.theme.typography.font_family,
                "color": spec.theme.surface.foreground,
            },
            "xaxis": {
                "title": spec.x_axis.title,
                "showgrid": spec.x_axis.show_grid,
                "gridcolor": spec.theme.grid.major,
                "zerolinecolor": spec.theme.grid.zero_line,
            },
            "yaxis": {
                "title": spec.y_axis.title,
                "showgrid": spec.y_axis.show_grid,
                "gridcolor": spec.theme.grid.major,
                "zerolinecolor": spec.theme.grid.zero_line,
            },
            "showlegend": spec.legend.show,
            "hovermode": hovermode,
            "shapes": shapes,
            "annotations": annotations,
        },
        "config": {
            "responsive": true,
            "displaylogo": false,
        }
    })
}

/// Export a standalone HTML document embedding the Plotly JSON spec.
///
/// If `inline_plotly_js` is `Some(script)`, the bundle is embedded directly for offline use;
/// otherwise [`PLOTLY_CDN_URL`] is referenced.
pub fn render_plotly_html(spec: &RenderSpec, inline_plotly_js: Option<&str>) -> String {
    let payload = build_plotly_json(spec).to_string();
    let title = escape_xml(spec.title.as_deref().unwrap_or("QVizz Chart"));
    let script_tag = match inline_plotly_js {
        Some(bundle) => format!("<script>{bundle}</script>"),
        None => format!("<script src=\"{PLOTLY_CDN_URL}\"></script>"),
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>{title}</title>
  {script_tag}
</head>
<body style="margin:0;background:{bg};">
  <div id="qvizz-chart" style="width:100%;height:100%;"></div>
  <script>
    const fig = {payload};
    Plotly.newPlot('qvizz-chart', fig.data, fig.layout, fig.config);
  </script>
</body>
</html>
"#,
        bg = spec.theme.surface.background
    )
}

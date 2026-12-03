//! HTML5 Canvas 2D backend (batched command stream + optional WASM browser renderer).

use qvizz_core::backend::{Backend, BackendCapabilities, BackendKind};
use qvizz_core::chart::{ChartOutput, OutputFormat, Primitive, RenderSpec};
use qvizz_core::config::LayoutConfig;
use qvizz_core::error::VizError;
use qvizz_core::layout::PlotRect;
use serde_json::{json, Value};

/// Batched 2D Canvas renderer.
#[derive(Debug, Default)]
pub struct CanvasBackend;

impl Backend for CanvasBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Canvas
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            kind: BackendKind::Canvas,
            formats: vec![OutputFormat::CanvasCommands],
            interactive: true,
            streaming: true,
            supports_3d_surface: false,
            max_tested_points: 250_000,
            runtime_requirements: vec!["HTMLCanvasElement / CanvasRenderingContext2d".to_string()],
            unsupported_charts: Vec::new(),
        }
    }

    fn render(&self, spec: &RenderSpec) -> Result<ChartOutput, VizError> {
        self.validate_spec(spec)?;
        Ok(ChartOutput::CanvasCommands(build_canvas_commands(spec)))
    }
}

/// Build a batched 2D Canvas command buffer for browser execution or streaming updates.
pub fn build_canvas_commands(spec: &RenderSpec) -> Value {
    let layout_cfg = LayoutConfig {
        width: spec.width,
        height: spec.height,
        title: spec.title.clone(),
        subtitle: spec.subtitle.clone(),
        ..Default::default()
    };
    let plot = PlotRect::from_layout(&layout_cfg, &spec.theme);

    let mut commands = vec![
        json!({ "op": "clear", "width": spec.width, "height": spec.height, "fill": spec.theme.surface.background }),
        json!({ "op": "rect", "x": plot.x, "y": plot.y, "w": plot.width, "h": plot.height, "fill": spec.theme.surface.plot_background }),
    ];

    for prim in &spec.primitives {
        match prim {
            Primitive::Line {
                x, y, color, width, ..
            } => {
                let pts: Vec<[f64; 2]> = x
                    .iter()
                    .zip(y.iter())
                    .filter(|(a, b)| a.is_finite() && b.is_finite())
                    .map(|(&xv, &yv)| {
                        [
                            plot.map_x(xv, spec.x_axis.min, spec.x_axis.max),
                            plot.map_y(yv, spec.y_axis.min, spec.y_axis.max),
                        ]
                    })
                    .collect();
                commands.push(
                    json!({ "op": "polyline", "points": pts, "stroke": color, "width": width }),
                );
            }
            Primitive::Points {
                x,
                y,
                color,
                size,
                opacity,
                ..
            } => {
                let pts: Vec<[f64; 2]> = x
                    .iter()
                    .zip(y.iter())
                    .filter(|(a, b)| a.is_finite() && b.is_finite())
                    .map(|(&xv, &yv)| {
                        [
                            plot.map_x(xv, spec.x_axis.min, spec.x_axis.max),
                            plot.map_y(yv, spec.y_axis.min, spec.y_axis.max),
                        ]
                    })
                    .collect();
                commands.push(json!({ "op": "points", "points": pts, "fill": color, "size": size, "opacity": opacity }));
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
                let mut rects = Vec::with_capacity(x0.len());
                for i in 0..x0.len() {
                    let px0 = plot.map_x(x0[i], spec.x_axis.min, spec.x_axis.max);
                    let px1 = plot.map_x(x1[i], spec.x_axis.min, spec.x_axis.max);
                    let py0 = plot.map_y(y0[i], spec.y_axis.min, spec.y_axis.max);
                    let py1 = plot.map_y(y1[i], spec.y_axis.min, spec.y_axis.max);
                    rects.push(json!({
                        "x": px0.min(px1),
                        "y": py0.min(py1),
                        "w": (px1 - px0).abs().max(1.0),
                        "h": (py1 - py0).abs().max(1.0),
                        "fill": colors.get(i).map(String::as_str).unwrap_or("#0072B2"),
                    }));
                }
                commands.push(json!({ "op": "bars", "rects": rects, "opacity": opacity }));
            }
            _ => {}
        }
    }

    json!({
        "width": spec.width,
        "height": spec.height,
        "plot_rect": { "x": plot.x, "y": plot.y, "width": plot.width, "height": plot.height },
        "commands": commands
    })
}

/// Direct browser Canvas 2D draw call with device-pixel-ratio scaling.
#[cfg(all(feature = "canvas", target_arch = "wasm32"))]
pub fn draw_to_canvas_2d(
    canvas: &web_sys::HtmlCanvasElement,
    spec: &RenderSpec,
    dpr: f64,
) -> Result<(), VizError> {
    use wasm_bindgen::JsCast;

    let dpr = dpr.clamp(1.0, 4.0);
    canvas.set_width((spec.width as f64 * dpr).round() as u32);
    canvas.set_height((spec.height as f64 * dpr).round() as u32);

    let ctx = canvas
        .get_context("2d")
        .map_err(|e| qvizz_core::error::RenderError::BackendFailure(format!("{e:?}")))?
        .ok_or_else(|| {
            qvizz_core::error::RenderError::BackendFailure("2d context unavailable".to_string())
        })?
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .map_err(|e| qvizz_core::error::RenderError::BackendFailure(format!("{e:?}")))?;

    let _ = ctx.scale(dpr, dpr);
    ctx.set_fill_style_str(&spec.theme.surface.background);
    ctx.fill_rect(0.0, 0.0, spec.width as f64, spec.height as f64);
    Ok(())
}

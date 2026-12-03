//! GPU-accelerated WebGL2 backend for high-density scatter and line datasets.

use qvizz_core::backend::{Backend, BackendCapabilities, BackendKind};
use qvizz_core::chart::{ChartOutput, OutputFormat, Primitive, RenderSpec};
use qvizz_core::error::VizError;
use serde_json::{json, Value};

/// GPU-assisted WebGL2 renderer.
#[derive(Debug, Default)]
pub struct WebGlBackend;

impl Backend for WebGlBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::WebGl
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            kind: BackendKind::WebGl,
            formats: vec![OutputFormat::WebGlBuffer],
            interactive: true,
            streaming: true,
            supports_3d_surface: true,
            max_tested_points: 2_000_000,
            runtime_requirements: vec!["WebGL2RenderingContext (browser GPU)".to_string()],
            unsupported_charts: Vec::new(),
        }
    }

    fn render(&self, spec: &RenderSpec) -> Result<ChartOutput, VizError> {
        self.validate_spec(spec)?;
        Ok(ChartOutput::WebGlBuffer(build_webgl_buffers(spec)))
    }
}

/// Build normalized device-coordinate (`[-1, 1]`) vertex batches for WebGL2 rendering.
pub fn build_webgl_buffers(spec: &RenderSpec) -> Value {
    let x_span = (spec.x_axis.max - spec.x_axis.min).max(1e-12);
    let y_span = (spec.y_axis.max - spec.y_axis.min).max(1e-12);

    let mut batches = Vec::new();
    for prim in &spec.primitives {
        match prim {
            Primitive::Points {
                x, y, color, size, ..
            } => {
                let mut vertices = Vec::with_capacity(x.len() * 2);
                for (&xv, &yv) in x.iter().zip(y.iter()) {
                    if xv.is_finite() && yv.is_finite() {
                        let nx = ((xv - spec.x_axis.min) / x_span) * 2.0 - 1.0;
                        let ny = ((yv - spec.y_axis.min) / y_span) * 2.0 - 1.0;
                        vertices.push(nx as f32);
                        vertices.push(ny as f32);
                    }
                }
                batches.push(json!({
                    "mode": "POINTS",
                    "color": color,
                    "point_size": size,
                    "count": vertices.len() / 2,
                    "vertices": vertices,
                }));
            }
            Primitive::Line {
                x, y, color, width, ..
            } => {
                let mut vertices = Vec::with_capacity(x.len() * 2);
                for (&xv, &yv) in x.iter().zip(y.iter()) {
                    if xv.is_finite() && yv.is_finite() {
                        let nx = ((xv - spec.x_axis.min) / x_span) * 2.0 - 1.0;
                        let ny = ((yv - spec.y_axis.min) / y_span) * 2.0 - 1.0;
                        vertices.push(nx as f32);
                        vertices.push(ny as f32);
                    }
                }
                batches.push(json!({
                    "mode": "LINE_STRIP",
                    "color": color,
                    "line_width": width,
                    "count": vertices.len() / 2,
                    "vertices": vertices,
                }));
            }
            _ => {}
        }
    }

    json!({
        "width": spec.width,
        "height": spec.height,
        "clear_color": spec.theme.surface.background,
        "batches": batches,
    })
}

//! # QVizz Backends (`qvizz-backends`) — Multi-Target Rendering Engines
//!
//! `qvizz-backends` implements concrete [`qvizz_core::Backend`] renderers that
//! consume a backend-agnostic [`qvizz_core::RenderSpec`] and emit target-specific
//! output (SVG markup, Plotly JSON specs, HTML5 Canvas instructions, or WebGL scene
//! payloads).
//!
//! ## Modules & Feature Flags
//!
//! - [`svg`] *(feature = `"svg"`)*: Crisp, standalone vector SVG renderer for reports and SSR.
//! - [`plotly`] *(feature = `"plotly"`)*: Interactive Plotly.js JSON specification emitter.
//! - [`canvas`] *(feature = `"canvas"`)*: 2D HTML5 Canvas command-stream renderer.
//! - [`webgl`] *(feature = `"webgl"`)*: GPU-accelerated WebGL renderer for high-density data.
//! - [`common`]: Shared coordinate transforms, color serialization, and capability helpers.

pub mod common;

#[cfg(feature = "svg")]
pub mod svg;

#[cfg(feature = "plotly")]
pub mod plotly;

#[cfg(feature = "canvas")]
pub mod canvas;

#[cfg(feature = "webgl")]
pub mod webgl;

use std::sync::Arc;

use qvizz_core::error::RegistryError;
use qvizz_core::registry::BackendRegistry;

/// Register all enabled backends into a [`BackendRegistry`].
pub fn register_default_backends(registry: &mut BackendRegistry) -> Result<(), RegistryError> {
    #[cfg(feature = "svg")]
    registry.register(Arc::new(svg::SvgBackend))?;

    #[cfg(feature = "plotly")]
    registry.register(Arc::new(plotly::PlotlyBackend))?;

    #[cfg(feature = "canvas")]
    registry.register(Arc::new(canvas::CanvasBackend))?;

    #[cfg(feature = "webgl")]
    registry.register(Arc::new(webgl::WebGlBackend))?;

    Ok(())
}

/// Build a [`BackendRegistry`] pre-populated with all enabled backends.
pub fn default_registry() -> BackendRegistry {
    let mut reg = BackendRegistry::new();
    register_default_backends(&mut reg).expect("built-in backends must be unique");
    reg
}

//! Rendering backends (SVG, Plotly, Canvas, WebGL) for QVizz.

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

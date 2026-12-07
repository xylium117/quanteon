//! # QVizz (`qvizz`) — Quantitative Visualization Facade
//!
//! `qvizz` is the top-level, batteries-included entry point for the QVizz quantitative
//! visualization ecosystem. It combines [`qvizz_core`] abstractions, [`qvizz_charts`]
//! (33 built-in statistical, financial, portfolio, and time-series chart types),
//! [`qvizz_backends`] (SVG, Plotly, Canvas, and WebGL renderers), and optional
//! [`qvizz_adapters`] for Quanteon engine types into a single ergonomic [`Chart`] API.
//!
//! ## Architecture
//!
//! - [`core`] (`qvizz_core`): Canonical [`ChartConfig`], [`ChartData`], [`RenderSpec`],
//!   [`Theme`], [`Palette`], and [`VizError`] types.
//! - [`charts`] (`qvizz_charts`): Chart catalog and [`RenderSpec`] builders.
//! - [`backends`] (`qvizz_backends`): Pluggable rendering backends ([`BackendKind`]).
//! - [`adapters`] (`qvizz_adapters`, *feature = `"adapters"`*): Converters from
//!   `quantcore`, `qdata`, `qallocation`, and `qexec` outputs to [`ChartData`].
//!
//! ## Quick Start
//!
//! ```rust
//! use qvizz::{BackendKind, Chart, ChartConfig, ChartData, ChartType};
//!
//! let config = ChartConfig::new(ChartType::Histogram);
//! let data = ChartData::from_values(vec![1.0, 2.0, 2.5, 3.0, 4.0, 5.0]);
//! let chart = Chart::new(config).unwrap();
//! let output = chart.render(&data, BackendKind::Svg).unwrap();
//! assert!(output.as_text().unwrap().contains("<svg"));
//! ```

pub use qvizz_backends as backends;
pub use qvizz_charts as charts;
pub use qvizz_core as core;

#[cfg(feature = "adapters")]
pub use qvizz_adapters as adapters;

pub use qvizz_core::{
    AdapterError, AdapterRegistry, AxisConfig, AxisMeta, Backend, BackendCapabilities,
    BackendError, BackendKind, BackendRegistry, BackendSelection, Chart as ChartTrait, ChartConfig,
    ChartData, ChartMetadata, ChartOptions, ChartOutput, ChartRegistry, ChartType, ColorEncoding,
    ConfigError, DataMapping, DistributionData, EncodingConfig, ErrorPayload, FallbackPolicy,
    FinancialData, GreekType, InteractionConfig, LayoutConfig, LegendConfig, LegendPosition,
    LineStyle, Margin, MatrixData, MissingValuePolicy, OhlcvBar, OutputFormat, OverflowPolicy,
    Palette, PaletteError, PaletteKind, PaletteRef, Primitive, RegistryError, RenderError,
    RenderSpec, Result, SeriesData, StatusLevel, SymbolShape, TableData, Theme, ThemeError,
    ThemeKind, TimeSeriesData, ValidationError, VizError, CONFIG_VERSION,
};

/// High-level facade for validating configs, building [`RenderSpec`]s, and rendering
/// through any enabled backend.
pub struct Chart {
    config: ChartConfig,
    charts: ChartRegistry,
    backends: BackendRegistry,
}

impl Chart {
    /// Create a new [`Chart`] from a validated [`ChartConfig`].
    pub fn new(config: ChartConfig) -> Result<Self> {
        config.validate()?;
        Ok(Self {
            config,
            charts: qvizz_charts::default_registry(),
            backends: qvizz_backends::default_registry(),
        })
    }

    /// Access the underlying [`ChartConfig`].
    pub fn config(&self) -> &ChartConfig {
        &self.config
    }

    /// Resolve the effective [`Theme`] from `config.theme` (defaults to `Theme::light()`).
    pub fn resolve_theme(&self) -> Result<Theme> {
        match &self.config.theme {
            Some(name) => Ok(Theme::by_name(name)?),
            None => Ok(Theme::light()),
        }
    }

    /// Build a backend-agnostic [`RenderSpec`] for `data` and `theme`.
    pub fn build_spec(&self, data: &ChartData, theme: &Theme) -> Result<RenderSpec> {
        let chart_impl = self.charts.get(self.config.chart_type)?;
        chart_impl.validate(data, &self.config)?;
        chart_impl.build_spec(data, &self.config, theme)
    }

    /// Render `data` using the theme configured in `self.config` (or Light theme by default).
    pub fn render(&self, data: &ChartData, backend: BackendKind) -> Result<ChartOutput> {
        let theme = self.resolve_theme()?;
        self.render_with_theme(data, backend, &theme)
    }

    /// Render `data` with an explicit [`Theme`].
    pub fn render_with_theme(
        &self,
        data: &ChartData,
        backend: BackendKind,
        theme: &Theme,
    ) -> Result<ChartOutput> {
        let spec = self.build_spec(data, theme)?;
        let backend_impl = self
            .backends
            .get(backend)
            .map_err(|_| BackendError::Unavailable(backend.as_str().to_string()))?;
        backend_impl.render(&spec)
    }

    /// Render `data` with an explicit [`FallbackPolicy`], returning both output and selection metadata.
    pub fn render_with_fallback(
        &self,
        data: &ChartData,
        requested: BackendKind,
        theme: &Theme,
        policy: &FallbackPolicy,
    ) -> Result<(ChartOutput, BackendSelection)> {
        let spec = self.build_spec(data, theme)?;
        let (backend_impl, selection) =
            qvizz_backends::common::resolve_backend(&self.backends, requested, &spec, policy)?;
        let output = backend_impl.render(&spec)?;
        Ok((output, selection))
    }

    /// List all available backends compiled into this build.
    pub fn available_backends(&self) -> Vec<BackendKind> {
        self.backends.list()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_facade_svg_and_plotly_render() {
        let mut cfg = ChartConfig::new(ChartType::Histogram);
        cfg.layout.title = Some("Returns Distribution".to_string());
        let data = ChartData::from_values(vec![-0.02, -0.01, 0.0, 0.01, 0.015, 0.03]);

        let chart = Chart::new(cfg).unwrap();
        let svg_out = chart.render(&data, BackendKind::Svg).unwrap();
        let svg_text = svg_out.as_text().unwrap();
        assert!(svg_text.contains("<svg"));
        assert!(svg_text.contains("Returns Distribution"));

        #[cfg(feature = "plotly")]
        {
            let plotly_out = chart.render(&data, BackendKind::Plotly).unwrap();
            assert!(matches!(plotly_out, ChartOutput::PlotlyJson(_)));
        }
    }
}

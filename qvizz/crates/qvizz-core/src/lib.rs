//! QVizz Core (Quanteon Visualization Core)
//!
//! Foundational, backend-agnostic abstractions for the QVizz ecosystem:
//! - [`chart`]: `Chart` trait, `RenderSpec`, `Primitive`, `ChartOutput`, `OutputFormat`
//! - [`config`]: Declarative `ChartConfig` with strict JSON/TOML round-trip & versioning
//! - [`data`]: Canonical `ChartData` (tables, series, time-series, matrices, distributions, financial)
//! - [`encoding`]: Visual encoding channels, shapes, line styles, and overflow policies
//! - [`layout`]: Shared plot area calculation, nice tick generation, and numeric formatting
//! - [`theme`]: Explicit `Theme::light()` and `Theme::dark()` design tokens
//! - [`palette`]: Colorblind-safe categorical, sequential, diverging, and status palettes
//! - [`backend`]: `Backend` trait, `BackendKind`, `BackendCapabilities`, and `FallbackPolicy`
//! - [`registry`]: `ChartRegistry`, `BackendRegistry`, `AdapterRegistry`
//! - [`error`]: Unified `VizError` and structured `ErrorPayload`

pub mod backend;
pub mod chart;
pub mod config;
pub mod data;
pub mod encoding;
pub mod error;
pub mod layout;
pub mod palette;
pub mod registry;
pub mod theme;

pub use backend::{Backend, BackendCapabilities, BackendKind, BackendSelection, FallbackPolicy};
pub use chart::{
    AnnotationSpec, AxisSpec, Chart, ChartMetadata, ChartOutput, LegendItem, LegendSpec,
    OutputFormat, Primitive, RenderSpec, RuleOrientation,
};
pub use config::{
    AnnotationConfig, AxisConfig, ChartConfig, ChartOptions, ChartType, ColorEncoding, DataMapping,
    EncodingConfig, GreekType, InteractionConfig, LayoutConfig, LegendConfig, LegendPosition,
    Margin, OpacityEncoding, PaletteRef, ShapeEncoding, SizeEncoding, StrokeEncoding,
    CONFIG_VERSION,
};
pub use data::{
    AxisMeta, ChartData, Column, ColumnData, DistributionData, FinancialData, MatrixData,
    MissingValuePolicy, OhlcvBar, SeriesData, TableData, TimeSeriesData,
};
pub use encoding::{LineStyle, OverflowPolicy, ResolvedSeriesStyle, ScaleKind, SymbolShape};
pub use error::{
    AdapterError, BackendError, ConfigError, ErrorPayload, PaletteError, RegistryError,
    RenderError, Result, ThemeError, ValidationError, VizError,
};
pub use layout::{compute_bounds, format_number, generate_ticks, PlotRect, Tick};
pub use palette::{Palette, PaletteKind, Rgb, StatusLevel};
pub use registry::{AdapterRegistry, BackendRegistry, ChartRegistry, DataAdapter, IntoChartData};
pub use theme::{
    AnnotationStyle, AxisColors, GridColors, LegendStyle, SpacingTokens, SurfaceColors, Theme,
    ThemeKind, TypographyTokens,
};

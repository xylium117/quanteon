//! # QVizz Core (`qvizz-core`) — Visualization Primitives & Contracts
//!
//! `qvizz-core` defines the foundational, backend-agnostic abstractions shared across
//! the entire QVizz visualization ecosystem. It has zero rendering-backend dependencies
//! and provides strict schema-versioned configuration (`CONFIG_VERSION`).
//!
//! ## Modules
//!
//! - [`chart`]: [`Chart`] trait, [`RenderSpec`], [`Primitive`], [`ChartOutput`], and [`OutputFormat`].
//! - [`config`]: Declarative [`ChartConfig`] with strict JSON/TOML round-tripping and validation.
//! - [`data`]: Canonical [`ChartData`] variants (tables, series, time-series, matrices,
//!   distributions, and OHLCV financial bars).
//! - [`encoding`]: Visual encoding channels, [`ScaleKind`], [`SymbolShape`], [`LineStyle`],
//!   and [`OverflowPolicy`].
//! - [`layout`]: Plot area calculation ([`compute_bounds`]), nice tick generation
//!   ([`generate_ticks`]), and locale-independent numeric formatting ([`format_number`]).
//! - [`theme`]: Explicit [`Theme::light()`] and [`Theme::dark()`] design token systems.
//! - [`palette`]: Colorblind-safe categorical, sequential, diverging, and status [`Palette`]s.
//! - [`backend`]: [`Backend`] trait, [`BackendKind`], [`BackendCapabilities`], and [`FallbackPolicy`].
//! - [`registry`]: Extensible [`ChartRegistry`], [`BackendRegistry`], and [`AdapterRegistry`].
//! - [`error`]: Unified [`VizError`] enum and serializable [`ErrorPayload`].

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

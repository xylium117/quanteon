//! # QVizz Charts (`qvizz-charts`) — Chart Catalog & Specification Engine
//!
//! `qvizz-charts` implements the 33 built-in [`qvizz_core::Chart`] specifications,
//! validating canonical [`qvizz_core::ChartData`] inputs and compiling them into
//! theme-aware [`qvizz_core::RenderSpec`] primitives.
//!
//! ## Chart Categories
//!
//! - [`statistical`]: Histograms, KDE density plots, box/violin/ridge plots, Q-Q & P-P
//!   plots, ECDFs, and scatter-matrix grids.
//! - [`financial`]: Option payoff diagrams, Greeks surfaces, volatility smiles/surfaces,
//!   and yield/term-structure curves.
//! - [`portfolio`]: Correlation heatmaps, factor exposures, weights, and risk-contribution
//!   decompositions.
//! - [`timeseries`]: Line/area charts, OHLC candlesticks, drawdown curves, and rolling metrics.
//! - [`general`]: General-purpose scatter, bar, and tabular visualizations.
//! - [`common`]: Shared axis, legend, and geometry helpers.

pub mod common;
pub mod financial;
pub mod general;
pub mod portfolio;
pub mod statistical;
pub mod timeseries;

use std::sync::Arc;

use qvizz_core::config::ChartType;
use qvizz_core::error::RegistryError;
use qvizz_core::registry::ChartRegistry;

/// Populate a [`ChartRegistry`] with all 33 built-in QVizz chart types.
pub fn register_default_charts(registry: &mut ChartRegistry) -> Result<(), RegistryError> {
    // Statistical
    registry.register(Arc::new(statistical::HistogramChart))?;
    registry.register(Arc::new(statistical::DensityChart))?;
    registry.register(Arc::new(statistical::BoxPlotChart))?;
    registry.register(Arc::new(statistical::ViolinPlotChart))?;
    registry.register(Arc::new(statistical::RidgePlotChart))?;
    registry.register(Arc::new(statistical::QqPlotChart))?;
    registry.register(Arc::new(statistical::PpPlotChart))?;
    registry.register(Arc::new(statistical::EcdfChart))?;
    registry.register(Arc::new(statistical::ScatterMatrixChart))?;

    // Financial
    registry.register(Arc::new(financial::PayoffDiagramChart))?;
    registry.register(Arc::new(financial::GreeksSurfaceChart))?;
    registry.register(Arc::new(financial::VolatilitySmileChart))?;
    registry.register(Arc::new(financial::VolatilitySurfaceChart))?;
    registry.register(Arc::new(financial::TermStructureChart))?;

    // Portfolio
    registry.register(Arc::new(portfolio::CorrelationHeatmapChart))?;
    registry.register(Arc::new(portfolio::PortfolioBarChart {
        kind: ChartType::FactorExposure,
    }))?;
    registry.register(Arc::new(portfolio::PortfolioBarChart {
        kind: ChartType::RiskDecomposition,
    }))?;
    registry.register(Arc::new(portfolio::AttributionWaterfallChart))?;
    registry.register(Arc::new(portfolio::PortfolioBarChart {
        kind: ChartType::Allocation,
    }))?;
    registry.register(Arc::new(portfolio::EfficientFrontierChart))?;

    // Time-series
    registry.register(Arc::new(timeseries::TimeSeriesLineChart {
        kind: ChartType::EquityCurve,
    }))?;
    registry.register(Arc::new(timeseries::DrawdownUnderwaterChart))?;
    registry.register(Arc::new(timeseries::TimeSeriesLineChart {
        kind: ChartType::RollingMetrics,
    }))?;
    registry.register(Arc::new(timeseries::RegimeShadingChart))?;
    registry.register(Arc::new(timeseries::TimeSeriesLineChart {
        kind: ChartType::MultiSeriesComparison,
    }))?;
    registry.register(Arc::new(timeseries::OhlcvChart))?;

    // General-purpose
    registry.register(Arc::new(general::XyChart {
        kind: ChartType::Line,
    }))?;
    registry.register(Arc::new(general::XyChart {
        kind: ChartType::Area,
    }))?;
    registry.register(Arc::new(general::XyChart {
        kind: ChartType::Scatter,
    }))?;
    registry.register(Arc::new(general::BarChart {
        kind: ChartType::Bar,
    }))?;
    registry.register(Arc::new(general::BarChart {
        kind: ChartType::GroupedBar,
    }))?;
    registry.register(Arc::new(general::BarChart {
        kind: ChartType::StackedBar,
    }))?;
    registry.register(Arc::new(general::HeatmapChart))?;

    Ok(())
}

/// Build a [`ChartRegistry`] pre-populated with all built-in chart types.
pub fn default_registry() -> ChartRegistry {
    let mut reg = ChartRegistry::new();
    register_default_charts(&mut reg).expect("built-in chart types must be unique");
    reg
}

#[cfg(test)]
mod tests {
    use super::*;
    use qvizz_core::config::ChartConfig;
    use qvizz_core::data::{ChartData, OhlcvBar, TimeSeriesData};
    use qvizz_core::theme::Theme;

    #[test]
    fn test_all_33_charts_registered() {
        let reg = default_registry();
        assert_eq!(reg.list().len(), 33);
    }

    #[test]
    fn test_statistical_and_general_specs() {
        let reg = default_registry();
        let theme = Theme::light();
        let samples = ChartData::from_values(vec![1.0, 2.0, 2.5, 3.0, 4.0, 5.0, 10.0]);

        for ct in [
            ChartType::Histogram,
            ChartType::Density,
            ChartType::BoxPlot,
            ChartType::ViolinPlot,
            ChartType::RidgePlot,
            ChartType::QqPlot,
            ChartType::PpPlot,
            ChartType::Ecdf,
        ] {
            let chart = reg.get(ct).unwrap();
            let cfg = ChartConfig::new(ct);
            chart.validate(&samples, &cfg).unwrap();
            let spec = chart.build_spec(&samples, &cfg, &theme).unwrap();
            assert!(!spec.primitives.is_empty());
        }

        let ts = ChartData::TimeSeries(TimeSeriesData {
            ohlcv: vec![
                OhlcvBar {
                    timestamp_ms: 1000,
                    open: 100.0,
                    high: 105.0,
                    low: 99.0,
                    close: 103.0,
                    volume: 500.0,
                },
                OhlcvBar {
                    timestamp_ms: 2000,
                    open: 103.0,
                    high: 106.0,
                    low: 101.0,
                    close: 102.0,
                    volume: 450.0,
                },
            ],
            ..Default::default()
        });
        let ohlcv = reg.get(ChartType::Ohlcv).unwrap();
        let spec = ohlcv
            .build_spec(&ts, &ChartConfig::new(ChartType::Ohlcv), &theme)
            .unwrap();
        assert_eq!(spec.primitives.len(), 1);
    }
}

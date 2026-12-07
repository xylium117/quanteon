//! # QVizz Adapters (`qvizz-adapters`) — Quanteon Engine Converters
//!
//! `qvizz-adapters` bridges Quanteon's quantitative computation crates (`quantcore`,
//! `qdata`, `qallocation`, and `qexec`) with QVizz by transforming domain-specific
//! simulation, market, portfolio, and backtest outputs into canonical
//! [`qvizz_core::ChartData`].
//!
//! ## Modules
//!
//! - [`distributions`]: Empirical samples, PDFs/CDFs, and quantile-comparison adapters.
//! - [`simulation`]: Monte Carlo path ensembles and fan-chart adapters.
//! - [`market`]: OHLCV bar, tick, and return-series adapters from `qdata`.
//! - [`portfolio`]: Asset weights, risk-decomposition, and correlation-matrix adapters.
//! - [`backtest`]: Equity curve, drawdown, and trade-attribution adapters from `qexec`.
//! - [`financial`]: Option payoff, Greeks, and volatility-surface adapters.
//! - [`common`]: Shared adapter traits, validation, and metadata helpers.

pub mod backtest;
pub mod common;
pub mod distributions;
pub mod financial;
pub mod market;
pub mod portfolio;
pub mod simulation;

use std::sync::Arc;

use qvizz_core::error::RegistryError;
use qvizz_core::registry::AdapterRegistry;

/// Register all built-in Quanteon adapters into an [`AdapterRegistry`].
pub fn register_default_adapters(registry: &mut AdapterRegistry) -> Result<(), RegistryError> {
    registry.register(Arc::new(distributions::DistributionAdapter))?;
    registry.register(Arc::new(simulation::SimulationAdapter))?;
    registry.register(Arc::new(market::MarketAdapter))?;
    registry.register(Arc::new(portfolio::PortfolioAdapter))?;
    registry.register(Arc::new(backtest::BacktestAdapter))?;
    registry.register(Arc::new(financial::FinancialAdapter))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use qvizz_core::data::{ChartData, OhlcvBar};

    #[test]
    fn test_adapter_registry_and_conversions() {
        let mut reg = AdapterRegistry::new();
        register_default_adapters(&mut reg).unwrap();
        assert_eq!(reg.list().len(), 6);
        assert!(register_default_adapters(&mut reg).is_err());

        let dist = distributions::from_samples("returns", &[0.01, -0.02, 0.03]).unwrap();
        assert_eq!(dist.observation_count(), 3);

        let bars = [OhlcvBar {
            timestamp_ms: 1_700_000_000_000,
            open: 100.0,
            high: 105.0,
            low: 99.0,
            close: 104.0,
            volume: 1000.0,
        }];
        let mkt = market::from_ohlcv_bars(&bars, Some("AAPL"), Some("1d"), None).unwrap();
        assert_eq!(mkt.observation_count(), 1);

        let mat = portfolio::from_matrix(
            &["A".to_string(), "B".to_string()],
            &[1.0, 0.5, 0.5, 1.0],
            "Correlation",
        )
        .unwrap();
        assert!(matches!(mat, ChartData::Matrix(_)));

        let eq = backtest::from_equity_curve(&[1, 2, 3], &[100.0, 102.0, 105.0], None).unwrap();
        assert_eq!(eq.observation_count(), 3);

        let fin = financial::from_payoff_legs(
            Some("SPY"),
            &[90.0, 100.0, 110.0],
            &[("Long Call", &[0.0, 0.0, 10.0])],
        )
        .unwrap();
        assert_eq!(fin.observation_count(), 3);
    }

    #[test]
    fn test_adapter_error_cases() {
        assert!(distributions::from_samples("empty", &[]).is_err());
        assert!(distributions::from_samples("all_nan", &[f64::NAN, f64::INFINITY]).is_err());
        assert!(backtest::from_equity_curve(&[1, 2], &[100.0], None).is_err());
        assert!(portfolio::from_matrix(&["A".to_string(), "B".to_string()], &[1.0], "c").is_err());
    }
}

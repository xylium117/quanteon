//! Backtesting adapters (consuming `qexec` equity curves, drawdowns, and trade histories).

use std::collections::HashMap;

use qvizz_core::data::{ChartData, SeriesData, TimeSeriesData};
use qvizz_core::error::AdapterError;
use qvizz_core::registry::DataAdapter;

use crate::common::{ensure_non_empty, ensure_same_len};

/// Adapter for backtest equity curves, drawdowns, and benchmark comparisons.
pub struct BacktestAdapter;

impl DataAdapter for BacktestAdapter {
    fn id(&self) -> &'static str {
        "qexec.backtest"
    }

    fn description(&self) -> &'static str {
        "Transforms backtest equity curves, drawdowns, and benchmark series into ChartData"
    }
}

/// Convert equity curve `(timestamps_ms, equity)` and optional benchmark into `ChartData::TimeSeries`.
pub fn from_equity_curve(
    timestamps_ms: &[i64],
    equity: &[f64],
    benchmark: Option<(&str, &[f64])>,
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(timestamps_ms, "timestamps_ms")?;
    ensure_same_len(timestamps_ms, equity, "timestamps_ms", "equity")?;

    let x: Vec<f64> = timestamps_ms.iter().map(|&t| t as f64).collect();
    let mut series = vec![SeriesData {
        name: "Strategy".to_string(),
        x: x.clone(),
        y: equity.to_vec(),
        group: None,
        lower: None,
        upper: None,
    }];

    if let Some((bench_name, bench_vals)) = benchmark {
        ensure_same_len(timestamps_ms, bench_vals, "timestamps_ms", bench_name)?;
        series.push(SeriesData {
            name: bench_name.to_string(),
            x,
            y: bench_vals.to_vec(),
            group: None,
            lower: None,
            upper: None,
        });
    }

    Ok(ChartData::TimeSeries(TimeSeriesData {
        timezone: Some("UTC".to_string()),
        frequency: None,
        series,
        ohlcv: Vec::new(),
        regimes: Vec::new(),
        metadata: HashMap::new(),
    }))
}

/// Convert precomputed underwater drawdown series `(timestamps_ms, drawdown_pct)` into `ChartData::TimeSeries`.
pub fn from_drawdown_series(
    timestamps_ms: &[i64],
    drawdown: &[f64],
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(timestamps_ms, "timestamps_ms")?;
    ensure_same_len(timestamps_ms, drawdown, "timestamps_ms", "drawdown")?;

    Ok(ChartData::TimeSeries(TimeSeriesData {
        timezone: Some("UTC".to_string()),
        frequency: None,
        series: vec![SeriesData {
            name: "Drawdown".to_string(),
            x: timestamps_ms.iter().map(|&t| t as f64).collect(),
            y: drawdown.to_vec(),
            group: None,
            lower: None,
            upper: None,
        }],
        ohlcv: Vec::new(),
        regimes: Vec::new(),
        metadata: HashMap::new(),
    }))
}

/// Direct integration with `qexec::types::EquityPoint`.
#[cfg(feature = "qexec")]
pub fn from_qexec_equity_curve(
    points: &[qexec::types::EquityPoint],
) -> Result<ChartData, AdapterError> {
    let ts: Vec<i64> = points
        .iter()
        .map(|p| p.timestamp.timestamp_millis())
        .collect();
    let eq: Vec<f64> = points.iter().map(|p| p.equity).collect();
    from_equity_curve(&ts, &eq, None)
}

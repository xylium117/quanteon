//! Market data adapters (consuming `qdata` OHLCV bars and multi-asset time series).

use std::collections::HashMap;

use qvizz_core::data::{ChartData, OhlcvBar, SeriesData, TimeSeriesData};
use qvizz_core::error::AdapterError;
use qvizz_core::registry::DataAdapter;

use crate::common::{ensure_non_empty, ensure_same_len};

/// Adapter for market OHLCV and multi-asset time series.
pub struct MarketAdapter;

impl DataAdapter for MarketAdapter {
    fn id(&self) -> &'static str {
        "qdata.market"
    }

    fn description(&self) -> &'static str {
        "Transforms qdata OHLCV bars and multi-asset time series into ChartData"
    }
}

/// Convert raw OHLCV bars into `ChartData::TimeSeries`.
pub fn from_ohlcv_bars(
    bars: &[OhlcvBar],
    symbol: Option<&str>,
    frequency: Option<&str>,
    timezone: Option<&str>,
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(bars, "bars")?;
    let mut metadata = HashMap::new();
    if let Some(sym) = symbol {
        metadata.insert("symbol".to_string(), sym.to_string());
    }
    Ok(ChartData::TimeSeries(TimeSeriesData {
        timezone: timezone
            .map(str::to_string)
            .or_else(|| Some("UTC".to_string())),
        frequency: frequency.map(str::to_string),
        series: Vec::new(),
        ohlcv: bars.to_vec(),
        regimes: Vec::new(),
        metadata,
    }))
}

/// Convert multi-asset timestamped series `(name, timestamps_ms, values)` into `ChartData::TimeSeries`.
pub fn from_multi_asset_series(
    assets: &[(&str, &[i64], &[f64])],
    frequency: Option<&str>,
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(assets, "assets")?;
    let mut series = Vec::with_capacity(assets.len());
    for (name, ts, vals) in assets {
        ensure_non_empty(ts, name)?;
        ensure_same_len(ts, vals, "timestamps_ms", name)?;
        series.push(SeriesData {
            name: (*name).to_string(),
            x: ts.iter().map(|&t| t as f64).collect(),
            y: vals.to_vec(),
            group: None,
            lower: None,
            upper: None,
        });
    }
    Ok(ChartData::TimeSeries(TimeSeriesData {
        timezone: Some("UTC".to_string()),
        frequency: frequency.map(str::to_string),
        series,
        ohlcv: Vec::new(),
        regimes: Vec::new(),
        metadata: HashMap::new(),
    }))
}

/// Direct integration with `qdata::types::Bar`.
#[cfg(feature = "qdata")]
pub fn from_qdata_bars(bars: &[qdata::types::Bar]) -> Result<ChartData, AdapterError> {
    ensure_non_empty(bars, "qdata::Bar")?;
    let first = &bars[0];
    let mut metadata = HashMap::new();
    metadata.insert("symbol".to_string(), first.symbol.clone());
    metadata.insert("exchange".to_string(), first.exchange.clone());

    let ohlcv = bars
        .iter()
        .map(|b| OhlcvBar {
            timestamp_ms: b.timestamp.timestamp_millis(),
            open: b.open.to_f64(),
            high: b.high.to_f64(),
            low: b.low.to_f64(),
            close: b.close.to_f64(),
            volume: b.volume.to_f64(),
        })
        .collect();

    Ok(ChartData::TimeSeries(TimeSeriesData {
        timezone: Some("UTC".to_string()),
        frequency: Some(first.timeframe.name().to_string()),
        series: Vec::new(),
        ohlcv,
        regimes: Vec::new(),
        metadata,
    }))
}

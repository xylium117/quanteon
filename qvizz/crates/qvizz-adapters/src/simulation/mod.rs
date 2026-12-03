//! Simulation adapters (Monte Carlo paths, confidence bands, scenario sweeps).

use qvizz_core::data::{ChartData, SeriesData};
use qvizz_core::error::AdapterError;
use qvizz_core::registry::DataAdapter;

use crate::common::{ensure_non_empty, ensure_same_len};

/// Adapter for Monte Carlo and scenario simulation outputs.
pub struct SimulationAdapter;

impl DataAdapter for SimulationAdapter {
    fn id(&self) -> &'static str {
        "quantcore.simulation"
    }

    fn description(&self) -> &'static str {
        "Transforms Monte Carlo paths, mean trajectories, and confidence intervals into ChartData"
    }
}

/// Convert Monte Carlo paths (`paths[path_idx][step_idx]`) into `ChartData::Series`.
pub fn from_monte_carlo_paths(
    time_grid: &[f64],
    paths: &[Vec<f64>],
    max_paths: usize,
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(time_grid, "time_grid")?;
    ensure_non_empty(paths, "paths")?;

    let mut series = Vec::with_capacity(paths.len().min(max_paths));
    for (idx, path) in paths.iter().take(max_paths).enumerate() {
        ensure_same_len(time_grid, path, "time_grid", "path")?;
        series.push(SeriesData {
            name: format!("Path {}", idx + 1),
            x: time_grid.to_vec(),
            y: path.clone(),
            group: Some("monte_carlo".to_string()),
            lower: None,
            upper: None,
        });
    }
    Ok(ChartData::Series(series))
}

/// Convert a mean trajectory with lower/upper confidence bounds into `ChartData::Series`.
pub fn from_confidence_band(
    name: impl Into<String>,
    x: &[f64],
    mean: &[f64],
    lower: &[f64],
    upper: &[f64],
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(x, "x")?;
    ensure_same_len(x, mean, "x", "mean")?;
    ensure_same_len(x, lower, "x", "lower")?;
    ensure_same_len(x, upper, "x", "upper")?;
    Ok(ChartData::Series(vec![SeriesData {
        name: name.into(),
        x: x.to_vec(),
        y: mean.to_vec(),
        group: None,
        lower: Some(lower.to_vec()),
        upper: Some(upper.to_vec()),
    }]))
}

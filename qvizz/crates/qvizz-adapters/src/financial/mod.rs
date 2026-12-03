//! Financial derivatives adapters (option payoffs, Greeks surfaces, vol smiles/surfaces, term structures).

use std::collections::HashMap;

use qvizz_core::data::{AxisMeta, ChartData, FinancialData, MatrixData, SeriesData};
use qvizz_core::error::AdapterError;
use qvizz_core::registry::DataAdapter;

use crate::common::{ensure_non_empty, ensure_same_len};

/// Adapter for options, Greeks, volatility surfaces, and term structures.
pub struct FinancialAdapter;

impl DataAdapter for FinancialAdapter {
    fn id(&self) -> &'static str {
        "quantcore.financial"
    }

    fn description(&self) -> &'static str {
        "Transforms option payoffs, Greeks matrices, volatility surfaces, and term structures into ChartData"
    }
}

/// Convert option payoff legs into `ChartData::Financial`.
pub fn from_payoff_legs(
    underlying: Option<&str>,
    spot_grid: &[f64],
    legs: &[(&str, &[f64])],
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(spot_grid, "spot_grid")?;
    ensure_non_empty(legs, "legs")?;

    let mut payoffs = Vec::with_capacity(legs.len());
    for (name, vals) in legs {
        ensure_same_len(spot_grid, vals, "spot_grid", name)?;
        payoffs.push(SeriesData {
            name: (*name).to_string(),
            x: spot_grid.to_vec(),
            y: vals.to_vec(),
            group: None,
            lower: None,
            upper: None,
        });
    }

    Ok(ChartData::Financial(FinancialData {
        spot_grid: spot_grid.to_vec(),
        strikes: Vec::new(),
        expiries: Vec::new(),
        payoffs,
        implied_vol: None,
        greeks: HashMap::new(),
        underlying: underlying.map(str::to_string),
    }))
}

/// Convert an implied volatility surface (`expiries.len() * strikes.len()` row-major) into `ChartData::Financial`.
pub fn from_volatility_surface(
    underlying: Option<&str>,
    strikes: &[f64],
    expiries: &[f64],
    vols_row_major: &[f64],
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(strikes, "strikes")?;
    ensure_non_empty(expiries, "expiries")?;
    let expected = strikes.len() * expiries.len();
    if vols_row_major.len() != expected {
        return Err(AdapterError::InvalidSource(format!(
            "Volatility surface has {} values, expected {} ({}x{})",
            vols_row_major.len(),
            expected,
            expiries.len(),
            strikes.len()
        )));
    }

    let matrix = MatrixData {
        row_labels: expiries.iter().map(|t| format!("{t:.2}y")).collect(),
        col_labels: strikes.iter().map(|k| format!("{k:.2}")).collect(),
        values: vols_row_major.to_vec(),
        x_coords: Some(strikes.to_vec()),
        y_coords: Some(expiries.to_vec()),
        value_meta: AxisMeta {
            label: Some("Implied Volatility".to_string()),
            unit: Some("%".to_string()),
            categories: Vec::new(),
        },
    };

    Ok(ChartData::Financial(FinancialData {
        spot_grid: Vec::new(),
        strikes: strikes.to_vec(),
        expiries: expiries.to_vec(),
        payoffs: Vec::new(),
        implied_vol: Some(matrix),
        greeks: HashMap::new(),
        underlying: underlying.map(str::to_string),
    }))
}

/// Convert named Greek matrices (`"delta"`, `"gamma"`, `"vega"`, `"theta"`, `"rho"`) into `ChartData::Financial`.
pub fn from_greeks_surface(
    underlying: Option<&str>,
    strikes: &[f64],
    expiries: &[f64],
    greek_name: &str,
    values_row_major: &[f64],
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(strikes, "strikes")?;
    ensure_non_empty(expiries, "expiries")?;
    let expected = strikes.len() * expiries.len();
    if values_row_major.len() != expected {
        return Err(AdapterError::InvalidSource(format!(
            "Greek '{}' surface has {} values, expected {}",
            greek_name,
            values_row_major.len(),
            expected
        )));
    }

    let mut greeks = HashMap::new();
    greeks.insert(
        greek_name.to_ascii_lowercase(),
        MatrixData {
            row_labels: expiries.iter().map(|t| format!("{t:.2}y")).collect(),
            col_labels: strikes.iter().map(|k| format!("{k:.2}")).collect(),
            values: values_row_major.to_vec(),
            x_coords: Some(strikes.to_vec()),
            y_coords: Some(expiries.to_vec()),
            value_meta: AxisMeta {
                label: Some(greek_name.to_string()),
                unit: None,
                categories: Vec::new(),
            },
        },
    );

    Ok(ChartData::Financial(FinancialData {
        spot_grid: Vec::new(),
        strikes: strikes.to_vec(),
        expiries: expiries.to_vec(),
        payoffs: Vec::new(),
        implied_vol: None,
        greeks,
        underlying: underlying.map(str::to_string),
    }))
}

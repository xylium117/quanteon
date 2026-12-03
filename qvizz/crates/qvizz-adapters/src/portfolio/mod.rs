//! Portfolio optimization & risk adapters (consuming `qallocation` outputs).

#[cfg(feature = "qallocation")]
use std::collections::HashMap;

use qvizz_core::data::{
    AxisMeta, ChartData, Column, ColumnData, MatrixData, SeriesData, TableData,
};
use qvizz_core::error::AdapterError;
use qvizz_core::registry::DataAdapter;

use crate::common::{ensure_non_empty, ensure_same_len};

/// Adapter for portfolio allocations, matrices, risk decomposition, and efficient frontiers.
pub struct PortfolioAdapter;

impl DataAdapter for PortfolioAdapter {
    fn id(&self) -> &'static str {
        "qallocation.portfolio"
    }

    fn description(&self) -> &'static str {
        "Transforms portfolio weights, correlation/covariance matrices, factor exposures, risk decomposition, and efficient frontiers into ChartData"
    }
}

/// Convert asset names and weights (or exposures / risk contributions) into `ChartData::Table`.
pub fn from_asset_values(
    assets: &[String],
    values: &[f64],
    value_col: &str,
    unit: Option<&str>,
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(assets, "assets")?;
    ensure_same_len(assets, values, "assets", value_col)?;

    let mut table = TableData::new();
    table
        .add_column(Column {
            name: "asset".to_string(),
            data: ColumnData::Category(assets.to_vec()),
            meta: AxisMeta {
                label: Some("Asset".to_string()),
                unit: None,
                categories: assets.to_vec(),
            },
        })
        .map_err(|e| AdapterError::ConversionFailed(e.to_string()))?;

    table
        .add_column(Column {
            name: value_col.to_string(),
            data: ColumnData::Float(values.to_vec()),
            meta: AxisMeta {
                label: Some(value_col.to_string()),
                unit: unit.map(str::to_string),
                categories: Vec::new(),
            },
        })
        .map_err(|e| AdapterError::ConversionFailed(e.to_string()))?;

    Ok(ChartData::Table(table))
}

/// Convert a square correlation or covariance matrix into `ChartData::Matrix`.
pub fn from_matrix(
    labels: &[String],
    values_row_major: &[f64],
    value_label: &str,
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(labels, "labels")?;
    let expected = labels.len() * labels.len();
    if values_row_major.len() != expected {
        return Err(AdapterError::InvalidSource(format!(
            "Matrix length {} does not match {}x{} ({})",
            values_row_major.len(),
            labels.len(),
            labels.len(),
            expected
        )));
    }
    Ok(ChartData::Matrix(MatrixData {
        row_labels: labels.to_vec(),
        col_labels: labels.to_vec(),
        values: values_row_major.to_vec(),
        x_coords: None,
        y_coords: None,
        value_meta: AxisMeta {
            label: Some(value_label.to_string()),
            unit: None,
            categories: Vec::new(),
        },
    }))
}

/// Convert an efficient frontier `(volatilities, expected_returns)` into `ChartData::Series`.
pub fn from_efficient_frontier(
    volatilities: &[f64],
    expected_returns: &[f64],
) -> Result<ChartData, AdapterError> {
    ensure_non_empty(volatilities, "volatilities")?;
    ensure_same_len(
        volatilities,
        expected_returns,
        "volatilities",
        "expected_returns",
    )?;
    Ok(ChartData::Series(vec![SeriesData {
        name: "Efficient Frontier".to_string(),
        x: volatilities.to_vec(),
        y: expected_returns.to_vec(),
        group: None,
        lower: None,
        upper: None,
    }]))
}

/// Direct integration with `qallocation::RiskDecomposition`.
#[cfg(feature = "qallocation")]
pub fn from_risk_decomposition(
    assets: &[String],
    decomp: &qallocation::RiskDecomposition,
) -> Result<ChartData, AdapterError> {
    let pct: Vec<f64> = decomp.risk_contribution_pct.iter().copied().collect();
    from_asset_values(assets, &pct, "risk_contribution", Some("%"))
}

/// Direct integration with `qallocation::OptimizationSolution`.
#[cfg(feature = "qallocation")]
pub fn from_optimization_solution(
    assets: &[String],
    solution: &qallocation::OptimizationSolution,
) -> Result<ChartData, AdapterError> {
    let weights: Vec<f64> = solution.weights.iter().copied().collect();
    let mut table_data = from_asset_values(assets, &weights, "weight", Some("%"))?;
    if let ChartData::Table(ref mut t) = table_data {
        let mut meta = HashMap::new();
        meta.insert("status".to_string(), format!("{:?}", solution.status));
        t.metadata = meta;
    }
    Ok(table_data)
}

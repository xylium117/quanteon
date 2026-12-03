//! Canonical chart data model for QVizz.
//!
//! Supports tabular datasets, numeric arrays, matrix data, multi-series data,
//! distribution data, financial/option data, and OHLCV time-series data.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::ValidationError;

/// Metadata describing an axis or data dimension.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AxisMeta {
    /// Display label.
    pub label: Option<String>,
    /// Physical or financial unit (e.g., `"USD"`, `"%"`, `"bps"`, `"days"`).
    pub unit: Option<String>,
    /// Optional explicit category ordering for categorical axes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
}

/// Policy for handling missing (`NaN`, `None`, infinite) values.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MissingValuePolicy {
    /// Drop missing observations before plotting.
    #[default]
    Drop,
    /// Keep gaps (e.g., break line segments at missing values).
    Gap,
    /// Fail validation if any missing value is encountered.
    Error,
}

/// Typed column data for tabular datasets.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", content = "values", rename_all = "snake_case")]
pub enum ColumnData {
    /// Floating-point numeric values (`f64::NAN` represents missing).
    Float(Vec<f64>),
    /// Integer values.
    Int(Vec<i64>),
    /// Categorical / string values.
    Category(Vec<String>),
    /// Optional string values (explicit nulls).
    OptionalCategory(Vec<Option<String>>),
    /// Unix epoch timestamps in milliseconds (UTC).
    TimestampMs(Vec<i64>),
    /// Boolean flags.
    Bool(Vec<bool>),
}

impl ColumnData {
    /// Number of elements in the column.
    pub fn len(&self) -> usize {
        match self {
            ColumnData::Float(v) => v.len(),
            ColumnData::Int(v) => v.len(),
            ColumnData::Category(v) => v.len(),
            ColumnData::OptionalCategory(v) => v.len(),
            ColumnData::TimestampMs(v) => v.len(),
            ColumnData::Bool(v) => v.len(),
        }
    }

    /// Returns true if the column has no elements.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Extract values as `f64` where numeric or timestamp.
    pub fn as_f64(&self) -> Option<Vec<f64>> {
        match self {
            ColumnData::Float(v) => Some(v.clone()),
            ColumnData::Int(v) => Some(v.iter().map(|&x| x as f64).collect()),
            ColumnData::TimestampMs(v) => Some(v.iter().map(|&x| x as f64).collect()),
            ColumnData::Bool(v) => Some(v.iter().map(|&b| if b { 1.0 } else { 0.0 }).collect()),
            ColumnData::Category(_) | ColumnData::OptionalCategory(_) => None,
        }
    }
}

/// A named column in a tabular dataset.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Column {
    /// Column name.
    pub name: String,
    /// Column values.
    pub data: ColumnData,
    /// Optional unit / axis metadata.
    #[serde(default)]
    pub meta: AxisMeta,
}

/// Tabular dataset composed of equal-length columns.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TableData {
    /// Named columns.
    pub columns: Vec<Column>,
    /// Dataset-level metadata.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub metadata: HashMap<String, String>,
}

impl TableData {
    /// Create a new empty table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a column to the table, checking row count consistency.
    pub fn add_column(&mut self, column: Column) -> Result<(), ValidationError> {
        if let Some(first) = self.columns.first() {
            if first.data.len() != column.data.len() {
                return Err(ValidationError::DimensionMismatch(format!(
                    "Column '{}' has length {}, expected {}",
                    column.name,
                    column.data.len(),
                    first.data.len()
                )));
            }
        }
        self.columns.push(column);
        Ok(())
    }

    /// Look up a column by name.
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }

    /// Number of rows in the table.
    pub fn row_count(&self) -> usize {
        self.columns.first().map(|c| c.data.len()).unwrap_or(0)
    }
}

/// A single named XY series.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SeriesData {
    /// Series identifier / legend label.
    pub name: String,
    /// X values (numeric or epoch ms).
    pub x: Vec<f64>,
    /// Y values.
    pub y: Vec<f64>,
    /// Optional category or group tag.
    pub group: Option<String>,
    /// Optional lower confidence bound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lower: Option<Vec<f64>>,
    /// Optional upper confidence bound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upper: Option<Vec<f64>>,
}

/// Single OHLCV candlestick bar.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct OhlcvBar {
    /// Timestamp in Unix epoch milliseconds (UTC).
    pub timestamp_ms: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

/// Time-series dataset with timestamps, optional OHLCV bars, and multi-series values.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TimeSeriesData {
    /// Timezone label (e.g., `"UTC"`, `"America/New_York"`).
    pub timezone: Option<String>,
    /// Sampling frequency label (e.g., `"1d"`, `"1h"`, `"1m"`).
    pub frequency: Option<String>,
    /// Named series.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub series: Vec<SeriesData>,
    /// Optional OHLCV bars.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ohlcv: Vec<OhlcvBar>,
    /// Optional regime intervals `(start_ms, end_ms, label)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regimes: Vec<(i64, i64, String)>,
    /// Metadata.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub metadata: HashMap<String, String>,
}

/// 2D matrix dataset (e.g., correlation matrix, heatmap, surface).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatrixData {
    /// Row labels.
    pub row_labels: Vec<String>,
    /// Column labels.
    pub col_labels: Vec<String>,
    /// Row-major values (`rows * cols`).
    pub values: Vec<f64>,
    /// Optional numeric X coordinates (for surfaces).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_coords: Option<Vec<f64>>,
    /// Optional numeric Y coordinates (for surfaces).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y_coords: Option<Vec<f64>>,
    /// Value unit/label.
    #[serde(default)]
    pub value_meta: AxisMeta,
}

impl MatrixData {
    /// Validate that `values.len() == row_labels.len() * col_labels.len()`.
    pub fn validate(&self) -> Result<(), ValidationError> {
        let expected = self.row_labels.len() * self.col_labels.len();
        if self.values.len() != expected {
            return Err(ValidationError::DimensionMismatch(format!(
                "Matrix has {} values, expected {} ({}x{})",
                self.values.len(),
                expected,
                self.row_labels.len(),
                self.col_labels.len()
            )));
        }
        Ok(())
    }
}

/// Distribution dataset (samples and optional pre-evaluated PDF/CDF/quantiles).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct DistributionData {
    /// Distribution or sample name.
    pub name: Option<String>,
    /// Raw sample observations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<f64>,
    /// Optional theoretical/empirical grid points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_x: Option<Vec<f64>>,
    /// Optional density values evaluated at `grid_x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<Vec<f64>>,
    /// Optional CDF values evaluated at `grid_x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cdf: Option<Vec<f64>>,
    /// Optional named groups for multi-group distributions (violin/ridge/box).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<(String, Vec<f64>)>,
    /// Value metadata.
    #[serde(default)]
    pub meta: AxisMeta,
}

/// Financial options / derivatives dataset.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FinancialData {
    /// Underlying spot price grid.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spot_grid: Vec<f64>,
    /// Strike prices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strikes: Vec<f64>,
    /// Expiries in years (time to maturity).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expiries: Vec<f64>,
    /// Payoff values along `spot_grid` (or named legs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub payoffs: Vec<SeriesData>,
    /// Implied volatility smile or surface (`expiries x strikes` row-major, or single smile).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implied_vol: Option<MatrixData>,
    /// Named Greek matrices (e.g., `"delta"`, `"gamma"`, `"vega"`, `"theta"`, `"rho"`).
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub greeks: HashMap<String, MatrixData>,
    /// Underlying symbol or description.
    pub underlying: Option<String>,
}

/// Canonical data container passed to charts and backends.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "data_kind", content = "payload", rename_all = "snake_case")]
pub enum ChartData {
    /// Single 1D numeric array.
    NumericArray { values: Vec<f64>, meta: AxisMeta },
    /// Tabular multi-column dataset.
    Table(TableData),
    /// One or more XY series.
    Series(Vec<SeriesData>),
    /// Time-series and/or OHLCV dataset.
    TimeSeries(TimeSeriesData),
    /// 2D matrix dataset.
    Matrix(MatrixData),
    /// Distribution observations / curves.
    Distribution(DistributionData),
    /// Financial derivatives / Greeks / vol surface dataset.
    Financial(FinancialData),
}

impl ChartData {
    /// Construct a `ChartData::NumericArray`.
    pub fn from_values(values: Vec<f64>) -> Self {
        Self::NumericArray {
            values,
            meta: AxisMeta::default(),
        }
    }

    /// Construct a `ChartData::Series` from a single `(x, y)` series.
    pub fn from_xy(name: impl Into<String>, x: Vec<f64>, y: Vec<f64>) -> Self {
        Self::Series(vec![SeriesData {
            name: name.into(),
            x,
            y,
            group: None,
            lower: None,
            upper: None,
        }])
    }

    /// Return total observation count for size/limit checks.
    pub fn observation_count(&self) -> usize {
        match self {
            ChartData::NumericArray { values, .. } => values.len(),
            ChartData::Table(t) => t.row_count(),
            ChartData::Series(s) => s.iter().map(|item| item.x.len().max(item.y.len())).sum(),
            ChartData::TimeSeries(ts) => {
                let s_count: usize = ts.series.iter().map(|item| item.x.len()).sum();
                s_count + ts.ohlcv.len()
            }
            ChartData::Matrix(m) => m.values.len(),
            ChartData::Distribution(d) => {
                let g_count: usize = d.groups.iter().map(|(_, v)| v.len()).sum();
                d.samples.len() + g_count + d.grid_x.as_ref().map(|v| v.len()).unwrap_or(0)
            }
            ChartData::Financial(f) => {
                let p_count: usize = f.payoffs.iter().map(|s| s.x.len()).sum();
                p_count + f.strikes.len() * f.expiries.len().max(1)
            }
        }
    }
}

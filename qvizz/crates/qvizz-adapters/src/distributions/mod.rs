//! Distribution adapters (consuming `quantcore::distributions` outputs).

use qvizz_core::data::{AxisMeta, ChartData, DistributionData};
use qvizz_core::error::AdapterError;
use qvizz_core::registry::DataAdapter;

use crate::common::{ensure_has_finite, ensure_same_len};

/// Adapter for probability distributions and empirical samples.
pub struct DistributionAdapter;

impl DataAdapter for DistributionAdapter {
    fn id(&self) -> &'static str {
        "quantcore.distribution"
    }

    fn description(&self) -> &'static str {
        "Transforms quantcore distributions, PDF/CDF evaluations, and sample observations into ChartData"
    }
}

/// Convert raw sample observations into `ChartData::Distribution`.
pub fn from_samples(name: impl Into<String>, samples: &[f64]) -> Result<ChartData, AdapterError> {
    ensure_has_finite(samples, "samples")?;
    let label = name.into();
    Ok(ChartData::Distribution(DistributionData {
        name: Some(label.clone()),
        samples: samples.to_vec(),
        grid_x: None,
        density: None,
        cdf: None,
        groups: Vec::new(),
        meta: AxisMeta {
            label: Some(label),
            unit: None,
            categories: Vec::new(),
        },
    }))
}

/// Convert pre-evaluated density/CDF grids into `ChartData::Distribution`.
pub fn from_evaluated_curves(
    name: impl Into<String>,
    grid_x: &[f64],
    density: Option<&[f64]>,
    cdf: Option<&[f64]>,
) -> Result<ChartData, AdapterError> {
    ensure_has_finite(grid_x, "grid_x")?;
    if let Some(d) = density {
        ensure_same_len(grid_x, d, "grid_x", "density")?;
    }
    if let Some(c) = cdf {
        ensure_same_len(grid_x, c, "grid_x", "cdf")?;
    }
    if density.is_none() && cdf.is_none() {
        return Err(AdapterError::InvalidSource(
            "At least one of density or cdf must be provided".to_string(),
        ));
    }
    let label = name.into();
    Ok(ChartData::Distribution(DistributionData {
        name: Some(label.clone()),
        samples: Vec::new(),
        grid_x: Some(grid_x.to_vec()),
        density: density.map(|v| v.to_vec()),
        cdf: cdf.map(|v| v.to_vec()),
        groups: Vec::new(),
        meta: AxisMeta {
            label: Some(label),
            unit: None,
            categories: Vec::new(),
        },
    }))
}

/// Convert named sample groups (for box/violin/ridge plots) into `ChartData::Distribution`.
pub fn from_grouped_samples(groups: Vec<(String, Vec<f64>)>) -> Result<ChartData, AdapterError> {
    if groups.is_empty() {
        return Err(AdapterError::InvalidSource(
            "groups cannot be empty".to_string(),
        ));
    }
    for (name, vals) in &groups {
        ensure_has_finite(vals, name)?;
    }
    Ok(ChartData::Distribution(DistributionData {
        name: None,
        samples: Vec::new(),
        grid_x: None,
        density: None,
        cdf: None,
        groups,
        meta: AxisMeta::default(),
    }))
}

/// Direct integration with `quantcore::distributions::Distribution` trait.
#[cfg(feature = "quantcore")]
pub fn from_quantcore_distribution<D: quantcore::distributions::Distribution>(
    dist: &D,
    min_x: f64,
    max_x: f64,
    points: usize,
) -> Result<ChartData, AdapterError> {
    if !min_x.is_finite() || !max_x.is_finite() || min_x >= max_x {
        return Err(AdapterError::InvalidSource(
            "Invalid grid bounds for distribution evaluation".to_string(),
        ));
    }
    let n = points.max(2);
    let step = (max_x - min_x) / (n - 1) as f64;
    let mut grid_x = Vec::with_capacity(n);
    let mut density = Vec::with_capacity(n);
    let mut cdf = Vec::with_capacity(n);
    for i in 0..n {
        let x = min_x + i as f64 * step;
        grid_x.push(x);
        density.push(dist.pdf(x));
        cdf.push(dist.cdf(x));
    }
    from_evaluated_curves(dist.name(), &grid_x, Some(&density), Some(&cdf))
}

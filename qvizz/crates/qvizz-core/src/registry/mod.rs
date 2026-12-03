//! Registries for charts, backends, and data adapters with duplicate-registration guards.

use std::collections::HashMap;
use std::sync::Arc;

use crate::backend::{Backend, BackendKind};
use crate::chart::Chart;
use crate::config::ChartType;
use crate::data::ChartData;
use crate::error::{AdapterError, RegistryError};

/// Trait implemented by upstream Quanteon data adapters.
pub trait DataAdapter: Send + Sync {
    /// Unique adapter identifier (e.g., `"quantcore.distribution"`, `"qdata.ohlcv"`).
    fn id(&self) -> &'static str;

    /// Human-readable description.
    fn description(&self) -> &'static str;
}

/// Typed conversion helper trait for adapters transforming `T` into `ChartData`.
pub trait IntoChartData {
    /// Transform `&self` into canonical `ChartData`.
    fn to_chart_data(&self) -> Result<ChartData, AdapterError>;
}

/// Registry of chart implementations keyed by `ChartType`.
#[derive(Default)]
pub struct ChartRegistry {
    charts: HashMap<ChartType, Arc<dyn Chart>>,
}

impl ChartRegistry {
    /// Create an empty `ChartRegistry`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a chart implementation, rejecting duplicates.
    pub fn register(&mut self, chart: Arc<dyn Chart>) -> Result<(), RegistryError> {
        let key = chart.chart_type();
        if self.charts.contains_key(&key) {
            return Err(RegistryError::Duplicate {
                kind: "chart".to_string(),
                key: key.as_str().to_string(),
            });
        }
        self.charts.insert(key, chart);
        Ok(())
    }

    /// Look up a chart by `ChartType`.
    pub fn get(&self, chart_type: ChartType) -> Result<&Arc<dyn Chart>, RegistryError> {
        self.charts
            .get(&chart_type)
            .ok_or_else(|| RegistryError::NotFound {
                kind: "chart".to_string(),
                key: chart_type.as_str().to_string(),
            })
    }

    /// List all registered chart types.
    pub fn list(&self) -> Vec<ChartType> {
        self.charts.keys().copied().collect()
    }
}

/// Registry of rendering backends keyed by `BackendKind`.
#[derive(Default)]
pub struct BackendRegistry {
    backends: HashMap<BackendKind, Arc<dyn Backend>>,
}

impl BackendRegistry {
    /// Create an empty `BackendRegistry`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a backend implementation, rejecting duplicates.
    pub fn register(&mut self, backend: Arc<dyn Backend>) -> Result<(), RegistryError> {
        let key = backend.kind();
        if self.backends.contains_key(&key) {
            return Err(RegistryError::Duplicate {
                kind: "backend".to_string(),
                key: key.as_str().to_string(),
            });
        }
        self.backends.insert(key, backend);
        Ok(())
    }

    /// Look up a backend by `BackendKind`.
    pub fn get(&self, kind: BackendKind) -> Result<&Arc<dyn Backend>, RegistryError> {
        self.backends
            .get(&kind)
            .ok_or_else(|| RegistryError::NotFound {
                kind: "backend".to_string(),
                key: kind.as_str().to_string(),
            })
    }

    /// List all registered backends.
    pub fn list(&self) -> Vec<BackendKind> {
        self.backends.keys().copied().collect()
    }
}

/// Registry of data adapters keyed by adapter ID.
#[derive(Default)]
pub struct AdapterRegistry {
    adapters: HashMap<String, Arc<dyn DataAdapter>>,
}

impl AdapterRegistry {
    /// Create an empty `AdapterRegistry`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a data adapter, rejecting duplicates.
    pub fn register(&mut self, adapter: Arc<dyn DataAdapter>) -> Result<(), RegistryError> {
        let key = adapter.id().to_string();
        if self.adapters.contains_key(&key) {
            return Err(RegistryError::Duplicate {
                kind: "adapter".to_string(),
                key,
            });
        }
        self.adapters.insert(key, adapter);
        Ok(())
    }

    /// Look up an adapter by ID.
    pub fn get(&self, id: &str) -> Result<&Arc<dyn DataAdapter>, RegistryError> {
        self.adapters
            .get(id)
            .ok_or_else(|| RegistryError::NotFound {
                kind: "adapter".to_string(),
                key: id.to_string(),
            })
    }

    /// List all registered adapter IDs.
    pub fn list(&self) -> Vec<&str> {
        self.adapters.keys().map(String::as_str).collect()
    }
}

//! Transport-independent application services shared across REST, gRPC, GraphQL, and WebSockets.
//!
//! Each service delegates domain computation to its owning Quanteon crate.

pub mod calibration;
pub mod compute;
pub mod data;
pub mod distributions;
pub mod portfolio;
pub mod stats;
pub mod viz;

pub use calibration::CalibrationService;
pub use compute::ComputeService;
pub use data::DataService;
pub use distributions::DistributionService;
pub use portfolio::{BacktestService, PortfolioService};
pub use stats::StatisticsService;
pub use viz::VisualizationService;

use crate::infra::{CacheService, JobManager};
use std::sync::Arc;

/// Container for all application services.
#[derive(Clone)]
pub struct AppServices {
    pub distributions: Arc<DistributionService>,
    pub compute: Arc<ComputeService>,
    pub statistics: Arc<StatisticsService>,
    pub data: Arc<DataService>,
    pub portfolio: Arc<PortfolioService>,
    pub backtest: Arc<BacktestService>,
    pub calibration: Arc<CalibrationService>,
    pub viz: Arc<VisualizationService>,
    pub jobs: JobManager,
    pub cache: CacheService,
}

impl AppServices {
    pub fn new(jobs: JobManager, cache: CacheService) -> Self {
        Self {
            distributions: Arc::new(DistributionService::new()),
            compute: Arc::new(ComputeService::new(jobs.clone())),
            statistics: Arc::new(StatisticsService::new()),
            data: Arc::new(DataService::new()),
            portfolio: Arc::new(PortfolioService::new()),
            backtest: Arc::new(BacktestService::new(jobs.clone())),
            calibration: Arc::new(CalibrationService::new(jobs.clone())),
            viz: Arc::new(VisualizationService::new()),
            jobs,
            cache,
        }
    }
}

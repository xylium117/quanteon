//! Observability setup: structured tracing and Prometheus metrics.

use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// Re-export for documentation: `std::task::Context` used by tower::Service trait.
pub use std::task::Context;

/// Re-export for documentation: `tower::dispatch::Dispatcher` used by tower middleware.
#[allow(unused_imports)]
pub use tower::dispatch::Dispatcher as _dispatcher;

#[derive(Clone)]
pub struct Observability {
    prometheus: PrometheusHandle,
}

impl Observability {
    /// Initialize structured JSON tracing and Prometheus metrics recorder.
    pub fn init(log_level: &str) -> Self {
        let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(log_level));

        let _ = tracing_subscriber::registry()
            .with(env_filter)
            .with(
                tracing_subscriber::fmt::layer()
                    .json()
                    .with_current_span(true)
                    .with_span_list(true),
            )
            .try_init();

        let prometheus = PrometheusBuilder::new()
            .install_recorder()
            .unwrap_or_else(|_| {
                // If already installed (e.g., in tests), build a standalone handle
                PrometheusBuilder::new().build_recorder().handle()
            });

        Self { prometheus }
    }

    /// Render Prometheus metrics text exposition format.
    pub fn render_metrics(&self) -> String {
        self.prometheus.render()
    }
}

//! # Quanteon API (`quanteon-api`) — Server & Transport Layer
//!
//! `quanteon-api` provides the transport-independent application services, shared
//! infrastructure, and multi-protocol network endpoints (REST, gRPC, GraphQL, and
//! WebSocket) for the Quanteon quantitative finance platform.
//!
//! ## Architecture & Modules
//!
//! - [`services`]: Transport-agnostic application orchestration layer (`AppServices`)
//!   coordinating `quantcore`, `qdata`, `qallocation`, `qalibrate`, `qexec`, and `qvizz`.
//! - [`api`]: Protocol adapters, authentication (`AuthService`), rate limiting,
//!   request validation, and OpenAPI schema generation.
//! - [`infra`]: Configuration loading (`ServerConfig`), distributed/in-memory caching
//!   (`CacheService`), background job management (`JobManager`), and OpenTelemetry /
//!   Prometheus observability (`Observability`).

#![allow(unused_crate_dependencies)]
#![allow(unused_imports)]

pub mod api;
pub mod infra;
pub mod services;

// Suppress unused crate dependencies (library portion only; binary uses these)
use async_compression as _;
use async_trait as _;
use axum_extra as _;
use base64 as _;
use bcrypt as _;
use bytes as _;
use config as _;
use dashmap as _;
use eyre as _;
use figment as _;
use flate2 as _;
use futures as _;
use garde as _;
use governor as _;
use hex as _;
use jsonwebtoken as _;
use metrics as _;
use metrics_exporter_prometheus as _;
use mime as _;
use mime_guess as _;
use oauth2 as _;
use opentelemetry as _;
use opentelemetry_otlp as _;
use opentelemetry_prometheus as _;
use percent_encoding as _;
use prost as _;
use qalibrate as _;
use qallocation as _;
use qdata as _;
use qexec as _;
use quantcore as _;
use qvizz as _;
use qvizz_adapters as _;
use redis as _;
use reqwest as _;
use ring as _;
use serde as _;
use serde_json as _;
use serde_with as _;
use sha2 as _;
use sqlx as _;
use thiserror as _;
use tokio_stream as _;
use tokio_util as _;
use tracing_opentelemetry as _;
use url as _;
use utoipa_axum as _;
use utoipa_redoc as _;

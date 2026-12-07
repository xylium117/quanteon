// Suppress unused crate dependencies (example only uses quantcore)
use anyhow as _;
use async_compression as _;
use async_trait as _;
use axum as _;
use axum_extra as _;
use base64 as _;
use bcrypt as _;
use bytes as _;
use chrono as _;
use config as _;
use dashmap as _;
use eyre as _;
use figment as _;
use flate2 as _;
use futures as _;
use garde as _;
use governor as _;
use hex as _;
use home as _;
use jsonwebtoken as _;
use lapack_src as _;
use metrics as _;
use metrics_exporter_prometheus as _;
use mime as _;
use mime_guess as _;
use oauth2 as _;
use openblas_src as _;
use opentelemetry as _;
use opentelemetry_otlp as _;
use opentelemetry_prometheus as _;
use percent_encoding as _;
use prost as _;
use psm as _;
use qalibrate as _;
use qallocation as _;
use qdata as _;
use qexec as _;
use quantcore as _;
use quanteon_api as _;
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
use tokio as _;
use tokio_stream as _;
use tokio_util as _;
use toml_edit as _;
use tonic as _;
use tower as _;
use tower_http as _;
use tracing as _;
use tracing_opentelemetry as _;
use tracing_subscriber as _;
use url as _;
use utoipa as _;
use utoipa_axum as _;
use utoipa_redoc as _;
use uuid as _;
use validator as _;

use quantcore::distributions::{Distribution, Empirical};

fn main() {
    let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
    let emp_interp = Empirical::new(data.clone(), true).unwrap();

    println!("CDF values:");
    for x in &data {
        println!("  cdf({}) = {}", x, emp_interp.cdf(*x));
    }

    println!("\nQuantile values:");
    for p in [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0] {
        println!("  quantile({}) = {}", p, emp_interp.quantile(p).unwrap());
    }

    println!("\nStep function:");
    let emp = Empirical::new(data, false).unwrap();
    for p in [0.0, 0.1, 0.2, 0.21, 0.5, 1.0] {
        println!("  quantile({}) = {}", p, emp.quantile(p).unwrap());
    }
}

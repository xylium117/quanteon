//! Rate limiting module: in-memory token bucket + optional Redis distributed limiter.

use crate::api::rest::error::ProblemDetails;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Instant;

#[async_trait::async_trait]
pub trait RateLimiter: Send + Sync {
    async fn check_limit(&self, key: &str, cost: u32) -> Result<(), RateLimitExceeded>;
    async fn get_limit_info(&self, key: &str) -> Option<RateLimitInfo>;
    async fn reset_limit(&self, key: &str) -> Result<(), RateLimitError>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitInfo {
    pub limit: u32,
    pub remaining: u32,
    pub reset_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, thiserror::Error)]
#[error("Rate limit exceeded: retry after {retry_after_secs}s")]
pub struct RateLimitExceeded {
    pub retry_after_secs: u64,
    pub limit: u32,
    pub remaining: u32,
}

impl IntoResponse for RateLimitExceeded {
    fn into_response(self) -> Response {
        ProblemDetails::new(
            "https://api.quanteon.com/errors/rate-limited",
            "Rate Limit Exceeded",
            StatusCode::TOO_MANY_REQUESTS,
            self.to_string(),
            "rate-limit",
        )
        .with_extension("retry_after", serde_json::json!(self.retry_after_secs))
        .into_response()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RateLimitError {
    #[error("Redis error: {0}")]
    RedisError(String),
}

#[derive(Debug, Clone, Default)]
pub struct CostModel;

impl CostModel {
    pub fn cost_for_path(&self, path: &str) -> u32 {
        if path.contains("/compute/monte-carlo") || path.contains("/calibration/estimate") {
            50
        } else if path.contains("/portfolio/optimize") || path.contains("/portfolio/backtest") {
            25
        } else {
            1
        }
    }
}

struct TokenBucket {
    limit: u32,
    tokens: f64,
    refill_rate: f64,
    last_refill: Instant,
}

impl TokenBucket {
    fn new(limit: u32, refill_rate: f64, burst: u32) -> Self {
        Self {
            limit,
            tokens: burst as f64,
            refill_rate,
            last_refill: Instant::now(),
        }
    }

    fn refill(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_refill).as_secs_f64();
        self.tokens = (self.tokens + elapsed * self.refill_rate).min(self.limit as f64);
        self.last_refill = now;
    }
}

pub struct TokenBucketLimiter {
    buckets: Arc<DashMap<String, TokenBucket>>,
    default_limit: u32,
    default_refill_rate: f64,
    default_burst: u32,
}

impl TokenBucketLimiter {
    pub fn new(default_limit: u32, default_refill_rate: f64, default_burst: u32) -> Self {
        Self {
            buckets: Arc::new(DashMap::new()),
            default_limit,
            default_refill_rate,
            default_burst,
        }
    }
}

#[async_trait::async_trait]
impl RateLimiter for TokenBucketLimiter {
    async fn check_limit(&self, key: &str, cost: u32) -> Result<(), RateLimitExceeded> {
        let mut bucket = self.buckets.entry(key.to_string()).or_insert_with(|| {
            TokenBucket::new(
                self.default_limit,
                self.default_refill_rate,
                self.default_burst,
            )
        });
        bucket.refill();

        if bucket.tokens >= cost as f64 {
            bucket.tokens -= cost as f64;
            Ok(())
        } else {
            let retry_after = ((cost as f64 - bucket.tokens) / bucket.refill_rate).ceil() as u64;
            Err(RateLimitExceeded {
                retry_after_secs: retry_after.max(1),
                limit: bucket.limit,
                remaining: bucket.tokens.floor() as u32,
            })
        }
    }

    async fn get_limit_info(&self, key: &str) -> Option<RateLimitInfo> {
        let mut bucket = self.buckets.get_mut(key)?;
        bucket.refill();
        let secs = ((bucket.limit as f64 - bucket.tokens) / bucket.refill_rate).ceil() as i64;
        Some(RateLimitInfo {
            limit: bucket.limit,
            remaining: bucket.tokens.floor() as u32,
            reset_at: chrono::Utc::now() + chrono::Duration::seconds(secs.max(0)),
        })
    }

    async fn reset_limit(&self, key: &str) -> Result<(), RateLimitError> {
        self.buckets.remove(key);
        Ok(())
    }
}

pub struct RedisRateLimiter {
    client: redis::Client,
    fallback: TokenBucketLimiter,
    default_limit: u32,
}

impl RedisRateLimiter {
    pub fn new(
        redis_url: &str,
        default_limit: u32,
        default_refill_rate: f64,
        default_burst: u32,
    ) -> Result<Self, RateLimitError> {
        let client = redis::Client::open(redis_url)
            .map_err(|e| RateLimitError::RedisError(e.to_string()))?;
        Ok(Self {
            client,
            fallback: TokenBucketLimiter::new(default_limit, default_refill_rate, default_burst),
            default_limit,
        })
    }
}

#[async_trait::async_trait]
impl RateLimiter for RedisRateLimiter {
    async fn check_limit(&self, key: &str, cost: u32) -> Result<(), RateLimitExceeded> {
        if let Ok(mut conn) = self.client.get_multiplexed_async_connection().await {
            let redis_key = format!("qnt:rl:{}", key);
            let count: i64 = redis::cmd("INCRBY")
                .arg(&redis_key)
                .arg(cost as i64)
                .query_async(&mut conn)
                .await
                .unwrap_or(0);
            if count == cost as i64 {
                let _ = redis::cmd("EXPIRE")
                    .arg(&redis_key)
                    .arg(60)
                    .query_async::<_, ()>(&mut conn)
                    .await;
            }
            if count > self.default_limit as i64 {
                return Err(RateLimitExceeded {
                    retry_after_secs: 60,
                    limit: self.default_limit,
                    remaining: 0,
                });
            }
            return Ok(());
        }
        self.fallback.check_limit(key, cost).await
    }

    async fn get_limit_info(&self, key: &str) -> Option<RateLimitInfo> {
        self.fallback.get_limit_info(key).await
    }

    async fn reset_limit(&self, key: &str) -> Result<(), RateLimitError> {
        self.fallback.reset_limit(key).await
    }
}

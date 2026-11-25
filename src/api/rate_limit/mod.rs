use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    middleware::Next,
    response::Response,
};
use dashmap::DashMap;
use redis::{AsyncCommands, Client as RedisClient, Script};
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

use crate::api::rate_limit::cost::CostModel;
use crate::api::rest::AppState;
use crate::api::rest::middleware::RateLimitExceeded;

/// Rate limiter trait
#[async_trait::async_trait]
pub trait RateLimiter: Send + Sync {
    async fn check_limit(&self, key: &str, cost: u32) -> Result<(), RateLimitExceeded>;
    async fn get_limit_info(&self, key: &str) -> Option<RateLimitInfo>;
    async fn reset_limit(&self, key: &str) -> Result<(), RateLimitError>;
}

/// Rate limit info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitInfo {
    pub limit: u32,
    pub remaining: u32,
    pub reset_at: chrono::DateTime<chrono::Utc>,
    pub retry_after_secs: Option<u64>,
}

/// Rate limit errors
#[derive(Debug, thiserror::Error)]
pub enum RateLimitError {
    #[error("Redis error: {0}")]
    RedisError(String),
    #[error("Configuration error: {0}")]
    ConfigError(String),
    #[error("Script error: {0}")]
    ScriptError(String),
}

/// In-memory token bucket rate limiter
pub struct TokenBucketLimiter {
    buckets: Arc<DashMap<String, TokenBucket>>,
    default_limit: u32,
    default_refill_rate: f64, // tokens per second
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

    pub fn with_config(&self, key: &str, limit: u32, refill_rate: f64, burst: u32) {
        self.buckets.insert(key.to_string(), TokenBucket::new(limit, refill_rate, burst));
    }
}

#[async_trait::async_trait]
impl RateLimiter for TokenBucketLimiter {
    async fn check_limit(&self, key: &str, cost: u32) -> Result<(), RateLimitExceeded> {
        let mut bucket = self.buckets.entry(key.to_string())
            .or_insert_with(|| TokenBucket::new(self.default_limit, self.default_refill_rate, self.default_burst));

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
        let bucket = self.buckets.get(key)?;
        let mut bucket = bucket;
        bucket.refill();

        Some(RateLimitInfo {
            limit: bucket.limit,
            remaining: bucket.tokens.floor() as u32,
            reset_at: chrono::Utc::now() + chrono::Duration::seconds(
                ((bucket.limit as f64 - bucket.tokens) / bucket.refill_rate).ceil() as i64
            ),
            retry_after_secs: None,
        })
    }

    async fn reset_limit(&self, key: &str) -> Result<(), RateLimitError> {
        self.buckets.remove(key);
        Ok(())
    }
}

/// Token bucket implementation
struct TokenBucket {
    limit: u32,
    tokens: f64,
    refill_rate: f64, // tokens per second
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

/// Sliding window rate limiter
pub struct SlidingWindowLimiter {
    windows: Arc<DashMap<String, SlidingWindow>>,
    default_limit: u32,
    default_window_secs: u64,
}

impl SlidingWindowLimiter {
    pub fn new(default_limit: u32, default_window_secs: u64) -> Self {
        Self {
            windows: Arc::new(DashMap::new()),
            default_limit,
            default_window_secs,
        }
    }
}

#[async_trait::async_trait]
impl RateLimiter for SlidingWindowLimiter {
    async fn check_limit(&self, key: &str, cost: u32) -> Result<(), RateLimitExceeded> {
        let mut window = self.windows.entry(key.to_string())
            .or_insert_with(|| SlidingWindow::new(self.default_limit, self.default_window_secs));

        window.prune_old_entries();

        let current_count = window.requests.iter().map(|(_, count)| *count).sum::<u32>();

        if current_count + cost <= window.limit {
            window.add_request(cost);
            Ok(())
        } else {
            let oldest = window.requests.front().map(|(t, _)| *t);
            let retry_after = if let Some(oldest) = oldest {
                (oldest + Duration::from_secs(window.window_secs) - Instant::now()).as_secs().max(1)
            } else {
                1
            };

            Err(RateLimitExceeded {
                retry_after_secs: retry_after,
                limit: window.limit,
                remaining: window.limit.saturating_sub(current_count),
            })
        }
    }

    async fn get_limit_info(&self, key: &str) -> Option<RateLimitInfo> {
        let window = self.windows.get(key)?;
        let mut window = window;
        window.prune_old_entries();

        let current_count = window.requests.iter().map(|(_, count)| *count).sum::<u32>();

        Some(RateLimitInfo {
            limit: window.limit,
            remaining: window.limit.saturating_sub(current_count),
            reset_at: chrono::Utc::now() + chrono::Duration::seconds(window.window_secs as i64),
            retry_after_secs: None,
        })
    }

    async fn reset_limit(&self, key: &str) -> Result<(), RateLimitError> {
        self.windows.remove(key);
        Ok(())
    }
}

/// Sliding window implementation
struct SlidingWindow {
    limit: u32,
    window_secs: u64,
    requests: std::collections::VecDeque<(Instant, u32)>,
}

impl SlidingWindow {
    fn new(limit: u32, window_secs: u64) -> Self {
        Self {
            limit,
            window_secs,
            requests: std::collections::VecDeque::new(),
        }
    }

    fn prune_old_entries(&mut self) {
        let cutoff = Instant::now() - Duration::from_secs(self.window_secs);
        while let Some((time, _)) = self.requests.front() {
            if *time < cutoff {
                self.requests.pop_front();
            } else {
                break;
            }
        }
    }

    fn add_request(&mut self, count: u32) {
        self.requests.push_back((Instant::now(), count));
    }
}

/// Redis-backed distributed rate limiter
pub struct RedisRateLimiter {
    client: RedisClient,
    script: Script,
    default_limit: u32,
    default_window_secs: u64,
    cost_model: Arc<CostModel>,
}

impl RedisRateLimiter {
    pub fn new(
        redis_url: &str,
        default_limit: u32,
        default_window_secs: u64,
        cost_model: CostModel,
    ) -> Result<Self, RateLimitError> {
        let client = RedisClient::open(redis_url)
            .map_err(|e| RateLimitError::ConfigError(e.to_string()))?;

        // Lua script for atomic rate limiting
        let script = Script::new(r#"
            local key = KEYS[1]
            local limit = tonumber(ARGV[1])
            local window = tonumber(ARGV[2])
            local cost = tonumber(ARGV[3])
            local now = tonumber(ARGV[4])

            -- Remove expired entries
            redis.call('ZREMRANGEBYSCORE', key, 0, now - window * 1000)

            -- Get current count
            local current = redis.call('ZCARD', key)

            if current + cost <= limit then
                -- Add new entries
                for i = 1, cost do
                    redis.call('ZADD', key, now, now .. ':' .. i)
                end
                redis.call('EXPIRE', key, window + 1)
                return {1, limit - current - cost}
            else
                local oldest = redis.call('ZRANGE', key, 0, 0, 'WITHSCORES')
                local retry_after = 0
                if #oldest > 0 then
                    retry_after = math.ceil((oldest[2] + window * 1000 - now) / 1000)
                end
                return {0, limit - current, retry_after}
            end
        "#);

        Ok(Self {
            client,
            script,
            default_limit,
            default_window_secs,
            cost_model: Arc::new(cost_model),
        })
    }
}

#[async_trait::async_trait]
impl RateLimiter for RedisRateLimiter {
    async fn check_limit(&self, key: &str, cost: u32) -> Result<(), RateLimitExceeded> {
        let mut conn = self.client.get_multiplexed_async_connection().await
            .map_err(|e| RateLimitError::RedisError(e.to_string()))?;

        let now = chrono::Utc::now().timestamp_millis();
        let result: Vec<redis::Value> = self.script
            .key(key)
            .arg(self.default_limit)
            .arg(self.default_window_secs)
            .arg(cost)
            .arg(now)
            .invoke_async(&mut conn)
            .await
            .map_err(|e| RateLimitError::RedisError(e.to_string()))?;

        let allowed = result.get(0).and_then(|v| v.as_integer()).unwrap_or(0) == 1;
        let remaining = result.get(1).and_then(|v| v.as_integer()).unwrap_or(0) as u32;
        let retry_after = result.get(2).and_then(|v| v.as_integer()).unwrap_or(1) as u64;

        if allowed {
            Ok(())
        } else {
            Err(RateLimitExceeded {
                retry_after_secs: retry_after.max(1),
                limit: self.default_limit,
                remaining,
            })
        }
    }

    async fn get_limit_info(&self, key: &str) -> Option<RateLimitInfo> {
        let mut conn = self.client.get_multiplexed_async_connection().await.ok()?;
        let now = chrono::Utc::now().timestamp_millis();
        let window_start = now - (self.default_window_secs as i64 * 1000);

        let current: u32 = conn.zcount(key, window_start, now).await.ok()?;
        let remaining = self.default_limit.saturating_sub(current);

        Some(RateLimitInfo {
            limit: self.default_limit,
            remaining,
            reset_at: chrono::Utc::now() + chrono::Duration::seconds(self.default_window_secs as i64),
            retry_after_secs: None,
        })
    }

    async fn reset_limit(&self, key: &str) -> Result<(), RateLimitError> {
        let mut conn = self.client.get_multiplexed_async_connection().await
            .map_err(|e| RateLimitError::RedisError(e.to_string()))?;
        conn.del(key).await
            .map_err(|e| RateLimitError::RedisError(e.to_string()))?;
        Ok(())
    }
}

/// Composite rate limiter (tries multiple limiters)
pub struct CompositeRateLimiter {
    limiters: Vec<Box<dyn RateLimiter>>,
}

impl CompositeRateLimiter {
    pub fn new(limiters: Vec<Box<dyn RateLimiter>>) -> Self {
        Self { limiters }
    }
}

#[async_trait::async_trait]
impl RateLimiter for CompositeRateLimiter {
    async fn check_limit(&self, key: &str, cost: u32) -> Result<(), RateLimitExceeded> {
        for limiter in &self.limiters {
            limiter.check_limit(key, cost).await?;
        }
        Ok(())
    }

    async fn get_limit_info(&self, key: &str) -> Option<RateLimitInfo> {
        // Return the most restrictive limit
        let mut min_remaining = u32::MAX;
        let mut earliest_reset = chrono::DateTime::<chrono::Utc>::MAX;

        for limiter in &self.limiters {
            if let Some(info) = limiter.get_limit_info(key).await {
                min_remaining = min_remaining.min(info.remaining);
                if info.reset_at < earliest_reset {
                    earliest_reset = info.reset_at;
                }
            }
        }

        if min_remaining == u32::MAX {
            None
        } else {
            Some(RateLimitInfo {
                limit: 0, // Composite doesn't have a single limit
                remaining: min_remaining,
                reset_at: earliest_reset,
                retry_after_secs: None,
            })
        }
    }

    async fn reset_limit(&self, key: &str) -> Result<(), RateLimitError> {
        for limiter in &self.limiters {
            limiter.reset_limit(key).await?;
        }
        Ok(())
    }
}

/// Rate limit middleware
pub async fn rate_limit_middleware(
    State(state): State<crate::api::rest::AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let client_id = extract_client_id(&request, &state);
    let cost = get_endpoint_cost(request.uri().path());

    if let Err(e) = state.rate_limiter.check_limit(&client_id, cost).await {
        let mut response = e.into_response();
        if let Some(info) = state.rate_limiter.get_limit_info(&client_id).await {
            response.headers_mut().insert("X-RateLimit-Limit", HeaderValue::from_str(&info.limit.to_string()).unwrap());
            response.headers_mut().insert("X-RateLimit-Remaining", HeaderValue::from_str(&info.remaining.to_string()).unwrap());
            response.headers_mut().insert("X-RateLimit-Reset", HeaderValue::from_str(&info.reset_at.timestamp().to_string()).unwrap());
            if let Some(retry_after) = info.retry_after_secs {
                response.headers_mut().insert("Retry-After", HeaderValue::from_str(&retry_after.to_string()).unwrap());
            }
        }
        return response;
    }

    let mut response = next.run(request).await;

    if let Some(info) = state.rate_limiter.get_limit_info(&client_id).await {
        response.headers_mut().insert("X-RateLimit-Limit", HeaderValue::from_str(&info.limit.to_string()).unwrap());
        response.headers_mut().insert("X-RateLimit-Remaining", HeaderValue::from_str(&info.remaining.to_string()).unwrap());
        response.headers_mut().insert("X-RateLimit-Reset", HeaderValue::from_str(&info.reset_at.timestamp().to_string()).unwrap());
    }

    response
}

fn extract_client_id(request: &Request, state: &crate::api::rest::AppState) -> String {
    // Check for JWT claims
    if let Some(claims) = request.extensions().get::<crate::api::auth::JwtClaims>() {
        return format!("jwt:{}", claims.sub);
    }

    // Check for API key
    if let Some(key_info) = request.extensions().get::<crate::api::auth::ApiKeyInfo>() {
        return format!("apikey:{}", key_info.key_id);
    }

    // Fall back to IP
    request
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .map(|s| format!("ip:{}", s.split(',').next().unwrap().trim()))
        .unwrap_or_else(|| "ip:unknown".to_string())
}

fn get_endpoint_cost(path: &str) -> u32 {
    // Cost model: compute-heavy operations cost more
    if path.contains("/compute/monte-carlo") || path.contains("/calibration/") {
        100
    } else if path.contains("/portfolio/optimize") || path.contains("/portfolio/backtest") {
        50
    } else if path.contains("/compute/") {
        10
    } else if path.contains("/data/") {
        5
    } else {
        1
    }
}

/// Rate limit configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    pub default_limit: u32,
    pub default_window_secs: u64,
    pub default_burst: u32,
    pub redis_url: Option<String>,
    pub endpoint_limits: HashMap<String, EndpointLimit>,
    pub scope_limits: HashMap<String, ScopeLimit>,
}

/// Endpoint-specific limit
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointLimit {
    pub path_pattern: String,
    pub limit: u32,
    pub window_secs: u64,
    pub burst: u32,
    pub methods: Vec<String>,
}

/// Scope-specific limit
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScopeLimit {
    pub scope: String,
    pub limit: u32,
    pub window_secs: u64,
    pub multiplier: f64,
}

/// Rate limit headers
pub mod headers {
    use axum::http::HeaderValue;

    pub const RATE_LIMIT_LIMIT: &str = "X-RateLimit-Limit";
    pub const RATE_LIMIT_REMAINING: &str = "X-RateLimit-Remaining";
    pub const RATE_LIMIT_RESET: &str = "X-RateLimit-Reset";
    pub const RETRY_AFTER: &str = "Retry-After";

    pub fn set_rate_limit_headers(headers: &mut HeaderMap, limit: u32, remaining: u32, reset_at: chrono::DateTime<chrono::Utc>) {
        headers.insert(RATE_LIMIT_LIMIT, HeaderValue::from_str(&limit.to_string()).unwrap());
        headers.insert(RATE_LIMIT_REMAINING, HeaderValue::from_str(&remaining.to_string()).unwrap());
        headers.insert(RATE_LIMIT_RESET, HeaderValue::from_str(&reset_at.timestamp().to_string()).unwrap());
    }

    pub fn set_retry_after(headers: &mut HeaderMap, seconds: u64) {
        headers.insert(RETRY_AFTER, HeaderValue::from_str(&seconds.to_string()).unwrap());
    }
}
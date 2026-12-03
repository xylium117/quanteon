//! Unified caching abstraction (in-memory DashMap with TTL + optional Redis backend).

use dashmap::DashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone)]
struct CacheEntry {
    bytes: Vec<u8>,
    expires_at: Instant,
}

/// Cache backend trait.
#[async_trait::async_trait]
pub trait CacheBackend: Send + Sync {
    async fn get(&self, key: &str) -> Option<Vec<u8>>;
    async fn set(&self, key: &str, value: &[u8], ttl: Duration);
    async fn delete(&self, key: &str);
    async fn exists(&self, key: &str) -> bool;
}

/// Unified cache service supporting in-memory TTL cache and optional Redis.
#[derive(Clone)]
pub struct CacheService {
    memory: Arc<DashMap<String, CacheEntry>>,
    redis: Option<redis::Client>,
    default_ttl: Duration,
}

impl CacheService {
    /// Create an in-memory cache service.
    pub fn in_memory(default_ttl: Duration) -> Self {
        Self {
            memory: Arc::new(DashMap::new()),
            redis: None,
            default_ttl,
        }
    }

    /// Create a cache service backed by Redis with an in-memory L1 fallback.
    pub fn with_redis(redis_url: &str, default_ttl: Duration) -> anyhow::Result<Self> {
        let client = redis::Client::open(redis_url)?;
        Ok(Self {
            memory: Arc::new(DashMap::new()),
            redis: Some(client),
            default_ttl,
        })
    }

    pub fn default_ttl(&self) -> Duration {
        self.default_ttl
    }

    pub async fn get(&self, key: &str) -> Option<Vec<u8>> {
        if let Some(entry) = self.memory.get(key) {
            if entry.expires_at > Instant::now() {
                return Some(entry.bytes.clone());
            }
            drop(entry);
            self.memory.remove(key);
        }

        if let Some(client) = &self.redis {
            if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
                if let Ok(Some(bytes)) = redis::cmd("GET")
                    .arg(key)
                    .query_async::<_, Option<Vec<u8>>>(&mut conn)
                    .await
                {
                    return Some(bytes);
                }
            }
        }
        None
    }

    pub async fn set(&self, key: &str, value: &[u8], ttl: Duration) {
        let ttl = if ttl.is_zero() { self.default_ttl } else { ttl };
        self.memory.insert(
            key.to_string(),
            CacheEntry {
                bytes: value.to_vec(),
                expires_at: Instant::now() + ttl,
            },
        );

        if let Some(client) = &self.redis {
            if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
                let _ = redis::cmd("SETEX")
                    .arg(key)
                    .arg(ttl.as_secs().max(1))
                    .arg(value)
                    .query_async::<_, ()>(&mut conn)
                    .await;
            }
        }
    }

    pub async fn delete(&self, key: &str) {
        self.memory.remove(key);
        if let Some(client) = &self.redis {
            if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
                let _ = redis::cmd("DEL")
                    .arg(key)
                    .query_async::<_, ()>(&mut conn)
                    .await;
            }
        }
    }

    pub async fn exists(&self, key: &str) -> bool {
        self.get(key).await.is_some()
    }

    /// Evict expired entries from the in-memory L1 cache.
    pub fn purge_expired(&self) {
        let now = Instant::now();
        self.memory.retain(|_, v| v.expires_at > now);
    }
}

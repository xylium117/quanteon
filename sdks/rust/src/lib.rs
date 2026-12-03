//! Quanteon Rust Client SDK (lightweight reqwest wrapper matching Quanteon REST API).

use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct QuanteonClient {
    base_url: String,
    api_version: String,
    bearer_token: Option<String>,
    api_key: Option<String>,
    http: reqwest::Client,
}

impl QuanteonClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_version: "v1".to_string(),
            bearer_token: None,
            api_key: None,
            http: reqwest::Client::new(),
        }
    }

    pub fn with_bearer_token(mut self, token: impl Into<String>) -> Self {
        self.bearer_token = Some(token.into());
        self
    }

    pub fn with_api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }

    async fn post<B: Serialize, R: DeserializeOwned>(&self, path: &str, body: &B) -> reqwest::Result<R> {
        let mut req = self
            .http
            .post(format!("{}/api/{}{}", self.base_url, self.api_version, path))
            .json(body);
        if let Some(t) = &self.bearer_token {
            req = req.bearer_auth(t);
        }
        if let Some(k) = &self.api_key {
            req = req.header("X-API-Key", k);
        }
        req.send().await?.error_for_status()?.json().await
    }

    async fn get<R: DeserializeOwned>(&self, path: &str) -> reqwest::Result<R> {
        let mut req = self
            .http
            .get(format!("{}/api/{}{}", self.base_url, self.api_version, path));
        if let Some(t) = &self.bearer_token {
            req = req.bearer_auth(t);
        }
        if let Some(k) = &self.api_key {
            req = req.header("X-API-Key", k);
        }
        req.send().await?.error_for_status()?.json().await
    }

    pub async fn list_distributions(&self) -> reqwest::Result<Value> {
        self.get("/distributions").await
    }

    pub async fn price_option(&self, payload: &Value) -> reqwest::Result<Value> {
        self.post("/compute/price", payload).await
    }

    pub async fn optimize_portfolio(&self, payload: &Value) -> reqwest::Result<Value> {
        self.post("/portfolio/optimize", payload).await
    }

    pub async fn get_job(&self, job_id: &str) -> reqwest::Result<Value> {
        self.get(&format!("/jobs/{}", job_id)).await
    }
}

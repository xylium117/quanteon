//! Authentication module: JWT (HS256/RS256/JWKS), hashed API keys, and OAuth2 metadata.

use dashmap::DashMap;
use jsonwebtoken::{
    decode, decode_header, encode, jwk::JwkSet, Algorithm, DecodingKey, EncodingKey, Header,
    Validation,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("Invalid token: {0}")]
    InvalidToken(String),
    #[error("Missing key id in JWT header")]
    MissingKeyId,
    #[error("Signing key not found")]
    KeyNotFound,
    #[error("Invalid API key")]
    InvalidApiKey,
    #[error("Configuration error: {0}")]
    Config(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub email: Option<String>,
    pub roles: Vec<String>,
    pub scopes: Vec<String>,
    pub tenant_id: Option<String>,
    pub exp: usize,
    pub iat: usize,
    pub iss: String,
    pub aud: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeyInfo {
    pub key_id: String,
    pub owner: String,
    pub roles: Vec<String>,
    pub scopes: Vec<String>,
    pub is_live: bool,
}

#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub jwt_secret: Option<String>,
    pub jwt_issuer: String,
    pub jwt_audience: String,
    pub jwks_url: Option<String>,
    pub leeway: Duration,
    pub allow_anonymous_dev: bool,
}

#[derive(Clone)]
pub struct AuthService {
    config: AuthConfig,
    jwks: Arc<tokio::sync::RwLock<Option<JwkSet>>>,
    api_keys: Arc<DashMap<String, ApiKeyInfo>>,
    revoked_jtis: Arc<DashMap<String, usize>>,
    http: reqwest::Client,
}

impl AuthService {
    pub fn new(config: AuthConfig) -> Self {
        let svc = Self {
            config,
            jwks: Arc::new(tokio::sync::RwLock::new(None)),
            api_keys: Arc::new(DashMap::new()),
            revoked_jtis: Arc::new(DashMap::new()),
            http: reqwest::Client::new(),
        };
        // Register a default dev test key when anonymous dev is enabled
        if svc.config.allow_anonymous_dev {
            svc.register_api_key(
                "qnt_test_dev_key",
                ApiKeyInfo {
                    key_id: "dev-key-1".to_string(),
                    owner: "developer".to_string(),
                    roles: vec!["admin".to_string()],
                    scopes: vec!["read".to_string(), "write".to_string(), "admin".to_string()],
                    is_live: false,
                },
            );
        }
        svc
    }

    pub fn allow_anonymous_dev(&self) -> bool {
        self.config.allow_anonymous_dev
    }

    fn hash_api_key(raw: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(raw.as_bytes());
        hex::encode(hasher.finalize())
    }

    /// Store only the SHA-256 hash of the API key.
    pub fn register_api_key(&self, raw_key: &str, info: ApiKeyInfo) {
        self.api_keys.insert(Self::hash_api_key(raw_key), info);
    }

    pub fn validate_api_key(&self, raw_key: &str) -> Result<ApiKeyInfo, AuthError> {
        let hash = Self::hash_api_key(raw_key);
        self.api_keys
            .get(&hash)
            .map(|e| e.value().clone())
            .ok_or(AuthError::InvalidApiKey)
    }

    pub fn issue_token(
        &self,
        sub: &str,
        roles: Vec<String>,
        scopes: Vec<String>,
        ttl_secs: i64,
    ) -> Result<String, AuthError> {
        let secret = self
            .config
            .jwt_secret
            .as_deref()
            .ok_or_else(|| AuthError::Config("JWT secret not configured".to_string()))?;
        let now = chrono::Utc::now();
        let exp = (now + chrono::Duration::seconds(ttl_secs)).timestamp() as usize;
        let claims = JwtClaims {
            sub: sub.to_string(),
            email: None,
            roles,
            scopes,
            tenant_id: None,
            exp,
            iat: now.timestamp() as usize,
            iss: self.config.jwt_issuer.clone(),
            aud: self.config.jwt_audience.clone(),
        };
        encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .map_err(|e| AuthError::InvalidToken(e.to_string()))
    }

    pub fn revoke_token(&self, token_id: &str, exp: usize) {
        self.revoked_jtis.insert(token_id.to_string(), exp);
    }

    pub async fn validate_token(&self, token: &str) -> Result<JwtClaims, AuthError> {
        if self.revoked_jtis.contains_key(token) {
            return Err(AuthError::InvalidToken(
                "Token has been revoked".to_string(),
            ));
        }

        // Try HS256 secret first if configured
        if let Some(secret) = &self.config.jwt_secret {
            let mut validation = Validation::new(Algorithm::HS256);
            validation.set_issuer(&[&self.config.jwt_issuer]);
            validation.set_audience(&[&self.config.jwt_audience]);
            validation.leeway = self.config.leeway.as_secs();
            if let Ok(data) = decode::<JwtClaims>(
                token,
                &DecodingKey::from_secret(secret.as_bytes()),
                &validation,
            ) {
                return Ok(data.claims);
            }
        }

        // Fallback to JWKS RS256 if configured
        if let Some(jwks_url) = &self.config.jwks_url {
            let jwks = self.get_jwks(jwks_url).await?;
            let header =
                decode_header(token).map_err(|e| AuthError::InvalidToken(e.to_string()))?;
            let kid = header.kid.ok_or(AuthError::MissingKeyId)?;
            let jwk = jwks.find(&kid).ok_or(AuthError::KeyNotFound)?;
            let key =
                DecodingKey::from_jwk(jwk).map_err(|e| AuthError::InvalidToken(e.to_string()))?;
            let mut validation = Validation::new(Algorithm::RS256);
            validation.set_issuer(&[&self.config.jwt_issuer]);
            validation.set_audience(&[&self.config.jwt_audience]);
            validation.leeway = self.config.leeway.as_secs();
            let data = decode::<JwtClaims>(token, &key, &validation)
                .map_err(|e| AuthError::InvalidToken(e.to_string()))?;
            return Ok(data.claims);
        }

        Err(AuthError::InvalidToken(
            "Invalid or expired token".to_string(),
        ))
    }

    async fn get_jwks(&self, url: &str) -> Result<JwkSet, AuthError> {
        if let Some(cached) = self.jwks.read().await.as_ref() {
            return Ok(cached.clone());
        }
        let jwks: JwkSet = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| AuthError::InvalidToken(e.to_string()))?
            .json()
            .await
            .map_err(|e| AuthError::InvalidToken(e.to_string()))?;
        *self.jwks.write().await = Some(jwks.clone());
        Ok(jwks)
    }

    pub fn generate_api_key(prefix: &str) -> String {
        format!("{}{}", prefix, Uuid::now_v7().simple())
    }
}

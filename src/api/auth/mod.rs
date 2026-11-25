use std::sync::Arc;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::{
    extract::{FromRequestParts, Request},
    http::request::Parts,
    TypedHeader,
};
use axum_extra::headers::{authorization::Bearer, Authorization};
use jsonwebtoken::{decode, decode_header, jwk::JwkSet, Algorithm, DecodingKey, TokenData, Validation};
use oauth2::{
    basic::BasicClient, AuthUrl, ClientId, ClientSecret, CsrfToken, RedirectUrl, Scope, TokenUrl,
};
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};
use uuid::Uuid;

use crate::api::auth::api_keys::ApiKeyStore;
use crate::api::auth::jwt::JwtConfig;

/// Authentication service
pub struct AuthService {
    jwt_auth: JwtAuth,
    api_key_auth: ApiKeyAuth,
    oauth2_client: Option<BasicClient>,
}

impl AuthService {
    pub fn new(config: AuthConfig) -> Self {
        let jwt_auth = JwtAuth::new(config.jwt);
        let api_key_auth = ApiKeyAuth::new(config.api_keys);
        let oauth2_client = config.oauth2.map(|c| {
            BasicClient::new(
                ClientId::new(c.client_id),
                Some(ClientSecret::new(c.client_secret)),
                AuthUrl::new(c.auth_url).unwrap(),
                Some(TokenUrl::new(c.token_url).unwrap()),
            )
            .set_redirect_uri(RedirectUrl::new(c.redirect_url).unwrap())
        });

        Self {
            jwt_auth,
            api_key_auth,
            oauth2_client,
        }
    }

    pub fn jwt_auth(&self) -> &JwtAuth {
        &self.jwt_auth
    }

    pub fn api_key_auth(&self) -> &ApiKeyAuth {
        &self.api_key_auth
    }

    pub fn oauth2_client(&self) -> Option<&BasicClient> {
        self.oauth2_client.as_ref()
    }
}

/// Authentication configuration
#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub jwt: JwtConfig,
    pub api_keys: ApiKeyConfig,
    pub oauth2: Option<OAuth2Config>,
}

/// JWT configuration
#[derive(Debug, Clone)]
pub struct JwtConfig {
    pub issuer: String,
    pub audience: String,
    pub jwks_url: String,
    pub algorithm: Algorithm,
    pub leeway: Duration,
}

/// API key configuration
#[derive(Debug, Clone)]
pub struct ApiKeyConfig {
    pub prefix_live: String,
    pub prefix_test: String,
    pub hash_cost: u32,
    pub default_scopes: Vec<String>,
}

/// OAuth2 configuration
#[derive(Debug, Clone)]
pub struct OAuth2Config {
    pub client_id: String,
    pub client_secret: String,
    pub auth_url: String,
    pub token_url: String,
    pub redirect_url: String,
    pub scopes: Vec<String>,
}

/// JWT authentication handler
pub struct JwtAuth {
    config: JwtConfig,
    jwks: Arc<tokio::sync::RwLock<Option<JwkSet>>>,
    client: reqwest::Client,
}

impl JwtAuth {
    pub fn new(config: JwtConfig) -> Self {
        Self {
            config,
            jwks: Arc::new(tokio::sync::RwLock::new(None)),
            client: reqwest::Client::new(),
        }
    }

    /// Validate a JWT token and return claims
    pub async fn validate_token(&self, token: &str) -> Result<JwtClaims, JwtError> {
        // Fetch JWKS if not cached
        let jwks = self.get_jwks().await?;

        // Decode header to get key ID
        let header = decode_header(token)?;
        let kid = header.kid.ok_or(JwtError::MissingKeyId)?;

        // Find matching key
        let jwk = jwks.find(&kid).ok_or(JwtError::KeyNotFound)?;

        // Create decoding key
        let decoding_key = DecodingKey::from_jwk(jwk)?;

        // Validate token
        let mut validation = Validation::new(self.config.algorithm);
        validation.set_issuer(&[&self.config.issuer]);
        validation.set_audience(&[&self.config.audience]);
        validation.leeway = self.config.leeway.as_secs();

        let token_data: TokenData<JwtClaims> = decode(token, &decoding_key, &validation)?;
        Ok(token_data.claims)
    }

    /// Get or fetch JWKS
    async fn get_jwks(&self) -> Result<JwkSet, JwtError> {
        let mut jwks_guard = self.jwks.write().await;
        if jwks_guard.is_none() {
            let jwks = self.fetch_jwks().await?;
            *jwks_guard = Some(jwks);
        }
        Ok(jwks_guard.as_ref().unwrap().clone())
    }

    /// Fetch JWKS from URL
    async fn fetch_jwks(&self) -> Result<JwkSet, JwtError> {
        let response = self.client.get(&self.config.jwks_url).send().await?;
        let jwks: JwkSet = response.json().await?;
        Ok(jwks)
    }

    /// Create a new JWT token (for testing/internal use)
    pub fn create_token(&self, claims: JwtClaims, encoding_key: &jsonwebtoken::EncodingKey) -> Result<String, JwtError> {
        let header = jsonwebtoken::Header::new(self.config.algorithm);
        jsonwebtoken::encode(&header, &claims, encoding_key).map_err(JwtError::from)
    }
}

/// JWT claims
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,           // Subject (user ID)
    pub iss: String,           // Issuer
    pub aud: String,           // Audience
    pub exp: usize,            // Expiration time
    pub iat: usize,            // Issued at
    pub nbf: Option<usize>,    // Not before
    pub jti: String,           // JWT ID
    pub scopes: Vec<String>,   // Scopes/permissions
    pub tenant_id: Option<String>,
    pub roles: Vec<String>,
}

impl JwtClaims {
    pub fn new(sub: String, scopes: Vec<String>, ttl: Duration) -> Self {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() as usize;
        Self {
            sub,
            iss: "quanteon".to_string(),
            aud: "quanteon-api".to_string(),
            exp: now + ttl.as_secs() as usize,
            iat: now,
            nbf: Some(now),
            jti: Uuid::now_v7().to_string(),
            scopes,
            tenant_id: None,
            roles: vec![],
        }
    }

    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope || s == "*")
    }

    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r == role || r == "admin")
    }
}

/// API key authentication handler
pub struct ApiKeyAuth {
    store: Arc<ApiKeyStore>,
    config: ApiKeyConfig,
}

impl ApiKeyAuth {
    pub fn new(config: ApiKeyConfig) -> Self {
        Self {
            store: Arc::new(ApiKeyStore::new(config.hash_cost)),
            config,
        }
    }

    /// Validate an API key
    pub async fn validate_key(&self, key: &str) -> Result<ApiKeyInfo, ApiKeyError> {
        // Check prefix
        let is_live = key.starts_with(&self.config.prefix_live);
        let is_test = key.starts_with(&self.config.prefix_test);

        if !is_live && !is_test {
            return Err(ApiKeyError::InvalidPrefix);
        }

        // Hash the key and look up
        let key_hash = self.hash_key(key);
        let key_info = self.store.get(&key_hash).await
            .ok_or(ApiKeyError::NotFound)?;

        // Check expiration
        if let Some(expires_at) = key_info.expires_at {
            if chrono::Utc::now() > expires_at {
                return Err(ApiKeyError::Expired);
            }
        }

        // Check if revoked
        if key_info.revoked {
            return Err(ApiKeyError::Revoked);
        }

        // Update last used
        self.store.update_last_used(&key_hash).await;

        Ok(key_info)
    }

    /// Create a new API key
    pub async fn create_key(&self, request: CreateApiKeyRequest) -> Result<CreateApiKeyResponse, ApiKeyError> {
        let prefix = if request.is_live { &self.config.prefix_live } else { &self.config.prefix_test };
        let raw_key = format!("{}_{}", prefix, Uuid::now_v7().simple());
        let key_hash = self.hash_key(&raw_key);

        let key_info = ApiKeyInfo {
            key_id: Uuid::now_v7(),
            key_hash: key_hash.clone(),
            name: request.name,
            scopes: request.scopes.unwrap_or_else(|| self.config.default_scopes.clone()),
            is_live,
            created_at: chrono::Utc::now(),
            expires_at: request.expires_at,
            revoked: false,
            last_used_at: None,
        };

        self.store.insert(key_hash, key_info.clone()).await;

        Ok(CreateApiKeyResponse {
            key: raw_key,
            key_info,
        })
    }

    /// Revoke an API key
    pub async fn revoke_key(&self, key_id: Uuid) -> Result<(), ApiKeyError> {
        self.store.revoke(key_id).await
    }

    fn hash_key(&self, key: &str) -> String {
        use bcrypt::Bcrypt;
        bcrypt::hash(key, self.config.hash_cost).unwrap()
    }

    fn is_live(&self, key: &str) -> bool {
        key.starts_with(&self.config.prefix_live)
    }
}

/// API key info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeyInfo {
    pub key_id: Uuid,
    pub key_hash: String,
    pub name: String,
    pub scopes: Vec<String>,
    pub is_live: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
    pub revoked: bool,
    pub last_used_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl ApiKeyInfo {
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope || s == "*")
    }
}

/// Create API key request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateApiKeyRequest {
    pub name: String,
    pub scopes: Option<Vec<String>>,
    pub is_live: bool,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Create API key response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateApiKeyResponse {
    pub key: String, // Only returned once!
    pub key_info: ApiKeyInfo,
}

/// API key errors
#[derive(Debug, thiserror::Error)]
pub enum ApiKeyError {
    #[error("Invalid API key prefix")]
    InvalidPrefix,
    #[error("API key not found")]
    NotFound,
    #[error("API key expired")]
    Expired,
    #[error("API key revoked")]
    Revoked,
    #[error("Insufficient scopes")]
    InsufficientScopes,
    #[error("Store error: {0}")]
    StoreError(String),
}

/// API key store (in-memory, replace with Redis/database for production)
mod api_keys {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;
    use tokio::sync::RwLock;

    pub struct ApiKeyStore {
        inner: Arc<RwLock<HashMap<String, ApiKeyInfo>>>,
        by_id: Arc<RwLock<HashMap<Uuid, String>>>,
    }

    impl ApiKeyStore {
        pub fn new(_hash_cost: u32) -> Self {
            Self {
                inner: Arc::new(RwLock::new(HashMap::new())),
                by_id: Arc::new(RwLock::new(HashMap::new())),
            }
        }

        pub async fn get(&self, key_hash: &str) -> Option<ApiKeyInfo> {
            self.inner.read().await.get(key_hash).cloned()
        }

        pub async fn insert(&self, key_hash: String, key_info: ApiKeyInfo) {
            let key_id = key_info.key_id;
            self.inner.write().await.insert(key_hash.clone(), key_info);
            self.by_id.write().await.insert(key_id, key_hash);
        }

        pub async fn revoke(&self, key_id: Uuid) -> Result<(), ApiKeyError> {
            let mut by_id = self.by_id.write().await;
            let key_hash = by_id.remove(&key_id).ok_or(ApiKeyError::NotFound)?;
            self.inner.write().await.remove(&key_hash);
            Ok(())
        }

        pub async fn update_last_used(&self, key_hash: &str) {
            if let Some(info) = self.inner.write().await.get_mut(key_hash) {
                info.last_used_at = Some(chrono::Utc::now());
            }
        }
    }
}

/// JWT errors
#[derive(Debug, thiserror::Error)]
pub enum JwtError {
    #[error("Missing key ID in token header")]
    MissingKeyId,
    #[error("Key not found in JWKS")]
    KeyNotFound,
    #[error("JWT validation failed: {0}")]
    ValidationFailed(String),
    #[error("JWKS fetch failed: {0}")]
    JwksFetchFailed(String),
    #[error("JSON Web Key error: {0}")]
    JwkError(String),
    #[error("Token creation failed: {0}")]
    TokenCreationFailed(String),
}

impl From<jsonwebtoken::errors::Error> for JwtError {
    fn from(e: jsonwebtoken::errors::Error) -> Self {
        JwtError::ValidationFailed(e.to_string())
    }
}

impl From<reqwest::Error> for JwtError {
    fn from(e: reqwest::Error) -> Self {
        JwtError::JwksFetchFailed(e.to_string())
    }
}

impl From<jsonwebtoken::jwk::JwkError> for JwtError {
    fn from(e: jsonwebtoken::jwk::JwkError) -> Self {
        JwtError::JwkError(e.to_string())
    }
}

/// OAuth2 handler
pub mod oauth2 {
    use super::*;
    use oauth2::{AuthorizationCode, PkceCodeChallenge, PkceCodeVerifier, TokenResponse};

    /// OAuth2 flow state
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct OAuth2State {
        pub csrf_token: CsrfToken,
        pub pkce_verifier: Option<PkceCodeVerifier>,
        pub redirect_url: String,
        pub scopes: Vec<String>,
        pub created_at: chrono::DateTime<chrono::Utc>,
    }

    /// Generate authorization URL with PKCE
    pub fn generate_auth_url(
        client: &BasicClient,
        scopes: Vec<String>,
        pkce: bool,
    ) -> (String, OAuth2State) {
        let (pkce_challenge, pkce_verifier) = if pkce {
            let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
            (Some(challenge), Some(verifier))
        } else {
            (None, None)
        };

        let mut auth_request = client
            .authorize_url(CsrfToken::new_random)
            .add_scopes(scopes.iter().map(|s| Scope::new(s.clone())).collect());

        if let Some(challenge) = pkce_challenge {
            auth_request = auth_request.set_pkce_challenge(challenge);
        }

        let (auth_url, csrf_token) = auth_request.url();

        let state = OAuth2State {
            csrf_token,
            pkce_verifier,
            redirect_url: client.redirect_uri().to_string(),
            scopes,
            created_at: chrono::Utc::now(),
        };

        (auth_url.to_string(), state)
    }

    /// Exchange authorization code for tokens
    pub async fn exchange_code(
        client: &BasicClient,
        code: String,
        state: OAuth2State,
    ) -> Result<oauth2::StandardTokenResponse, oauth2::RequestTokenError> {
        let code = AuthorizationCode::new(code);

        let mut token_request = client.exchange_code(code);

        if let Some(verifier) = state.pkce_verifier {
            token_request = token_request.set_pkce_verifier(verifier);
        }

        token_request.request_async(oauth2::reqwest::async_http_client).await
    }
}

// Extractor for JWT claims
#[async_trait]
impl<S> FromRequestParts<S> for JwtClaims
where
    S: Send + Sync,
{
    type Rejection = crate::api::rest::middleware::ProblemDetailsResponse;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let auth_header = TypedHeader::<Authorization<Bearer>>::from_request_parts(parts, _state).await
            .map_err(|_| crate::api::rest::middleware::ProblemDetailsResponse::new(
                axum::http::StatusCode::UNAUTHORIZED,
                "Unauthorized",
                "Missing or invalid Authorization header",
                "unauthorized",
            ))?;

        // In a real implementation, you'd get the JwtAuth from state
        // For now, return an error indicating auth needs to be configured
        Err(crate::api::rest::middleware::ProblemDetailsResponse::new(
            axum::http::StatusCode::UNAUTHORIZED,
            "Unauthorized",
            "JWT authentication not configured",
            "auth_not_configured",
        ))
    }
}

// Extractor for API key
#[async_trait]
impl<S> FromRequestParts<S> for ApiKeyInfo
where
    S: Send + Sync,
{
    type Rejection = crate::api::rest::middleware::ProblemDetailsResponse;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let api_key = parts
            .headers
            .get("X-API-Key")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| crate::api::rest::middleware::ProblemDetailsResponse::new(
                axum::http::StatusCode::UNAUTHORIZED,
                "Unauthorized",
                "Missing X-API-Key header",
                "missing_api_key",
            ))?;

        // In a real implementation, you'd get the ApiKeyAuth from state
        Err(crate::api::rest::middleware::ProblemDetailsResponse::new(
            axum::http::StatusCode::UNAUTHORIZED,
            "Unauthorized",
            "API key authentication not configured",
            "auth_not_configured",
        ))
    }
}

// Re-export
pub use self::api_keys::ApiKeyStore;
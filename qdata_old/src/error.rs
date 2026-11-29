//! Error types for the data ingestion layer.

use thiserror::Error;

/// Result type for data ingestion operations.
pub type Result<T> = std::result::Result<T, DataError>;

/// Errors that can occur during data ingestion.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DataError {
    /// Provider-specific error with provider name and message.
    #[error("Provider '{provider}': {message}")]
    ProviderError {
        /// Name of the provider that generated the error.
        provider: String,
        /// Error message from the provider.
        message: String,
    },

    /// HTTP request error.
    #[error("HTTP error: {status} - {message}")]
    HttpError {
        /// HTTP status code.
        status: u16,
        /// Error message.
        message: String,
    },

    /// Network/connection error.
    #[error("Network error: {0}")]
    NetworkError(String),

    /// WebSocket error.
    #[error("WebSocket error: {0}")]
    WebSocketError(String),

    /// Rate limit exceeded.
    #[error("Rate limit exceeded for provider '{provider}': {limit} requests per {window}")]
    RateLimitExceeded {
        /// Provider name.
        provider: String,
        /// Request limit.
        limit: u32,
        /// Time window description.
        window: String,
    },

    /// Authentication error.
    #[error("Authentication failed for provider '{provider}': {message}")]
    AuthenticationError {
        /// Provider name.
        provider: String,
        /// Error message.
        message: String,
    },

    /// Invalid symbol or instrument.
    #[error("Invalid symbol '{symbol}' for provider '{provider}': {message}")]
    InvalidSymbol {
        /// Provider name.
        provider: String,
        /// Symbol that was invalid.
        symbol: String,
        /// Error message.
        message: String,
    },

    /// Data parsing error.
    #[error("Failed to parse data from provider '{provider}': {message}")]
    ParseError {
        /// Provider name.
        provider: String,
        /// Error message.
        message: String,
    },

    /// Data validation error.
    #[error("Data validation failed: {0}")]
    ValidationError(String),

    /// Storage error.
    #[error("Storage error: {0}")]
    StorageError(String),

    /// Configuration error.
    #[error("Configuration error: {0}")]
    ConfigError(String),

    /// Pagination error.
    #[error("Pagination error: {0}")]
    PaginationError(String),

    /// Timeout error.
    #[error("Request timeout after {seconds}s for provider '{provider}'")]
    Timeout {
        /// Provider name.
        provider: String,
        /// Timeout in seconds.
        seconds: u64,
    },

    /// Retry exhausted error.
    #[error("Max retries ({max_retries}) exceeded for provider '{provider}': {last_error}")]
    RetryExhausted {
        /// Provider name.
        provider: String,
        /// Maximum retries attempted.
        max_retries: u32,
        /// Last error message.
        last_error: String,
    },

    /// Unsupported operation.
    #[error("Operation '{operation}' not supported by provider '{provider}'")]
    UnsupportedOperation {
        /// Provider name.
        provider: String,
        /// Operation name.
        operation: String,
    },

    /// Data gap detected.
    #[error("Data gap detected: {0}")]
    DataGap(String),

    /// Invalid time range.
    #[error("Invalid time range: {0}")]
    InvalidTimeRange(String),

    /// Insufficient data.
    #[error("Insufficient data: {0}")]
    InsufficientData(String),

    /// Serialization/deserialization error.
    #[error("Serialization error: {0}")]
    SerializationError(String),

    /// IO error.
    #[error("IO error: {0}")]
    IoError(String),

    /// Internal error.
    #[error("Internal error: {0}")]
    InternalError(String),
}

impl DataError {
    /// Create a provider error.
    pub fn provider<S: Into<String>>(provider: S, message: S) -> Self {
        Self::ProviderError {
            provider: provider.into(),
            message: message.into(),
        }
    }

    /// Create an HTTP error.
    pub fn http<S: Into<String>>(status: u16, message: S) -> Self {
        Self::HttpError {
            status,
            message: message.into(),
        }
    }

    /// Create a network error.
    pub fn network<S: Into<String>>(message: S) -> Self {
        Self::NetworkError(message.into())
    }

    /// Create a rate limit error.
    pub fn rate_limit<S: Into<String>>(provider: S, limit: u32, window: S) -> Self {
        Self::RateLimitExceeded {
            provider: provider.into(),
            limit,
            window: window.into(),
        }
    }

    /// Create an authentication error.
    pub fn auth<S: Into<String>>(provider: S, message: S) -> Self {
        Self::AuthenticationError {
            provider: provider.into(),
            message: message.into(),
        }
    }

    /// Create an invalid symbol error.
    pub fn invalid_symbol<S: Into<String>>(provider: S, symbol: S, message: S) -> Self {
        Self::InvalidSymbol {
            provider: provider.into(),
            symbol: symbol.into(),
            message: message.into(),
        }
    }

    /// Create a parse error.
    pub fn parse<S: Into<String>>(provider: S, message: S) -> Self {
        Self::ParseError {
            provider: provider.into(),
            message: message.into(),
        }
    }

    /// Create a validation error.
    pub fn validation<S: Into<String>>(message: S) -> Self {
        Self::ValidationError(message.into())
    }

    /// Create a timeout error.
    pub fn timeout<S: Into<String>>(provider: S, seconds: u64) -> Self {
        Self::Timeout {
            provider: provider.into(),
            seconds,
        }
    }

    /// Create a retry exhausted error.
    pub fn retry_exhausted<S: Into<String>>(provider: S, max_retries: u32, last_error: S) -> Self {
        Self::RetryExhausted {
            provider: provider.into(),
            max_retries,
            last_error: last_error.into(),
        }
    }

    /// Create an unsupported operation error.
    pub fn unsupported<S: Into<String>>(provider: S, operation: S) -> Self {
        Self::UnsupportedOperation {
            provider: provider.into(),
            operation: operation.into(),
        }
    }

    /// Check if the error is retryable.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::NetworkError(_)
                | Self::Timeout { .. }
                | Self::HttpError { status, .. } if *status >= 500 || *status == 429
        )
    }

    /// Check if the error is a rate limit error.
    pub fn is_rate_limit(&self) -> bool {
        matches!(self, Self::RateLimitExceeded { .. })
            || matches!(self, Self::HttpError { status, .. } if *status == 429)
    }
}

impl From<reqwest::Error> for DataError {
    fn from(err: reqwest::Error) -> Self {
        if err.is_timeout() {
            Self::NetworkError(format!("Request timeout: {}", err))
        } else if err.is_connect() {
            Self::NetworkError(format!("Connection error: {}", err))
        } else if let Some(status) = err.status() {
            Self::HttpError {
                status: status.as_u16(),
                message: err.to_string(),
            }
        } else {
            Self::NetworkError(err.to_string())
        }
    }
}

impl From<tokio_tungstenite::tungstenite::Error> for DataError {
    fn from(err: tokio_tungstenite::tungstenite::Error) -> Self {
        Self::WebSocketError(err.to_string())
    }
}

impl From<serde_json::Error> for DataError {
    fn from(err: serde_json::Error) -> Self {
        Self::SerializationError(err.to_string())
    }
}

impl From<std::io::Error> for DataError {
    fn from(err: std::io::Error) -> Self {
        Self::IoError(err.to_string())
    }
}

impl From<sqlx::Error> for DataError {
    fn from(err: sqlx::Error) -> Self {
        Self::StorageError(err.to_string())
    }
}

impl From<redis::RedisError> for DataError {
    fn from(err: redis::RedisError) -> Self {
        Self::StorageError(err.to_string())
    }
}
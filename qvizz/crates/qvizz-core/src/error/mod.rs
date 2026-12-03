//! Canonical error architecture for QVizz.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Unified error type across the QVizz ecosystem.
#[derive(Debug, Error)]
pub enum VizError {
    /// Configuration parsing, versioning, or structural error.
    #[error("Configuration error: {0}")]
    Config(#[from] ConfigError),

    /// Input data or specification validation error.
    #[error("Validation error: {0}")]
    Validation(#[from] ValidationError),

    /// Data adapter transformation error.
    #[error("Adapter error: {0}")]
    Adapter(#[from] AdapterError),

    /// Chart rendering error.
    #[error("Render error: {0}")]
    Render(#[from] RenderError),

    /// Backend capability or execution error.
    #[error("Backend error: {0}")]
    Backend(#[from] BackendError),

    /// Theme lookup or resolution error.
    #[error("Theme error: {0}")]
    Theme(#[from] ThemeError),

    /// Palette lookup or validation error.
    #[error("Palette error: {0}")]
    Palette(#[from] PaletteError),

    /// Registry lookup or duplicate registration error.
    #[error("Registry error: {0}")]
    Registry(#[from] RegistryError),

    /// I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Configuration errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum ConfigError {
    /// Failed to parse JSON configuration.
    #[error("Invalid JSON config: {0}")]
    JsonParse(String),

    /// Failed to parse TOML configuration.
    #[error("Invalid TOML config: {0}")]
    TomlParse(String),

    /// Failed to serialize configuration.
    #[error("Config serialization failed: {0}")]
    Serialize(String),

    /// Unsupported configuration schema version.
    #[error("Unsupported config version '{found}'; expected '{expected}'")]
    UnsupportedVersion { expected: String, found: String },

    /// Missing or invalid configuration field.
    #[error("Invalid config field '{field}': {message}")]
    InvalidField { field: String, message: String },
}

/// Validation errors for configs, mappings, and datasets.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum ValidationError {
    /// Required field is missing.
    #[error("Missing required field: {0}")]
    MissingField(String),

    /// Dataset is empty when observations are required.
    #[error("Empty dataset: {0}")]
    EmptyData(String),

    /// Dimension or length mismatch.
    #[error("Dimension mismatch: {0}")]
    DimensionMismatch(String),

    /// Invalid numeric value (e.g., all NaN/Inf, negative bins).
    #[error("Invalid numeric value for '{field}': {message}")]
    InvalidNumeric { field: String, message: String },

    /// Referenced column or series does not exist in ChartData.
    #[error("Missing column or series '{name}'")]
    MissingColumn { name: String },
}

/// Adapter errors when converting upstream Quanteon types into `ChartData`.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum AdapterError {
    /// Source data is empty or malformed.
    #[error("Invalid source data: {0}")]
    InvalidSource(String),

    /// Required metadata or timestamp is missing.
    #[error("Missing metadata: {0}")]
    MissingMetadata(String),

    /// Numeric conversion or precision overflow.
    #[error("Conversion failed: {0}")]
    ConversionFailed(String),

    /// Unsupported upstream type or variant.
    #[error("Unsupported source type: {0}")]
    UnsupportedType(String),
}

/// Rendering pipeline errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum RenderError {
    /// Chart type is not registered or supported.
    #[error("Unsupported chart type: {0}")]
    UnsupportedChart(String),

    /// Chart specification could not be built.
    #[error("Specification build failed: {0}")]
    SpecBuild(String),

    /// Backend failed during rendering.
    #[error("Backend rendering failed: {0}")]
    BackendFailure(String),
}

/// Backend errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum BackendError {
    /// Requested backend is not available or not compiled in.
    #[error("Backend '{0}' is not available")]
    Unavailable(String),

    /// Backend does not support the requested chart type or output format.
    #[error("Backend '{backend}' does not support feature '{feature}'")]
    UnsupportedFeature { backend: String, feature: String },

    /// Dataset exceeds backend tested/configured limits.
    #[error("Data size {size} exceeds backend '{backend}' limit {limit}")]
    DataLimitExceeded {
        backend: String,
        size: usize,
        limit: usize,
    },

    /// Fallback failed because no compatible backend was found.
    #[error("No compatible fallback backend found: {0}")]
    FallbackFailed(String),
}

/// Theme errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum ThemeError {
    /// Unknown theme name.
    #[error("Unknown theme: {0}")]
    UnknownTheme(String),

    /// Invalid color or token value.
    #[error("Invalid theme token '{token}': {message}")]
    InvalidToken { token: String, message: String },
}

/// Palette errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum PaletteError {
    /// Unknown palette name.
    #[error("Unknown palette: {0}")]
    UnknownPalette(String),

    /// Palette kind mismatch (e.g., sequential palette used for categorical).
    #[error("Palette '{name}' kind mismatch: expected {expected}, found {found}")]
    KindMismatch {
        name: String,
        expected: String,
        found: String,
    },

    /// Category count exceeded palette size under strict overflow policy.
    #[error("Category count {count} exceeds palette '{name}' size {capacity}")]
    CategoryOverflow {
        name: String,
        count: usize,
        capacity: usize,
    },

    /// Invalid color string.
    #[error("Invalid color '{0}'")]
    InvalidColor(String),
}

/// Registry errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum RegistryError {
    /// Duplicate registration attempted.
    #[error("Duplicate {kind} registration: '{key}'")]
    Duplicate { kind: String, key: String },

    /// Item not found in registry.
    #[error("{kind} not found: '{key}'")]
    NotFound { kind: String, key: String },
}

/// Structured, serializable error payload for CLI, Python, and WASM FFI boundaries.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ErrorPayload {
    /// Machine-readable error category.
    pub category: String,
    /// Human-readable error message.
    pub message: String,
}

impl VizError {
    /// Convert any `VizError` into a structured, serializable payload.
    pub fn to_payload(&self) -> ErrorPayload {
        let category = match self {
            VizError::Config(_) => "config",
            VizError::Validation(_) => "validation",
            VizError::Adapter(_) => "adapter",
            VizError::Render(_) => "render",
            VizError::Backend(_) => "backend",
            VizError::Theme(_) => "theme",
            VizError::Palette(_) => "palette",
            VizError::Registry(_) => "registry",
            VizError::Io(_) => "io",
        };
        ErrorPayload {
            category: category.to_string(),
            message: self.to_string(),
        }
    }
}

/// Convenience result alias for QVizz operations.
pub type Result<T> = std::result::Result<T, VizError>;

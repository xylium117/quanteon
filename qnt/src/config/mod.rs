//! Layered configuration management with profiles and env overrides (Figment)

use crate::cli::args::GlobalArgs;
use chrono::{DateTime, Utc};
use figment::{
    providers::{Env, Format, Serialized, Toml},
    Figment,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Failed to load configuration: {0}")]
    Load(String),

    #[error("Invalid configuration key '{0}': {1}")]
    InvalidKey(String, String),

    #[error("Profile '{0}' not found")]
    ProfileNotFound(String),

    #[error("Profile '{0}' already exists")]
    ProfileExists(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub active_profile: String,
    pub default_output: String,
    pub log_level: String,
    pub parallelism: usize,
    pub data: DataSettings,
    pub portfolio: PortfolioSettings,
    pub backtest: BacktestSettings,
    pub experiment: ExperimentSettings,
    pub report: ReportSettings,
    pub telemetry: TelemetrySettings,
    pub extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DataSettings {
    pub default_provider: String,
    pub default_storage: String,
    pub cache_ttl_seconds: u64,
    pub yahoo_timeout_ms: u64,
    pub alpha_vantage_key: Option<String>,
    pub polygon_key: Option<String>,
    pub twelve_data_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PortfolioSettings {
    pub default_method: String,
    pub risk_free_rate: f64,
    pub max_weight: f64,
    pub min_weight: f64,
    pub rebalance_frequency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BacktestSettings {
    pub initial_capital: f64,
    pub commission_bps: f64,
    pub slippage_bps: f64,
    pub execution_model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ExperimentSettings {
    pub store_backend: String,
    pub auto_git_log: bool,
    pub remote_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportSettings {
    pub default_theme: String,
    pub palette: String,
    pub embed_charts: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TelemetrySettings {
    pub enabled: bool,
    pub otlp_endpoint: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            active_profile: "default".to_string(),
            default_output: "table".to_string(),
            log_level: "info".to_string(),
            parallelism: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4),
            data: DataSettings::default(),
            portfolio: PortfolioSettings::default(),
            backtest: BacktestSettings::default(),
            experiment: ExperimentSettings::default(),
            report: ReportSettings::default(),
            telemetry: TelemetrySettings::default(),
            extra: BTreeMap::new(),
        }
    }
}

impl Default for DataSettings {
    fn default() -> Self {
        Self {
            default_provider: "yahoo".to_string(),
            default_storage: "memory".to_string(),
            cache_ttl_seconds: 3600,
            yahoo_timeout_ms: 10_000,
            alpha_vantage_key: None,
            polygon_key: None,
            twelve_data_key: None,
        }
    }
}

impl Default for PortfolioSettings {
    fn default() -> Self {
        Self {
            default_method: "mean-variance".to_string(),
            risk_free_rate: 0.04,
            max_weight: 1.0,
            min_weight: 0.0,
            rebalance_frequency: "monthly".to_string(),
        }
    }
}

impl Default for BacktestSettings {
    fn default() -> Self {
        Self {
            initial_capital: 100_000.0,
            commission_bps: 5.0,
            slippage_bps: 2.0,
            execution_model: "realistic".to_string(),
        }
    }
}

impl Default for ExperimentSettings {
    fn default() -> Self {
        Self {
            store_backend: "local".to_string(),
            auto_git_log: true,
            remote_url: None,
        }
    }
}

impl Default for ReportSettings {
    fn default() -> Self {
        Self {
            default_theme: "light".to_string(),
            palette: "okabe-ito".to_string(),
            embed_charts: true,
        }
    }
}

impl Default for TelemetrySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            otlp_endpoint: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub description: String,
    pub is_default: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub config: Config,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileStore {
    pub active: String,
    pub default: String,
    pub profiles: BTreeMap<String, Profile>,
}

pub struct ConfigManager {
    global_dir: PathBuf,
    global_config_path: PathBuf,
    profiles_path: PathBuf,
}

impl ConfigManager {
    pub fn new() -> crate::Result<Self> {
        let global_dir = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".quanteon");
        let global_config_path = global_dir.join("config.toml");
        let profiles_path = global_dir.join("profiles.toml");
        Ok(Self {
            global_dir,
            global_config_path,
            profiles_path,
        })
    }

    pub fn global_config_path(&self) -> &PathBuf {
        &self.global_config_path
    }

    pub fn project_config_path(&self) -> Option<PathBuf> {
        let cwd = std::env::current_dir().ok()?;
        for candidate in ["quanteon.toml", ".qnt.toml", "qnt.toml"] {
            let p = cwd.join(candidate);
            if p.exists() {
                return Some(p);
            }
        }
        None
    }

    pub fn profiles_path(&self) -> &PathBuf {
        &self.profiles_path
    }

    /// Layered config: defaults < global < profile < project < env < CLI --set
    pub fn load(&self, global: &GlobalArgs) -> crate::Result<Config> {
        let mut figment = Figment::from(Serialized::defaults(Config::default()));

        if self.global_config_path.exists() {
            figment = figment.merge(Toml::file(&self.global_config_path));
        }

        // Load profile if specified or active in profiles.toml
        let store = self.load_profiles_store().unwrap_or_default();
        let profile_name = global
            .profile
            .clone()
            .or_else(|| {
                if !store.active.is_empty() {
                    Some(store.active.clone())
                } else if !store.default.is_empty() {
                    Some(store.default.clone())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| "default".to_string());

        if let Some(prof) = store.profiles.get(&profile_name) {
            figment = figment.merge(Serialized::defaults(&prof.config));
        }

        if let Some(explicit) = &global.config {
            figment = figment.merge(Toml::file(explicit));
        } else if let Some(proj) = self.project_config_path() {
            figment = figment.merge(Toml::file(proj));
        }

        figment = figment.merge(Env::prefixed("QUANTEON_").split("__"));

        let mut cfg: Config = figment
            .extract()
            .map_err(|e| ConfigError::Load(e.to_string()))?;
        cfg.active_profile = profile_name;

        // Apply --set overrides
        for (k, v) in &global.set {
            Self::apply_override(&mut cfg, k, v)?;
        }

        Ok(cfg)
    }

    pub fn apply_override(cfg: &mut Config, key: &str, value: &str) -> crate::Result<()> {
        match key {
            "log_level" => cfg.log_level = value.to_string(),
            "default_output" => cfg.default_output = value.to_string(),
            "parallelism" => {
                cfg.parallelism = value
                    .parse()
                    .map_err(|_| ConfigError::InvalidKey(key.into(), "expected usize".into()))?;
            }
            "data.default_provider" => cfg.data.default_provider = value.to_string(),
            "data.default_storage" => cfg.data.default_storage = value.to_string(),
            "data.cache_ttl_seconds" => {
                cfg.data.cache_ttl_seconds = value
                    .parse()
                    .map_err(|_| ConfigError::InvalidKey(key.into(), "expected u64".into()))?;
            }
            "data.alpha_vantage_key" => cfg.data.alpha_vantage_key = Some(value.to_string()),
            "data.polygon_key" => cfg.data.polygon_key = Some(value.to_string()),
            "data.twelve_data_key" => cfg.data.twelve_data_key = Some(value.to_string()),
            "portfolio.default_method" => cfg.portfolio.default_method = value.to_string(),
            "portfolio.risk_free_rate" => {
                cfg.portfolio.risk_free_rate = value
                    .parse()
                    .map_err(|_| ConfigError::InvalidKey(key.into(), "expected f64".into()))?;
            }
            "backtest.initial_capital" => {
                cfg.backtest.initial_capital = value
                    .parse()
                    .map_err(|_| ConfigError::InvalidKey(key.into(), "expected f64".into()))?;
            }
            "backtest.commission_bps" => {
                cfg.backtest.commission_bps = value
                    .parse()
                    .map_err(|_| ConfigError::InvalidKey(key.into(), "expected f64".into()))?;
            }
            "report.default_theme" => cfg.report.default_theme = value.to_string(),
            "report.palette" => cfg.report.palette = value.to_string(),
            _ => {
                let parsed = serde_json::from_str(value)
                    .unwrap_or_else(|_| serde_json::Value::String(value.to_string()));
                cfg.extra.insert(key.to_string(), parsed);
            }
        }
        Ok(())
    }

    pub fn save_global(&self, cfg: &Config) -> crate::Result<()> {
        std::fs::create_dir_all(&self.global_dir)?;
        let content = toml::to_string_pretty(cfg)
            .map_err(|e| ConfigError::Load(e.to_string()))?;
        std::fs::write(&self.global_config_path, content)?;
        Ok(())
    }

    pub fn load_profiles_store(&self) -> crate::Result<ProfileStore> {
        if !self.profiles_path.exists() {
            let mut profiles = BTreeMap::new();
            let now = Utc::now();
            profiles.insert(
                "default".to_string(),
                Profile {
                    name: "default".to_string(),
                    description: "Default Quanteon profile".to_string(),
                    is_default: true,
                    created_at: now,
                    updated_at: now,
                    config: Config::default(),
                },
            );
            return Ok(ProfileStore {
                active: "default".to_string(),
                default: "default".to_string(),
                profiles,
            });
        }
        let raw = std::fs::read_to_string(&self.profiles_path)?;
        let store: ProfileStore =
            toml::from_str(&raw).map_err(|e| ConfigError::Load(e.to_string()))?;
        Ok(store)
    }

    pub fn save_profiles_store(&self, store: &ProfileStore) -> crate::Result<()> {
        std::fs::create_dir_all(&self.global_dir)?;
        let raw =
            toml::to_string_pretty(store).map_err(|e| ConfigError::Load(e.to_string()))?;
        std::fs::write(&self.profiles_path, raw)?;
        Ok(())
    }

    pub fn validate(cfg: &Config) -> std::result::Result<(), Vec<String>> {
        let mut errs = Vec::new();
        if cfg.parallelism == 0 {
            errs.push("parallelism must be >= 1".to_string());
        }
        if cfg.portfolio.min_weight > cfg.portfolio.max_weight {
            errs.push("portfolio.min_weight cannot exceed portfolio.max_weight".to_string());
        }
        if cfg.backtest.initial_capital <= 0.0 {
            errs.push("backtest.initial_capital must be positive".to_string());
        }
        if !["light", "dark"].contains(&cfg.report.default_theme.as_str()) {
            errs.push("report.default_theme must be 'light' or 'dark'".to_string());
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(errs)
        }
    }

    pub fn json_schema() -> serde_json::Value {
        serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "Quanteon CLI Configuration",
            "type": "object",
            "properties": {
                "active_profile": { "type": "string" },
                "default_output": { "type": "string", "enum": ["table", "json", "csv", "yaml", "toml"] },
                "log_level": { "type": "string", "enum": ["trace", "debug", "info", "warn", "error"] },
                "parallelism": { "type": "integer", "minimum": 1 },
                "data": {
                    "type": "object",
                    "properties": {
                        "default_provider": { "type": "string" },
                        "default_storage": { "type": "string", "enum": ["memory", "parquet", "duckdb"] },
                        "cache_ttl_seconds": { "type": "integer", "minimum": 0 }
                    }
                },
                "portfolio": {
                    "type": "object",
                    "properties": {
                        "default_method": { "type": "string" },
                        "risk_free_rate": { "type": "number" },
                        "max_weight": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                        "min_weight": { "type": "number", "minimum": -1.0, "maximum": 1.0 }
                    }
                },
                "backtest": {
                    "type": "object",
                    "properties": {
                        "initial_capital": { "type": "number", "exclusiveMinimum": 0.0 },
                        "commission_bps": { "type": "number", "minimum": 0.0 },
                        "slippage_bps": { "type": "number", "minimum": 0.0 }
                    }
                }
            }
        })
    }
}

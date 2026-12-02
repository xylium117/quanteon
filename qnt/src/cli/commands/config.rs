//! Config & profile commands (show, get, set, reset, validate, schema, profile, paths, edit)

use crate::config::{Config, ConfigError, ConfigManager, Profile};
use crate::core::Context;
use crate::{CliError, CommandOutput, Result};
use chrono::Utc;
use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};

#[derive(Subcommand, Debug)]
pub enum ConfigCmd {
    /// Show current layered configuration
    Show,

    /// Set configuration value(s) (key=value)
    Set(SetArgs),

    /// Get configuration value by key
    Get(GetArgs),

    /// Reset global configuration to defaults
    Reset,

    /// Validate current configuration
    Validate,

    /// Print JSON Schema for configuration
    Schema,

    /// Manage configuration profiles (list, create, delete, switch, show, set-default)
    Profile(ProfileArgs),

    /// Show config file paths
    Paths,
}

#[derive(Args, Debug)]
pub struct SetArgs {
    /// Key=value pairs
    #[arg(value_name = "KEY=VALUE", num_args = 1.., value_parser = parse_key_value)]
    pub pairs: Vec<(String, String)>,
}

#[derive(Args, Debug)]
pub struct GetArgs {
    /// Dot-separated key (e.g. data.default_provider)
    #[arg(value_name = "KEY")]
    pub key: String,
}

#[derive(Args, Debug)]
pub struct ProfileArgs {
    /// Profile action
    #[arg(value_name = "ACTION", value_enum)]
    pub action: ProfileAction,

    /// Profile name
    #[arg(value_name = "NAME")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum ProfileAction {
    List,
    Create,
    Delete,
    Switch,
    Show,
    SetDefault,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProfileRow {
    pub name: String,
    pub is_active: bool,
    pub is_default: bool,
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ConfigPaths {
    pub global_config: String,
    pub profiles_file: String,
    pub project_config: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ConfigOutput {
    Show(Config),
    Get { key: String, value: serde_json::Value },
    Validate { valid: bool, errors: Vec<String> },
    Schema(serde_json::Value),
    Profiles(Vec<ProfileRow>),
    Paths(ConfigPaths),
}

impl ConfigCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<ConfigOutput>> {
        let fmt = ctx.output_format();
        let mgr = ConfigManager::new()?;
        match self {
            ConfigCmd::Show => Ok(CommandOutput::new(ConfigOutput::Show(ctx.config().clone()))),
            ConfigCmd::Set(args) => {
                let mut cfg = ctx.config().clone();
                for (k, v) in &args.pairs {
                    ConfigManager::apply_override(&mut cfg, k, v)?;
                }
                mgr.save_global(&cfg)?;
                Ok(CommandOutput::new(ConfigOutput::Show(cfg)))
            }
            ConfigCmd::Get(args) => {
                let root = serde_json::to_value(ctx.config())?;
                let mut cur = &root;
                for part in args.key.split('.') {
                    cur = cur.get(part).ok_or_else(|| {
                        ConfigError::InvalidKey(args.key.clone(), "key not found".into())
                    })?;
                }
                Ok(CommandOutput::new(ConfigOutput::Get {
                    key: args.key.clone(),
                    value: cur.clone(),
                }))
            }
            ConfigCmd::Reset => {
                let cfg = Config::default();
                mgr.save_global(&cfg)?;
                Ok(CommandOutput::new(ConfigOutput::Show(cfg)))
            }
            ConfigCmd::Validate => match ConfigManager::validate(ctx.config()) {
                Ok(()) => Ok(CommandOutput::new(ConfigOutput::Validate {
                    valid: true,
                    errors: vec![],
                })),
                Err(errors) => Ok(CommandOutput::new(ConfigOutput::Validate {
                    valid: false,
                    errors,
                })),
            },
            ConfigCmd::Schema => Ok(CommandOutput::new(ConfigOutput::Schema(
                ConfigManager::json_schema(),
            ))),
            ConfigCmd::Profile(args) => Self::profile(&mgr, args).await,
            ConfigCmd::Paths => Ok(CommandOutput::new(ConfigOutput::Paths(ConfigPaths {
                global_config: mgr.global_config_path().display().to_string(),
                profiles_file: mgr.profiles_path().display().to_string(),
                project_config: mgr.project_config_path().map(|p| p.display().to_string()),
            }))),
        }
        .map(|out| out.with_format(fmt))
    }

    async fn profile(mgr: &ConfigManager, args: &ProfileArgs) -> Result<CommandOutput<ConfigOutput>> {
        let mut store = mgr.load_profiles_store()?;
        let need_name = || {
            args.name
                .clone()
                .ok_or_else(|| CliError::MissingInput("Profile name is required".into()))
        };
        match args.action {
            ProfileAction::Create => {
                let name = need_name()?;
                if store.profiles.contains_key(&name) {
                    return Err(ConfigError::ProfileExists(name).into());
                }
                let now = Utc::now();
                store.profiles.insert(
                    name.clone(),
                    Profile {
                        name: name.clone(),
                        description: format!("Profile {name}"),
                        is_default: false,
                        created_at: now,
                        updated_at: now,
                        config: Config::default(),
                    },
                );
                mgr.save_profiles_store(&store)?;
            }
            ProfileAction::Delete => {
                let name = need_name()?;
                if store.profiles.remove(&name).is_none() {
                    return Err(ConfigError::ProfileNotFound(name).into());
                }
                mgr.save_profiles_store(&store)?;
            }
            ProfileAction::Switch => {
                let name = need_name()?;
                if !store.profiles.contains_key(&name) {
                    return Err(ConfigError::ProfileNotFound(name).into());
                }
                store.active = name;
                mgr.save_profiles_store(&store)?;
            }
            ProfileAction::SetDefault => {
                let name = need_name()?;
                if !store.profiles.contains_key(&name) {
                    return Err(ConfigError::ProfileNotFound(name).into());
                }
                for (k, p) in &mut store.profiles {
                    p.is_default = k == &name;
                }
                store.default = name;
                mgr.save_profiles_store(&store)?;
            }
            ProfileAction::List | ProfileAction::Show => {}
        }

        let rows: Vec<ProfileRow> = store
            .profiles
            .values()
            .map(|p| ProfileRow {
                name: p.name.clone(),
                is_active: p.name == store.active,
                is_default: p.name == store.default,
                description: p.description.clone(),
            })
            .collect();
        Ok(CommandOutput::new(ConfigOutput::Profiles(rows)))
    }
}

fn parse_key_value(s: &str) -> std::result::Result<(String, String), String> {
    let pos = s.find('=').ok_or_else(|| "expected KEY=VALUE format".to_string())?;
    Ok((s[..pos].to_string(), s[pos + 1..].to_string()))
}

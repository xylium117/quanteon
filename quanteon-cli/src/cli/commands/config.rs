//! Config commands

use clap::{Args, Subcommand};
use crate::{Command, CommandOutput, Result};
use crate::core::Context;
use serde::{Deserialize, Serialize};
use tabled::Tabled;

#[derive(Subcommand, Debug)]
pub enum ConfigCmd {
    /// Show current configuration
    Show(ShowArgs),

    /// Set configuration value
    Set(SetArgs),

    /// Get configuration value
    Get(GetArgs),

    /// Reset to defaults
    Reset(ResetArgs),

    /// Validate configuration
    Validate,

    /// Manage profiles
    Profile(ProfileArgs),

    /// Edit configuration in editor
    Edit,

    /// Show config file paths
    Paths,
}

#[derive(Args, Debug)]
pub struct ShowArgs {
    /// Show all (including defaults)
    #[arg(long)]
    pub all: bool,

    /// Output format
    #[arg(short, long, default_value = "table")]
    pub format: String,
}

#[derive(Args, Debug)]
pub struct SetArgs {
    /// Key=value pairs
    #[arg(value_name = "KEY=VALUE", num_args = 1.., value_parser = parse_key_value)]
    pub pairs: Vec<(String, String)>,

    /// Profile to modify
    #[arg(short, long)]
    pub profile: Option<String>,

    /// Persist to config file
    #[arg(long, default_value = "true")]
    pub persist: bool,
}

#[derive(Args, Debug)]
pub struct GetArgs {
    /// Key to get
    #[arg(value_name = "KEY")]
    pub key: String,

    /// Profile to query
    #[arg(short, long)]
    pub profile: Option<String>,
}

#[derive(Args, Debug)]
pub struct ResetArgs {
    /// Profile to reset
    #[arg(short, long)]
    pub profile: Option<String>,

    /// Confirm reset
    #[arg(short, long)]
    pub force: bool,
}

#[derive(Args, Debug)]
pub struct ProfileArgs {
    /// Profile action
    #[arg(value_name = "ACTION", value_enum)]
    pub action: ProfileAction,

    /// Profile name
    #[arg(value_name = "NAME")]
    pub name: Option<String>,

    /// Base profile to copy from
    #[arg(long)]
    pub base: Option<String>,

    /// Set as default
    #[arg(long)]
    pub default: bool,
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

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct ConfigValue {
    pub key: String,
    pub value: String,
    pub source: String,
    pub profile: String,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct ProfileInfo {
    pub name: String,
    pub is_default: bool,
    pub is_active: bool,
    pub description: String,
    pub created: String,
    pub modified: String,
}

impl ConfigCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<ConfigOutput>> {
        match self {
            ConfigCmd::Show(args) => Self::show(args, ctx).await,
            ConfigCmd::Set(args) => Self::set(args, ctx).await,
            ConfigCmd::Get(args) => Self::get(args, ctx).await,
            ConfigCmd::Reset(args) => Self::reset(args, ctx).await,
            ConfigCmd::Validate => Self::validate(ctx).await,
            ConfigCmd::Profile(args) => Self::profile(args, ctx).await,
            ConfigCmd::Edit => Self::edit(ctx).await,
            ConfigCmd::Paths => Self::paths(ctx).await,
        }
    }

    async fn show(args: &ShowArgs, ctx: &Context) -> Result<CommandOutput<ConfigOutput>> {
        let config = ctx.config();
        let mut values = vec![];

        // Add config values
        if let Ok(map) = serde_json::to_value(config) {
            if let serde_json::Value::Object(obj) = map {
                for (k, v) in obj {
                    values.push(ConfigValue {
                        key: k,
                        value: v.to_string(),
                        source: "config".into(),
                        profile: ctx.active_profile().unwrap_or_default(),
                    });
                }
            }
        }

        Ok(CommandOutput::new(ConfigOutput::Show(values)))
    }

    async fn set(args: &SetArgs, ctx: &Context) -> Result<CommandOutput<ConfigOutput>> {
        Ok(CommandOutput::new(ConfigOutput::Set(serde_json::json!({}))))
    }

    async fn get(args: &GetArgs, ctx: &Context) -> Result<CommandOutput<ConfigOutput>> {
        Ok(CommandOutput::new(ConfigOutput::Get(ConfigValue {
            key: args.key.clone(),
            value: String::new(),
            source: String::new(),
            profile: args.profile.clone().unwrap_or_default(),
        })))
    }

    async fn reset(args: &ResetArgs, ctx: &Context) -> Result<CommandOutput<ConfigOutput>> {
        Ok(CommandOutput::new(ConfigOutput::Reset(serde_json::json!({}))))
    }

    async fn validate(ctx: &Context) -> Result<CommandOutput<ConfigOutput>> {
        Ok(CommandOutput::new(ConfigOutput::Validate(serde_json::json!({}))))
    }

    async fn profile(args: &ProfileArgs, ctx: &Context) -> Result<CommandOutput<ConfigOutput>> {
        match args.action {
            ProfileAction::List => {
                let profiles = vec![
                    ProfileInfo { name: "default".into(), is_default: true, is_active: true, description: "Default profile".into(), created: String::new(), modified: String::new() },
                ];
                Ok(CommandOutput::new(ConfigOutput::ProfileList(profiles)))
            }
            ProfileAction::Create => Ok(CommandOutput::new(ConfigOutput::ProfileCreate(serde_json::json!({})))),
            ProfileAction::Delete => Ok(CommandOutput::new(ConfigOutput::ProfileDelete(serde_json::json!({})))),
            ProfileAction::Switch => Ok(CommandOutput::new(ConfigOutput::ProfileSwitch(serde_json::json!({})))),
            ProfileAction::Show => Ok(CommandOutput::new(ConfigOutput::ProfileShow(serde_json::json!({})))),
            ProfileAction::SetDefault => Ok(CommandOutput::new(ConfigOutput::ProfileSetDefault(serde_json::json!({})))),
        }
    }

    async fn edit(ctx: &Context) -> Result<CommandOutput<ConfigOutput>> {
        Ok(CommandOutput::new(ConfigOutput::Edit(serde_json::json!({}))))
    }

    async fn paths(ctx: &Context) -> Result<CommandOutput<ConfigOutput>> {
        Ok(CommandOutput::new(ConfigOutput::Paths(vec![])))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ConfigOutput {
    Show(Vec<ConfigValue>),
    Set(serde_json::Value),
    Get(ConfigValue),
    Reset(serde_json::Value),
    Validate(serde_json::Value),
    ProfileList(Vec<ProfileInfo>),
    ProfileCreate(serde_json::Value),
    ProfileDelete(serde_json::Value),
    ProfileSwitch(serde_json::Value),
    ProfileShow(serde_json::Value),
    ProfileSetDefault(serde_json::Value),
    Edit(serde_json::Value),
    Paths(Vec<String>),
}

fn parse_key_value(s: &str) -> Result<(String, String), String> {
    let pos = s.find('=').ok_or("expected KEY=VALUE format")?;
    Ok((s[..pos].to_string(), s[pos + 1..].to_string()))
}
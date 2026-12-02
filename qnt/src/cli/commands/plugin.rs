//! Plugin commands (list, install, remove, enable, disable, develop)

use crate::core::Context;
use crate::plugin::{PluginManager, PluginManifest};
use crate::{CommandOutput, Result};
use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};

#[derive(Subcommand, Debug)]
pub enum PluginCmd {
    /// List installed plugins
    List,

    /// Install plugin from local path or manifest
    Install(InstallArgs),

    /// Remove an installed plugin
    #[command(alias = "uninstall")]
    Remove(NameArgs),

    /// Enable plugin
    Enable(NameArgs),

    /// Disable plugin
    Disable(NameArgs),

    /// Scaffold a new plugin project
    Develop(DevelopArgs),
}

#[derive(Args, Debug)]
pub struct InstallArgs {
    /// Local path to plugin directory or plugin.toml
    #[arg(value_name = "PATH")]
    pub path: std::path::PathBuf,
}

#[derive(Args, Debug)]
pub struct NameArgs {
    /// Plugin name
    #[arg(value_name = "NAME")]
    pub name: String,
}

#[derive(Args, Debug)]
pub struct DevelopArgs {
    /// Plugin name
    #[arg(value_name = "NAME")]
    pub name: String,

    /// Template (command, data_provider, model, visualizer)
    #[arg(short, long, default_value = "command")]
    pub template: String,

    /// Output parent directory
    #[arg(short, long, default_value = ".")]
    pub output: std::path::PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum PluginOutput {
    List(Vec<PluginManifest>),
    Install(PluginManifest),
    Remove { name: String, removed: bool },
    Toggle(PluginManifest),
    Develop { name: String, path: String },
}

impl PluginCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<PluginOutput>> {
        let fmt = ctx.output_format();
        let mgr = PluginManager::new(ctx)?;
        match self {
            PluginCmd::List => Ok(CommandOutput::new(PluginOutput::List(mgr.list()?))),
            PluginCmd::Install(args) => {
                let m = mgr.install_local(&args.path)?;
                Ok(CommandOutput::new(PluginOutput::Install(m)))
            }
            PluginCmd::Remove(args) => {
                mgr.remove(&args.name)?;
                Ok(CommandOutput::new(PluginOutput::Remove {
                    name: args.name.clone(),
                    removed: true,
                }))
            }
            PluginCmd::Enable(args) => {
                let m = mgr.set_enabled(&args.name, true)?;
                Ok(CommandOutput::new(PluginOutput::Toggle(m)))
            }
            PluginCmd::Disable(args) => {
                let m = mgr.set_enabled(&args.name, false)?;
                Ok(CommandOutput::new(PluginOutput::Toggle(m)))
            }
            PluginCmd::Develop(args) => {
                let path = PluginManager::scaffold_plugin(&args.output, &args.name, &args.template)?;
                Ok(CommandOutput::new(PluginOutput::Develop {
                    name: args.name.clone(),
                    path: path.display().to_string(),
                }))
            }
        }
        .map(|out| out.with_format(fmt))
    }
}

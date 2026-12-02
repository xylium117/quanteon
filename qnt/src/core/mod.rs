//! Core execution context shared across all CLI commands

use crate::cli::args::GlobalArgs;
use crate::config::Config;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Context {
    config: Config,
    global: GlobalArgs,
    quanteon_home: PathBuf,
    workdir: PathBuf,
}

impl Context {
    pub fn new(config: Config, global: GlobalArgs) -> Self {
        let quanteon_home = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".quanteon");
        let workdir = global
            .workdir
            .clone()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

        Self {
            config,
            global,
            quanteon_home,
            workdir,
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut Config {
        &mut self.config
    }

    pub fn global(&self) -> &GlobalArgs {
        &self.global
    }

    pub fn quanteon_home(&self) -> &PathBuf {
        &self.quanteon_home
    }

    pub fn experiments_dir(&self) -> PathBuf {
        self.quanteon_home.join("experiments")
    }

    pub fn plugins_dir(&self) -> PathBuf {
        self.quanteon_home.join("plugins")
    }

    pub fn batch_dir(&self) -> PathBuf {
        self.quanteon_home.join("batch")
    }

    pub fn reports_dir(&self) -> PathBuf {
        self.quanteon_home.join("reports")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.quanteon_home.join("cache")
    }

    pub fn workdir(&self) -> &PathBuf {
        &self.workdir
    }

    pub fn is_dry_run(&self) -> bool {
        self.global.dry_run
    }

    pub fn is_quiet(&self) -> bool {
        self.global.quiet
    }

    pub fn output_format(&self) -> crate::cli::args::OutputFormat {
        self.global.format
    }
}

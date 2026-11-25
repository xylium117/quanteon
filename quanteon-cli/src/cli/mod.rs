//! CLI module - command definitions, arguments, and styles

pub mod args;
pub mod commands;
pub mod styles;

use clap::Parser;
use crate::Result;

#[derive(Parser, Debug, Clone)]
pub struct GlobalArgs {
    /// Configuration file path
    #[arg(short, long, global = true, env = "QUANTEON_CONFIG")]
    pub config: Option<std::path::PathBuf>,

    /// Profile to use
    #[arg(short, long, global = true, env = "QUANTEON_PROFILE")]
    pub profile: Option<String>,

    /// Output format
    #[arg(short, long, global = true, value_enum, default_value = "table")]
    pub output: OutputFormat,

    /// Disable colored output
    #[arg(long, global = true, env = "NO_COLOR")]
    pub no_color: bool,

    /// Verbose output
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// Quiet mode (suppress non-error output)
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// Dry run (show what would be done)
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// Override config values (key=value)
    #[arg(long, global = true, value_parser = parse_key_value)]
    pub set: Vec<(String, String)>,

    /// Working directory
    #[arg(long, global = true, env = "QUANTEON_WORKDIR")]
    pub workdir: Option<std::path::PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum OutputFormat {
    Table,
    Json,
    Csv,
    Yaml,
    Toml,
}

impl std::fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutputFormat::Table => write!(f, "table"),
            OutputFormat::Json => write!(f, "json"),
            OutputFormat::Csv => write!(f, "csv"),
            OutputFormat::Yaml => write!(f, "yaml"),
            OutputFormat::Toml => write!(f, "toml"),
        }
    }
}

fn parse_key_value(s: &str) -> Result<(String, String), String> {
    let pos = s.find('=').ok_or("expected KEY=VALUE format")?;
    Ok((s[..pos].to_string(), s[pos + 1..].to_string()))
}

pub trait Command {
    type Output;
    async fn execute(&self, ctx: &crate::core::Context) -> Result<CommandOutput<Self::Output>>;
}

pub struct CommandOutput<T> {
    pub data: T,
    pub formatter: Option<Box<dyn crate::output::OutputFormatter>>,
}

impl<T> CommandOutput<T> {
    pub fn new(data: T) -> Self {
        Self { data, formatter: None }
    }

    pub fn with_format(mut self, format: crate::output::OutputFormat) -> Self {
        self.formatter = Some(Box::new(crate::output::get_formatter(format)));
        self
    }
}
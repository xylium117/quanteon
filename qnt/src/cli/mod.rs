//! CLI module - command definitions, arguments, and styles

pub mod args;
pub mod commands;
pub mod styles;

pub use args::{GlobalArgs, OutputFormat};
use crate::Result;

#[derive(Debug, thiserror::Error)]
pub enum CliError {
    #[error("Invalid argument: {0}")]
    InvalidArgument(String),

    #[error("Command failed: {0}")]
    ExecutionFailed(String),

    #[error("Missing required input: {0}")]
    MissingInput(String),
}

#[allow(async_fn_in_trait)]
pub trait Command {
    type Output: serde::Serialize;
    async fn execute(&self, ctx: &crate::core::Context) -> Result<CommandOutput<Self::Output>>;
}

pub struct CommandOutput<T: serde::Serialize> {
    pub data: T,
    pub formatter: Option<crate::output::OutputFormatter>,
}

impl<T: serde::Serialize> CommandOutput<T> {
    pub fn new(data: T) -> Self {
        Self {
            data,
            formatter: Some(crate::output::get_formatter(OutputFormat::Table)),
        }
    }

    pub fn silent(data: T) -> Self {
        Self {
            data,
            formatter: None,
        }
    }

    pub fn with_format(mut self, format: OutputFormat) -> Self {
        self.formatter = Some(crate::output::get_formatter(format));
        self
    }
}

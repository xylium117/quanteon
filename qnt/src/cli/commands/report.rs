//! Report commands (generate, templates, create-template, validate-template, chart, gallery)

use crate::core::Context;
use crate::report::{GalleryEntry, ReportGenerator, ReportTemplateInfo};
use crate::{CliError, CommandOutput, Result};
use chrono::Utc;
use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};

#[derive(Subcommand, Debug)]
pub enum ReportCmd {
    /// Generate report from template and data
    Generate(GenerateArgs),

    /// List available report templates
    Templates,

    /// Create a custom template
    CreateTemplate(CreateTemplateArgs),

    /// Validate a template file
    ValidateTemplate(ValidateTemplateArgs),

    /// List generated reports in gallery
    Gallery,
}

#[derive(Args, Debug)]
pub struct GenerateArgs {
    /// Template name or file
    #[arg(value_name = "TEMPLATE", default_value = "experiment-summary")]
    pub template: String,

    /// Data file (JSON)
    #[arg(short, long, value_name = "FILE")]
    pub data: std::path::PathBuf,

    /// Output format (html, markdown, jupyter, pdf)
    #[arg(short, long, default_value = "html")]
    pub format: String,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,

    /// Theme (light, dark)
    #[arg(long, default_value = "dark")]
    pub theme: String,

    /// Embed charts
    #[arg(long, default_value = "true")]
    pub charts: bool,
}

#[derive(Args, Debug)]
pub struct CreateTemplateArgs {
    /// Template name
    #[arg(value_name = "NAME")]
    pub name: String,

    /// Output directory
    #[arg(short, long, default_value = ".")]
    pub output: std::path::PathBuf,
}

#[derive(Args, Debug)]
pub struct ValidateTemplateArgs {
    /// Template file
    #[arg(value_name = "FILE")]
    pub file: std::path::PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GenerateResult {
    pub template: String,
    pub format: String,
    pub output_path: String,
    pub bytes_written: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TemplateValidationResult {
    pub file: String,
    pub valid: bool,
    pub size_bytes: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ReportOutput {
    Generate(GenerateResult),
    Templates(Vec<ReportTemplateInfo>),
    CreateTemplate { name: String, path: String },
    ValidateTemplate(TemplateValidationResult),
    Gallery(Vec<GalleryEntry>),
}

impl ReportCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<ReportOutput>> {
        let fmt = ctx.output_format();
        let gen = ReportGenerator::new(ctx.reports_dir())?;
        match self {
            ReportCmd::Generate(args) => {
                let raw = std::fs::read_to_string(&args.data)?;
                let data: serde_json::Value = serde_json::from_str(&raw)
                    .unwrap_or_else(|_| serde_json::json!({ "raw": raw }));
                let rendered =
                    gen.render(&args.template, &data, &args.format, &args.theme, args.charts)?;
                let ext = match args.format.to_lowercase().as_str() {
                    "markdown" | "md" => "md",
                    "jupyter" | "ipynb" => "ipynb",
                    _ => "html",
                };
                let out_path = args.output.clone().unwrap_or_else(|| {
                    ctx.reports_dir()
                        .join(format!("{}-{}.{ext}", args.template, Utc::now().timestamp()))
                });
                crate::output::write_output_file(&out_path, &rendered)?;
                gen.record_gallery(GalleryEntry {
                    title: args.template.clone(),
                    template: args.template.clone(),
                    format: args.format.clone(),
                    path: out_path.display().to_string(),
                    created_at: Utc::now(),
                })?;
                Ok(CommandOutput::new(ReportOutput::Generate(GenerateResult {
                    template: args.template.clone(),
                    format: args.format.clone(),
                    output_path: out_path.display().to_string(),
                    bytes_written: rendered.len(),
                })))
            }
            ReportCmd::Templates => Ok(CommandOutput::new(ReportOutput::Templates(
                ReportGenerator::builtin_templates(),
            ))),
            ReportCmd::CreateTemplate(args) => {
                let path = args.output.join(format!("{}.html.tera", args.name));
                let body = format!(
                    "<!-- Quanteon Report Template: {} -->\n<h1>{{{{ title }}}}</h1>\n<div>{{{{ body }}}}</div>\n",
                    args.name
                );
                crate::output::write_output_file(&path, &body)?;
                Ok(CommandOutput::new(ReportOutput::CreateTemplate {
                    name: args.name.clone(),
                    path: path.display().to_string(),
                }))
            }
            ReportCmd::ValidateTemplate(args) => {
                if !args.file.exists() {
                    return Err(CliError::MissingInput(format!(
                        "Template file not found: {}",
                        args.file.display()
                    ))
                    .into());
                }
                let content = std::fs::read_to_string(&args.file)?;
                Ok(CommandOutput::new(ReportOutput::ValidateTemplate(
                    TemplateValidationResult {
                        file: args.file.display().to_string(),
                        valid: !content.trim().is_empty(),
                        size_bytes: content.len(),
                    },
                )))
            }
            ReportCmd::Gallery => Ok(CommandOutput::new(ReportOutput::Gallery(
                gen.list_gallery()?,
            ))),
        }
        .map(|out| out.with_format(fmt))
    }
}

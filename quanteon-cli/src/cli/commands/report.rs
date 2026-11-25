//! Report commands

use clap::{Args, Subcommand};
use crate::{Command, CommandOutput, Result};
use crate::core::Context;
use serde::{Deserialize, Serialize};
use tabled::Tabled;

#[derive(Subcommand, Debug)]
pub enum ReportCmd {
    /// Generate report from template
    Generate(GenerateArgs),

    /// List available templates
    Templates,

    /// Create custom template
    CreateTemplate(CreateTemplateArgs),

    /// Validate template
    ValidateTemplate(ValidateTemplateArgs),

    /// Render chart
    Chart(ChartArgs),

    /// Export dashboard
    Dashboard(DashboardArgs),
}

#[derive(Args, Debug)]
pub struct GenerateArgs {
    /// Template name or file
    #[arg(value_name = "TEMPLATE")]
    pub template: String,

    /// Data file (JSON, YAML, CSV)
    #[arg(short, long, value_name = "FILE")]
    pub data: std::path::PathBuf,

    /// Parameters override (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, String)>,

    /// Output format (html, pdf, markdown, docx)
    #[arg(short, long, default_value = "html")]
    pub format: ReportFormat,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,

    /// Include charts
    #[arg(long, default_value = "true")]
    pub charts: bool,

    /// Chart theme
    #[arg(long, default_value = "default")]
    pub theme: String,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum ReportFormat {
    Html,
    Pdf,
    Markdown,
    Docx,
}

#[derive(Args, Debug)]
pub struct CreateTemplateArgs {
    /// Template name
    #[arg(value_name = "NAME")]
    pub name: String,

    /// Base template (optional)
    #[arg(long)]
    pub base: Option<String>,

    /// Output directory
    #[arg(short, long)]
    pub output: std::path::PathBuf,

    /// Open in editor
    #[arg(long)]
    pub edit: bool,
}

#[derive(Args, Debug)]
pub struct ValidateTemplateArgs {
    /// Template file
    #[arg(value_name = "FILE")]
    pub file: std::path::PathBuf,

    /// Test data file
    #[arg(long)]
    pub data: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct ChartArgs {
    /// Chart type (line, bar, scatter, heatmap, histogram, box, violin, candlestick, surface, greeks)
    #[arg(value_name = "TYPE", value_enum)]
    pub chart_type: ChartType,

    /// Data file
    #[arg(short, long, value_name = "FILE")]
    pub data: std::path::PathBuf,

    /// X column
    #[arg(long)]
    pub x: String,

    /// Y column(s)
    #[arg(long, value_delimiter = ',')]
    pub y: Vec<String>,

    /// Group column
    #[arg(long)]
    pub group: Option<String>,

    /// Title
    #[arg(long)]
    pub title: Option<String>,

    /// Output format (html, png, svg, pdf)
    #[arg(short, long, default_value = "html")]
    pub format: ChartFormat,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,

    /// Width
    #[arg(long, default_value = "800")]
    pub width: u32,

    /// Height
    #[arg(long, default_value = "600")]
    pub height: u32,

    /// Theme
    #[arg(long, default_value = "default")]
    pub theme: String,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum ChartType {
    Line,
    Bar,
    Scatter,
    Heatmap,
    Histogram,
    Box,
    Violin,
    Candlestick,
    Surface,
    Greeks,
    Payoff,
    Distribution,
    Correlation,
    EfficientFrontier,
    Drawdown,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum ChartFormat {
    Html,
    Png,
    Svg,
    Pdf,
}

#[derive(Args, Debug)]
pub struct DashboardArgs {
    /// Dashboard config file
    #[arg(value_name = "FILE")]
    pub file: std::path::PathBuf,

    /// Data directory
    #[arg(short, long)]
    pub data: Option<std::path::PathBuf>,

    /// Output format (html, pdf)
    #[arg(short, long, default_value = "html")]
    pub format: String,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct TemplateInfo {
    pub name: String,
    pub description: String,
    pub category: String,
    pub parameters: Vec<TemplateParameter>,
    pub created: String,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct TemplateParameter {
    pub name: String,
    pub type_: String,
    pub required: bool,
    pub default: Option<String>,
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct GenerateResult {
    pub template: String,
    pub format: String,
    pub output: String,
    pub pages: usize,
    pub charts: usize,
    pub size_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize, Tabled)]
pub struct ChartResult {
    pub chart_type: String,
    pub data_points: usize,
    pub format: String,
    pub output: Option<String>,
    pub width: u32,
    pub height: u32,
}

impl ReportCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<ReportOutput>> {
        match self {
            ReportCmd::Generate(args) => Self::generate(args, ctx).await,
            ReportCmd::Templates => Self::templates(ctx).await,
            ReportCmd::CreateTemplate(args) => Self::create_template(args, ctx).await,
            ReportCmd::ValidateTemplate(args) => Self::validate_template(args, ctx).await,
            ReportCmd::Chart(args) => Self::chart(args, ctx).await,
            ReportCmd::Dashboard(args) => Self::dashboard(args, ctx).await,
        }
    }

    async fn generate(args: &GenerateArgs, ctx: &Context) -> Result<CommandOutput<ReportOutput>> {
        Ok(CommandOutput::new(ReportOutput::Generate(GenerateResult {
            template: args.template.clone(),
            format: format!("{:?}", args.format).to_lowercase(),
            output: args.output.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
            pages: 0,
            charts: 0,
            size_bytes: 0,
        })))
    }

    async fn templates(ctx: &Context) -> Result<CommandOutput<ReportOutput>> {
        let templates = vec![
            TemplateInfo { name: "portfolio_summary".into(), description: "Portfolio performance summary".into(), category: "portfolio".into(), parameters: vec![], created: String::new() },
            TemplateInfo { name: "risk_report".into(), description: "Risk analytics report".into(), category: "risk".into(), parameters: vec![], created: String::new() },
            TemplateInfo { name: "calibration_report".into(), description: "Model calibration report".into(), category: "calibration".into(), parameters: vec![], created: String::new() },
            TemplateInfo { name: "backtest_report".into(), description: "Backtest results report".into(), category: "backtest".into(), parameters: vec![], created: String::new() },
            TemplateInfo { name: "experiment_summary".into(), description: "Experiment comparison report".into(), category: "experiment".into(), parameters: vec![], created: String::new() },
        ];
        Ok(CommandOutput::new(ReportOutput::Templates(templates)))
    }

    async fn create_template(args: &CreateTemplateArgs, ctx: &Context) -> Result<CommandOutput<ReportOutput>> {
        Ok(CommandOutput::new(ReportOutput::CreateTemplate(serde_json::json!({}))))
    }

    async fn validate_template(args: &ValidateTemplateArgs, ctx: &Context) -> Result<CommandOutput<ReportOutput>> {
        Ok(CommandOutput::new(ReportOutput::ValidateTemplate(serde_json::json!({}))))
    }

    async fn chart(args: &ChartArgs, ctx: &Context) -> Result<CommandOutput<ReportOutput>> {
        Ok(CommandOutput::new(ReportOutput::Chart(ChartResult {
            chart_type: format!("{:?}", args.chart_type),
            data_points: 0,
            format: format!("{:?}", args.format).to_lowercase(),
            output: args.output.as_ref().map(|p| p.to_string_lossy().to_string()),
            width: args.width,
            height: args.height,
        })))
    }

    async fn dashboard(args: &DashboardArgs, ctx: &Context) -> Result<CommandOutput<ReportOutput>> {
        Ok(CommandOutput::new(ReportOutput::Dashboard(serde_json::json!({}))))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ReportOutput {
    Generate(GenerateResult),
    Templates(Vec<TemplateInfo>),
    CreateTemplate(serde_json::Value),
    ValidateTemplate(serde_json::Value),
    Chart(ChartResult),
    Dashboard(serde_json::Value),
}

fn parse_key_value(s: &str) -> Result<(String, String), String> {
    let pos = s.find('=').ok_or("expected KEY=VALUE format")?;
    Ok((s[..pos].to_string(), s[pos + 1..].to_string()))
}
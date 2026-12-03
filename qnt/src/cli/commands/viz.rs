//! Visualization commands powered by `qvizz`.

use crate::cli::args::read_numeric_series;
use crate::core::Context;
use crate::{CommandOutput, Result};
use clap::{Args, Subcommand};
use qvizz::{BackendKind, Chart, ChartConfig, ChartData, ChartOutput, ChartType, Palette, Theme};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Subcommand, Debug)]
pub enum VizCmd {
    /// Render a chart from a declarative TOML/JSON config and data file
    Render(RenderArgs),

    /// Batch render multiple charts in parallel
    Batch(BatchArgs),

    /// List available colorblind-safe palettes
    Palettes,

    /// List available rendering backends
    Backends,

    /// Validate a chart configuration file (TOML or JSON)
    Validate(ValidateArgs),

    /// Quick-render a chart (line, histogram, payoff, greeks, heatmap)
    Chart(ChartArgs),

    /// Export chart to SVG or interactive Plotly HTML
    Export(ExportArgs),

    /// List or preview colorblind-safe themes & palettes
    Theme(ThemeArgs),
}

#[derive(Args, Debug)]
pub struct RenderArgs {
    /// Path to chart configuration (.toml or .json)
    #[arg(short, long, value_name = "CONFIG")]
    pub config: PathBuf,

    /// Path to input data (.json ChartData or .csv)
    #[arg(short, long, value_name = "DATA")]
    pub data: PathBuf,

    /// Rendering backend (svg, plotly, html)
    #[arg(short, long, default_value = "svg")]
    pub backend: String,

    /// Output file path
    #[arg(short, long, value_name = "OUTPUT")]
    pub output: PathBuf,

    /// Theme name (light, dark)
    #[arg(long)]
    pub theme: Option<String>,
}

#[derive(Args, Debug)]
pub struct BatchArgs {
    /// Directory containing chart configs (.toml / .json)
    #[arg(long, value_name = "DIR")]
    pub config_dir: PathBuf,

    /// Directory containing matching data files (.json / .csv)
    #[arg(long, value_name = "DIR")]
    pub data_dir: PathBuf,

    /// Rendering backend (svg, plotly, html)
    #[arg(short, long, default_value = "svg")]
    pub backend: String,

    /// Output directory
    #[arg(short, long, value_name = "DIR")]
    pub output_dir: PathBuf,

    /// Parallel worker threads
    #[arg(short, long, default_value = "4")]
    pub parallel: usize,

    /// Theme name (light, dark)
    #[arg(long)]
    pub theme: Option<String>,
}

#[derive(Args, Debug)]
pub struct ValidateArgs {
    /// Path to chart configuration (.toml or .json)
    #[arg(short, long, value_name = "CONFIG")]
    pub config: PathBuf,
}

#[derive(Args, Debug)]
pub struct ChartArgs {
    /// Chart type (line, histogram, payoff, greeks)
    #[arg(value_name = "TYPE", default_value = "line")]
    pub chart_type: String,

    /// Input data file (or '-' for stdin)
    #[arg(short, long, value_name = "FILE")]
    pub data: Option<PathBuf>,

    /// Column name
    #[arg(short, long)]
    pub column: Option<String>,

    /// Chart title
    #[arg(long, default_value = "Quanteon Chart")]
    pub title: String,

    /// Theme (light, dark)
    #[arg(long, default_value = "dark")]
    pub theme: String,

    /// Output file (.svg or .html)
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct ExportArgs {
    /// Input data file
    #[arg(short, long, value_name = "FILE")]
    pub data: PathBuf,

    /// Format (svg, html)
    #[arg(short, long, default_value = "svg")]
    pub format: String,

    /// Output file
    #[arg(short, long, value_name = "FILE")]
    pub output: PathBuf,

    /// Chart title
    #[arg(long, default_value = "Quanteon Visualization")]
    pub title: String,
}

#[derive(Args, Debug)]
pub struct ThemeArgs {
    /// Palette name (okabe-ito, viridis, cividis, tableau10)
    #[arg(value_name = "PALETTE")]
    pub palette: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChartResult {
    pub chart_type: String,
    pub title: String,
    pub points: usize,
    pub min: f64,
    pub max: f64,
    pub sparkline: String,
    pub output_path: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ThemeInfo {
    pub name: String,
    pub colors: Vec<String>,
    pub colorblind_safe: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum VizOutput {
    Chart(ChartResult),
    Export(ChartResult),
    Theme(Vec<ThemeInfo>),
    Message { status: String, detail: String },
}

fn load_config(path: &Path) -> Result<ChartConfig> {
    let raw = std::fs::read_to_string(path)?;
    let is_json = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("json"))
        .unwrap_or(false);
    let cfg = if is_json {
        ChartConfig::from_json(&raw).map_err(|e| crate::Error::Internal(e.to_string()))?
    } else {
        ChartConfig::from_toml(&raw).map_err(|e| crate::Error::Internal(e.to_string()))?
    };
    Ok(cfg)
}

fn load_data(path: &Path) -> Result<ChartData> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "json" {
        let raw = std::fs::read_to_string(path)?;
        if let Ok(cd) = serde_json::from_str::<ChartData>(&raw) {
            return Ok(cd);
        }
        if let Ok(vals) = serde_json::from_str::<Vec<f64>>(&raw) {
            return Ok(ChartData::from_values(vals));
        }
    }
    let values = read_numeric_series(Some(&path.to_path_buf()), None)?;
    Ok(ChartData::from_values(values))
}

pub(crate) fn render_svg_line_chart(values: &[f64], title: &str, dark: bool) -> String {
    let mut cfg = ChartConfig::new(ChartType::Line);
    cfg.layout.title = Some(title.to_string());
    let theme = if dark { Theme::dark() } else { Theme::light() };
    let data = ChartData::from_values(values.to_vec());
    Chart::new(cfg)
        .and_then(|c| c.render_with_theme(&data, BackendKind::Svg, &theme))
        .and_then(|o| o.as_text().ok_or_else(|| qvizz::VizError::Render(qvizz::RenderError::SpecBuild("missing svg".into()))))
        .unwrap_or_default()
}

fn render_to_string(
    chart: &Chart,
    data: &ChartData,
    backend_name: &str,
    theme: &Theme,
) -> Result<String> {
    if backend_name.eq_ignore_ascii_case("html") {
        let spec = chart
            .build_spec(data, theme)
            .map_err(|e| crate::Error::Internal(e.to_string()))?;
        return Ok(qvizz::backends::plotly::render_plotly_html(&spec, None));
    }
    let kind = BackendKind::from_name(backend_name)
        .map_err(|e| crate::Error::Internal(e.to_string()))?;
    let out = chart
        .render_with_theme(data, kind, theme)
        .map_err(|e| crate::Error::Internal(e.to_string()))?;
    match out {
        ChartOutput::Svg(s) | ChartOutput::Html(s) => Ok(s),
        other => other
            .as_text()
            .ok_or_else(|| crate::Error::Internal("Binary output not supported as text".into())),
    }
}

pub(crate) fn ascii_sparkline(values: &[f64]) -> String {
    if values.is_empty() {
        return String::new();
    }
    let blocks = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).abs().max(1e-9);
    let step = (values.len() / 40).max(1);
    values
        .iter()
        .step_by(step)
        .map(|&v| {
            let idx = (((v - min) / span) * 7.0).round().clamp(0.0, 7.0) as usize;
            blocks[idx]
        })
        .collect()
}

impl VizCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<VizOutput>> {
        let fmt = ctx.output_format();
        match self {
            VizCmd::Render(args) => Self::render(args).await,
            VizCmd::Batch(args) => Self::batch(args).await,
            VizCmd::Palettes => Self::palettes().await,
            VizCmd::Backends => Self::backends().await,
            VizCmd::Validate(args) => Self::validate(args).await,
            VizCmd::Chart(args) => Self::chart(args).await,
            VizCmd::Export(args) => Self::export(args).await,
            VizCmd::Theme(args) => Self::theme(args).await,
        }
        .map(|out| out.with_format(fmt))
    }

    async fn render(args: &RenderArgs) -> Result<CommandOutput<VizOutput>> {
        let cfg = load_config(&args.config)?;
        let data = load_data(&args.data)?;
        let chart = Chart::new(cfg).map_err(|e| crate::Error::Internal(e.to_string()))?;
        let theme = match &args.theme {
            Some(t) => Theme::by_name(t).map_err(|e| crate::Error::Internal(e.to_string()))?,
            None => chart
                .resolve_theme()
                .map_err(|e| crate::Error::Internal(e.to_string()))?,
        };
        let content = render_to_string(&chart, &data, &args.backend, &theme)?;
        crate::output::write_output_file(&args.output, &content)?;
        Ok(CommandOutput::new(VizOutput::Message {
            status: "ok".to_string(),
            detail: format!("Rendered to {}", args.output.display()),
        }))
    }

    async fn batch(args: &BatchArgs) -> Result<CommandOutput<VizOutput>> {
        std::fs::create_dir_all(&args.output_dir)?;
        let entries: Vec<PathBuf> = std::fs::read_dir(&args.config_dir)?
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| {
                matches!(
                    p.extension().and_then(|s| s.to_str()),
                    Some("toml") | Some("json")
                )
            })
            .collect();

        let ext = if args.backend.eq_ignore_ascii_case("plotly") {
            "plotly.json"
        } else if args.backend.eq_ignore_ascii_case("html") {
            "html"
        } else {
            "svg"
        };

        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(args.parallel.max(1))
            .build()
            .map_err(|e| crate::Error::Internal(e.to_string()))?;

        let results: Vec<Result<()>> = pool.install(|| {
            entries
                .par_iter()
                .map(|cfg_path| {
                    let stem = cfg_path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("chart");
                    let data_json = args.data_dir.join(format!("{stem}.json"));
                    let data_csv = args.data_dir.join(format!("{stem}.csv"));
                    let data_path = if data_json.exists() { data_json } else { data_csv };
                    let cfg = load_config(cfg_path)?;
                    let data = load_data(&data_path)?;
                    let chart = Chart::new(cfg).map_err(|e| crate::Error::Internal(e.to_string()))?;
                    let theme = match &args.theme {
                        Some(t) => Theme::by_name(t).map_err(|e| crate::Error::Internal(e.to_string()))?,
                        None => chart
                            .resolve_theme()
                            .map_err(|e| crate::Error::Internal(e.to_string()))?,
                    };
                    let out = render_to_string(&chart, &data, &args.backend, &theme)?;
                    let out_path = args.output_dir.join(format!("{stem}.{ext}"));
                    crate::output::write_output_file(&out_path, &out)?;
                    Ok(())
                })
                .collect()
        });

        let mut ok_count = 0usize;
        for r in results {
            r?;
            ok_count += 1;
        }

        Ok(CommandOutput::new(VizOutput::Message {
            status: "ok".to_string(),
            detail: format!("Batch rendered {ok_count} charts to {}", args.output_dir.display()),
        }))
    }

    async fn palettes() -> Result<CommandOutput<VizOutput>> {
        let names = [
            "okabe-ito", "colorblind8", "tableau10", "viridis", "plasma", "cividis", "blues",
            "greens", "oranges", "rdbu", "rgyb", "brbg", "piyg", "status",
        ];
        let infos = names
            .iter()
            .filter_map(|&n| {
                Palette::builtin(n).ok().map(|p| ThemeInfo {
                    name: p.name,
                    colors: p.colors,
                    colorblind_safe: n != "tableau10",
                })
            })
            .collect();
        Ok(CommandOutput::new(VizOutput::Theme(infos)))
    }

    async fn backends() -> Result<CommandOutput<VizOutput>> {
        let chart = Chart::new(ChartConfig::new(ChartType::Line))
            .map_err(|e| crate::Error::Internal(e.to_string()))?;
        let list: Vec<&str> = chart.available_backends().into_iter().map(|b| b.as_str()).collect();
        Ok(CommandOutput::new(VizOutput::Message {
            status: "ok".to_string(),
            detail: format!("Available backends: {}", list.join(", ")),
        }))
    }

    async fn validate(args: &ValidateArgs) -> Result<CommandOutput<VizOutput>> {
        let cfg = load_config(&args.config)?;
        Ok(CommandOutput::new(VizOutput::Message {
            status: "valid".to_string(),
            detail: format!(
                "Valid {} config (v{})",
                cfg.chart_type.as_str(),
                cfg.version
            ),
        }))
    }

    async fn chart(args: &ChartArgs) -> Result<CommandOutput<VizOutput>> {
        let values = if let Some(p) = &args.data {
            read_numeric_series(Some(p), args.column.as_deref())?
        } else {
            (0..40).map(|i| (i as f64 * 0.2).sin() * 10.0 + 100.0).collect()
        };
        let min = values.iter().copied().fold(f64::INFINITY, f64::min);
        let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let spark = ascii_sparkline(&values);

        let ct = match args.chart_type.to_ascii_lowercase().as_str() {
            "histogram" => ChartType::Histogram,
            "density" => ChartType::Density,
            "area" => ChartType::Area,
            "scatter" => ChartType::Scatter,
            "bar" => ChartType::Bar,
            _ => ChartType::Line,
        };
        let mut cfg = ChartConfig::new(ct);
        cfg.layout.title = Some(args.title.clone());
        let theme = Theme::by_name(&args.theme).unwrap_or_else(|_| Theme::dark());
        let chart = Chart::new(cfg).map_err(|e| crate::Error::Internal(e.to_string()))?;
        let data = ChartData::from_values(values.clone());

        let out_path = if let Some(p) = &args.output {
            let is_html = p.extension().and_then(|e| e.to_str()) == Some("html");
            let backend = if is_html { "html" } else { "svg" };
            let content = render_to_string(&chart, &data, backend, &theme)?;
            crate::output::write_output_file(p, &content)?;
            Some(p.display().to_string())
        } else {
            None
        };

        Ok(CommandOutput::new(VizOutput::Chart(ChartResult {
            chart_type: args.chart_type.clone(),
            title: args.title.clone(),
            points: values.len(),
            min,
            max,
            sparkline: spark,
            output_path: out_path,
        })))
    }

    async fn export(args: &ExportArgs) -> Result<CommandOutput<VizOutput>> {
        let values = read_numeric_series(Some(&args.data), None)?;
        let min = values.iter().copied().fold(f64::INFINITY, f64::min);
        let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);

        let mut cfg = ChartConfig::new(ChartType::Line);
        cfg.layout.title = Some(args.title.clone());
        let chart = Chart::new(cfg).map_err(|e| crate::Error::Internal(e.to_string()))?;
        let data = ChartData::from_values(values.clone());
        let backend = if args.format.eq_ignore_ascii_case("html") {
            "html"
        } else {
            "svg"
        };
        let content = render_to_string(&chart, &data, backend, &Theme::dark())?;
        crate::output::write_output_file(&args.output, &content)?;

        Ok(CommandOutput::new(VizOutput::Export(ChartResult {
            chart_type: args.format.clone(),
            title: args.title.clone(),
            points: values.len(),
            min,
            max,
            sparkline: ascii_sparkline(&values),
            output_path: Some(args.output.display().to_string()),
        })))
    }

    async fn theme(args: &ThemeArgs) -> Result<CommandOutput<VizOutput>> {
        let names = ["okabe-ito", "colorblind8", "tableau10", "viridis", "cividis"];
        let mut themes: Vec<ThemeInfo> = names
            .iter()
            .filter_map(|&n| {
                Palette::builtin(n).ok().map(|p| ThemeInfo {
                    name: p.name,
                    colors: p.colors,
                    colorblind_safe: n != "tableau10",
                })
            })
            .collect();
        if let Some(p) = &args.palette {
            themes.retain(|t| t.name.eq_ignore_ascii_case(p));
        }
        Ok(CommandOutput::new(VizOutput::Theme(themes)))
    }
}

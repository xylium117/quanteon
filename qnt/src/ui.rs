//! Modern neon terminal UI, multi-format output renderer, Unicode sparklines,
//! and unified `qvizz` SVG / Plotly HTML chart exporter.

use crate::Result;
use clap::builder::styling::{AnsiColor, Effects, Styles};
use clap::ValueEnum;
use colored::Colorize;
use qvizz::{BackendKind, Chart, ChartConfig, ChartData, ChartOutput, ChartType};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tabled::{builder::Builder, settings::Style};

/// Output format supported by every `qnt` command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum OutputFormat {
    /// Rounded modern terminal table.
    #[default]
    Table,
    /// Pretty-printed JSON.
    Json,
    /// YAML document.
    Yaml,
    /// Comma-separated values.
    Csv,
    /// TOML document.
    Toml,
}

/// Global execution context passed to every command handler.
#[derive(Debug, Clone)]
pub struct RunContext {
    /// Desired output format.
    pub format: OutputFormat,
    /// Optional file path for serialized output.
    pub output: Option<PathBuf>,
    /// Suppress status badges on stderr.
    pub quiet: bool,
}

/// Quanteon neon ANSI palette for `clap` 4 help and usage screens.
pub fn cli_styles() -> Styles {
    Styles::styled()
        .header(AnsiColor::BrightCyan.on_default() | Effects::BOLD)
        .usage(AnsiColor::BrightGreen.on_default() | Effects::BOLD)
        .literal(AnsiColor::BrightMagenta.on_default() | Effects::BOLD)
        .placeholder(AnsiColor::Cyan.on_default())
        .error(AnsiColor::BrightRed.on_default() | Effects::BOLD)
        .valid(AnsiColor::BrightGreen.on_default() | Effects::BOLD)
        .invalid(AnsiColor::BrightRed.on_default() | Effects::BOLD)
}

/// Prints a crisp neon status badge to `stderr` unless `--quiet` is enabled.
pub fn status(ctx: &RunContext, tag: &str, msg: &str) {
    if !ctx.quiet {
        eprintln!(
            "{} {}",
            format!("▸ {tag}").bright_cyan().bold(),
            msg.bright_white()
        );
    }
}

/// Renders a single-line Unicode sparkline (`▁▂▃▄▅▆▇█`) for instant terminal visualization.
pub fn sparkline(values: &[f64], max_width: usize) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    if values.is_empty() || max_width == 0 {
        return String::new();
    }
    let sampled: Vec<f64> = if values.len() <= max_width {
        values.to_vec()
    } else {
        (0..max_width)
            .map(|i| values[i * (values.len() - 1) / (max_width - 1).max(1)])
            .collect()
    };
    let min = sampled
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(f64::INFINITY, f64::min);
    let max = sampled
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(f64::NEG_INFINITY, f64::max);
    if !min.is_finite() || !max.is_finite() {
        return String::new();
    }
    let span = (max - min).abs();
    sampled
        .iter()
        .map(|&v| {
            if span <= 1e-15 {
                BARS[3]
            } else {
                let idx = (((v - min) / span).clamp(0.0, 1.0) * 7.0).round() as usize;
                BARS[idx.min(7)]
            }
        })
        .collect()
}

/// Serializes and emits command output to stdout or `--output <FILE>`.
pub fn emit<T: Serialize>(ctx: &RunContext, data: &T) -> Result<()> {
    let val = serde_json::to_value(data)?;
    let text = match ctx.format {
        OutputFormat::Json => serde_json::to_string_pretty(&val)?,
        OutputFormat::Yaml => {
            serde_yaml::to_string(&val).map_err(|e| crate::Error::Message(e.to_string()))?
        }
        OutputFormat::Toml => {
            toml::to_string_pretty(&val).map_err(|e| crate::Error::Message(e.to_string()))?
        }
        OutputFormat::Csv => value_to_csv(&val)?,
        OutputFormat::Table => value_to_table(&val),
    };

    if let Some(path) = &ctx.output {
        write_file(path, &text)?;
        status(ctx, "output", &format!("Saved -> {}", path.display()));
    } else {
        println!("{text}");
    }
    Ok(())
}

/// Writes UTF-8 content to `path`, creating parent directories as needed.
pub fn write_file(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, content)?;
    Ok(())
}

/// Renders an XY chart via `qvizz` as SVG (default) or interactive Plotly HTML (`.html`).
#[allow(clippy::too_many_arguments)]
pub fn render_qvizz_xy(
    ctx: &RunContext,
    path: &Path,
    chart_type: ChartType,
    title: &str,
    x: Vec<f64>,
    y: Vec<f64>,
    x_label: &str,
    y_label: &str,
    theme_name: &str,
) -> Result<String> {
    let is_html = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("html"));

    let mut config = ChartConfig::new(chart_type);
    config.layout.title = Some(title.to_string());
    config.theme = Some(theme_name.to_string());
    let _ = x_label;

    let backend = if is_html {
        BackendKind::Plotly
    } else {
        BackendKind::Svg
    };
    let data = ChartData::from_xy(y_label, x, y);
    let chart = Chart::new(config)
        .map_err(|e| crate::Error::Message(format!("qvizz config error: {e}")))?;
    let output = chart
        .render(&data, backend)
        .map_err(|e| crate::Error::Message(format!("qvizz render error: {e}")))?;

    match output {
        ChartOutput::Svg(s) => write_file(path, &s)?,
        ChartOutput::Html(h) => write_file(path, &h)?,
        ChartOutput::Png(bytes) => {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            std::fs::write(path, bytes)?;
        }
        other => write_file(path, &format!("{other:?}"))?,
    }

    let path_str = path.display().to_string();
    status(ctx, "qvizz", &format!("Rendered chart -> {path_str}"));
    Ok(path_str)
}

fn scalar(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => "-".to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                if f.fract().abs() < 1e-12 && f.abs() < 1e12 {
                    format!("{f:.0}")
                } else {
                    format!("{f:.6}")
                }
            } else {
                n.to_string()
            }
        }
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(arr) => {
            let items: Vec<String> = arr.iter().take(12).map(scalar).collect();
            if arr.len() > 12 {
                format!("[{}, ... ({})]", items.join(", "), arr.len())
            } else {
                format!("[{}]", items.join(", "))
            }
        }
        serde_json::Value::Object(_) => v.to_string(),
    }
}

fn value_to_table(val: &serde_json::Value) -> String {
    match val {
        serde_json::Value::Object(map) => {
            let mut b = Builder::default();
            b.push_record(["Metric", "Value"]);
            for (k, v) in map {
                b.push_record([k.as_str(), &scalar(v)]);
            }
            b.build().with(Style::rounded()).to_string()
        }
        serde_json::Value::Array(arr) if !arr.is_empty() => {
            if let Some(serde_json::Value::Object(first)) = arr.first() {
                let headers: Vec<String> = first.keys().cloned().collect();
                let mut b = Builder::default();
                b.push_record(headers.iter().map(String::as_str));
                for row in arr {
                    if let serde_json::Value::Object(m) = row {
                        let rec: Vec<String> = headers
                            .iter()
                            .map(|h| m.get(h).map(scalar).unwrap_or_default())
                            .collect();
                        b.push_record(rec);
                    }
                }
                b.build().with(Style::rounded()).to_string()
            } else {
                let mut b = Builder::default();
                b.push_record(["#", "Value"]);
                for (i, v) in arr.iter().enumerate() {
                    b.push_record([i.to_string(), scalar(v)]);
                }
                b.build().with(Style::rounded()).to_string()
            }
        }
        _ => scalar(val),
    }
}

fn value_to_csv(val: &serde_json::Value) -> Result<String> {
    let mut wtr = csv::Writer::from_writer(vec![]);
    match val {
        serde_json::Value::Object(map) => {
            wtr.write_record(["metric", "value"])
                .map_err(|e| crate::Error::Message(e.to_string()))?;
            for (k, v) in map {
                wtr.write_record([k.as_str(), &scalar(v)])
                    .map_err(|e| crate::Error::Message(e.to_string()))?;
            }
        }
        serde_json::Value::Array(arr) => {
            if let Some(serde_json::Value::Object(first)) = arr.first() {
                let headers: Vec<String> = first.keys().cloned().collect();
                wtr.write_record(&headers)
                    .map_err(|e| crate::Error::Message(e.to_string()))?;
                for row in arr {
                    if let serde_json::Value::Object(m) = row {
                        let rec: Vec<String> = headers
                            .iter()
                            .map(|h| m.get(h).map(scalar).unwrap_or_default())
                            .collect();
                        wtr.write_record(&rec)
                            .map_err(|e| crate::Error::Message(e.to_string()))?;
                    }
                }
            }
        }
        _ => {
            wtr.write_record(["value"])
                .map_err(|e| crate::Error::Message(e.to_string()))?;
            wtr.write_record([scalar(val)])
                .map_err(|e| crate::Error::Message(e.to_string()))?;
        }
    }
    let bytes = wtr
        .into_inner()
        .map_err(|e| crate::Error::Message(e.to_string()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

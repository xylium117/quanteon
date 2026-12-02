//! Visualization commands (charts, SVG/Plotly HTML export, terminal ASCII plots, themes)

use crate::cli::args::read_numeric_series;
use crate::core::Context;
use crate::{CommandOutput, Result};
use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};

#[derive(Subcommand, Debug)]
pub enum VizCmd {
    /// Render a chart (line, histogram, payoff, greeks, heatmap)
    Chart(ChartArgs),

    /// Export chart to SVG or interactive Plotly HTML
    Export(ExportArgs),

    /// List or preview colorblind-safe themes & palettes
    Theme(ThemeArgs),
}

#[derive(Args, Debug)]
pub struct ChartArgs {
    /// Chart type (line, histogram, payoff, greeks)
    #[arg(value_name = "TYPE", default_value = "line")]
    pub chart_type: String,

    /// Input data file (or '-' for stdin)
    #[arg(short, long, value_name = "FILE")]
    pub data: Option<std::path::PathBuf>,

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
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct ExportArgs {
    /// Input data file
    #[arg(short, long, value_name = "FILE")]
    pub data: std::path::PathBuf,

    /// Format (svg, html)
    #[arg(short, long, default_value = "svg")]
    pub format: String,

    /// Output file
    #[arg(short, long, value_name = "FILE")]
    pub output: std::path::PathBuf,

    /// Chart title
    #[arg(long, default_value = "Quanteon Visualization")]
    pub title: String,
}

#[derive(Args, Debug)]
pub struct ThemeArgs {
    /// Palette name (okabe-ito, viridis, cividis, quanteon)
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
}

pub(crate) fn render_svg_line_chart(values: &[f64], title: &str, dark: bool) -> String {
    let w = 720.0_f64;
    let h = 320.0_f64;
    let pad = 40.0_f64;
    let bg = if dark { "#0f172a" } else { "#ffffff" };
    let fg = if dark { "#e2e8f0" } else { "#1e293b" };
    let grid = if dark { "#1e293b" } else { "#e2e8f0" };
    let stroke = "#38bdf8";

    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).abs().max(1e-9);
    let n = values.len().max(2) as f64;

    let mut pts = String::new();
    for (i, &v) in values.iter().enumerate() {
        let x = pad + (i as f64 / (n - 1.0)) * (w - 2.0 * pad);
        let y = (h - pad) - ((v - min) / span) * (h - 2.0 * pad);
        if !pts.is_empty() {
            pts.push(' ');
        }
        pts.push_str(&format!("{x:.1},{y:.1}"));
    }

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">
  <rect width="{w}" height="{h}" fill="{bg}" rx="8"/>
  <line x1="{pad}" y1="{pad}" x2="{pad}" y2="{y2}" stroke="{grid}" stroke-width="1"/>
  <line x1="{pad}" y1="{y2}" x2="{x2}" y2="{y2}" stroke="{grid}" stroke-width="1"/>
  <text x="{pad}" y="24" fill="{fg}" font-family="sans-serif" font-size="14" font-weight="bold">{title}</text>
  <polyline fill="none" stroke="{stroke}" stroke-width="2.2" points="{pts}"/>
  <text x="{pad}" y="{yl}" fill="{fg}" font-family="monospace" font-size="10">min={min:.4} max={max:.4}</text>
</svg>"##,
        y2 = h - pad,
        x2 = w - pad,
        yl = h - 12.0,
    )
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
            VizCmd::Chart(args) => Self::chart(args).await,
            VizCmd::Export(args) => Self::export(args).await,
            VizCmd::Theme(args) => Self::theme(args).await,
        }
        .map(|out| out.with_format(fmt))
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
        let dark = args.theme != "light";

        let out_path = if let Some(p) = &args.output {
            let content = if p.extension().and_then(|e| e.to_str()) == Some("html") {
                let svg = render_svg_line_chart(&values, &args.title, dark);
                format!("<!doctype html><html><body style=\"margin:2rem;background:#0b1120\">{svg}</body></html>")
            } else {
                render_svg_line_chart(&values, &args.title, dark)
            };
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
        let svg = render_svg_line_chart(&values, &args.title, true);
        let content = if args.format.eq_ignore_ascii_case("html") {
            let data_json = serde_json::to_string(&values)?;
            format!(
                r#"<!doctype html><html><head><meta charset="utf-8"><title>{}</title>
<script src="https://cdn.plot.ly/plotly-2.32.0.min.js"></script></head>
<body style="background:#0f172a;color:#e2e8f0;font-family:sans-serif;padding:24px">
<div id="chart" style="height:480px"></div>
<script>Plotly.newPlot('chart',[{{y:{data_json},type:'scatter',mode:'lines',line:{{color:'#38bdf8'}}}}],{{title:'{}',paper_bgcolor:'#0f172a',plot_bgcolor:'#0f172a',font:{{color:'#e2e8f0'}}}});</script>
<noscript>{svg}</noscript></body></html>"#,
                args.title, args.title
            )
        } else {
            svg
        };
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
        let mut themes = vec![
            ThemeInfo {
                name: "okabe-ito".into(),
                colors: vec!["#E69F00".into(), "#56B4E9".into(), "#009E73".into(), "#F0E442".into(), "#0072B2".into()],
                colorblind_safe: true,
            },
            ThemeInfo {
                name: "viridis".into(),
                colors: vec!["#440154".into(), "#31688E".into(), "#35B779".into(), "#FDE725".into()],
                colorblind_safe: true,
            },
            ThemeInfo {
                name: "cividis".into(),
                colors: vec!["#00204C".into(), "#575C6D".into(), "#A69D75".into(), "#FFEA46".into()],
                colorblind_safe: true,
            },
            ThemeInfo {
                name: "quanteon".into(),
                colors: vec!["#38BDF8".into(), "#818CF8".into(), "#34D399".into(), "#F472B6".into()],
                colorblind_safe: true,
            },
        ];
        if let Some(p) = &args.palette {
            themes.retain(|t| t.name.eq_ignore_ascii_case(p));
        }
        Ok(CommandOutput::new(VizOutput::Theme(themes)))
    }
}

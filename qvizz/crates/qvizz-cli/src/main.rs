//! Thin standalone CLI frontend for QVizz.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use qvizz::{BackendKind, Chart, ChartConfig, ChartData, ChartOutput, ChartType, Palette, Theme};
use rayon::prelude::*;

#[derive(Parser)]
#[command(
    name = "qvizz",
    version,
    about = "QVizz quantitative visualization CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Render a single chart from config and data
    Render {
        #[arg(short, long)]
        config: PathBuf,
        #[arg(short, long)]
        data: PathBuf,
        #[arg(short, long, default_value = "svg")]
        backend: String,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        theme: Option<String>,
    },
    /// Batch render a directory of chart configs
    Batch {
        #[arg(long)]
        config_dir: PathBuf,
        #[arg(long)]
        data_dir: PathBuf,
        #[arg(short, long, default_value = "svg")]
        backend: String,
        #[arg(short, long)]
        output_dir: PathBuf,
        #[arg(short, long, default_value = "4")]
        parallel: usize,
        #[arg(long)]
        theme: Option<String>,
    },
    /// List bundled palettes
    Palettes,
    /// List compiled rendering backends
    Backends,
    /// Validate a chart configuration file
    Validate {
        #[arg(short, long)]
        config: PathBuf,
    },
}

fn load_config(path: &Path) -> Result<ChartConfig, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let is_json = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("json"))
        .unwrap_or(false);
    if is_json {
        ChartConfig::from_json(&raw).map_err(|e| e.to_string())
    } else {
        ChartConfig::from_toml(&raw).map_err(|e| e.to_string())
    }
}

fn load_data(path: &Path) -> Result<ChartData, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "json" {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        if let Ok(cd) = serde_json::from_str::<ChartData>(&raw) {
            return Ok(cd);
        }
        if let Ok(vals) = serde_json::from_str::<Vec<f64>>(&raw) {
            return Ok(ChartData::from_values(vals));
        }
    }
    let mut rdr = csv::Reader::from_path(path).map_err(|e| e.to_string())?;
    let mut vals = Vec::new();
    for rec in rdr.records() {
        let rec = rec.map_err(|e| e.to_string())?;
        if let Some(first) = rec.get(0) {
            if let Ok(v) = first.trim().parse::<f64>() {
                vals.push(v);
            }
        }
    }
    Ok(ChartData::from_values(vals))
}

fn render_one(
    cfg_path: &Path,
    data_path: &Path,
    backend: &str,
    out_path: &Path,
    theme_opt: Option<&str>,
) -> Result<(), String> {
    let cfg = load_config(cfg_path)?;
    let data = load_data(data_path)?;
    let chart = Chart::new(cfg).map_err(|e| e.to_string())?;
    let theme = match theme_opt {
        Some(t) => Theme::by_name(t).map_err(|e| e.to_string())?,
        None => chart.resolve_theme().map_err(|e| e.to_string())?,
    };
    let text = if backend.eq_ignore_ascii_case("html") {
        let spec = chart.build_spec(&data, &theme).map_err(|e| e.to_string())?;
        qvizz::backends::plotly::render_plotly_html(&spec, None)
    } else {
        let kind = BackendKind::from_name(backend).map_err(|e| e.to_string())?;
        let out = chart
            .render_with_theme(&data, kind, &theme)
            .map_err(|e| e.to_string())?;
        match out {
            ChartOutput::Svg(s) | ChartOutput::Html(s) => s,
            other => other.as_text().ok_or("Binary output unsupported")?,
        }
    };
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(out_path, text).map_err(|e| e.to_string())
}

fn run() -> Result<(), String> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Render {
            config,
            data,
            backend,
            output,
            theme,
        } => {
            render_one(&config, &data, &backend, &output, theme.as_deref())?;
            println!("Rendered {}", output.display());
        }
        Commands::Batch {
            config_dir,
            data_dir,
            backend,
            output_dir,
            parallel,
            theme,
        } => {
            std::fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;
            let configs: Vec<PathBuf> = std::fs::read_dir(&config_dir)
                .map_err(|e| e.to_string())?
                .filter_map(|e| e.ok().map(|x| x.path()))
                .filter(|p| {
                    matches!(
                        p.extension().and_then(|s| s.to_str()),
                        Some("toml") | Some("json")
                    )
                })
                .collect();
            let ext = if backend.eq_ignore_ascii_case("plotly") {
                "plotly.json"
            } else if backend.eq_ignore_ascii_case("html") {
                "html"
            } else {
                "svg"
            };
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(parallel.max(1))
                .build()
                .map_err(|e| e.to_string())?;
            let results: Vec<Result<(), String>> = pool.install(|| {
                configs
                    .par_iter()
                    .map(|c| {
                        let stem = c.file_stem().and_then(|s| s.to_str()).unwrap_or("chart");
                        let dj = data_dir.join(format!("{stem}.json"));
                        let dc = data_dir.join(format!("{stem}.csv"));
                        let dp = if dj.exists() { dj } else { dc };
                        let op = output_dir.join(format!("{stem}.{ext}"));
                        render_one(c, &dp, &backend, &op, theme.as_deref())
                    })
                    .collect()
            });
            for r in results {
                r?;
            }
            println!("Batch rendered {} charts", configs.len());
        }
        Commands::Palettes => {
            for name in [
                "okabe-ito",
                "colorblind8",
                "tableau10",
                "viridis",
                "plasma",
                "cividis",
                "blues",
                "greens",
                "oranges",
                "rdbu",
                "rgyb",
                "brbg",
                "piyg",
                "status",
            ] {
                if let Ok(p) = Palette::builtin(name) {
                    println!("{:<14} ({:?}): {}", p.name, p.kind, p.colors.join(" "));
                }
            }
        }
        Commands::Backends => {
            let chart = Chart::new(ChartConfig::new(ChartType::Line)).map_err(|e| e.to_string())?;
            for b in chart.available_backends() {
                println!("{}", b.as_str());
            }
        }
        Commands::Validate { config } => {
            let cfg = load_config(&config)?;
            println!(
                "Valid {} config (v{})",
                cfg.chart_type.as_str(),
                cfg.version
            );
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

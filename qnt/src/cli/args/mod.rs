//! Global CLI arguments and input helpers

use clap::Parser;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::PathBuf;

#[derive(Parser, Debug, Clone, Default)]
pub struct GlobalArgs {
    /// Configuration file path
    #[arg(short, long, global = true, env = "QUANTEON_CONFIG")]
    pub config: Option<PathBuf>,

    /// Profile to use
    #[arg(short, long, global = true, env = "QUANTEON_PROFILE")]
    pub profile: Option<String>,

    /// Output format (table, json, csv, yaml, toml)
    #[arg(short = 'f', long = "format", global = true, value_enum, default_value = "table")]
    pub format: OutputFormat,

    /// Output file path (stdout if omitted)
    #[arg(short = 'o', long = "output", global = true)]
    pub output: Option<PathBuf>,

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
    pub workdir: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    #[default]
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

pub fn parse_key_value(s: &str) -> std::result::Result<(String, String), String> {
    let pos = s.find('=').ok_or_else(|| "expected KEY=VALUE format".to_string())?;
    Ok((s[..pos].to_string(), s[pos + 1..].to_string()))
}

/// Read numeric series from a file (CSV, JSON, or newline-delimited) or stdin (`-`).
pub fn read_numeric_series(path: Option<&PathBuf>, column: Option<&str>) -> crate::Result<Vec<f64>> {
    let raw = match path {
        Some(p) if p.as_os_str() != "-" => std::fs::read_to_string(p)?,
        _ => {
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf)?;
            buf
        }
    };

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(vec![]);
    }

    // Try JSON array or object with "samples"/"values"/"data"
    if trimmed.starts_with('[') {
        if let Ok(vals) = serde_json::from_str::<Vec<f64>>(trimmed) {
            return Ok(vals);
        }
        if let Ok(objs) = serde_json::from_str::<Vec<serde_json::Value>>(trimmed) {
            let col = column.unwrap_or("value");
            let vals: Vec<f64> = objs
                .iter()
                .filter_map(|o| o.get(col).and_then(|v| v.as_f64()))
                .collect();
            if !vals.is_empty() {
                return Ok(vals);
            }
        }
    } else if trimmed.starts_with('{') {
        if let Ok(obj) = serde_json::from_str::<serde_json::Value>(trimmed) {
            for key in [column, Some("samples"), Some("values"), Some("data"), Some("returns")]
                .into_iter()
                .flatten()
            {
                if let Some(arr) = obj.get(key).and_then(|v| v.as_array()) {
                    let vals: Vec<f64> = arr.iter().filter_map(|v| v.as_f64()).collect();
                    if !vals.is_empty() {
                        return Ok(vals);
                    }
                }
            }
        }
    }

    // Try CSV
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(trimmed.as_bytes());
    if let Ok(headers) = rdr.headers() {
        let col_idx = if let Some(col_name) = column {
            headers.iter().position(|h| h.eq_ignore_ascii_case(col_name))
        } else {
            headers
                .iter()
                .position(|h| matches!(h.to_lowercase().as_str(), "value" | "close" | "return" | "returns" | "x"))
                .or(Some(0))
        };
        if let Some(idx) = col_idx {
            let mut out = Vec::new();
            for rec in rdr.records().flatten() {
                if let Some(cell) = rec.get(idx) {
                    if let Ok(v) = cell.trim().parse::<f64>() {
                        out.push(v);
                    }
                }
            }
            if !out.is_empty() {
                return Ok(out);
            }
        }
    }

    // Fallback: whitespace/newline/comma-separated numbers
    let out: Vec<f64> = trimmed
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    Ok(out)
}

//! Report generation (HTML, Markdown, Jupyter, PDF) with embedded SVG charts and theming

use crate::cli::commands::viz::render_svg_line_chart;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum ReportError {
    #[error("Template '{0}' not found")]
    TemplateNotFound(String),

    #[error("Invalid template: {0}")]
    InvalidTemplate(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportTemplateInfo {
    pub name: String,
    pub description: String,
    pub sections: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GalleryEntry {
    pub title: String,
    pub template: String,
    pub format: String,
    pub path: String,
    pub created_at: DateTime<Utc>,
}

pub struct ReportGenerator {
    root: PathBuf,
}

impl ReportGenerator {
    pub fn new(root: PathBuf) -> crate::Result<Self> {
        std::fs::create_dir_all(&root)?;
        std::fs::create_dir_all(root.join("templates"))?;
        Ok(Self { root })
    }

    pub fn builtin_templates() -> Vec<ReportTemplateInfo> {
        vec![
            ReportTemplateInfo {
                name: "experiment-summary".into(),
                description: "Experiment parameters, metrics, artifacts, and plots".into(),
                sections: vec!["Overview".into(), "Parameters".into(), "Metrics".into(), "Charts".into()],
            },
            ReportTemplateInfo {
                name: "model-validation".into(),
                description: "In/out-of-sample fit, residuals, and posterior predictive checks".into(),
                sections: vec!["Summary".into(), "Residuals".into(), "Diagnostics".into()],
            },
            ReportTemplateInfo {
                name: "backtest-tearsheet".into(),
                description: "Equity curve, drawdown, risk metrics, and trade analysis".into(),
                sections: vec!["Performance".into(), "Equity Curve".into(), "Risk".into()],
            },
            ReportTemplateInfo {
                name: "risk-report".into(),
                description: "VaR/CVaR, factor decomposition, stress tests, correlation".into(),
                sections: vec!["VaR/CVaR".into(), "Exposure".into(), "Stress Tests".into()],
            },
            ReportTemplateInfo {
                name: "calibration-diagnostics".into(),
                description: "Trace plots, R-hat, ESS, and divergence summary".into(),
                sections: vec!["Convergence".into(), "Posteriors".into()],
            },
            ReportTemplateInfo {
                name: "portfolio-attribution".into(),
                description: "Factor, sector, selection, and allocation attribution".into(),
                sections: vec!["Weights".into(), "Attribution".into(), "Frontier".into()],
            },
        ]
    }

    pub fn render(
        &self,
        template: &str,
        data: &serde_json::Value,
        format: &str,
        theme: &str,
        embed_charts: bool,
    ) -> crate::Result<String> {
        let dark = theme.eq_ignore_ascii_case("dark");
        let series = extract_numeric_series(data);
        let svg = if embed_charts && !series.is_empty() {
            render_svg_line_chart(&series, template, dark)
        } else {
            String::new()
        };

        let pretty_json = serde_json::to_string_pretty(data)?;

        match format.to_lowercase().as_str() {
            "markdown" | "md" => {
                let mut md = format!(
                    "---\ntitle: \"Quanteon Report: {template}\"\ngenerated_at: \"{}\"\n---\n\n# {template}\n\n```mermaid\nflowchart LR\n  Data[Market / Input Data] --> Engine[Quanteon Core]\n  Engine --> Report[Generated Report]\n```\n\n## Data Summary\n\n```json\n{pretty_json}\n```\n",
                    Utc::now().to_rfc3339()
                );
                if !svg.is_empty() {
                    use base64::Engine;
                    let b64 = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
                    md.push_str(&format!("\n![Chart](data:image/svg+xml;base64,{b64})\n"));
                }
                Ok(md)
            }
            "jupyter" | "ipynb" => {
                let nb = serde_json::json!({
                    "nbformat": 4,
                    "nbformat_minor": 5,
                    "metadata": { "kernelspec": { "display_name": "Python 3", "name": "python3" } },
                    "cells": [
                        { "cell_type": "markdown", "metadata": {}, "source": [format!("# Quanteon Report: {template}\n")] },
                        { "cell_type": "code", "metadata": {}, "outputs": [], "execution_count": null, "source": [format!("report_data = {pretty_json}\nprint(list(report_data.keys()) if isinstance(report_data, dict) else len(report_data))\n")] }
                    ]
                });
                Ok(serde_json::to_string_pretty(&nb)?)
            }
            _ => {
                let (bg, fg, card) = if dark {
                    ("#0b1120", "#e2e8f0", "#111827")
                } else {
                    ("#f8fafc", "#0f172a", "#ffffff")
                };
                Ok(format!(
                    r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>Quanteon — {template}</title>
<style>
  :root {{ --bg: {bg}; --fg: {fg}; --card: {card}; --accent: #38bdf8; }}
  body {{ margin: 0; padding: 2rem; font-family: system-ui, -apple-system, sans-serif; background: var(--bg); color: var(--fg); }}
  .card {{ background: var(--card); border-radius: 12px; padding: 1.5rem; margin-bottom: 1.5rem; box-shadow: 0 4px 20px rgba(0,0,0,0.15); }}
  pre {{ overflow-x: auto; font-size: 0.85rem; }}
</style>
</head>
<body>
  <div class="card">
    <h1>Quanteon Report: {template}</h1>
    <p>Generated at {} | Theme: {theme}</p>
  </div>
  {}
  <div class="card">
    <h2>Metrics &amp; Data</h2>
    <pre>{pretty_json}</pre>
  </div>
</body>
</html>"#,
                    Utc::now().to_rfc3339(),
                    if svg.is_empty() {
                        String::new()
                    } else {
                        format!("<div class=\"card\"><h2>Visualization</h2>{svg}</div>")
                    }
                ))
            }
        }
    }

    pub fn record_gallery(&self, entry: GalleryEntry) -> crate::Result<()> {
        let path = self.root.join("gallery.json");
        let mut entries: Vec<GalleryEntry> = if path.exists() {
            serde_json::from_str(&std::fs::read_to_string(&path)?).unwrap_or_default()
        } else {
            vec![]
        };
        entries.push(entry);
        std::fs::write(path, serde_json::to_string_pretty(&entries)?)?;
        Ok(())
    }

    pub fn list_gallery(&self) -> crate::Result<Vec<GalleryEntry>> {
        let path = self.root.join("gallery.json");
        if !path.exists() {
            return Ok(vec![]);
        }
        Ok(serde_json::from_str(&std::fs::read_to_string(path)?).unwrap_or_default())
    }

    pub fn root(&self) -> &PathBuf {
        &self.root
    }
}

fn extract_numeric_series(v: &serde_json::Value) -> Vec<f64> {
    if let Some(arr) = v.as_array() {
        let nums: Vec<f64> = arr.iter().filter_map(|x| x.as_f64()).collect();
        if !nums.is_empty() {
            return nums;
        }
    }
    if let Some(obj) = v.as_object() {
        for key in ["equity_curve", "samples", "values", "data"] {
            if let Some(arr) = obj.get(key).and_then(|x| x.as_array()) {
                let nums: Vec<f64> = arr.iter().filter_map(|x| x.as_f64()).collect();
                if !nums.is_empty() {
                    return nums;
                }
            }
        }
    }
    vec![]
}

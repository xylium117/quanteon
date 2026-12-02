//! Output formatting (table, json, csv, yaml, toml) and file/stdout writing

pub use crate::cli::args::OutputFormat;
use serde::Serialize;
use std::path::Path;
use tabled::{builder::Builder, settings::Style};

#[derive(Debug, Clone)]
pub struct OutputFormatter {
    format: OutputFormat,
    output_file: Option<std::path::PathBuf>,
}

pub fn get_formatter(format: OutputFormat) -> OutputFormatter {
    OutputFormatter {
        format,
        output_file: None,
    }
}

impl OutputFormatter {
    pub fn with_output_file(mut self, path: Option<std::path::PathBuf>) -> Self {
        self.output_file = path;
        self
    }

    pub fn format_to_string<T: Serialize>(&self, data: &T) -> crate::Result<String> {
        let value = serde_json::to_value(data)?;
        match self.format {
            OutputFormat::Json => Ok(serde_json::to_string_pretty(&value)?),
            OutputFormat::Yaml => serde_yaml::to_string(&value)
                .map_err(|e| crate::Error::Internal(format!("YAML serialization error: {e}"))),
            OutputFormat::Toml => toml::to_string_pretty(&value)
                .map_err(|e| crate::Error::Internal(format!("TOML serialization error: {e}"))),
            OutputFormat::Csv => value_to_csv(&value),
            OutputFormat::Table => Ok(value_to_table(&value)),
        }
    }

    pub fn print<T: Serialize>(&self, data: &T) -> crate::Result<()> {
        let rendered = self.format_to_string(data)?;
        if let Some(path) = &self.output_file {
            write_output_file(path, &rendered)?;
        } else {
            println!("{rendered}");
        }
        Ok(())
    }
}

pub fn write_output_file(path: &Path, content: &str) -> crate::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, content)?;
    Ok(())
}

fn value_to_csv(value: &serde_json::Value) -> crate::Result<String> {
    let mut wtr = csv::Writer::from_writer(vec![]);
    let rows: Vec<&serde_json::Value> = match value {
        serde_json::Value::Array(arr) => arr.iter().collect(),
        serde_json::Value::Object(map) => {
            // Unwrap tagged enum like {"type": "...", "<Variant>": [...]} if single data field
            if let Some(inner) = unwrap_tagged_enum(map) {
                return value_to_csv(inner);
            }
            vec![value]
        }
        _ => vec![value],
    };

    if rows.is_empty() {
        return Ok(String::new());
    }

    if let Some(serde_json::Value::Object(first_map)) = rows.first() {
        let headers: Vec<String> = first_map.keys().cloned().collect();
        wtr.write_record(&headers)
            .map_err(|e| crate::Error::Internal(e.to_string()))?;
        for row in &rows {
            if let serde_json::Value::Object(m) = row {
                let record: Vec<String> = headers
                    .iter()
                    .map(|h| m.get(h).map(scalar_string).unwrap_or_default())
                    .collect();
                wtr.write_record(&record)
                    .map_err(|e| crate::Error::Internal(e.to_string()))?;
            }
        }
    } else {
        wtr.write_record(["value"])
            .map_err(|e| crate::Error::Internal(e.to_string()))?;
        for row in &rows {
            wtr.write_record([scalar_string(row)])
                .map_err(|e| crate::Error::Internal(e.to_string()))?;
        }
    }

    let bytes = wtr
        .into_inner()
        .map_err(|e| crate::Error::Internal(e.to_string()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn value_to_table(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Object(map) => {
            if let Some(inner) = unwrap_tagged_enum(map) {
                return value_to_table(inner);
            }
            let mut builder = Builder::default();
            builder.push_record(["Field", "Value"]);
            for (k, v) in map {
                builder.push_record([k.as_str(), &scalar_string(v)]);
            }
            builder.build().with(Style::rounded()).to_string()
        }
        serde_json::Value::Array(arr) => {
            if arr.is_empty() {
                return "(empty)".to_string();
            }
            if let Some(serde_json::Value::Object(first)) = arr.first() {
                let headers: Vec<String> = first.keys().cloned().collect();
                let mut builder = Builder::default();
                builder.push_record(headers.iter().map(|s| s.as_str()));
                for item in arr {
                    if let serde_json::Value::Object(m) = item {
                        let row: Vec<String> = headers
                            .iter()
                            .map(|h| m.get(h).map(scalar_string).unwrap_or_default())
                            .collect();
                        builder.push_record(row);
                    }
                }
                builder.build().with(Style::rounded()).to_string()
            } else {
                let mut builder = Builder::default();
                builder.push_record(["Index", "Value"]);
                for (i, item) in arr.iter().enumerate() {
                    builder.push_record([i.to_string(), scalar_string(item)]);
                }
                builder.build().with(Style::rounded()).to_string()
            }
        }
        other => scalar_string(other),
    }
}

fn unwrap_tagged_enum(map: &serde_json::Map<String, serde_json::Value>) -> Option<&serde_json::Value> {
    if map.len() == 2 && map.contains_key("type") {
        for (k, v) in map {
            if k != "type" {
                return Some(v);
            }
        }
    }
    None
}

fn scalar_string(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => "".to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                if f.fract().abs() < 1e-12 && f.abs() < 1e15 {
                    format!("{:.0}", f)
                } else {
                    format!("{:.6}", f)
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_string()
                }
            } else {
                n.to_string()
            }
        }
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(arr) => {
            if arr.len() <= 6 {
                let items: Vec<String> = arr.iter().map(scalar_string).collect();
                format!("[{}]", items.join(", "))
            } else {
                format!("[{} items]", arr.len())
            }
        }
        serde_json::Value::Object(_) => serde_json::to_string(v).unwrap_or_default(),
    }
}

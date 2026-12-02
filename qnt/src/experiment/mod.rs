//! Experiment management: blake3 content-addressed artifact store, SQLite index, templates, reproducibility

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum ExperimentError {
    #[error("Experiment '{0}' not found")]
    NotFound(String),

    #[error("Experiment '{0}' already exists")]
    AlreadyExists(String),

    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Invalid experiment configuration: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentRecord {
    pub id: String,
    pub name: String,
    pub template: String,
    pub status: String,
    pub description: String,
    pub git_commit: Option<String>,
    pub git_dirty: bool,
    pub config_hash: String,
    pub seed: u64,
    pub params: BTreeMap<String, String>,
    pub metrics: BTreeMap<String, f64>,
    pub tags: Vec<String>,
    pub artifacts: Vec<ArtifactRef>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactRef {
    pub name: String,
    pub blake3_hash: String,
    pub size_bytes: usize,
}

pub struct ExperimentManager {
    root: PathBuf,
    artifacts_dir: PathBuf,
    db_path: PathBuf,
}

impl ExperimentManager {
    pub fn new(root: PathBuf) -> crate::Result<Self> {
        let artifacts_dir = root.join("artifacts");
        std::fs::create_dir_all(&artifacts_dir)?;
        let db_path = root.join("index.db");
        let mgr = Self {
            root,
            artifacts_dir,
            db_path,
        };
        mgr.init_db()?;
        Ok(mgr)
    }

    fn conn(&self) -> std::result::Result<Connection, ExperimentError> {
        Ok(Connection::open(&self.db_path)?)
    }

    fn init_db(&self) -> std::result::Result<(), ExperimentError> {
        let conn = self.conn()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS experiments (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                template TEXT NOT NULL,
                status TEXT NOT NULL,
                description TEXT NOT NULL,
                git_commit TEXT,
                git_dirty INTEGER NOT NULL DEFAULT 0,
                config_hash TEXT NOT NULL,
                seed INTEGER NOT NULL DEFAULT 42,
                params_json TEXT NOT NULL,
                metrics_json TEXT NOT NULL,
                tags_json TEXT NOT NULL,
                artifacts_json TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_exp_name ON experiments(name);
            CREATE INDEX IF NOT EXISTS idx_exp_status ON experiments(status);",
        )?;
        Ok(())
    }

    pub fn store_artifact(&self, name: &str, bytes: &[u8]) -> crate::Result<ArtifactRef> {
        let hash = blake3::hash(bytes).to_hex().to_string();
        let path = self.artifacts_dir.join(&hash);
        if !path.exists() {
            std::fs::write(&path, bytes)?;
        }
        Ok(ArtifactRef {
            name: name.to_string(),
            blake3_hash: hash,
            size_bytes: bytes.len(),
        })
    }

    pub fn scaffold_dir(
        dir: &Path,
        name: &str,
        template: &str,
        description: Option<&str>,
    ) -> crate::Result<()> {
        std::fs::create_dir_all(dir)?;
        let desc = description.unwrap_or("Quanteon quantitative experiment");
        let exp_toml = format!(
            r#"[experiment]
name = "{name}"
template = "{template}"
description = "{desc}"
seed = 42

[crates]
quantcore = "0.2"
qdata = "0.1"
qallocation = "0.1"
qsim = "0.1"
"#
        );
        let params_yaml = match template {
            "backtest" => "strategy: sma-crossover\nfast: 10\nslow: 30\ncapital: 100000.0\ncosts_bps: 5.0\n",
            "calibration" => "model: gbm\nmethod: mle\nchains: 4\ndraws: 1000\n",
            "portfolio" => "method: risk-parity\nrisk_free: 0.04\nmax_weight: 0.4\nrebalance: monthly\n",
            _ => "seed: 42\niterations: 1000\n",
        };
        std::fs::write(dir.join("experiment.toml"), exp_toml)?;
        std::fs::write(dir.join("params.yaml"), params_yaml)?;
        std::fs::write(dir.join(".gitignore"), "artifacts/\n*.db\n*.parquet\ntarget/\n")?;
        std::fs::write(
            dir.join("README.md"),
            format!("# {name}\n\nTemplate: `{template}`\n\n{desc}\n"),
        )?;
        Ok(())
    }

    pub fn record_run(&self, rec: &ExperimentRecord) -> crate::Result<()> {
        let conn = self.conn().map_err(crate::Error::Experiment)?;
        conn.execute(
            "INSERT OR REPLACE INTO experiments (
                id, name, template, status, description, git_commit, git_dirty,
                config_hash, seed, params_json, metrics_json, tags_json, artifacts_json,
                created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                rec.id,
                rec.name,
                rec.template,
                rec.status,
                rec.description,
                rec.git_commit,
                rec.git_dirty as i32,
                rec.config_hash,
                rec.seed as i64,
                serde_json::to_string(&rec.params)?,
                serde_json::to_string(&rec.metrics)?,
                serde_json::to_string(&rec.tags)?,
                serde_json::to_string(&rec.artifacts)?,
                rec.created_at.to_rfc3339(),
                rec.updated_at.to_rfc3339(),
            ],
        )
        .map_err(ExperimentError::Db)?;
        Ok(())
    }

    pub fn get(&self, id_or_name: &str) -> crate::Result<ExperimentRecord> {
        let conn = self.conn().map_err(crate::Error::Experiment)?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, template, status, description, git_commit, git_dirty,
                        config_hash, seed, params_json, metrics_json, tags_json, artifacts_json,
                        created_at, updated_at
                 FROM experiments WHERE id = ?1 OR name = ?1 ORDER BY updated_at DESC LIMIT 1",
            )
            .map_err(ExperimentError::Db)?;
        let row = stmt
            .query_row(params![id_or_name], row_to_record)
            .map_err(|_| ExperimentError::NotFound(id_or_name.to_string()))?;
        Ok(row)
    }

    pub fn list(
        &self,
        status: Option<&str>,
        tag: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> crate::Result<Vec<ExperimentRecord>> {
        let conn = self.conn().map_err(crate::Error::Experiment)?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, template, status, description, git_commit, git_dirty,
                        config_hash, seed, params_json, metrics_json, tags_json, artifacts_json,
                        created_at, updated_at
                 FROM experiments ORDER BY updated_at DESC LIMIT ?1 OFFSET ?2",
            )
            .map_err(ExperimentError::Db)?;
        let rows = stmt
            .query_map(params![limit as i64, offset as i64], row_to_record)
            .map_err(ExperimentError::Db)?;
        let mut out = Vec::new();
        for r in rows.flatten() {
            if let Some(st) = status {
                if !r.status.eq_ignore_ascii_case(st) {
                    continue;
                }
            }
            if let Some(tg) = tag {
                if !r.tags.iter().any(|t| t == tg) {
                    continue;
                }
            }
            out.push(r);
        }
        Ok(out)
    }

    pub fn delete(&self, id_or_name: &str) -> crate::Result<usize> {
        let conn = self.conn().map_err(crate::Error::Experiment)?;
        let n = conn
            .execute(
                "DELETE FROM experiments WHERE id = ?1 OR name = ?1",
                params![id_or_name],
            )
            .map_err(ExperimentError::Db)?;
        Ok(n)
    }

    pub fn new_id() -> String {
        Uuid::new_v4().to_string()[..8].to_string()
    }

    pub fn git_info(dir: &Path) -> (Option<String>, bool) {
        let commit = std::process::Command::new("git")
            .args(["rev-parse", "--short", "HEAD"])
            .current_dir(dir)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        let dirty = std::process::Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(dir)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| !o.stdout.is_empty())
            .unwrap_or(false);
        (commit, dirty)
    }

    pub fn root(&self) -> &PathBuf {
        &self.root
    }
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<ExperimentRecord> {
    let params_json: String = row.get(9)?;
    let metrics_json: String = row.get(10)?;
    let tags_json: String = row.get(11)?;
    let artifacts_json: String = row.get(12)?;
    let created_s: String = row.get(13)?;
    let updated_s: String = row.get(14)?;

    Ok(ExperimentRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        template: row.get(2)?,
        status: row.get(3)?,
        description: row.get(4)?,
        git_commit: row.get(5)?,
        git_dirty: row.get::<_, i32>(6)? != 0,
        config_hash: row.get(7)?,
        seed: row.get::<_, i64>(8)? as u64,
        params: serde_json::from_str(&params_json).unwrap_or_default(),
        metrics: serde_json::from_str(&metrics_json).unwrap_or_default(),
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        artifacts: serde_json::from_str(&artifacts_json).unwrap_or_default(),
        created_at: DateTime::parse_from_rfc3339(&created_s)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now()),
        updated_at: DateTime::parse_from_rfc3339(&updated_s)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now()),
    })
}

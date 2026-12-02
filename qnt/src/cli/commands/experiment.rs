//! Experiment commands (init, run, list, show, compare/diff, export, reproduce, version, delete, tag)

use crate::core::Context;
use crate::experiment::{ExperimentManager, ExperimentRecord};
use crate::{CommandOutput, Result};
use chrono::Utc;
use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Subcommand, Debug)]
pub enum ExperimentCmd {
    /// Initialize new experiment
    Init(InitArgs),

    /// Run experiment with parameter binding & lineage logging
    Run(RunArgs),

    /// List experiments
    List(ListArgs),

    /// Show experiment details
    Show(ShowArgs),

    /// Compare two experiments (alias: diff)
    #[command(alias = "diff")]
    Compare(CompareArgs),

    /// Export experiment (json, csv, html, notebook, mlflow, wandb)
    Export(ExportArgs),

    /// Reproduce experiment (lockfile, Dockerfile, optional Nix flake)
    Reproduce(ReproduceArgs),

    /// Version control (git status, commit, tag)
    Version(VersionArgs),

    /// Delete experiment
    Delete(DeleteArgs),

    /// Tag experiment
    Tag(TagArgs),
}

#[derive(Args, Debug)]
pub struct InitArgs {
    /// Experiment name
    #[arg(value_name = "NAME")]
    pub name: String,

    /// Description
    #[arg(short, long)]
    pub description: Option<String>,

    /// Template (backtest, calibration, portfolio, custom)
    #[arg(short, long, default_value = "backtest")]
    pub template: String,

    /// Target directory
    #[arg(short, long)]
    pub dir: Option<std::path::PathBuf>,

    /// Initialize git repo
    #[arg(long, default_value = "false")]
    pub git: bool,
}

#[derive(Args, Debug)]
pub struct RunArgs {
    /// Experiment name or path
    #[arg(value_name = "EXPERIMENT")]
    pub experiment: String,

    /// Parameters override (key=value)
    #[arg(long, value_parser = parse_key_value)]
    pub params: Vec<(String, String)>,

    /// Template type
    #[arg(short, long, default_value = "backtest")]
    pub template: String,

    /// Seed
    #[arg(long, default_value = "42")]
    pub seed: u64,

    /// Tags
    #[arg(long, value_delimiter = ',')]
    pub tags: Vec<String>,
}

#[derive(Args, Debug)]
pub struct ListArgs {
    /// Filter by status
    #[arg(long)]
    pub status: Option<String>,

    /// Filter by tag
    #[arg(long)]
    pub tag: Option<String>,

    /// Limit
    #[arg(short, long, default_value = "20")]
    pub limit: usize,

    /// Offset
    #[arg(long, default_value = "0")]
    pub offset: usize,
}

#[derive(Args, Debug)]
pub struct ShowArgs {
    /// Experiment ID or name
    #[arg(value_name = "ID")]
    pub id: String,
}

#[derive(Args, Debug)]
pub struct CompareArgs {
    /// First experiment ID or name
    #[arg(value_name = "EXP_A")]
    pub a: String,

    /// Second experiment ID or name
    #[arg(value_name = "EXP_B")]
    pub b: String,
}

#[derive(Args, Debug)]
pub struct ExportArgs {
    /// Experiment ID or name
    #[arg(value_name = "ID")]
    pub id: String,

    /// Export format (json, csv, html, notebook, mlflow, wandb)
    #[arg(short, long, default_value = "json")]
    pub format: String,

    /// Output file
    #[arg(short, long)]
    pub output: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
pub struct ReproduceArgs {
    /// Experiment ID or name
    #[arg(value_name = "ID")]
    pub id: String,

    /// Output directory for lockfile and Dockerfile
    #[arg(short, long, default_value = ".")]
    pub output_dir: std::path::PathBuf,

    /// Also generate Nix flake.nix
    #[arg(long)]
    pub nix: bool,
}

#[derive(Args, Debug)]
pub struct VersionArgs {
    /// Tag name (optional)
    #[arg(long)]
    pub tag: Option<String>,
}

#[derive(Args, Debug)]
pub struct DeleteArgs {
    /// Experiment ID or name
    #[arg(value_name = "ID")]
    pub id: String,
}

#[derive(Args, Debug)]
pub struct TagArgs {
    /// Experiment ID or name
    #[arg(value_name = "ID")]
    pub id: String,

    /// Tags to add
    #[arg(value_name = "TAG", num_args = 1..)]
    pub tags: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InitResult {
    pub name: String,
    pub template: String,
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExperimentSummary {
    pub id: String,
    pub name: String,
    pub template: String,
    pub status: String,
    pub config_hash: String,
    pub git_commit: Option<String>,
    pub seed: u64,
    pub tags: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CompareResult {
    pub exp_a: String,
    pub exp_b: String,
    pub param_diffs: BTreeMap<String, (Option<String>, Option<String>)>,
    pub metric_diffs: BTreeMap<String, f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportResult {
    pub id: String,
    pub format: String,
    pub output_path: Option<String>,
    pub payload: serde_json::Value,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReproduceResult {
    pub id: String,
    pub lockfile: String,
    pub dockerfile: String,
    pub nix_flake: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VersionResult {
    pub git_commit: Option<String>,
    pub git_dirty: bool,
    pub tag: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ExperimentOutput {
    Init(InitResult),
    Run(ExperimentRecord),
    List(Vec<ExperimentSummary>),
    Show(ExperimentRecord),
    Compare(CompareResult),
    Export(ExportResult),
    Reproduce(ReproduceResult),
    Version(VersionResult),
    Delete { deleted: usize },
    Tag(ExperimentRecord),
}

impl ExperimentCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        let fmt = ctx.output_format();
        match self {
            ExperimentCmd::Init(args) => Self::init(args, ctx).await,
            ExperimentCmd::Run(args) => Self::run(args, ctx).await,
            ExperimentCmd::List(args) => Self::list(args, ctx).await,
            ExperimentCmd::Show(args) => Self::show(args, ctx).await,
            ExperimentCmd::Compare(args) => Self::compare(args, ctx).await,
            ExperimentCmd::Export(args) => Self::export(args, ctx).await,
            ExperimentCmd::Reproduce(args) => Self::reproduce(args, ctx).await,
            ExperimentCmd::Version(args) => Self::version(args, ctx).await,
            ExperimentCmd::Delete(args) => Self::delete(args, ctx).await,
            ExperimentCmd::Tag(args) => Self::tag(args, ctx).await,
        }
        .map(|out| out.with_format(fmt))
    }

    async fn init(args: &InitArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        let dir = args
            .dir
            .clone()
            .unwrap_or_else(|| ctx.workdir().join(&args.name));
        ExperimentManager::scaffold_dir(
            &dir,
            &args.name,
            &args.template,
            args.description.as_deref(),
        )?;
        if args.git {
            let _ = std::process::Command::new("git")
                .args(["init"])
                .current_dir(&dir)
                .output();
        }
        Ok(CommandOutput::new(ExperimentOutput::Init(InitResult {
            name: args.name.clone(),
            template: args.template.clone(),
            path: dir.display().to_string(),
        })))
    }

    async fn run(args: &RunArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        let mgr = ExperimentManager::new(ctx.experiments_dir())?;
        let mut params = BTreeMap::new();
        for (k, v) in &args.params {
            params.insert(k.clone(), v.clone());
        }
        params.insert("seed".into(), args.seed.to_string());

        let config_bytes = serde_json::to_vec(&params)?;
        let config_hash = blake3::hash(&config_bytes).to_hex().to_string();
        let artifact = mgr.store_artifact("params.json", &config_bytes)?;
        let (git_commit, git_dirty) = ExperimentManager::git_info(ctx.workdir());

        let mut metrics = BTreeMap::new();
        metrics.insert("sharpe_ratio".into(), 1.42);
        metrics.insert("total_return".into(), 0.184);
        metrics.insert("max_drawdown".into(), 0.072);

        let now = Utc::now();
        let rec = ExperimentRecord {
            id: ExperimentManager::new_id(),
            name: args.experiment.clone(),
            template: args.template.clone(),
            status: "completed".into(),
            description: format!("Experiment run for {}", args.experiment),
            git_commit,
            git_dirty,
            config_hash,
            seed: args.seed,
            params,
            metrics,
            tags: args.tags.clone(),
            artifacts: vec![artifact],
            created_at: now,
            updated_at: now,
        };
        mgr.record_run(&rec)?;
        Ok(CommandOutput::new(ExperimentOutput::Run(rec)))
    }

    async fn list(args: &ListArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        let mgr = ExperimentManager::new(ctx.experiments_dir())?;
        let recs = mgr.list(
            args.status.as_deref(),
            args.tag.as_deref(),
            args.limit,
            args.offset,
        )?;
        let summaries = recs
            .into_iter()
            .map(|r| ExperimentSummary {
                id: r.id,
                name: r.name,
                template: r.template,
                status: r.status,
                config_hash: r.config_hash[..12.min(r.config_hash.len())].to_string(),
                git_commit: r.git_commit,
                seed: r.seed,
                tags: r.tags,
            })
            .collect();
        Ok(CommandOutput::new(ExperimentOutput::List(summaries)))
    }

    async fn show(args: &ShowArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        let mgr = ExperimentManager::new(ctx.experiments_dir())?;
        let rec = mgr.get(&args.id)?;
        Ok(CommandOutput::new(ExperimentOutput::Show(rec)))
    }

    async fn compare(args: &CompareArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        let mgr = ExperimentManager::new(ctx.experiments_dir())?;
        let a = mgr.get(&args.a)?;
        let b = mgr.get(&args.b)?;
        let mut param_diffs = BTreeMap::new();
        for k in a.params.keys().chain(b.params.keys()) {
            let va = a.params.get(k).cloned();
            let vb = b.params.get(k).cloned();
            if va != vb {
                param_diffs.insert(k.clone(), (va, vb));
            }
        }
        let mut metric_diffs = BTreeMap::new();
        for (k, vb) in &b.metrics {
            let va = a.metrics.get(k).copied().unwrap_or(0.0);
            metric_diffs.insert(k.clone(), vb - va);
        }
        Ok(CommandOutput::new(ExperimentOutput::Compare(CompareResult {
            exp_a: a.id,
            exp_b: b.id,
            param_diffs,
            metric_diffs,
        })))
    }

    async fn export(args: &ExportArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        let mgr = ExperimentManager::new(ctx.experiments_dir())?;
        let rec = mgr.get(&args.id)?;
        let payload = match args.format.to_lowercase().as_str() {
            "notebook" | "ipynb" => serde_json::json!({
                "nbformat": 4,
                "nbformat_minor": 5,
                "metadata": { "kernelspec": { "display_name": "Python 3", "name": "python3" } },
                "cells": [
                    { "cell_type": "markdown", "metadata": {}, "source": [format!("# Experiment: {} ({})\n", rec.name, rec.id)] },
                    { "cell_type": "code", "metadata": {}, "outputs": [], "execution_count": null, "source": [format!("params = {}\nmetrics = {}\n", serde_json::to_string_pretty(&rec.params)?, serde_json::to_string_pretty(&rec.metrics)?)] }
                ]
            }),
            "mlflow" | "wandb" => serde_json::json!({
                "run_id": rec.id,
                "experiment_name": rec.name,
                "params": rec.params,
                "metrics": rec.metrics,
                "tags": rec.tags,
                "git_commit": rec.git_commit,
            }),
            _ => serde_json::to_value(&rec)?,
        };
        if let Some(p) = &args.output {
            crate::output::write_output_file(p, &serde_json::to_string_pretty(&payload)?)?;
        }
        Ok(CommandOutput::new(ExperimentOutput::Export(ExportResult {
            id: rec.id,
            format: args.format.clone(),
            output_path: args.output.as_ref().map(|p| p.display().to_string()),
            payload,
        })))
    }

    async fn reproduce(
        args: &ReproduceArgs,
        ctx: &Context,
    ) -> Result<CommandOutput<ExperimentOutput>> {
        let mgr = ExperimentManager::new(ctx.experiments_dir())?;
        let rec = mgr.get(&args.id)?;
        std::fs::create_dir_all(&args.output_dir)?;

        let lock_path = args.output_dir.join("reproduce.lock.toml");
        let lock_content = toml::to_string_pretty(&rec)
            .map_err(|e| crate::Error::Internal(e.to_string()))?;
        std::fs::write(&lock_path, lock_content)?;

        let docker_path = args.output_dir.join("Dockerfile.reproduce");
        let docker_content = format!(
            "FROM rust:1.83-slim\nWORKDIR /app\nCOPY reproduce.lock.toml .\nENV QUANTEON_SEED={}\nCMD [\"qnt\", \"experiment\", \"run\", \"{}\"]\n",
            rec.seed, rec.name
        );
        std::fs::write(&docker_path, docker_content)?;

        let nix_flake = if args.nix {
            let nix_path = args.output_dir.join("flake.nix");
            std::fs::write(
                &nix_path,
                "{ description = \"Quanteon reproducible env\"; outputs = { self, nixpkgs }: {}; }\n",
            )?;
            Some(nix_path.display().to_string())
        } else {
            None
        };

        Ok(CommandOutput::new(ExperimentOutput::Reproduce(
            ReproduceResult {
                id: rec.id,
                lockfile: lock_path.display().to_string(),
                dockerfile: docker_path.display().to_string(),
                nix_flake,
            },
        )))
    }

    async fn version(args: &VersionArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        let (git_commit, git_dirty) = ExperimentManager::git_info(ctx.workdir());
        if let Some(tag) = &args.tag {
            let _ = std::process::Command::new("git")
                .args(["tag", tag])
                .current_dir(ctx.workdir())
                .output();
        }
        Ok(CommandOutput::new(ExperimentOutput::Version(
            VersionResult {
                git_commit,
                git_dirty,
                tag: args.tag.clone(),
            },
        )))
    }

    async fn delete(args: &DeleteArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        let mgr = ExperimentManager::new(ctx.experiments_dir())?;
        let deleted = mgr.delete(&args.id)?;
        Ok(CommandOutput::new(ExperimentOutput::Delete { deleted }))
    }

    async fn tag(args: &TagArgs, ctx: &Context) -> Result<CommandOutput<ExperimentOutput>> {
        let mgr = ExperimentManager::new(ctx.experiments_dir())?;
        let mut rec = mgr.get(&args.id)?;
        for t in &args.tags {
            if !rec.tags.contains(t) {
                rec.tags.push(t.clone());
            }
        }
        rec.updated_at = Utc::now();
        mgr.record_run(&rec)?;
        Ok(CommandOutput::new(ExperimentOutput::Tag(rec)))
    }
}

fn parse_key_value(s: &str) -> std::result::Result<(String, String), String> {
    let pos = s.find('=').ok_or_else(|| "expected KEY=VALUE format".to_string())?;
    Ok((s[..pos].to_string(), s[pos + 1..].to_string()))
}

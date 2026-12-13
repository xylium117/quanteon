//! `qnt update` & `qnt uninstall` — Crates.io registry self-management.

use crate::ui::{emit, status, RunContext};
use crate::{Error, Result};
use clap::Args;
use serde::Serialize;
use std::process::Command;

#[derive(Args, Debug)]
pub struct UpdateArgs {
    /// Specific version to install from crates.io (latest if omitted)
    #[arg(long)]
    pub version: Option<String>,
    /// Print the cargo command without executing it
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct UninstallArgs {
    /// Confirm uninstallation of `qnt`
    #[arg(short = 'y', long)]
    pub yes: bool,
    /// Print the cargo command without executing it
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Serialize)]
struct ManageResult {
    action: &'static str,
    command: String,
    executed: bool,
    status: String,
}

pub fn run_update(args: &UpdateArgs, ctx: &RunContext) -> Result<()> {
    let mut cmd_args = vec!["install", "qnt", "--force"];
    let ver_str;
    if let Some(v) = &args.version {
        ver_str = v.clone();
        cmd_args.push("--version");
        cmd_args.push(&ver_str);
    }
    let display_cmd = format!("cargo {}", cmd_args.join(" "));

    if args.dry_run {
        return emit(
            ctx,
            &ManageResult {
                action: "update",
                command: display_cmd,
                executed: false,
                status: "dry-run".into(),
            },
        );
    }

    status(ctx, "update", &format!("Running `{display_cmd}`..."));
    let exit = Command::new("cargo").args(&cmd_args).status()?;
    if !exit.success() {
        return Err(Error::Message(format!(
            "`{display_cmd}` failed with exit status {exit}"
        )));
    }
    emit(
        ctx,
        &ManageResult {
            action: "update",
            command: display_cmd,
            executed: true,
            status: "updated".into(),
        },
    )
}

pub fn run_uninstall(args: &UninstallArgs, ctx: &RunContext) -> Result<()> {
    let display_cmd = "cargo uninstall qnt".to_string();

    if args.dry_run {
        return emit(
            ctx,
            &ManageResult {
                action: "uninstall",
                command: display_cmd,
                executed: false,
                status: "dry-run".into(),
            },
        );
    }

    if !args.yes {
        return Err(Error::Message(
            "Pass `--yes` to confirm uninstalling `qnt` (or `--dry-run` to preview).".into(),
        ));
    }

    status(ctx, "uninstall", &format!("Running `{display_cmd}`..."));
    let exit = Command::new("cargo").args(["uninstall", "qnt"]).status()?;
    if !exit.success() {
        return Err(Error::Message(format!(
            "`{display_cmd}` failed with exit status {exit}"
        )));
    }
    emit(
        ctx,
        &ManageResult {
            action: "uninstall",
            command: display_cmd,
            executed: true,
            status: "uninstalled".into(),
        },
    )
}

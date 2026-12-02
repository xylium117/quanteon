//! Doctor diagnostics command (`qnt doctor`)

use crate::config::ConfigManager;
use crate::core::Context;
use crate::{CommandOutput, Result};
use clap::Args;
use quantcore::rng::{Pcg64, Rng};
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Args, Debug)]
pub struct DoctorArgs {
    /// Run quick RNG/compute micro-benchmark
    #[arg(long, default_value = "true")]
    pub bench: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiagnosticCheck {
    pub check: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DoctorOutput {
    pub healthy: bool,
    pub checks: Vec<DiagnosticCheck>,
}

fn probe_cmd(bin: &str, arg: &str) -> Option<String> {
    std::process::Command::new(bin)
        .arg(arg)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .unwrap_or("ok")
                .trim()
                .to_string()
        })
}

pub async fn run_doctor(args: &DoctorArgs, ctx: &Context) -> Result<CommandOutput<DoctorOutput>> {
    let mut checks = Vec::new();
    let mut healthy = true;

    for (name, bin, arg, required) in [
        ("rust/cargo", "cargo", "--version", true),
        ("git", "git", "--version", false),
        ("python", "python", "--version", false),
        ("docker", "docker", "--version", false),
    ] {
        match probe_cmd(bin, arg) {
            Some(ver) => checks.push(DiagnosticCheck {
                check: name.into(),
                status: "ok".into(),
                detail: ver,
            }),
            None => {
                if required {
                    healthy = false;
                }
                checks.push(DiagnosticCheck {
                    check: name.into(),
                    status: if required { "error".into() } else { "missing".into() },
                    detail: "not found in PATH".into(),
                });
            }
        }
    }

    match ConfigManager::validate(ctx.config()) {
        Ok(()) => checks.push(DiagnosticCheck {
            check: "config".into(),
            status: "ok".into(),
            detail: format!("profile '{}'", ctx.config().active_profile),
        }),
        Err(errs) => {
            healthy = false;
            checks.push(DiagnosticCheck {
                check: "config".into(),
                status: "error".into(),
                detail: errs.join("; "),
            });
        }
    }

    checks.push(DiagnosticCheck {
        check: "quanteon_home".into(),
        status: "ok".into(),
        detail: ctx.quanteon_home().display().to_string(),
    });

    if args.bench {
        let start = Instant::now();
        let mut rng = Pcg64::seed_from_u64(42);
        let mut s = 0.0;
        for _ in 0..500_000 {
            s += rng.next_f64();
        }
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        checks.push(DiagnosticCheck {
            check: "rng_bench_500k".into(),
            status: "ok".into(),
            detail: format!("{ms:.2} ms (mean={:.4})", s / 500_000.0),
        });
    }

    Ok(CommandOutput::new(DoctorOutput { healthy, checks }).with_format(ctx.output_format()))
}

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;
use colored::Colorize;
use qnt::commands::{
    doctor::run_doctor,
    manage::{run_uninstall, run_update},
    pipeline::run_pipeline,
    BacktestCmd, CalibrateCmd, CoreCmd, DataCmd, PipelineArgs, PortfolioCmd, UninstallArgs,
    UpdateArgs, VizCmd,
};
use qnt::ui::{cli_styles, OutputFormat, RunContext};
use qnt::Result;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "qnt",
    version,
    about = "Quanteon — Unified Quantitative Finance & Stochastic Computing CLI",
    long_about = "Modern, single-interface CLI linking all 6 Quanteon Rust crates:\n  quantcore · qdata · qallocation · qexec · qalibrate · qvizz",
    subcommand_required = true,
    arg_required_else_help = true,
    disable_help_subcommand = true,
    styles = cli_styles(),
)]
struct Cli {
    /// Output format (table, json, yaml, csv, toml)
    #[arg(short, long, value_enum, default_value_t = OutputFormat::Table, global = true)]
    format: OutputFormat,

    /// Optional file path to write serialized output
    #[arg(short, long, global = true, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Suppress stderr status badges
    #[arg(short, long, global = true)]
    quiet: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Core math, AAD Greeks, GPU/CPU Monte Carlo, SDEs, Tail Risk & Frontier Research (quantcore)
    #[command(subcommand)]
    Core(CoreCmd),

    /// Market data fabric, synthetic series, microstructure cleaning & PIT store (qdata)
    #[command(subcommand)]
    Data(DataCmd),

    /// Portfolio optimization, HRP & Black-Scholes Greeks (qallocation)
    #[command(subcommand)]
    Portfolio(PortfolioCmd),

    /// L2 OrderBook, Almgren-Chriss, Multi-Venue Routing & Purged K-Fold CV (qexec)
    #[command(subcommand)]
    Backtest(BacktestCmd),

    /// Statistical & stochastic model calibration (qalibrate)
    #[command(subcommand)]
    Calibrate(CalibrateCmd),

    /// Publication-grade SVG & interactive Plotly HTML charts (qvizz)
    #[command(subcommand)]
    Viz(VizCmd),

    /// Run a unified end-to-end pipeline across all 6 Quanteon crates
    Pipeline(PipelineArgs),

    /// Inspect linked Quanteon crates & system capabilities
    Doctor,

    /// Update `qnt` to the latest (or pinned) release from crates.io
    Update(UpdateArgs),

    /// Uninstall `qnt` installed from crates.io
    Uninstall(UninstallArgs),

    /// Generate shell completions (bash, zsh, fish, powershell, elvish)
    Completion {
        #[arg(value_enum)]
        shell: Shell,
    },
}

fn main() {
    let cli = Cli::parse();
    let ctx = RunContext {
        format: cli.format,
        output: cli.output,
        quiet: cli.quiet,
    };

    let res: Result<()> = match cli.command {
        Commands::Core(cmd) => cmd.run(&ctx),
        Commands::Data(cmd) => cmd.run(&ctx),
        Commands::Portfolio(cmd) => cmd.run(&ctx),
        Commands::Backtest(cmd) => cmd.run(&ctx),
        Commands::Calibrate(cmd) => cmd.run(&ctx),
        Commands::Viz(cmd) => cmd.run(&ctx),
        Commands::Pipeline(args) => run_pipeline(&args, &ctx),
        Commands::Doctor => run_doctor(&ctx),
        Commands::Update(args) => run_update(&args, &ctx),
        Commands::Uninstall(args) => run_uninstall(&args, &ctx),
        Commands::Completion { shell } => {
            let mut cmd = Cli::command();
            let name = cmd.get_name().to_string();
            clap_complete::generate(shell, &mut cmd, name, &mut std::io::stdout());
            Ok(())
        }
    };

    if let Err(err) = res {
        eprintln!("{} {}", "✖ Error:".bright_red().bold(), err);
        std::process::exit(1);
    }
}

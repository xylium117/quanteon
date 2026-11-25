use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;
use quanteon_cli::{
    cli::{commands::*, args::GlobalArgs},
    config::{Config, ConfigManager, Profile},
    core::Context,
    output::{OutputFormat, OutputFormatter},
    plugin::PluginManager,
    experiment::ExperimentManager,
    batch::BatchManager,
    report::ReportGenerator,
    tui::Dashboard,
    Result,
};

#[derive(Parser, Debug)]
#[command(
    name = "quanteon",
    version,
    about = "Quanteon Quantitative Finance CLI",
    long_about = "A comprehensive CLI for quantitative finance: distributions, RNG, statistics, computation, data ingestion, portfolio optimization, model calibration, experiments, and batch processing.",
    propagate_version = true,
    subcommand_required = true,
    arg_required_else_help = true,
    disable_help_subcommand = true,
    styles = quanteon_cli::cli::styles::default_styles(),
)]
struct Cli {
    #[command(flatten)]
    global: GlobalArgs,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Distribution operations (fit, sample, pdf, cdf, moments)
    #[command(subcommand)]
    Distribution(DistributionCmd),

    /// Random number generation (engines, seeds, streams, sampling)
    #[command(subcommand)]
    Rng(RngCmd),

    /// Statistical operations (descriptive, inference, hypothesis testing, regression)
    #[command(subcommand)]
    Stats(StatsCmd),

    /// Computation kernel (matrix ops, optimization, solvers, autodiff)
    #[command(subcommand)]
    Compute(ComputeCmd),

    /// Data ingestion (providers, storage, validation, transformation)
    #[command(subcommand)]
    Data(DataCmd),

    /// Portfolio optimization (mean-variance, risk parity, Black-Litterman, HRP)
    #[command(subcommand)]
    Portfolio(PortfolioCmd),

    /// Model calibration (MLE, Bayesian, MCMC, diagnostics)
    #[command(subcommand)]
    Calibration(CalibrationCmd),

    /// Experiment management (init, run, list, compare, export, reproduce)
    #[command(subcommand)]
    Experiment(ExperimentCmd),

    /// Batch & pipeline execution (parallel, sweeps, DAGs, scheduling)
    #[command(subcommand)]
    Batch(BatchCmd),

    /// Report generation (HTML, PDF, Markdown, templates, charts)
    #[command(subcommand)]
    Report(ReportCmd),

    /// Configuration management (profiles, env overrides, validation)
    #[command(subcommand)]
    Config(ConfigCmd),

    /// Plugin system (install, list, enable, disable, develop)
    #[command(subcommand)]
    Plugin(PluginCmd),

    /// TUI Dashboard (interactive terminal interface)
    #[command(subcommand)]
    Dashboard(DashboardCmd),

    /// Generate shell completions
    Completion {
        /// Target shell
        #[arg(value_enum)]
        shell: Shell,

        /// Output file (stdout if not specified)
        #[arg(short, long)]
        output: Option<std::path::PathBuf>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize config manager early
    let config_manager = ConfigManager::new()?;
    let config = config_manager.load(&cli.global)?;

    // Initialize logging
    init_tracing(&config, &cli.global)?;

    // Create application context
    let ctx = Context::new(config, cli.global.clone());

    // Initialize plugin manager
    let plugin_manager = PluginManager::new(&ctx)?;
    plugin_manager.load_all()?;

    // Execute command
    let result = match cli.command {
        Commands::Distribution(cmd) => cmd.execute(&ctx).await,
        Commands::Rng(cmd) => cmd.execute(&ctx).await,
        Commands::Stats(cmd) => cmd.execute(&ctx).await,
        Commands::Compute(cmd) => cmd.execute(&ctx).await,
        Commands::Data(cmd) => cmd.execute(&ctx).await,
        Commands::Portfolio(cmd) => cmd.execute(&ctx).await,
        Commands::Calibration(cmd) => cmd.execute(&ctx).await,
        Commands::Experiment(cmd) => cmd.execute(&ctx).await,
        Commands::Batch(cmd) => cmd.execute(&ctx).await,
        Commands::Report(cmd) => cmd.execute(&ctx).await,
        Commands::Config(cmd) => cmd.execute(&ctx).await,
        Commands::Plugin(cmd) => cmd.execute(&ctx).await,
        Commands::Dashboard(cmd) => cmd.execute(&ctx).await,
        Commands::Completion { shell, output } => {
            generate_completion(shell, output)?;
            Ok(())
        }
    };

    // Handle result with proper formatting
    match result {
        Ok(output) => {
            if let Some(formatter) = output.formatter {
                formatter.print(&output.data)?;
            }
            Ok(())
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }
}

fn init_tracing(config: &Config, global: &GlobalArgs) -> Result<()> {
    use tracing_subscriber::{fmt, EnvFilter, prelude::*};

    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new("info"))
        .unwrap();

    let fmt_layer = fmt::layer()
        .with_target(false)
        .with_thread_ids(false)
        .with_thread_names(false)
        .compact();

    tracing_subscriber::registry()
        .with(filter)
        .with(fmt_layer)
        .init();

    Ok(())
}

fn generate_completion(shell: Shell, output: Option<std::path::PathBuf>) -> Result<()> {
    let mut cmd = Cli::command();
    let name = cmd.get_name().to_string();

    if let Some(path) = output {
        let mut file = std::fs::File::create(path)?;
        clap_complete::generate(shell, &mut cmd, name, &mut file);
    } else {
        clap_complete::generate(shell, &mut cmd, name, &mut std::io::stdout());
    }
    Ok(())
}
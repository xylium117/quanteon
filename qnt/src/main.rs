use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;
use qnt::{
    cli::{args::GlobalArgs, commands::*},
    config::{Config, ConfigManager},
    core::Context,
    plugin::PluginManager,
    Result,
};

#[derive(Parser, Debug)]
#[command(
    name = "qnt",
    version,
    about = "Qnt - Quanteon Quantitative Finance CLI",
    long_about = "A comprehensive CLI for quantitative finance: distributions, RNG, statistics, computation, data ingestion, portfolio optimization, model calibration, backtesting, visualization, experiments, batch pipelines, reports, and TUI dashboard.",
    propagate_version = true,
    subcommand_required = true,
    arg_required_else_help = true,
    disable_help_subcommand = true,
    styles = qnt::cli::styles::default_styles(),
)]
struct Cli {
    #[command(flatten)]
    global: GlobalArgs,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Distribution operations (fit, sample, pdf, cdf, quantile, moments, list, compare)
    #[command(subcommand)]
    Distribution(DistributionCmd),

    /// Random number generation (list, create, generate, array, split, advance, bench)
    #[command(subcommand)]
    Rng(RngCmd),

    /// Statistical operations (describe, corr, cov, test, bootstrap, regress, timeseries, pca, outliers)
    #[command(subcommand)]
    Stats(StatsCmd),

    /// Computation kernel (monte-carlo, analytical, greeks, sensitivity, matrix, roots, integrate)
    #[command(subcommand)]
    Compute(ComputeCmd),

    /// Data ingestion (providers, fetch, store, validate, adjust, symbols)
    #[command(subcommand)]
    Data(DataCmd),

    /// Portfolio optimization (optimize, risk, backtest, allocate)
    #[command(subcommand)]
    Portfolio(PortfolioCmd),

    /// Model calibration (estimate, bayesian, diagnose, simulate)
    #[command(subcommand)]
    Calibration(CalibrationCmd),

    /// Event-driven backtesting (run, replay, analyze, optimize)
    #[command(subcommand)]
    Backtest(BacktestCmd),

    /// Visualization (chart, export, theme)
    #[command(subcommand)]
    Viz(VizCmd),

    /// Experiment management (init, run, list, show, compare, export, reproduce, version, delete, tag)
    #[command(subcommand)]
    Experiment(ExperimentCmd),

    /// Batch & pipeline execution (submit, sweep, dag/pipeline, schedule, list, status, cancel, retry, logs, aggregate)
    #[command(subcommand)]
    Batch(BatchCmd),

    /// Report generation (generate, templates, create-template, validate-template, gallery)
    #[command(subcommand)]
    Report(ReportCmd),

    /// Configuration & profile management (show, set, get, reset, validate, schema, profile, paths)
    #[command(subcommand)]
    Config(ConfigCmd),

    /// Plugin system (list, install, remove, enable, disable, develop)
    #[command(subcommand)]
    Plugin(PluginCmd),

    /// TUI Dashboard (interactive terminal interface)
    #[command(subcommand)]
    Dashboard(DashboardCmd),

    /// Environment & health diagnostics
    Doctor(DoctorArgs),

    /// Check for CLI updates
    SelfUpdate {
        /// Release channel (stable, beta, nightly)
        #[arg(long, default_value = "stable")]
        channel: String,
    },

    /// Generate shell completions (bash, zsh, fish, powershell, elvish)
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

    let config_manager = ConfigManager::new()?;
    let config = config_manager.load(&cli.global)?;

    init_tracing(&config, &cli.global)?;

    let ctx = Context::new(config, cli.global.clone());
    let plugin_manager = PluginManager::new(&ctx)?;
    let _ = plugin_manager.load_all();

    let output_file = cli.global.output.clone();

    let res: Result<()> = match cli.command {
        Commands::Distribution(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Rng(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Stats(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Compute(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Data(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Portfolio(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Calibration(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Backtest(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Viz(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Experiment(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Batch(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Report(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Config(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Plugin(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Dashboard(cmd) => emit(cmd.execute(&ctx).await, output_file),
        Commands::Doctor(args) => emit(doctor::run_doctor(&args, &ctx).await, output_file),
        Commands::SelfUpdate { channel } => {
            println!(
                "qnt v{} is up to date on channel '{}'.",
                env!("CARGO_PKG_VERSION"),
                channel
            );
            Ok(())
        }
        Commands::Completion { shell, output } => generate_completion(shell, output),
    };

    if let Err(e) = res {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
    Ok(())
}

fn emit<T: serde::Serialize>(
    result: Result<qnt::cli::CommandOutput<T>>,
    output_file: Option<std::path::PathBuf>,
) -> Result<()> {
    let out = result?;
    if let Some(formatter) = out.formatter {
        formatter.with_output_file(output_file).print(&out.data)?;
    }
    Ok(())
}

fn init_tracing(config: &Config, global: &GlobalArgs) -> Result<()> {
    use tracing_subscriber::{fmt, prelude::*, EnvFilter};

    let level = match global.verbose {
        0 => config.log_level.as_str(),
        1 => "debug",
        _ => "trace",
    };
    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new(level))
        .unwrap_or_else(|_| EnvFilter::new("info"));

    let fmt_layer = fmt::layer()
        .with_target(false)
        .with_thread_ids(false)
        .with_thread_names(false)
        .compact();

    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(fmt_layer)
        .try_init();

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

# Quanteon CLI Design Document

## Overview

A comprehensive CLI for quantitative finance built with **clap 4**, featuring 13 command groups, TOML configuration with profiles and env overrides, multiple output formats, shell autocomplete, a plugin system, and a TUI with ratatui.

---

## Command Groups (13 Total)

```
quanteon
├── distribution     # Probability distributions
├── rng              # Random number generation
├── stats            # Statistical computations
├── compute          # Computation kernel / GPU
├── data             # Market data ingestion
├── portfolio        # Portfolio optimization
├── calibration      # Model calibration
├── experiment       # Experiment management
├── batch            # Batch simulation
├── report           # Report generation
├── config           # Configuration management
├── plugin           # Plugin system
└── dashboard        # TUI dashboard
```

### 1. distribution
```
quanteon distribution
├── list                    # List available distributions
├── sample <DIST>           # Sample from distribution
├── pdf <DIST>              # Probability density function
├── cdf <DIST>              # Cumulative distribution function
├── quantile <DIST>         # Quantile function (inverse CDF)
├── moments <DIST>          # Mean, variance, skew, kurtosis
├── fit <DIST>              # Fit distribution to data
└── compare <DIST1> <DIST2> # Compare two distributions
```

### 2. rng
```
quanteon rng
├── seed <SEED>             # Set global seed
├── state                   # Show RNG state
├── next                    # Generate next random value
├── normal                  # Normal samples
├── uniform                 # Uniform samples
├── permutation             # Random permutation
├── shuffle                 # Shuffle array
└── benchmark               # RNG performance benchmark
```

### 3. stats
```
quanteon stats
├── describe                # Descriptive statistics
├── correlation             # Correlation matrix
├── covariance              # Covariance matrix
├── regression              # Linear regression
├── hypothesis              # Hypothesis tests (t-test, chi2, etc.)
├── anova                   # Analysis of variance
├── timeseries              # Time series statistics
├── bootstrap               # Bootstrap confidence intervals
└── monte-carlo             # Monte Carlo simulation
```

### 4. compute
```
quanteon compute
├── devices                 # List compute devices (CPU/GPU)
├── benchmark               # Benchmark compute kernels
├── matrix                  # Matrix operations
├── fft                     # Fast Fourier Transform
├── optimize                # Optimization routines
├── integrate               # Numerical integration
├── solve                   # Linear/nonlinear solvers
└── gpu                     # GPU-specific operations
```

### 5. data
```
quanteon data
├── providers               # List data providers
├── fetch <SYMBOL>          # Fetch market data
├── search <QUERY>          # Search symbols
├── validate                # Validate data quality
├── cache                   # Manage local cache
├── stream                  # Stream real-time data
├── export                  # Export to file
└── ingest                  # Ingest custom data
```

### 6. portfolio
```
quanteon portfolio
├── optimize                # Mean-variance optimization
├── risk-parity             # Risk parity allocation
├── black-litterman         # Black-Litterman model
├── hrp                     # Hierarchical Risk Parity
├── efficient-frontier      # Generate efficient frontier
├── backtest                # Portfolio backtest
├── rebalance               # Rebalancing signals
├── attribution             # Performance attribution
└── stress                  # Stress testing
```

### 7. calibration
```
quanteon calibration
├── mle                     # Maximum likelihood estimation
├── bayesian                # Bayesian calibration
├── mcmc                    # MCMC sampling
├── diagnostic              # Convergence diagnostics
├── profile                 # Profile likelihood
├── sensitivity             # Sensitivity analysis
├── validate                # Validate calibrated model
└── compare                 # Compare calibration methods
```

### 8. experiment
```
quanteon experiment
├── create                  # Create experiment from template
├── run <ID>                # Run experiment
├── list                    # List experiments
├── show <ID>               # Show experiment details
├── results <ID>            # Show results
├── compare <ID1> <ID2>     # Compare experiments
├── delete <ID>             # Delete experiment
├── export <ID>             # Export experiment
└── resume <ID>             # Resume interrupted experiment
```

### 9. batch
```
quanteon batch
├── submit                  # Submit batch job
├── status <JOB_ID>         # Job status
├── list                    # List batch jobs
├── cancel <JOB_ID>         # Cancel job
├── logs <JOB_ID>           # Job logs
├── results <JOB_ID>        # Job results
├── retry <JOB_ID>          # Retry failed job
├── queue                   # Show queue status
└── workers                 # Worker management
```

### 10. report
```
quanteon report
├── generate                # Generate report from template
├── templates               # List templates
├── render                  # Render report to output
├── schedule                # Schedule recurring reports
├── list                    # List generated reports
├── open <ID>               # Open report in browser
└── export <ID>             # Export report
```

### 11. config
```
quanteon config
├── show                    # Show current config
├── set <KEY> <VALUE>       # Set config value
├── get <KEY>               # Get config value
├── validate                # Validate config
├── profiles                # List profiles
├── use-profile <NAME>      # Switch profile
├── edit                    # Open config in editor
├── reset                   # Reset to defaults
├── export                  # Export config
└── import                  # Import config
```

### 12. plugin
```
quanteon plugin
├── list                    # List installed plugins
├── install <NAME>          # Install plugin
├── uninstall <NAME>        # Uninstall plugin
├── update                  # Update all plugins
├── search <QUERY>          # Search plugin registry
├── info <NAME>             # Plugin details
├── enable <NAME>           # Enable plugin
├── disable <NAME>          # Disable plugin
├── develop                 # Scaffold new plugin
└── validate <PATH>         # Validate plugin
```

### 13. dashboard (TUI)
```
quanteon dashboard
├── run                     # Launch interactive TUI
├── portfolio               # Portfolio view
├── market                  # Market data view
├── experiments             # Experiments view
├── batch                   # Batch jobs view
├── logs                    # Logs view
├── settings                # Settings view
└── help                    # TUI help
```

---

## Configuration System

### Config File Location (priority order)
1. `--config <PATH>` flag
2. `QUANTEON_CONFIG` environment variable
3. `$XDG_CONFIG_HOME/quanteon/config.toml` (~/.config/quanteon/config.toml)
4. `$HOME/.quanteon/config.toml`
5. `./quanteon.toml` (project-local)

### TOML Structure
```toml
# quanteon.toml
[core]
data_dir = "~/.quanteon/data"
cache_dir = "~/.quanteon/cache"
plugin_dir = "~/.quanteon/plugins"
log_level = "info"          # trace, debug, info, warn, error
log_format = "human"        # human, json
default_output = "table"    # table, json, csv, yaml
color = "auto"              # auto, always, never
parallelism = 4             # default parallel jobs

[profiles.dev]
data_dir = "./data"
cache_dir = "./cache"
log_level = "debug"
default_output = "json"

[profiles.prod]
data_dir = "/var/lib/quanteon/data"
cache_dir = "/var/lib/quanteon/cache"
log_level = "warn"
parallelism = 16

[profiles.ci]
log_level = "error"
default_output = "json"
color = "never"

[data.providers.yahoo]
enabled = true
rate_limit = 100
timeout = 30

[data.providers.alpha_vantage]
enabled = true
api_key = "${ALPHA_VANTAGE_KEY}"
rate_limit = 5

[portfolio.default_method] = "hrp"
[portfolio.risk_free_rate] = 0.02

[calibration.default_method] = "mle"
[calibration.mcmc.chains] = 4
[calibration.mcmc.samples] = 2000

[experiment.auto_save] = true
[experiment.checkpoint_interval] = 100

[batch.workers] = 4
[batch.queue_size] = 1000
[batch.retry_attempts] = 3

[plugin.registry] = "https://plugins.quanteon.dev"
[plugin.auto_update] = false

[dashboard.theme] = "dark"
[dashboard.refresh_rate] = 1000
```

### Environment Variable Overrides
```
QUANTEON_CORE_DATA_DIR=/custom/data
QUANTEON_PROFILES_DEV_LOG_LEVEL=trace
QUANTEON_DATA_PROVIDERS_YAHOO_RATE_LIMIT=200
QUANTEON_PORTFOLIO_RISK_FREE_RATE=0.03
QUANTEON_BATCH_WORKERS=8
```

### Profile Management
```bash
quanteon config profiles                    # List profiles
quanteon config use-profile prod            # Switch profile
quanteon config show --profile dev          # Show specific profile
QUANTEON_PROFILE=prod quanteon portfolio optimize  # One-shot profile
```

---

## Output Formats

### Table (default, human-readable)
```
┌─────────┬──────────┬──────────┬──────────┐
│ Symbol  │  Mean    │  StdDev  │  Sharpe  │
├─────────┼──────────┼──────────┼──────────┤
│ AAPL    │ 0.0012   │ 0.0234   │ 1.45     │
│ GOOGL   │ 0.0009   │ 0.0198   │ 1.32     │
└─────────┴──────────┴──────────┴──────────┘
```

### JSON (machine-readable)
```json
{
  "data": [
    {"symbol": "AAPL", "mean": 0.0012, "stddev": 0.0234, "sharpe": 1.45},
    {"symbol": "GOOGL", "mean": 0.0009, "stddev": 0.0198, "sharpe": 1.32}
  ],
  "metadata": {
    "command": "portfolio optimize",
    "timestamp": "2026-01-15T10:30:00Z",
    "version": "0.1.0"
  }
}
```

### CSV (spreadsheet-compatible)
```csv
symbol,mean,stddev,sharpe
AAPL,0.0012,0.0234,1.45
GOOGL,0.0009,0.0198,1.32
```

### YAML (config-like)
```yaml
data:
  - symbol: AAPL
    mean: 0.0012
    stddev: 0.0234
    sharpe: 1.45
  - symbol: GOOGL
    mean: 0.0009
    stddev: 0.0198
    sharpe: 1.32
metadata:
  command: "portfolio optimize"
  timestamp: "2026-01-15T10:30:00Z"
  version: "0.1.0"
```

### Format Selection
```bash
quanteon portfolio optimize --output json
quanteon portfolio optimize -o csv
quanteon portfolio optimize --output-format=yaml
QUANTEON_OUTPUT=json quanteon portfolio optimize  # env var
```

---

## Shell Autocomplete

### Supported Shells
- **bash** (>= 4.0)
- **zsh** (>= 5.0)
- **fish** (>= 3.0)
- **PowerShell** (>= 5.0 / PowerShell Core 6+)

### Installation
```bash
# bash
quanteon completion bash > /etc/bash_completion.d/quanteon

# zsh
quanteon completion zsh > "${fpath[1]}/_quanteon"

# fish
quanteon completion fish > ~/.config/fish/completions/quanteon.fish

# PowerShell
quanteon completion powershell | Out-String | Invoke-Expression
# Add to profile: quanteon completion powershell >> $PROFILE
```

### Features
- Command/subcommand completion
- Flag completion with descriptions
- Argument completion (symbols, profiles, plugin names, experiment IDs)
- Dynamic completion from API (data providers, running experiments)
- Profile-aware completions

---

## Plugin System

### Plugin Structure
```
~/.quanteon/plugins/
├── my-plugin/
│   ├── plugin.toml           # Manifest
│   ├── libmy_plugin.so       # Linux/macOS dynamic library
│   ├── my_plugin.dll         # Windows DLL
│   └── assets/               # Optional assets
```

### Plugin Manifest (plugin.toml)
```toml
name = "my-plugin"
version = "1.0.0"
description = "Custom volatility surface calibration"
author = "Quant Team"
license = "MIT"
quanteon_version = ">=0.1.0,<0.2.0"
api_version = 1

[commands]
vol-surface = { description = "Calibrate volatility surface", module = "vol_surface" }
custom-risk = { description = "Custom risk metric", module = "custom_risk" }

[dependencies]
quanteon-core = "0.1"
```

### Plugin API (Rust)
```rust
// Plugin entry point
#[quanteon_plugin]
pub fn register(registry: &mut PluginRegistry) {
    registry.add_command(Command::new("vol-surface")
        .description("Calibrate volatility surface")
        .args(&[Arg::new("method").short('m').long("method")])
        .handler(vol_surface_handler));
    
    registry.add_distribution("Heston", heston_distribution);
    registry.add_optimizer("CustomHRP", custom_hrp_optimizer);
}

// Handler signature
fn vol_surface_handler(args: &ArgMatches, ctx: &PluginContext) -> Result<Output, PluginError> {
    // Access core services via ctx
    let data = ctx.data_provider().fetch(args.get_one("symbol"))?;
    let result = calibrate_vol_surface(data, args.get_one("method"))?;
    Ok(Output::table(result))
}
```

### Plugin Commands
```bash
quanteon plugin install volatility-toolkit
quanteon plugin install ./local-plugin-path
quanteon plugin list
quanteon plugin info volatility-toolkit
quanteon vol-surface --method heston AAPL  # Plugin command
```

### Security
- Plugins run in same process (trusted)
- Future: WASM sandbox for untrusted plugins
- Signature verification for registry plugins
- Capability-based permissions (data access, network, filesystem)

---

## TUI Dashboard (ratatui)

### Layout
```
┌─────────────────────────────────────────────────────────────┐
│ Quanteon Dashboard                    [P]ortfolio [M]arket  │
├──────────────────┬──────────────────┬──────────────────────┤
│  Portfolio       │  Market Data     │  Experiments         │
│  ┌────────────┐  │  ┌────────────┐  │  ┌────────────────┐  │
│  │ AAPL  45%  │  │  │ AAPL 185.23│  │  │ exp-001 RUNNING│  │
│  │ GOOGL 30%  │  │  │ GOOGL 142.1│  │  │ exp-002 DONE   │  │
│  │ MSFT 25%   │  │  │ MSFT 378.5 │  │  │ exp-003 FAILED │  │
│  └────────────┘  │  └────────────┘  │  └────────────────┘  │
├──────────────────┼──────────────────┼──────────────────────┤
│  Batch Jobs      │  Logs            │  Status Bar          │
│  ┌────────────┐  │  ┌────────────┐  │  CPU: 45%  Mem: 2GB  │
│  │ job-1 ✓    │  │  │ INFO ...   │  │  Workers: 4/4        │
│  │ job-2 ███░ │  │  │ WARN ...   │  │  Queue: 12 pending   │
│  │ job-3 ░░░░ │  │  │ ERROR ...  │  │  [Q]uit [R]efresh    │
│  └────────────┘  │  └────────────┘  └──────────────────────┘
└──────────────────┴──────────────────┴──────────────────────┘
```

### Key Bindings
| Key | Action |
|-----|--------|
| `Tab` / `Shift+Tab` | Next/previous panel |
| `1-6` | Jump to panel |
| `P` | Portfolio view |
| `M` | Market view |
| `E` | Experiments view |
| `B` | Batch view |
| `L` | Logs view |
| `S` | Settings |
| `R` | Refresh |
| `Q` / `Ctrl+C` | Quit |
| `?` | Help overlay |
| `/` | Search/filter |
| `Enter` | Drill down |
| `Esc` | Back |

### Running the TUI
```bash
quanteon dashboard run              # Full dashboard
quanteon dashboard portfolio        # Portfolio-only view
quanteon dashboard --theme light    # Light theme
quanteon dashboard --refresh 500    # 500ms refresh
```

### TUI Features
- Real-time market data streaming
- Live portfolio P&L updates
- Experiment progress bars
- Batch job monitoring
- Log streaming with filters
- Keyboard-driven navigation
- Mouse support (click panels, scroll)
- Responsive layout (adapts to terminal size)
- Color themes (dark, light, high-contrast)
- Configurable refresh rates per panel

---

## Global Flags

```bash
quanteon [GLOBAL_FLAGS] <COMMAND> [ARGS]

Global Flags:
  -c, --config <PATH>           Config file path
  -p, --profile <NAME>          Config profile (dev, prod, ci)
  -o, --output <FORMAT>         Output format (table, json, csv, yaml)
  --color <WHEN>                Color output (auto, always, never)
  -j, --jobs <N>                Parallel jobs
  -v, --verbose                 Verbose output (-v, -vv, -vvv)
  -q, --quiet                   Suppress non-error output
  --json-logs                   Structured JSON logging
  --no-tui                      Disable TUI (for dashboard)
  --trace-id <ID>               Trace ID for distributed tracing
  --help                        Show help
  -V, --version                 Show version
```

---

## Error Handling

### Exit Codes
| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | General error |
| 2 | Invalid arguments |
| 3 | Config error |
| 4 | Data provider error |
| 5 | Computation error |
| 6 | Plugin error |
| 7 | Permission denied |
| 8 | Resource exhausted |
| 9 | Interrupted (Ctrl+C) |
| 10 | Plugin API version mismatch |

### Error Format (JSON)
```json
{
  "error": {
    "code": "COMPUTATION_ERROR",
    "message": "Matrix singular in optimization",
    "details": {
      "condition_number": 1.2e16,
      "suggestion": "Add regularization or check constraints"
    },
    "trace_id": "abc123"
  }
}
```

---

## Development Workflow

### Project Structure
```
quanteon-cli/
├── Cargo.toml
├── Cargo.lock
├── src/
│   ├── main.rs                 # Entry point
│   ├── cli/                    # CLI definitions
│   │   ├── mod.rs
│   │   ├── commands/           # Command implementations
│   │   │   ├── distribution.rs
│   │   │   ├── rng.rs
│   │   │   ├── stats.rs
│   │   │   ├── compute.rs
│   │   │   ├── data.rs
│   │   │   ├── portfolio.rs
│   │   │   ├── calibration.rs
│   │   │   ├── experiment.rs
│   │   │   ├── batch.rs
│   │   │   ├── report.rs
│   │   │   ├── config.rs
│   │   │   ├── plugin.rs
│   │   │   └── dashboard.rs
│   │   ├── args.rs             # Shared arg types
│   │   ├── completion.rs       # Shell completion
│   │   └── output.rs           # Output formatting
│   ├── config/                 # Configuration
│   │   ├── mod.rs
│   │   ├── schema.rs           # Config schema (serde)
│   │   ├── profiles.rs         # Profile management
│   │   └── validation.rs       # Config validation
│   ├── plugin/                 # Plugin system
│   │   ├── mod.rs
│   │   ├── loader.rs           # Dynamic loading
│   │   ├── registry.rs         # Plugin registry
│   │   ├── api.rs              # Plugin API traits
│   │   └── manifest.rs         # plugin.toml parsing
│   ├── tui/                    # TUI dashboard
│   │   ├── mod.rs
│   │   ├── app.rs              # Main app state
│   │   ├── panels/             # Panel implementations
│   │   │   ├── portfolio.rs
│   │   │   ├── market.rs
│   │   │   ├── experiments.rs
│   │   │   ├── batch.rs
│   │   │   ├── logs.rs
│   │   │   └── status.rs
│   │   ├── keys.rs             # Key bindings
│   │   └── theme.rs            # Color themes
│   ├── core/                   # Core services
│   │   ├── mod.rs
│   │   ├── data_provider.rs
│   │   ├── compute.rs
│   │   ├── storage.rs          # SQLite for experiments/batch
│   │   └── audit.rs            # Audit logging
│   └── error.rs                # Error types
├── tests/
│   ├── integration_tests.rs
│   ├── cli_snapshots/          # Output snapshot tests
│   └── fixtures/
├── plugins/                    # Built-in plugins
│   └── example-plugin/
├── clap_complete/              # Completion scripts (generated)
├── .github/
│   └── workflows/
│       ├── ci.yml
│       └── release.yml
├── README.md
├── LICENSE
└── CHANGELOG.md
```

### Key Dependencies (Cargo.toml)
```toml
[package]
name = "quanteon-cli"
version = "0.1.0"
edition = "2021"

[dependencies]
# CLI Framework
clap = { version = "4.5", features = ["derive", "env", "wrap_help", "color", "str"] }
clap_complete = "4.5"

# Config
config = "0.14"
toml = "0.8"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
serde_yaml = "0.9"
csv = "1.3"

# TUI
ratatui = "0.28"
crossterm = { version = "0.28", features = ["event-stream"] }
tui-textarea = "0.5"
tui-tree-widget = "0.3"

# Plugin System
libloading = "0.8"
semver = "1.0"

# Async/Runtime
tokio = { version = "1.38", features = ["full"] }
async-trait = "0.1"

# Storage
rusqlite = { version = "0.31", features = ["bundled"] }
sled = "0.34"

# Observability
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["json", "env-filter"] }
tracing-appender = "0.6"

# Utilities
anyhow = "1.0"
thiserror = "1.0"
dirs = "5.0"
uuid = { version = "1.6", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }
humantime = "2.1"
indicatif = "0.17"
tabled = "0.16"

# Quanteon Core (internal)
quanteon-core = { path = "../quanteon-core" }
quanteon-data = { path = "../quanteon-data" }
quanteon-portfolio = { path = "../quanteon-portfolio" }
quanteon-calibration = { path = "../quanteon-calibration" }

[dev-dependencies]
tempfile = "3.8"
assert_cmd = "2.0"
predicates = "3.0"
instants = "0.1"
```

---

## Implementation Priority

### Phase 1: Foundation (Week 1-2)
1. Project setup with Cargo workspace
2. Config system (TOML, profiles, env overrides, validation)
3. Core CLI structure with clap 4 derive
4. Output formatting (table, JSON, CSV, YAML)
5. Global flags and error handling
6. Shell completion generation

### Phase 2: Core Commands (Week 3-4)
7. Distribution commands (list, sample, pdf, cdf, fit)
8. RNG commands (seed, state, distributions)
9. Stats commands (describe, correlation, regression)
10. Compute commands (devices, benchmark, matrix)

### Phase 3: Data & Portfolio (Week 5-6)
11. Data commands (providers, fetch, cache, validate)
12. Portfolio commands (optimize, risk-parity, HRP, backtest)
13. Integration with quanteon-core, quanteon-data, quanteon-portfolio

### Phase 4: Advanced Features (Week 7-8)
14. Calibration commands (MLE, Bayesian, MCMC)
15. Experiment commands (create, run, list, compare, resume)
16. Batch commands (submit, status, queue, workers)
17. Report commands (generate, templates, schedule)

### Phase 5: Plugin & TUI (Week 9-10)
18. Plugin system (loader, registry, API, manifest)
19. Built-in example plugins
20. TUI dashboard (ratatui, panels, keybindings, themes)
21. Dashboard subcommands

### Phase 6: Polish (Week 11-12)
22. Config commands (show, set, validate, profiles, import/export)
23. Audit logging
24. Doctor/healthcheck command
25. Documentation, man pages
26. CI/CD, release automation
27. Integration tests, snapshot tests

---

## Testing Strategy

### Unit Tests
- Config parsing/validation
- Output formatters
- Command argument parsing
- Plugin manifest parsing

### Integration Tests (assert_cmd)
- Full command invocation
- Output format verification
- Config profile switching
- Plugin load/unload

### Snapshot Tests
- Table output formatting
- JSON structure
- Help text
- TUI rendering (headless)

### Property Tests
- Config round-trip (TOML -> struct -> TOML)
- Output format consistency

---

## Release Checklist

- [ ] All 13 command groups implemented
- [ ] Config system with profiles + env overrides
- [ ] 4 output formats working
- [ ] Shell completion for 4 shells
- [ ] Plugin system with dynamic loading
- [ ] TUI dashboard with 6 panels
- [ ] Audit logging
- [ ] Doctor command
- [ ] Man pages generated
- [ ] CI passes on Linux/macOS/Windows
- [ ] Binary size < 50MB
- [ ] Startup time < 100ms
- [ ] Memory usage < 50MB idle
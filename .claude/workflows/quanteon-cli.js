export const meta = {
  name: 'quanteon-cli',
  description: 'Build CLI for experiments, batch simulation, reports, config management',
  phases: [
    { title: 'Design', detail: 'CLI architecture, command structure, config, autocomplete' },
    { title: 'Core Commands', detail: 'distribution, rng, stats, compute, data, portfolio, calibration' },
    { title: 'Experiment Mgmt', detail: 'init, run, list, compare, export, reproduce, version control' },
    { title: 'Batch & Pipeline', detail: 'Parallel execution, parameter sweeps, workflow DAGs, scheduling' },
    { title: 'Reporting', detail: 'HTML/PDF/Markdown reports, templates, charts embedding' },
    { title: 'DX', detail: 'Autocomplete, config file, profiles, plugins, TUI dashboard' },
  ],
}
phase('Design')
const design = await agent("Design the Quanteon CLI with clap 4. Command groups: distribution, rng, stats, compute, data, portfolio, calibration, experiment, batch, report, config, plugin, dashboard. Config: TOML, profiles, env overrides. Output: table/JSON/CSV/YAML. Autocomplete: bash/zsh/fish/PowerShell. Plugin system. TUI with ratatui.", { label: 'cli-design', phase: 'Design', effort: 'high' })

phase('Core Commands')
const coreCommands = await agent("Implement core commands: distribution (fit/sample/pdf/cdf/quantile/moments/plot), rng (sample/benchmark/test), stats (describe/correlate/test/bootstrap), compute (monte-carlo/analytical/greeks/sensitivity), data (fetch/store/validate/adjust/symbols), portfolio (optimize/risk/backtest/allocate), calibration (estimate/diagnose/simulate). Each: --format, --output, stdin/stdout piping.", { label: 'core-commands-impl', phase: 'Core Commands', effort: 'high' })

phase('Experiment Mgmt')
const experimentMgmt = await agent("Implement experiment management: init (scaffold), run (execute), list (filter), diff (compare params/metrics), export (JSON/CSV/HTML/notebook/MLflow), reproduce (lockfile/seed/docker), version (git integration). Artifact store: local content-addressed or S3/GCS.", { label: 'experiment-mgmt-impl', phase: 'Experiment Mgmt', effort: 'high' })

phase('Batch & Pipeline')
const batch = await agent("Implement batch: submit (job ID), status (progress/ETA), logs (follow/tail/filter), cancel (graceful), sweep (grid/random/Bayesian/Sobol), pipeline (DAG with deps/retry), scheduler (cron/market hours). Backends: local (Rayon/tokio), remote (K8s/Slurm/AWS Batch), queue (Redis/RabbitMQ).", { label: 'batch-impl', phase: 'Batch & Pipeline', effort: 'high' })

phase('Reporting')
const reporting = await agent("Implement reporting: generate (results + template), template (Jinja2/Tera), charts (static PNG/SVG or interactive Plotly), formats (HTML/PDF/Markdown/Jupyter), serve (live reload), gallery (index/search/compare). Templates: experiment summary, model validation, backtest tearsheet, risk report.", { label: 'reporting-impl', phase: 'Reporting', effort: 'high' })

phase('DX')
const dx = await agent("Implement DX: autocomplete generation, config (TOML/profiles/env), profiles (switch contexts), plugins (CommandExt/dynamic loading), TUI (ratatui dashboard), self-update (GitHub releases/signature/rollback), doctor (env check). Shell integration: direnv, starship, VS Code. Packaging: cargo-binstall, homebrew, scoop, docker.", { label: 'dx-impl', phase: 'DX', effort: 'high' })

const results = [design, coreCommands, experimentMgmt, batch, reporting, dx].filter(Boolean)
log("CLI workflow complete. " + results.length + "/6 phases succeeded.")
return { design, coreCommands, experimentMgmt, batch, reporting, dx }
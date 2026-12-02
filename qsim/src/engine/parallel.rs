//! Parallel backtesting for Monte Carlo and parameter sweeps

use crate::engine::BacktestEngine;
use crate::types::*;
use anyhow::Result;
use chrono::{DateTime, Utc};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::{debug, info};

/// Configuration for parallel backtest runs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParallelConfig {
    pub num_threads: Option<usize>,
    pub batch_size: usize,
    pub show_progress: bool,
    pub save_intermediate: bool,
    pub intermediate_dir: Option<std::path::PathBuf>,
}

impl Default for ParallelConfig {
    fn default() -> Self {
        Self {
            num_threads: None, // Use all available
            batch_size: 100,
            show_progress: true,
            save_intermediate: false,
            intermediate_dir: None,
        }
    }
}

/// Result of a parallel backtest run
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParallelResult {
    pub results: Vec<BacktestResult>,
    pub config: ParallelConfig,
    pub total_time: std::time::Duration,
    pub successful: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

/// Parameter sweep configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterSweep {
    pub param_name: String,
    pub values: Vec<f64>,
    pub fixed_params: HashMap<String, f64>,
}

/// Strategy factory for creating strategy instances with different parameters
pub trait StrategyFactory: Send + Sync {
    fn create(&self, params: &HashMap<String, f64>) -> Box<dyn Strategy>;
    fn param_space(&self) -> Vec<ParameterSweep>;
}

/// Run multiple backtests in parallel (Monte Carlo paths)
pub fn run_monte_carlo<F>(
    _base_config: BacktestConfig,
    strategy_factory: Arc<dyn StrategyFactory>,
    num_paths: usize,
    path_generator: F,
    parallel_config: ParallelConfig,
) -> Result<ParallelResult>
where
    F: Fn(usize) -> BacktestConfig + Send + Sync,
{
    let start = std::time::Instant::now();
    let mut results = Vec::new();
    let mut errors = Vec::new();
    let mut successful = 0;
    let mut failed = 0;

    // Configure thread pool
    if let Some(threads) = parallel_config.num_threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build_global()
            .ok();
    }

    info!("Starting Monte Carlo backtest with {} paths", num_paths);

    let path_configs: Vec<_> = (0..num_paths).map(path_generator).collect();

    let path_results: Vec<Result<BacktestResult>> = path_configs
        .into_par_iter()
        .enumerate()
        .map(|(i, config)| {
            debug!("Running path {}", i);

            // Create strategy with default params
            let params = HashMap::new();
            let strategy = strategy_factory.create(&params);

            let mut engine = BacktestEngine::new(config)?.with_strategy(strategy);

            engine.run()
        })
        .collect();

    for (i, result) in path_results.into_iter().enumerate() {
        match result {
            Ok(r) => {
                results.push(r);
                successful += 1;
            }
            Err(e) => {
                errors.push(format!("Path {}: {}", i, e));
                failed += 1;
            }
        }

        if parallel_config.show_progress && (i + 1) % parallel_config.batch_size == 0 {
            info!("Completed {} / {} paths", i + 1, num_paths);
        }
    }

    let total_time = start.elapsed();
    info!(
        "Monte Carlo completed: {} successful, {} failed in {:.2}s",
        successful,
        failed,
        total_time.as_secs_f64()
    );

    Ok(ParallelResult {
        results,
        config: parallel_config,
        total_time,
        successful,
        failed,
        errors,
    })
}

/// Run parameter sweep (grid search)
pub fn run_parameter_sweep(
    base_config: BacktestConfig,
    strategy_factory: Arc<dyn StrategyFactory>,
    sweep: ParameterSweep,
    parallel_config: ParallelConfig,
) -> Result<ParallelResult> {
    let start = std::time::Instant::now();
    let mut results = Vec::new();
    let mut errors = Vec::new();
    let mut successful = 0;
    let mut failed = 0;

    if let Some(threads) = parallel_config.num_threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build_global()
            .ok();
    }

    info!(
        "Starting parameter sweep: {} with {} values",
        sweep.param_name,
        sweep.values.len()
    );

    let sweep_results: Vec<Result<BacktestResult>> = sweep
        .values
        .into_par_iter()
        .map(|value| {
            let mut params = sweep.fixed_params.clone();
            params.insert(sweep.param_name.clone(), value);

            let strategy = strategy_factory.create(&params);

            let mut engine = BacktestEngine::new(base_config.clone())?.with_strategy(strategy);

            engine.run()
        })
        .collect();

    for (i, result) in sweep_results.into_iter().enumerate() {
        match result {
            Ok(r) => {
                results.push(r);
                successful += 1;
            }
            Err(e) => {
                errors.push(format!("Value {}: {}", i, e));
                failed += 1;
            }
        }
    }

    let total_time = start.elapsed();
    info!(
        "Parameter sweep completed: {} successful, {} failed in {:.2}s",
        successful,
        failed,
        total_time.as_secs_f64()
    );

    Ok(ParallelResult {
        results,
        config: parallel_config,
        total_time,
        successful,
        failed,
        errors,
    })
}

/// Run multi-dimensional parameter sweep (grid search)
pub fn run_grid_search(
    base_config: BacktestConfig,
    strategy_factory: Arc<dyn StrategyFactory>,
    sweeps: Vec<ParameterSweep>,
    parallel_config: ParallelConfig,
) -> Result<ParallelResult> {
    // Generate all combinations
    let combinations = generate_combinations(&sweeps);

    let start = std::time::Instant::now();
    let mut results = Vec::new();
    let mut errors = Vec::new();
    let mut successful = 0;
    let mut failed = 0;

    if let Some(threads) = parallel_config.num_threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build_global()
            .ok();
    }

    info!(
        "Starting grid search with {} combinations",
        combinations.len()
    );

    let sweep_results: Vec<Result<BacktestResult>> = combinations
        .into_par_iter()
        .map(|params| {
            let strategy = strategy_factory.create(&params);

            let mut engine = BacktestEngine::new(base_config.clone())?.with_strategy(strategy);

            engine.run()
        })
        .collect();

    for (i, result) in sweep_results.into_iter().enumerate() {
        match result {
            Ok(r) => {
                results.push(r);
                successful += 1;
            }
            Err(e) => {
                errors.push(format!("Combination {}: {}", i, e));
                failed += 1;
            }
        }
    }

    let total_time = start.elapsed();
    info!(
        "Grid search completed: {} successful, {} failed in {:.2}s",
        successful,
        failed,
        total_time.as_secs_f64()
    );

    Ok(ParallelResult {
        results,
        config: parallel_config,
        total_time,
        successful,
        failed,
        errors,
    })
}

/// Generate all parameter combinations from sweeps
fn generate_combinations(sweeps: &[ParameterSweep]) -> Vec<HashMap<String, f64>> {
    if sweeps.is_empty() {
        return vec![HashMap::new()];
    }

    let mut result = vec![HashMap::new()];

    for sweep in sweeps {
        let mut new_result = Vec::new();
        for base in result {
            for value in &sweep.values {
                let mut combo = base.clone();
                combo.extend(sweep.fixed_params.clone());
                combo.insert(sweep.param_name.clone(), *value);
                new_result.push(combo);
            }
        }
        result = new_result;
    }

    result
}

/// Aggregate results from parallel runs
pub fn aggregate_results(results: &[BacktestResult]) -> AggregatedMetrics {
    if results.is_empty() {
        return AggregatedMetrics::default();
    }

    let count = results.len() as f64;

    let avg_return = results.iter().map(|r| r.total_return).sum::<f64>() / count;
    let avg_sharpe = results.iter().map(|r| r.sharpe_ratio).sum::<f64>() / count;
    let avg_sortino = results.iter().map(|r| r.sortino_ratio).sum::<f64>() / count;
    let avg_calmar = results.iter().map(|r| r.calmar_ratio).sum::<f64>() / count;
    let avg_max_dd = results.iter().map(|r| r.max_drawdown).sum::<f64>() / count;
    let avg_win_rate = results.iter().map(|r| r.win_rate).sum::<f64>() / count;
    let avg_profit_factor = results.iter().map(|r| r.profit_factor).sum::<f64>() / count;

    // Percentiles
    let mut returns: Vec<f64> = results.iter().map(|r| r.total_return).collect();
    returns.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let p5 = percentile(&returns, 0.05);
    let p25 = percentile(&returns, 0.25);
    let p50 = percentile(&returns, 0.50);
    let p75 = percentile(&returns, 0.75);
    let p95 = percentile(&returns, 0.95);

    let mut sharpes: Vec<f64> = results.iter().map(|r| r.sharpe_ratio).collect();
    sharpes.sort_by(|a, b| a.partial_cmp(b).unwrap());

    AggregatedMetrics {
        count: results.len(),
        avg_return,
        avg_sharpe,
        avg_sortino,
        avg_calmar,
        avg_max_dd,
        avg_win_rate,
        avg_profit_factor,
        return_percentiles: [p5, p25, p50, p75, p95],
        sharpe_percentiles: [
            percentile(&sharpes, 0.05),
            percentile(&sharpes, 0.25),
            percentile(&sharpes, 0.50),
            percentile(&sharpes, 0.75),
            percentile(&sharpes, 0.95),
        ],
        min_return: *returns.first().unwrap(),
        max_return: *returns.last().unwrap(),
        prob_profit: returns.iter().filter(|&&r| r > 0.0).count() as f64 / count,
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = (p * (sorted.len() - 1) as f64).floor() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Aggregated metrics from multiple backtest runs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregatedMetrics {
    pub count: usize,
    pub avg_return: f64,
    pub avg_sharpe: f64,
    pub avg_sortino: f64,
    pub avg_calmar: f64,
    pub avg_max_dd: f64,
    pub avg_win_rate: f64,
    pub avg_profit_factor: f64,
    pub return_percentiles: [f64; 5], // p5, p25, p50, p75, p95
    pub sharpe_percentiles: [f64; 5],
    pub min_return: f64,
    pub max_return: f64,
    pub prob_profit: f64,
}

impl Default for AggregatedMetrics {
    fn default() -> Self {
        Self {
            count: 0,
            avg_return: 0.0,
            avg_sharpe: 0.0,
            avg_sortino: 0.0,
            avg_calmar: 0.0,
            avg_max_dd: 0.0,
            avg_win_rate: 0.0,
            avg_profit_factor: 0.0,
            return_percentiles: [0.0; 5],
            sharpe_percentiles: [0.0; 5],
            min_return: 0.0,
            max_return: 0.0,
            prob_profit: 0.0,
        }
    }
}

/// Walk-forward analysis
pub mod walk_forward {
    use super::*;
    use chrono::Duration;

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct WalkForwardConfig {
        pub train_window: Duration,
        pub test_window: Duration,
        pub step_size: Duration,
        pub min_train_periods: usize,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct WalkForwardResult {
        pub windows: Vec<WalkForwardWindow>,
        pub aggregated: AggregatedMetrics,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct WalkForwardWindow {
        pub train_start: DateTime<Utc>,
        pub train_end: DateTime<Utc>,
        pub test_start: DateTime<Utc>,
        pub test_end: DateTime<Utc>,
        pub best_params: HashMap<String, f64>,
        pub train_result: BacktestResult,
        pub test_result: BacktestResult,
    }

    pub fn run_walk_forward(
        base_config: BacktestConfig,
        strategy_factory: Arc<dyn StrategyFactory>,
        param_sweeps: Vec<ParameterSweep>,
        wf_config: WalkForwardConfig,
        parallel_config: ParallelConfig,
    ) -> Result<WalkForwardResult> {
        let mut windows = Vec::new();
        let mut current_train_start = base_config.start_date;

        while current_train_start + wf_config.train_window + wf_config.test_window
            <= base_config.end_date
        {
            let train_end = current_train_start + wf_config.train_window;
            let test_start = train_end;
            let test_end = test_start + wf_config.test_window;

            // Train window config
            let train_config = BacktestConfig {
                start_date: current_train_start,
                end_date: train_end,
                ..base_config.clone()
            };

            // Test window config
            let test_config = BacktestConfig {
                start_date: test_start,
                end_date: test_end,
                ..base_config.clone()
            };

            // Find best params on train window
            let train_sweep = run_grid_search(
                train_config,
                strategy_factory.clone(),
                param_sweeps.clone(),
                parallel_config.clone(),
            )?;

            let best_result = train_sweep
                .results
                .iter()
                .max_by(|a, b| a.sharpe_ratio.partial_cmp(&b.sharpe_ratio).unwrap());

            let best_params = if let Some(_br) = best_result {
                // Extract params from config (simplified)
                HashMap::new()
            } else {
                HashMap::new()
            };

            // Test on out-of-sample window
            let strategy = strategy_factory.create(&best_params);
            let mut test_engine = BacktestEngine::new(test_config.clone())?.with_strategy(strategy);
            let test_result = test_engine.run()?;

            windows.push(WalkForwardWindow {
                train_start: current_train_start,
                train_end,
                test_start,
                test_end,
                best_params,
                train_result: best_result.cloned().unwrap_or_default(),
                test_result,
            });

            current_train_start += wf_config.step_size;
        }

        // Aggregate test results
        let test_results: Vec<_> = windows.iter().map(|w| w.test_result.clone()).collect();
        let aggregated = aggregate_results(&test_results);

        Ok(WalkForwardResult {
            windows,
            aggregated,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_generate_combinations() {
        let sweeps = vec![
            ParameterSweep {
                param_name: "param1".to_string(),
                values: vec![1.0, 2.0],
                fixed_params: HashMap::new(),
            },
            ParameterSweep {
                param_name: "param2".to_string(),
                values: vec![10.0, 20.0],
                fixed_params: HashMap::new(),
            },
        ];

        let combos = generate_combinations(&sweeps);
        assert_eq!(combos.len(), 4);

        // Check all combinations exist
        let vals: Vec<_> = combos.iter().map(|c| (c["param1"], c["param2"])).collect();
        assert!(vals.contains(&(1.0, 10.0)));
        assert!(vals.contains(&(1.0, 20.0)));
        assert!(vals.contains(&(2.0, 10.0)));
        assert!(vals.contains(&(2.0, 20.0)));
    }

    #[test]
    fn test_percentile() {
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        assert_eq!(percentile(&data, 0.5), 5.0); // median
        assert_eq!(percentile(&data, 0.0), 1.0); // min
        assert_eq!(percentile(&data, 1.0), 10.0); // max
    }

    #[test]
    fn test_aggregate_results() {
        let results = vec![
            BacktestResult {
                total_return: 0.1,
                sharpe_ratio: 1.0,
                sortino_ratio: 1.2,
                calmar_ratio: 2.0,
                max_drawdown: 0.1,
                win_rate: 0.55,
                profit_factor: 1.5,
                ..Default::default()
            },
            BacktestResult {
                total_return: 0.2,
                sharpe_ratio: 1.5,
                sortino_ratio: 1.8,
                calmar_ratio: 3.0,
                max_drawdown: 0.08,
                win_rate: 0.60,
                profit_factor: 2.0,
                ..Default::default()
            },
        ];

        let agg = aggregate_results(&results);
        assert_eq!(agg.count, 2);
        assert!((agg.avg_return - 0.15).abs() < 0.01);
        assert!((agg.avg_sharpe - 1.25).abs() < 0.01);
    }
}

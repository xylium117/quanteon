//! Parallel Execution for Backtesting
//!
//! Provides Rayon-based parallel execution for Monte Carlo simulations,
//! parameter sweeps, and independent backtest paths.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Utc};
use parking_lot::RwLock;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::{BacktestConfig, BacktestEngine, BacktestId, BacktestResult, Result, Strategy};

/// Parallel execution configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParallelConfig {
    /// Number of threads (0 = auto)
    pub num_threads: usize,
    /// Chunk size for parallel iteration
    pub chunk_size: usize,
    /// Enable work stealing
    pub work_stealing: bool,
    /// Progress reporting interval
    pub progress_interval: usize,
    /// Random seed base for reproducibility
    pub seed_base: u64,
}

impl Default for ParallelConfig {
    fn default() -> Self {
        Self {
            num_threads: 0,
            chunk_size: 100,
            work_stealing: true,
            progress_interval: 1000,
            seed_base: 42,
        }
    }
}

/// Parameter sweep configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterSweep {
    pub name: String,
    pub parameters: HashMap<String, ParameterRange>,
    pub fixed_params: HashMap<String, serde_json::Value>,
    pub max_combinations: usize,
    pub sampling_method: SweepSamplingMethod,
}

/// Parameter range definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ParameterRange {
    /// Linear range: min, max, steps
    Linear { min: f64, max: f64, steps: usize },
    /// Logarithmic range
    Log { min: f64, max: f64, steps: usize },
    /// Discrete values
    Discrete(Vec<serde_json::Value>),
    /// Random sampling
    Random { min: f64, max: f64, count: usize, distribution: RandomDistribution },
}

/// Random distribution for parameter sampling
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RandomDistribution {
    Uniform,
    Normal,
    LogNormal,
}

/// Sweep sampling method
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SweepSamplingMethod {
    Grid,       // Full grid search
    Random,     // Random sampling
    Sobol,      // Sobol sequence (quasi-random)
    LatinHypercube, // Latin Hypercube
}

/// Parameter combination
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterCombination {
    pub id: Uuid,
    pub parameters: HashMap<String, serde_json::Value>,
}

/// Result of a single backtest run in parallel execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParallelRunResult {
    pub run_id: Uuid,
    pub parameters: HashMap<String, serde_json::Value>,
    pub result: BacktestResult,
    pub duration_ms: u64,
    pub success: bool,
    pub error: Option<String>,
}

/// Aggregated results from parallel execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParallelResults {
    pub run_id: Uuid,
    pub sweep_name: String,
    pub total_runs: usize,
    pub successful_runs: usize,
    pub failed_runs: usize,
    pub results: Vec<ParallelRunResult>,
    pub summary_stats: SweepSummaryStats,
    pub started_at: DateTime<Utc>,
    pub completed_at: DateTime<Utc>,
    pub total_duration_ms: u64,
}

/// Summary statistics for parameter sweep
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SweepSummaryStats {
    pub best_return: f64,
    pub worst_return: f64,
    pub mean_return: f64,
    pub median_return: f64,
    pub std_return: f64,
    pub best_sharpe: f64,
    pub worst_sharpe: f64,
    pub mean_sharpe: f64,
    pub best_params: HashMap<String, serde_json::Value>,
    pub parameter_importance: HashMap<String, f64>, // Correlation with returns
}

/// Parallel runner for executing multiple backtests
pub struct ParallelRunner {
    config: ParallelConfig,
    thread_pool: Option<rayon::ThreadPool>,
}

impl ParallelRunner {
    /// Create a new parallel runner
    pub fn new(config: ParallelConfig) -> Result<Self> {
        let thread_pool = if config.num_threads > 0 {
            Some(rayon::ThreadPoolBuilder::new()
                .num_threads(config.num_threads)
                .build()
                .map_err(|e| crate::BacktestError::Internal(e.to_string()))?)
        } else {
            None
        };

        Ok(Self { config, thread_pool })
    }

    /// Create with default config
    pub fn default() -> Result<Self> {
        Self::new(ParallelConfig::default())
    }

    /// Execute a function in parallel
    pub fn run_parallel<T, F, R>(&self, items: Vec<T>, f: F) -> Vec<R>
    where
        T: Send + Sync,
        F: Fn(T) -> R + Send + Sync,
        R: Send,
    {
        if let Some(pool) = &self.thread_pool {
            pool.install(|| {
                items.into_par_iter()
                    .chunks(self.config.chunk_size)
                    .map(f)
                    .collect()
            })
        } else {
            items.into_par_iter()
                .chunks(self.config.chunk_size)
                .map(f)
                .collect()
        }
    }

    /// Run parameter sweep
    pub fn run_sweep<S>(
        &self,
        sweep: ParameterSweep,
        mut engine_factory: impl FnMut(&HashMap<String, serde_json::Value>) -> Result<BacktestEngine<S>> + Send + Sync,
    ) -> Result<ParallelResults>
    where
        S: Strategy + Send + Sync + Clone + 'static,
    {
        let started_at = Utc::now();
        let run_id = Uuid::new_v4();

        // Generate parameter combinations
        let combinations = self.generate_combinations(&sweep)?;
        let total = combinations.len();

        // Execute in parallel
        let results: Vec<ParallelRunResult> = self.run_parallel(combinations, |combo| {
            let start = Instant::now();

            match engine_factory(&combo.parameters) {
                Ok(mut engine) => {
                    match engine.run() {
                        Ok(result) => ParallelRunResult {
                            run_id: combo.id,
                            parameters: combo.parameters,
                            result,
                            duration_ms: start.elapsed().as_millis() as u64,
                            success: true,
                            error: None,
                        },
                        Err(e) => ParallelRunResult {
                            run_id: combo.id,
                            parameters: combo.parameters,
                            result: BacktestResult::default(), // Would need Default impl
                            duration_ms: start.elapsed().as_millis() as u64,
                            success: false,
                            error: Some(e.to_string()),
                        },
                    }
                },
                Err(e) => ParallelRunResult {
                    run_id: combo.id,
                    parameters: combo.parameters,
                    result: BacktestResult::default(),
                    duration_ms: start.elapsed().as_millis() as u64,
                    success: false,
                    error: Some(e.to_string()),
                },
            }
        });

        let completed_at = Utc::now();
        let total_duration_ms = (completed_at - started_at).num_milliseconds() as u64;

        // Calculate summary stats
        let successful: Vec<_> = results.iter().filter(|r| r.success).collect();
        let summary_stats = self.calculate_summary_stats(&successful);

        Ok(ParallelResults {
            run_id,
            sweep_name: sweep.name,
            total_runs: total,
            successful_runs: successful.len(),
            failed_runs: total - successful.len(),
            results,
            summary_stats,
            started_at,
            completed_at,
            total_duration_ms,
        })
    }

    /// Run Monte Carlo simulation (multiple paths with same parameters)
    pub fn run_monte_carlo<S>(
        &self,
        num_paths: usize,
        mut engine_factory: impl FnMut(u64) -> Result<BacktestEngine<S>> + Send + Sync,
    ) -> Result<ParallelResults>
    where
        S: Strategy + Send + Sync + Clone + 'static,
    {
        let started_at = Utc::now();
        let run_id = Uuid::new_v4();

        let seeds: Vec<u64> = (0..num_paths)
            .map(|i| self.config.seed_base.wrapping_add(i as u64))
            .collect();

        let results: Vec<ParallelRunResult> = self.run_parallel(seeds, |seed| {
            let start = Instant::now();

            match engine_factory(seed) {
                Ok(mut engine) => {
                    match engine.run() {
                        Ok(result) => ParallelRunResult {
                            run_id: Uuid::new_v4(),
                            parameters: HashMap::from([("seed".to_string(), serde_json::json!(seed))]),
                            result,
                            duration_ms: start.elapsed().as_millis() as u64,
                            success: true,
                            error: None,
                        },
                        Err(e) => ParallelRunResult {
                            run_id: Uuid::new_v4(),
                            parameters: HashMap::from([("seed".to_string(), serde_json::json!(seed))]),
                            result: BacktestResult::default(),
                            duration_ms: start.elapsed().as_millis() as u64,
                            success: false,
                            error: Some(e.to_string()),
                        },
                    }
                },
                Err(e) => ParallelRunResult {
                    run_id: Uuid::new_v4(),
                    parameters: HashMap::from([("seed".to_string(), serde_json::json!(seed))]),
                    result: BacktestResult::default(),
                    duration_ms: start.elapsed().as_millis() as u64,
                    success: false,
                    error: Some(e.to_string()),
                },
            }
        });

        let completed_at = Utc::now();
        let total_duration_ms = (completed_at - started_at).num_milliseconds() as u64;

        let successful: Vec<_> = results.iter().filter(|r| r.success).collect();
        let summary_stats = self.calculate_summary_stats(&successful);

        Ok(ParallelResults {
            run_id,
            sweep_name: "Monte Carlo".to_string(),
            total_runs: num_paths,
            successful_runs: successful.len(),
            failed_runs: num_paths - successful.len(),
            results,
            summary_stats,
            started_at,
            completed_at,
            total_duration_ms,
        })
    }

    /// Generate parameter combinations from sweep config
    fn generate_combinations(&self, sweep: &ParameterSweep) -> Result<Vec<ParameterCombination>> {
        let mut combinations = Vec::new();

        match sweep.sampling_method {
            SweepSamplingMethod::Grid => {
                combinations = self.generate_grid(sweep)?;
            }
            SweepSamplingMethod::Random => {
                combinations = self.generate_random(sweep)?;
            }
            SweepSamplingMethod::Sobol => {
                combinations = self.generate_sobol(sweep)?;
            }
            SweepSamplingMethod::LatinHypercube => {
                combinations = self.generate_lhs(sweep)?;
            }
        }

        // Limit combinations
        if combinations.len() > sweep.max_combinations {
            combinations.truncate(sweep.max_combinations);
        }

        // Add fixed parameters
        for combo in &mut combinations {
            for (key, value) in &sweep.fixed_params {
                combo.parameters.insert(key.clone(), value.clone());
            }
        }

        Ok(combinations)
    }

    /// Generate grid combinations
    fn generate_grid(&self, sweep: &ParameterSweep) -> Result<Vec<ParameterCombination>> {
        let param_names: Vec<_> = sweep.parameters.keys().cloned().collect();
        let param_values: Vec<Vec<serde_json::Value>> = param_names.iter()
            .map(|name| self.expand_range(&sweep.parameters[name]))
            .collect();

        // Cartesian product
        let mut combinations = vec![HashMap::new()];

        for (i, name) in param_names.iter().enumerate() {
            let values = &param_values[i];
            let mut new_combinations = Vec::new();

            for combo in combinations {
                for value in values {
                    let mut new_combo = combo.clone();
                    new_combo.insert(name.clone(), value.clone());
                    new_combinations.push(new_combo);
                }
            }

            combinations = new_combinations;
        }

        Ok(combinations.into_iter().map(|params| ParameterCombination {
            id: Uuid::new_v4(),
            parameters: params,
        }).collect())
    }

    /// Expand parameter range to values
    fn expand_range(&self, range: &ParameterRange) -> Vec<serde_json::Value> {
        match range {
            ParameterRange::Linear { min, max, steps } => {
                if *steps <= 1 {
                    return vec![serde_json::json!(*min)];
                }
                let step = (max - min) / (*steps - 1) as f64;
                (0..*steps).map(|i| serde_json::json!(min + i as f64 * step)).collect()
            }
            ParameterRange::Log { min, max, steps } => {
                if *steps <= 1 {
                    return vec![serde_json::json!(*min)];
                }
                let log_min = min.ln();
                let log_max = max.ln();
                let step = (log_max - log_min) / (*steps - 1) as f64;
                (0..*steps).map(|i| serde_json::json!((log_min + i as f64 * step).exp())).collect()
            }
            ParameterRange::Discrete(values) => values.clone(),
            ParameterRange::Random { min, max, count, distribution } => {
                use rand::Rng;
                use rand_distr::{Distribution, Uniform, Normal, LogNormal};
                let mut rng = rand::rng();

                match distribution {
                    RandomDistribution::Uniform => {
                        let dist = Uniform::new(*min, *max).unwrap();
                        (0..*count).map(|_| serde_json::json!(dist.sample(&mut rng))).collect()
                    }
                    RandomDistribution::Normal => {
                        let mean = (min + max) / 2.0;
                        let std = (max - min) / 6.0; // ~99.7% in range
                        let dist = Normal::new(mean, std).unwrap();
                        (0..*count).map(|_| serde_json::json!(dist.sample(&mut rng).clamp(*min, *max))).collect()
                    }
                    RandomDistribution::LogNormal => {
                        let mean = ((min * max).sqrt()).ln();
                        let std = (max / min).ln() / 4.0;
                        let dist = LogNormal::new(mean, std).unwrap();
                        (0..*count).map(|_| serde_json::json!(dist.sample(&mut rng).clamp(*min, *max))).collect()
                    }
                }
            }
        }
    }

    /// Generate random combinations
    fn generate_random(&self, sweep: &ParameterSweep) -> Result<Vec<ParameterCombination>> {
        use rand::Rng;
        let mut rng = rand::rng();
        let mut combinations = Vec::new();

        for _ in 0..sweep.max_combinations {
            let mut params = HashMap::new();
            for (name, range) in &sweep.parameters {
                let values = self.expand_range(range);
                if !values.is_empty() {
                    params.insert(name.clone(), values[rng.random_range(0..values.len())].clone());
                }
            }
            combinations.push(ParameterCombination {
                id: Uuid::new_v4(),
                parameters: params,
            });
        }

        Ok(combinations)
    }

    /// Generate Sobol sequence combinations (simplified)
    fn generate_sobol(&self, sweep: &ParameterSweep) -> Result<Vec<ParameterCombination>> {
        // Simplified - would use proper Sobol sequence library
        self.generate_random(sweep)
    }

    /// Generate Latin Hypercube combinations (simplified)
    fn generate_lhs(&self, sweep: &ParameterSweep) -> Result<Vec<ParameterCombination>> {
        // Simplified - would use proper LHS library
        self.generate_random(sweep)
    }

    /// Calculate summary statistics from results
    fn calculate_summary_stats(&self, results: &[&ParallelRunResult]) -> SweepSummaryStats {
        if results.is_empty() {
            return SweepSummaryStats::default();
        }

        let returns: Vec<f64> = results.iter()
            .map(|r| r.result.total_return_pct)
            .collect();

        let sharpes: Vec<f64> = results.iter()
            .map(|r| r.result.sharpe_ratio.unwrap_or(0.0))
            .collect();

        let mut sorted_returns = returns.clone();
        sorted_returns.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let mean_return = returns.iter().sum::<f64>() / returns.len() as f64;
        let median_return = sorted_returns[sorted_returns.len() / 2];
        let std_return = {
            let variance = returns.iter().map(|r| (r - mean_return).powi(2)).sum::<f64>() / returns.len() as f64;
            variance.sqrt()
        };

        let mean_sharpe = sharpes.iter().sum::<f64>() / sharpes.len() as f64;

        // Find best parameters
        let best_idx = returns.iter().enumerate().max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap()).map(|(i, _)| i).unwrap_or(0);
        let best_params = results[best_idx].parameters.clone();

        // Calculate parameter importance (correlation with returns)
        let mut param_importance = HashMap::new();
        if let Some(first) = results.first() {
            for (param_name, _) in &first.parameters {
                let param_values: Vec<f64> = results.iter().filter_map(|r| {
                    r.parameters.get(param_name).and_then(|v| v.as_f64())
                }).collect();

                if param_values.len() == returns.len() && param_values.len() > 1 {
                    let param_mean = param_values.iter().sum::<f64>() / param_values.len() as f64;
                    let cov = param_values.iter().zip(&returns)
                        .map(|(p, r)| (p - param_mean) * (r - mean_return))
                        .sum::<f64>() / param_values.len() as f64;
                    let param_std = {
                        let var = param_values.iter().map(|p| (p - param_mean).powi(2)).sum::<f64>() / param_values.len() as f64;
                        var.sqrt()
                    };

                    if param_std > 0.0 && std_return > 0.0 {
                        param_importance.insert(param_name.clone(), cov / (param_std * std_return));
                    }
                }
            }
        }

        SweepSummaryStats {
            best_return: *returns.iter().max_by(|a, b| a.partial_cmp(b).unwrap()).unwrap_or(&0.0),
            worst_return: *returns.iter().min_by(|a, b| a.partial_cmp(b).unwrap()).unwrap_or(&0.0),
            mean_return,
            median_return,
            std_return,
            best_sharpe: *sharpes.iter().max_by(|a, b| a.partial_cmp(b).unwrap()).unwrap_or(&0.0),
            worst_sharpe: *sharpes.iter().min_by(|a, b| a.partial_cmp(b).unwrap()).unwrap_or(&0.0),
            mean_sharpe,
            best_params,
            parameter_importance: param_importance,
        }
    }
}

/// Distributed execution support (for cluster deployment)
pub mod distributed {
    use super::*;
    use std::net::SocketAddr;

    /// Worker node info
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct WorkerNode {
        pub id: Uuid,
        pub address: SocketAddr,
        pub capacity: usize,
        pub current_load: usize,
        pub status: WorkerStatus,
        pub last_heartbeat: DateTime<Utc>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum WorkerStatus {
        Idle,
        Busy,
        Offline,
        Maintenance,
    }

    /// Distributed task
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct DistributedTask {
        pub id: Uuid,
        pub task_type: TaskType,
        pub payload: serde_json::Value,
        pub priority: u8,
        pub assigned_worker: Option<Uuid>,
        pub created_at: DateTime<Utc>,
        pub started_at: Option<DateTime<Utc>>,
        pub completed_at: Option<DateTime<Utc>>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum TaskType {
        BacktestRun,
        ParameterSweep,
        MonteCarloPath,
        DataProcessing,
        Custom(u32),
    }

    /// Task queue for distributed execution
    pub struct TaskQueue {
        tasks: RwLock<Vec<DistributedTask>>,
        workers: RwLock<HashMap<Uuid, WorkerNode>>,
    }

    impl TaskQueue {
        pub fn new() -> Self {
            Self {
                tasks: RwLock::new(Vec::new()),
                workers: RwLock::new(HashMap::new()),
            }
        }

        pub fn submit_task(&self, task: DistributedTask) {
            self.tasks.write().push(task);
        }

        pub fn register_worker(&self, worker: WorkerNode) {
            self.workers.write().insert(worker.id, worker);
        }

        pub fn get_next_task(&self, worker_id: Uuid) -> Option<DistributedTask> {
            let mut tasks = self.tasks.write();
            if let Some(idx) = tasks.iter().position(|t| t.assigned_worker.is_none()) {
                let mut task = tasks.remove(idx);
                task.assigned_worker = Some(worker_id);
                task.started_at = Some(Utc::now());
                Some(task)
            } else {
                None
            }
        }

        pub fn complete_task(&self, task_id: Uuid, result: serde_json::Value) {
            // Would update task status and store result
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_parallel_runner() {
        let runner = ParallelRunner::default().unwrap();

        let items: Vec<i32> = (0..100).collect();
        let results: Vec<i32> = runner.run_parallel(items, |x| x * 2);

        assert_eq!(results.len(), 100);
        assert_eq!(results[50], 100);
    }

    #[test]
    fn test_parameter_grid() {
        let runner = ParallelRunner::default().unwrap();

        let mut sweep = ParameterSweep {
            name: "test".to_string(),
            parameters: HashMap::new(),
            fixed_params: HashMap::new(),
            max_combinations: 100,
            sampling_method: SweepSamplingMethod::Grid,
        };

        sweep.parameters.insert("param1".to_string(), ParameterRange::Linear { min: 0.0, max: 1.0, steps: 3 });
        sweep.parameters.insert("param2".to_string(), ParameterRange::Linear { min: 10.0, max: 20.0, steps: 2 });

        let combinations = runner.generate_combinations(&sweep).unwrap();

        // 3 * 2 = 6 combinations
        assert_eq!(combinations.len(), 6);

        // Check all combinations have both parameters
        for combo in &combinations {
            assert!(combo.parameters.contains_key("param1"));
            assert!(combo.parameters.contains_key("param2"));
        }
    }

    #[test]
    fn test_parameter_random() {
        let runner = ParallelRunner::default().unwrap();

        let mut sweep = ParameterSweep {
            name: "test".to_string(),
            parameters: HashMap::new(),
            fixed_params: HashMap::new(),
            max_combinations: 10,
            sampling_method: SweepSamplingMethod::Random,
        };

        sweep.parameters.insert("param1".to_string(), ParameterRange::Linear { min: 0.0, max: 1.0, steps: 10 });

        let combinations = runner.generate_combinations(&sweep).unwrap();

        assert_eq!(combinations.len(), 10);
    }

    #[test]
    fn test_discrete_range() {
        let runner = ParallelRunner::default().unwrap();

        let values = runner.expand_range(&ParameterRange::Discrete(vec![
            serde_json::json!("a"),
            serde_json::json!("b"),
            serde_json::json!("c"),
        ]));

        assert_eq!(values.len(), 3);
    }

    #[test]
    fn test_log_range() {
        let runner = ParallelRunner::default().unwrap();

        let values = runner.expand_range(&ParameterRange::Log { min: 1.0, max: 1000.0, steps: 4 });

        assert_eq!(values.len(), 4);
        // Should be roughly 1, 10, 100, 1000
        assert!((values[0].as_f64().unwrap() - 1.0).abs() < 0.1);
        assert!((values[3].as_f64().unwrap() - 1000.0).abs() < 1.0);
    }

    #[test]
    fn test_summary_stats() {
        let runner = ParallelRunner::default().unwrap();

        // Create mock results
        let results: Vec<ParallelRunResult> = (0..10).map(|i| {
            ParallelRunResult {
                run_id: Uuid::new_v4(),
                parameters: HashMap::from([("param".to_string(), serde_json::json!(i as f64))]),
                result: BacktestResult {
                    total_return_pct: i as f64 * 0.1,
                    sharpe_ratio: Some(1.0 + i as f64 * 0.1),
                    ..Default::default()
                },
                duration_ms: 100,
                success: true,
                error: None,
            }
        }).collect();

        let refs: Vec<_> = results.iter().collect();
        let stats = runner.calculate_summary_stats(&refs);

        assert_eq!(stats.best_return, 0.9);
        assert_eq!(stats.worst_return, 0.0);
        assert_eq!(stats.mean_return, 0.45);
        assert!((stats.median_return - 0.45).abs() < 0.01);
    }
}
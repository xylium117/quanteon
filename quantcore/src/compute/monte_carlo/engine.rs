//! Core Monte Carlo Engine
//!
//! This module implements the main simulation engine with bounded batch processing,
//! streaming statistics, and support for both terminal-value and path-dependent payoffs.

use crate::compute::config::{
    ConfidenceInterval, Progress, ProgressCallback, RngAlgorithm, SimulationConfig,
    SimulationResult,
};
use crate::compute::errors::ComputeResult;
use crate::compute::rng::{MasterRng, RngStream, SimulationRng};
use crate::compute::traits::{PathPayoffFn, PayoffFn, SdeModel};
use crate::compute::utils::OnlineMoments;
use std::time::Instant;

/// Output of a single simulation batch
#[derive(Clone)]
pub struct BatchOutput {
    /// Sum of payoffs in this batch
    pub payoff_sum: f64,
    /// Sum of squared payoffs (for variance)
    pub payoff_sum_sq: f64,
    /// Number of samples in this batch
    pub n_samples: usize,
    /// Optional: sum of control variate values
    pub control_sum: Option<f64>,
    /// Optional: sum of importance sampling weights
    pub weight_sum: Option<f64>,
    /// Optional: sum of weighted payoffs
    pub weighted_payoff_sum: Option<f64>,
}

impl std::fmt::Debug for BatchOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BatchOutput")
            .field("payoff_sum", &self.payoff_sum)
            .field("payoff_sum_sq", &self.payoff_sum_sq)
            .field("n_samples", &self.n_samples)
            .field("control_sum", &self.control_sum)
            .field("weight_sum", &self.weight_sum)
            .field("weighted_payoff_sum", &self.weighted_payoff_sum)
            .finish()
    }
}

/// Complete simulation output with statistics
pub struct SimulationOutput {
    /// Online moments accumulator (contains all statistical info)
    pub moments: OnlineMoments,
    /// Effective sample size (accounts for variance reduction)
    pub effective_sample_size: usize,
    /// Variance reduction factor (naive variance / actual variance)
    pub variance_reduction_factor: Option<f64>,
    /// Total elapsed time in seconds
    pub elapsed_secs: f64,
    /// Seed used for reproducibility
    pub seed: u64,
    /// RNG algorithm used
    pub rng_algorithm: RngAlgorithm,
    /// Whether antithetic variates were used
    pub antithetic: bool,
    /// Raw samples (if stored)
    pub samples: Option<Vec<f64>>,
}

impl std::fmt::Debug for SimulationOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SimulationOutput")
            .field("mean", &self.moments.mean())
            .field("variance", &self.moments.variance())
            .field("effective_sample_size", &self.effective_sample_size)
            .field("variance_reduction_factor", &self.variance_reduction_factor)
            .field("elapsed_secs", &self.elapsed_secs)
            .field("seed", &self.seed)
            .field("rng_algorithm", &self.rng_algorithm)
            .field("antithetic", &self.antithetic)
            .field("samples_count", &self.samples.as_ref().map(|s| s.len()))
            .finish()
    }
}

/// Trait for simulating paths from an SDE model (specific to f64 state)
pub trait PathSimulator {
    /// Simulate a single path and return terminal value
    fn simulate_terminal(
        &self,
        rng: &mut dyn SimulationRng,
        model: &dyn SdeModel<State = f64>,
        initial_state: f64,
        n_steps: usize,
        dt: f64,
    ) -> ComputeResult<f64>;

    /// Simulate a full path (all time steps)
    fn simulate_path(
        &self,
        rng: &mut dyn SimulationRng,
        model: &dyn SdeModel<State = f64>,
        initial_state: f64,
        n_steps: usize,
        dt: f64,
    ) -> ComputeResult<Vec<f64>>;
}

/// Euler-Maruyama path simulator (standard)
#[derive(Debug, Clone, Copy)]
pub struct EulerSimulator;

impl PathSimulator for EulerSimulator {
    fn simulate_terminal(
        &self,
        rng: &mut dyn SimulationRng,
        model: &dyn SdeModel<State = f64>,
        initial_state: f64,
        n_steps: usize,
        dt: f64,
    ) -> ComputeResult<f64> {
        let mut state = initial_state;
        let sqrt_dt = dt.sqrt();

        for step in 0..n_steps {
            let t = step as f64 * dt;
            let drift = model.drift(t, &state);
            let diffusion = model.diffusion(t, &state);

            let z = rng.next_normal_vec(1)[0];

            // Euler-Maruyama: X_{t+dt} = X_t + drift*dt + diffusion*sqrt(dt)*Z
            state = state + drift * dt + diffusion * sqrt_dt * z;
        }

        Ok(state)
    }

    fn simulate_path(
        &self,
        rng: &mut dyn SimulationRng,
        model: &dyn SdeModel<State = f64>,
        initial_state: f64,
        n_steps: usize,
        dt: f64,
    ) -> ComputeResult<Vec<f64>> {
        let mut path = Vec::with_capacity(n_steps + 1);
        path.push(initial_state);
        let mut state = initial_state;
        let sqrt_dt = dt.sqrt();

        for step in 0..n_steps {
            let t = step as f64 * dt;
            let drift = model.drift(t, &state);
            let diffusion = model.diffusion(t, &state);

            let z = rng.next_normal_vec(1)[0];

            state = state + drift * dt + diffusion * sqrt_dt * z;
            path.push(state);
        }

        Ok(path)
    }
}

/// Milstein path simulator (higher order for commutative noise)
#[derive(Debug, Clone, Copy)]
pub struct MilsteinSimulator;

impl PathSimulator for MilsteinSimulator {
    fn simulate_terminal(
        &self,
        rng: &mut dyn SimulationRng,
        model: &dyn SdeModel<State = f64>,
        initial_state: f64,
        n_steps: usize,
        dt: f64,
    ) -> ComputeResult<f64> {
        let mut state = initial_state;
        let sqrt_dt = dt.sqrt();

        for step in 0..n_steps {
            let t = step as f64 * dt;
            let drift = model.drift(t, &state);
            let diffusion = model.diffusion(t, &state);

            let z = rng.next_normal_vec(1)[0];

            // Milstein: X_{t+dt} = X_t + drift*dt + diffusion*sqrt(dt)*Z + 0.5*diffusion*diffusion'*(dt*(Z^2-1))
            // For 1D diagonal diffusion: diffusion' = diffusion
            let milstein_correction = diffusion * 0.5 * dt * (z * z - 1.0);

            state = state + drift * dt + diffusion * sqrt_dt * z + milstein_correction;
        }

        Ok(state)
    }

    fn simulate_path(
        &self,
        rng: &mut dyn SimulationRng,
        model: &dyn SdeModel<State = f64>,
        initial_state: f64,
        n_steps: usize,
        dt: f64,
    ) -> ComputeResult<Vec<f64>> {
        let mut path = Vec::with_capacity(n_steps + 1);
        path.push(initial_state);
        let mut state = initial_state;
        let sqrt_dt = dt.sqrt();

        for step in 0..n_steps {
            let t = step as f64 * dt;
            let drift = model.drift(t, &state);
            let diffusion = model.diffusion(t, &state);

            let z = rng.next_normal_vec(1)[0];

            let milstein_correction = diffusion * 0.5 * dt * (z * z - 1.0);

            state = state + drift * dt + diffusion * sqrt_dt * z + milstein_correction;
            path.push(state);
        }

        Ok(path)
    }
}

/// Main Monte Carlo Engine
pub struct MonteCarloEngine {
    config: SimulationConfig,
    simulator: Box<dyn PathSimulator>,
    progress_callback: Option<ProgressCallback>,
}

impl std::fmt::Debug for MonteCarloEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MonteCarloEngine")
            .field("config", &self.config)
            .field("simulator", &"PathSimulator")
            .field("has_progress_callback", &self.progress_callback.is_some())
            .finish()
    }
}

impl MonteCarloEngine {
    /// Create a new Monte Carlo engine with default Euler simulator
    pub fn new(config: SimulationConfig) -> Self {
        config.validate().expect("Invalid simulation configuration");
        Self {
            config,
            simulator: Box::new(EulerSimulator),
            progress_callback: None,
        }
    }

    /// Create with a custom path simulator
    pub fn with_simulator(config: SimulationConfig, simulator: Box<dyn PathSimulator>) -> Self {
        config.validate().expect("Invalid simulation configuration");
        Self {
            config,
            simulator,
            progress_callback: None,
        }
    }

    /// Set a progress callback
    pub fn with_progress_callback(mut self, callback: ProgressCallback) -> Self {
        self.progress_callback = Some(callback);
        self
    }

    /// Get the configuration
    pub fn config(&self) -> &SimulationConfig {
        &self.config
    }

    /// Get a reference to the path simulator
    pub fn simulator(&self) -> &dyn PathSimulator {
        self.simulator.as_ref()
    }

    /// Run terminal-value simulation (European-style payoffs)
    pub fn simulate<S, P>(
        &self,
        model: &S,
        payoff: &P,
        initial_state: f64,
    ) -> ComputeResult<SimulationResult>
    where
        S: SdeModel<State = f64> + Send + Sync,
        P: PayoffFn<f64> + Send + Sync,
    {
        let start_time = Instant::now();
        let seed = self.config.seed.unwrap_or_else(rand::random::<u64>);

        // Create RNG stream
        let mut master = MasterRng::from_algorithm(self.config.rng_algorithm, seed);
        let mut rng = master.spawn_stream();

        // Initialize online statistics
        let mut moments = OnlineMoments::new();
        let mut samples = if self.config.store_paths {
            Some(Vec::with_capacity(self.config.n_samples))
        } else {
            None
        };

        // Batch processing
        let n_batches = self.config.n_samples.div_ceil(self.config.batch_size);
        let mut completed = 0;

        for _batch_idx in 0..n_batches {
            let batch_size = self
                .config
                .batch_size
                .min(self.config.n_samples - completed);

            // Process batch
            let batch_output =
                self.process_batch_terminal(&mut rng, model, payoff, initial_state, batch_size)?;

            // Update statistics
            for _ in 0..batch_output.n_samples {
                // We need individual payoffs for moments - reconstruct from sum
                // For proper online stats, we'd store individual values or use a different approach
            }

            // Use Kahan summation for mean, then compute variance separately
            // For now, accumulate individual payoffs
            let batch_payoffs = self.generate_batch_payoffs_terminal(
                &mut rng,
                model,
                payoff,
                initial_state,
                batch_size,
            )?;

            for payoff_val in &batch_payoffs {
                moments.add(*payoff_val);
            }

            if let Some(ref mut s) = samples {
                s.extend_from_slice(&batch_payoffs);
            }

            completed += batch_size;

            // Report progress
            if let Some(ref callback) = self.progress_callback {
                let elapsed = start_time.elapsed().as_secs_f64();
                let progress = Progress::new(completed, self.config.n_samples, elapsed)
                    .with_running_mean(moments.mean())
                    .with_running_std_error(moments.std_error().unwrap_or(0.0));
                callback(&progress);
            }

            // Check timeout
            if let Some(max_runtime) = self.config.max_runtime_secs {
                if start_time.elapsed().as_secs_f64() > max_runtime {
                    break;
                }
            }
        }

        let elapsed_secs = start_time.elapsed().as_secs_f64();

        // Build result
        let mean = moments.mean();
        let variance = moments.variance().unwrap_or(0.0);
        let std_error = moments.std_error().unwrap_or(0.0);

        let _confidence_interval = ConfidenceInterval::new(
            mean,
            std_error,
            moments.count(),
            self.config.confidence_level,
        );

        let mut result = SimulationResult::new(
            mean,
            std_error,
            variance,
            moments.count(),
            self.config.n_steps,
            elapsed_secs,
            seed,
            self.config.rng_algorithm,
            self.config.antithetic,
            self.config.confidence_level,
        );

        if let Some(skew) = moments.skewness() {
            result = result.with_skewness(skew);
        }
        if let Some(kurt) = moments.kurtosis() {
            result = result.with_kurtosis(kurt);
        }

        Ok(result)
    }

    /// Run path-dependent simulation (Asian, barrier, lookback, etc.)
    pub fn simulate_path_dependent<S, P>(
        &self,
        model: &S,
        payoff: &P,
        initial_state: f64,
    ) -> ComputeResult<SimulationResult>
    where
        S: SdeModel<State = f64> + Send + Sync,
        P: PathPayoffFn<f64> + Send + Sync,
    {
        let start_time = Instant::now();
        let seed = self.config.seed.unwrap_or_else(rand::random::<u64>);

        let mut master = MasterRng::from_algorithm(self.config.rng_algorithm, seed);
        let mut rng = master.spawn_stream();

        let mut moments = OnlineMoments::new();
        let mut samples = if self.config.store_paths {
            Some(Vec::with_capacity(self.config.n_samples))
        } else {
            None
        };

        let n_batches = self.config.n_samples.div_ceil(self.config.batch_size);
        let mut completed = 0;

        for _batch_idx in 0..n_batches {
            let batch_size = self
                .config
                .batch_size
                .min(self.config.n_samples - completed);

            let batch_payoffs = self.generate_batch_payoffs_path(
                &mut rng,
                model,
                payoff,
                initial_state,
                batch_size,
            )?;

            for payoff_val in &batch_payoffs {
                moments.add(*payoff_val);
            }

            if let Some(ref mut s) = samples {
                s.extend_from_slice(&batch_payoffs);
            }

            completed += batch_size;

            if let Some(ref callback) = self.progress_callback {
                let elapsed = start_time.elapsed().as_secs_f64();
                let progress = Progress::new(completed, self.config.n_samples, elapsed)
                    .with_running_mean(moments.mean())
                    .with_running_std_error(moments.std_error().unwrap_or(0.0));
                callback(&progress);
            }

            if let Some(max_runtime) = self.config.max_runtime_secs {
                if start_time.elapsed().as_secs_f64() > max_runtime {
                    break;
                }
            }
        }

        let elapsed_secs = start_time.elapsed().as_secs_f64();

        let mean = moments.mean();
        let variance = moments.variance().unwrap_or(0.0);
        let std_error = moments.std_error().unwrap_or(0.0);

        let _confidence_interval = ConfidenceInterval::new(
            mean,
            std_error,
            moments.count(),
            self.config.confidence_level,
        );

        let mut result = SimulationResult::new(
            mean,
            std_error,
            variance,
            moments.count(),
            self.config.n_steps,
            elapsed_secs,
            seed,
            self.config.rng_algorithm,
            self.config.antithetic,
            self.config.confidence_level,
        );

        if let Some(skew) = moments.skewness() {
            result = result.with_skewness(skew);
        }
        if let Some(kurt) = moments.kurtosis() {
            result = result.with_kurtosis(kurt);
        }

        Ok(result)
    }

    /// Process a batch of terminal-value simulations
    fn process_batch_terminal<S, P>(
        &self,
        rng: &mut RngStream,
        model: &S,
        payoff: &P,
        initial_state: f64,
        batch_size: usize,
    ) -> ComputeResult<BatchOutput>
    where
        S: SdeModel<State = f64>,
        P: PayoffFn<f64>,
    {
        let mut payoff_sum = 0.0;
        let mut payoff_sum_sq = 0.0;

        for _ in 0..batch_size {
            let terminal = self.simulator.simulate_terminal(
                rng,
                model,
                initial_state,
                self.config.n_steps,
                self.config.dt(),
            )?;
            let payoff_val = payoff.payoff(&terminal);
            payoff_sum += payoff_val;
            payoff_sum_sq += payoff_val * payoff_val;
        }

        Ok(BatchOutput {
            payoff_sum,
            payoff_sum_sq,
            n_samples: batch_size,
            control_sum: None,
            weight_sum: None,
            weighted_payoff_sum: None,
        })
    }

    /// Generate individual payoffs for a batch (terminal)
    fn generate_batch_payoffs_terminal<S, P>(
        &self,
        rng: &mut RngStream,
        model: &S,
        payoff: &P,
        initial_state: f64,
        batch_size: usize,
    ) -> ComputeResult<Vec<f64>>
    where
        S: SdeModel<State = f64>,
        P: PayoffFn<f64>,
    {
        let mut payoffs = Vec::with_capacity(batch_size);

        for _ in 0..batch_size {
            let terminal = self.simulator.simulate_terminal(
                rng,
                model,
                initial_state,
                self.config.n_steps,
                self.config.dt(),
            )?;
            payoffs.push(payoff.payoff(&terminal));
        }

        Ok(payoffs)
    }

    /// Generate individual payoffs for a batch (path-dependent)
    fn generate_batch_payoffs_path<S, P>(
        &self,
        rng: &mut RngStream,
        model: &S,
        payoff: &P,
        initial_state: f64,
        batch_size: usize,
    ) -> ComputeResult<Vec<f64>>
    where
        S: SdeModel<State = f64>,
        P: PathPayoffFn<f64>,
    {
        let mut payoffs = Vec::with_capacity(batch_size);

        for _ in 0..batch_size {
            let path = self.simulator.simulate_path(
                rng,
                model,
                initial_state,
                self.config.n_steps,
                self.config.dt(),
            )?;
            payoffs.push(payoff.path_payoff(&path, self.config.dt()));
        }

        Ok(payoffs)
    }

    /// Run simulation with variance reduction
    pub fn simulate_with_variance_reduction<S, P, V>(
        &self,
        model: &S,
        payoff: &P,
        initial_state: f64,
        variance_reducer: &V,
    ) -> ComputeResult<SimulationResult>
    where
        S: SdeModel<State = f64> + Send + Sync,
        P: PayoffFn<f64> + Send + Sync,
        V: VarianceReducer,
    {
        // Delegate to variance reduction module
        variance_reducer.reduce(self, model, payoff, initial_state)
    }
}

/// Trait for variance reduction techniques
pub trait VarianceReducer {
    /// Apply variance reduction to a simulation
    fn reduce<S, P>(
        &self,
        engine: &MonteCarloEngine,
        model: &S,
        payoff: &P,
        initial_state: f64,
    ) -> ComputeResult<SimulationResult>
    where
        S: SdeModel<State = f64> + Send + Sync,
        P: PayoffFn<f64> + Send + Sync;
}

impl Default for MonteCarloEngine {
    fn default() -> Self {
        Self::new(SimulationConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compute::traits::SdeModel;
    use crate::rng::{Pcg64, Rng};

    struct GbmModel {
        drift: f64,
        volatility: f64,
    }

    impl SdeModel for GbmModel {
        type State = f64;

        fn drift(&self, _t: f64, x: &f64) -> f64 {
            self.drift * x
        }

        fn diffusion(&self, _t: f64, x: &f64) -> f64 {
            self.volatility * x
        }

        fn dimension(&self) -> usize {
            1
        }
    }

    #[allow(dead_code)]
    struct EuropeanCall {
        strike: f64,
    }

    impl PayoffFn<f64> for EuropeanCall {
        fn payoff(&self, state: &f64) -> f64 {
            (state - self.strike).max(0.0)
        }
    }

    #[test]
    fn test_euler_simulator() {
        let model = GbmModel {
            drift: 0.05,
            volatility: 0.2,
        };
        let simulator = EulerSimulator;
        let mut rng = Pcg64::seed_from_u64(42);

        let terminal = simulator
            .simulate_terminal(&mut rng, &model, 100.0, 10, 0.1)
            .unwrap();
        assert!(terminal.is_finite());
        assert!(terminal > 0.0);
    }

    #[test]
    fn test_milstein_simulator() {
        let model = GbmModel {
            drift: 0.05,
            volatility: 0.2,
        };
        let simulator = MilsteinSimulator;
        let mut rng = Pcg64::seed_from_u64(42);

        let terminal = simulator
            .simulate_terminal(&mut rng, &model, 100.0, 10, 0.1)
            .unwrap();
        assert!(terminal.is_finite());
        assert!(terminal > 0.0);
    }

    #[test]
    fn test_path_simulation() {
        let model = GbmModel {
            drift: 0.05,
            volatility: 0.2,
        };
        let simulator = EulerSimulator;
        let mut rng = Pcg64::seed_from_u64(42);

        let path = simulator
            .simulate_path(&mut rng, &model, 100.0, 10, 0.1)
            .unwrap();
        assert_eq!(path.len(), 11); // n_steps + 1
        for &val in &path {
            assert!(val.is_finite());
            assert!(val > 0.0);
        }
    }

    #[test]
    fn test_engine_creation() {
        let config = SimulationConfig::new()
            .with_samples(1000)
            .with_steps(10)
            .with_seed(42);
        let engine = MonteCarloEngine::new(config);
        assert_eq!(engine.config().n_samples, 1000);
    }
}

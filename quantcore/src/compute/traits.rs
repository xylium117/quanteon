//! Core traits for the computation module.
//!
//! This module defines the fundamental traits for Monte Carlo simulation,
//! quasi-Monte Carlo, payoff functions, and random sequence generation.

use crate::compute::errors::ComputeResult;

/// Trait for payoff functions in Monte Carlo simulations.
///
/// A payoff function maps a set of underlying asset prices (or other state variables)
/// to a payoff value. This is the core abstraction for pricing derivatives and
/// computing risk measures via simulation.
///
/// # Type Parameters
/// * `S` - The state type (e.g., `f64` for single asset, `Vec<f64>` for basket)
///
/// # Example
/// ```rust
/// use quantcore::compute::traits::PayoffFn;
///
/// struct EuropeanCall {
///     strike: f64,
/// }
///
/// impl PayoffFn<f64> for EuropeanCall {
///     fn payoff(&self, spot: &f64) -> f64 {
///         (spot - self.strike).max(0.0)
///     }
/// }
/// ```
pub trait PayoffFn<S>: Send + Sync + 'static {
    /// Compute the payoff for a given state.
    fn payoff(&self, state: &S) -> f64;

    /// Optional: compute the payoff and its gradient (for Greeks).
    ///
    /// Default implementation returns `None`. Override if analytical gradients are available.
    fn payoff_with_gradient(&self, _state: &S) -> Option<(f64, Vec<f64>)> {
        None
    }

    /// Get the number of underlying assets/state variables.
    fn dimension(&self) -> usize {
        1
    }
}

/// Trait for path-dependent payoff functions.
///
/// Unlike [`PayoffFn`] which only sees the terminal state, a path payoff function
/// receives the entire simulated path. This is needed for Asian options, barrier
/// options, lookback options, and other path-dependent derivatives.
///
/// # Type Parameters
/// * `S` - The state type at each time step (e.g., `f64`, `Vec<f64>`)
pub trait PathPayoffFn<S>: Send + Sync + 'static {
    /// Compute the payoff for a complete path.
    ///
    /// # Arguments
    /// * `path` - Slice of states at each time step (length = n_steps + 1 including initial)
    /// * `dt` - Time step size (T / n_steps)
    fn path_payoff(&self, path: &[S], dt: f64) -> f64;

    /// Optional: compute the payoff and its gradient with respect to initial state.
    fn path_payoff_with_gradient(&self, _path: &[S], _dt: f64) -> Option<(f64, Vec<f64>)> {
        None
    }

    /// Get the number of underlying assets/state variables per time step.
    fn dimension(&self) -> usize {
        1
    }

    /// Whether this payoff depends on the full path or only terminal value.
    /// If false, the engine may optimize by not storing intermediate steps.
    fn is_path_dependent(&self) -> bool {
        true
    }
}

/// Trait for random number sequences used in simulation.
///
/// This abstracts over different sequence types: pseudo-random (MC), quasi-random (QMC),
/// and specialized sequences (e.g., Brownian bridge, antithetic).
pub trait RandomSequence: Send + Sync + 'static {
    /// The output type of this sequence (e.g., `f64`, `Vec<f64>`).
    type Output;

    /// Generate the next element in the sequence.
    fn next(&mut self) -> Self::Output;

    /// Generate `n` elements at once (may be more efficient than repeated `next()`).
    fn next_n(&mut self, n: usize) -> Vec<Self::Output> {
        (0..n).map(|_| self.next()).collect()
    }

    /// Reset the sequence to its initial state.
    fn reset(&mut self);

    /// Get the dimension of each output element.
    fn dimension(&self) -> usize;

    /// Check if the sequence is deterministic (reproducible).
    fn is_deterministic(&self) -> bool;
}

/// Trait for quasi-Monte Carlo (low-discrepancy) sequences.
///
/// QMC sequences provide better convergence rates than pseudo-random sequences
/// for smooth integrands. Common implementations include Sobol, Halton, and
/// Niederreiter sequences.
pub trait QmcSequence: RandomSequence<Output = Vec<f64>> {
    /// The maximum number of dimensions this sequence supports.
    fn max_dimension(&self) -> usize;

    /// Skip ahead by `n` points (for parallelization).
    fn skip(&mut self, n: usize);

    /// Scramble the sequence (randomized QMC for error estimation).
    fn scramble(&mut self, seed: u64);

    /// Get the sequence name (e.g., "Sobol", "Halton").
    fn sequence_name(&self) -> &'static str;
}

/// Trait for simulation methods.
///
/// This abstracts over different simulation approaches: standard Monte Carlo,
/// quasi-Monte Carlo, multilevel Monte Carlo, etc.
pub trait SimulationMethod: Send + Sync + 'static {
    /// The state type this method simulates.
    type State: Send + Sync + 'static;

    /// The sequence type used by this method.
    type Sequence: RandomSequence<Output = Self::State>;

    /// Create a new sequence generator for this method.
    fn create_sequence(&self, dimension: usize, seed: u64) -> ComputeResult<Self::Sequence>;

    /// Run a single simulation path.
    ///
    /// # Arguments
    /// * `sequence` - The random sequence to use
    /// * `initial_state` - The starting state
    /// * `n_steps` - Number of time steps
    /// * `dt` - Time step size
    /// * `drift` - Drift function (t, state) -> drift
    /// * `diffusion` - Diffusion function (t, state) -> diffusion
    fn simulate_path(
        &self,
        sequence: &mut Self::Sequence,
        initial_state: &Self::State,
        n_steps: usize,
        dt: f64,
        drift: &dyn Fn(f64, &Self::State) -> Self::State,
        diffusion: &dyn Fn(f64, &Self::State) -> Self::State,
    ) -> ComputeResult<Vec<Self::State>>;

    /// Get the method name.
    fn method_name(&self) -> &'static str;

    /// Whether this method supports path-dependent payoffs.
    fn supports_path_dependent(&self) -> bool {
        true
    }

    /// Whether this method provides variance reduction.
    fn has_variance_reduction(&self) -> bool {
        false
    }
}

/// Trait for SDE (stochastic differential equation) models.
///
/// Defines the drift and diffusion coefficients for a stochastic process.
pub trait SdeModel: Send + Sync + 'static {
    /// The state type (e.g., `f64` for 1D, `Vec<f64>` for multi-D).
    type State: Send + Sync + 'static + Clone;

    /// Drift coefficient μ(t, X).
    fn drift(&self, t: f64, x: &Self::State) -> Self::State;

    /// Diffusion coefficient σ(t, X).
    /// For multi-dimensional, this returns the lower-triangular Cholesky factor
    /// of the covariance matrix, or the full diffusion matrix.
    fn diffusion(&self, t: f64, x: &Self::State) -> Self::State;

    /// Dimension of the state space.
    fn dimension(&self) -> usize;

    /// Whether the diffusion is diagonal (simpler simulation).
    fn is_diagonal_diffusion(&self) -> bool {
        false
    }
}

/// Trait for variance reduction techniques.
pub trait VarianceReduction: Send + Sync + 'static {
    /// Apply variance reduction to a set of samples.
    fn apply(&self, samples: &mut [f64], weights: &mut [f64]);

    /// Get the name of this technique.
    fn name(&self) -> &'static str;
}

/// Trait for control variates.
pub trait ControlVariate: Send + Sync + 'static {
    /// The type of the control variable.
    type Control: Send + Sync + 'static;

    /// Compute the control variable value for a given state.
    fn control_value(&self, state: &Self::Control) -> f64;

    /// Known expected value of the control variable.
    fn expected_value(&self) -> f64;
}

/// Trait for importance sampling.
pub trait ImportanceSampling: Send + Sync + 'static {
    /// The proposal distribution parameters.
    type ProposalParams: Send + Sync + 'static;

    /// Get the proposal parameters for a given target.
    fn proposal_params(&self, target_params: &Self::ProposalParams) -> Self::ProposalParams;

    /// Compute the likelihood ratio (Radon-Nikodym derivative).
    fn likelihood_ratio(&self, x: &[f64], proposal: &Self::ProposalParams) -> f64;
}

/// Trait for stratification.
pub trait Stratification: Send + Sync + 'static {
    /// Get the strata boundaries for a given dimension.
    fn strata(&self, dimension: usize) -> Vec<f64>;

    /// Map a uniform sample to a stratified sample.
    fn stratify(&self, u: f64, stratum: usize) -> f64;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Pcg64;

    // Test PayoffFn
    struct TestPayoff;
    impl PayoffFn<f64> for TestPayoff {
        fn payoff(&self, state: &f64) -> f64 {
            *state
        }
    }

    #[test]
    fn test_payoff_trait() {
        let payoff = TestPayoff;
        assert_eq!(payoff.payoff(&5.0), 5.0);
        assert_eq!(payoff.dimension(), 1);
    }

    // Test PathPayoffFn
    struct TestPathPayoff;
    impl PathPayoffFn<f64> for TestPathPayoff {
        fn path_payoff(&self, path: &[f64], _dt: f64) -> f64 {
            path.last().copied().unwrap_or(0.0)
        }
    }

    #[test]
    fn test_path_payoff_trait() {
        let payoff = TestPathPayoff;
        let path = vec![1.0, 2.0, 3.0];
        assert_eq!(payoff.path_payoff(&path, 0.1), 3.0);
        assert!(payoff.is_path_dependent());
    }

    // Test RandomSequence
    struct TestSequence {
        values: Vec<f64>,
        index: usize,
    }

    impl TestSequence {
        fn new(values: Vec<f64>) -> Self {
            Self { values, index: 0 }
        }
    }

    impl RandomSequence for TestSequence {
        type Output = f64;

        fn next(&mut self) -> f64 {
            let val = self.values[self.index % self.values.len()];
            self.index += 1;
            val
        }

        fn reset(&mut self) {
            self.index = 0;
        }

        fn dimension(&self) -> usize {
            1
        }

        fn is_deterministic(&self) -> bool {
            true
        }
    }

    #[test]
    fn test_random_sequence() {
        let mut seq = TestSequence::new(vec![0.1, 0.2, 0.3]);
        assert_eq!(seq.next(), 0.1);
        assert_eq!(seq.next(), 0.2);
        seq.reset();
        assert_eq!(seq.next(), 0.1);
    }
}

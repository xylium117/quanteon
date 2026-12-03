//! Calibration problem, data representation, objectives, options, and model capability traits.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::error::{CalibrationError, Result};
use crate::parameters::ParameterSpace;

/// Calibration estimation method.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationMethod {
    #[default]
    Mle,
    BayesianMcmc,
    VariationalInference,
    MethodOfMoments,
    GeneralizedMethodOfMoments,
    LeastSquares,
    WeightedLeastSquares,
    NonlinearLeastSquares,
    ImpliedVolatility,
}

/// Calibration objective selector.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationObjective {
    #[default]
    NegativeLogLikelihood,
    LogLikelihood,
    LeastSquares,
    WeightedLeastSquares,
    GeneralizedMethodOfMoments,
    PenalizedLikelihood,
    Custom,
}

/// Option market observation for volatility/pricing calibration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OptionObservation {
    pub spot: f64,
    pub strike: f64,
    pub maturity: f64,
    pub rate: f64,
    pub dividend_yield: f64,
    pub is_call: bool,
    pub market_price: Option<f64>,
    pub implied_vol: Option<f64>,
    pub weight: f64,
}

/// Yield curve observation for term-structure calibration.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct YieldObservation {
    pub maturity: f64,
    pub rate: f64,
    pub weight: f64,
}

/// Canonical observed data passed into `CalibrationProblem`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum CalibrationData {
    /// Univariate return or level series.
    Univariate {
        values: Vec<f64>,
        timestamps_ms: Option<Vec<i64>>,
        frequency: Option<String>,
        unit: Option<String>,
    },
    /// Multivariate observations (`rows x cols` row-major).
    Multivariate {
        columns: Vec<String>,
        rows: Vec<Vec<f64>>,
        timestamps_ms: Option<Vec<i64>>,
    },
    /// Option prices and/or implied volatilities.
    Options {
        observations: Vec<OptionObservation>,
        underlying: Option<String>,
    },
    /// Yield curve zero/forward rate observations.
    YieldCurve {
        observations: Vec<YieldObservation>,
        currency: Option<String>,
    },
    /// Realized volatility with optional multi-horizon features.
    RealizedVolatility {
        rv: Vec<f64>,
        timestamps_ms: Option<Vec<i64>>,
    },
}

impl CalibrationData {
    pub fn univariate(values: Vec<f64>) -> Self {
        Self::Univariate {
            values,
            timestamps_ms: None,
            frequency: None,
            unit: None,
        }
    }

    pub fn multivariate(columns: Vec<String>, rows: Vec<Vec<f64>>) -> Self {
        Self::Multivariate {
            columns,
            rows,
            timestamps_ms: None,
        }
    }

    pub fn options(observations: Vec<OptionObservation>) -> Self {
        Self::Options {
            observations,
            underlying: None,
        }
    }

    pub fn yield_curve(observations: Vec<YieldObservation>) -> Self {
        Self::YieldCurve {
            observations,
            currency: None,
        }
    }

    pub fn as_univariate(&self) -> Result<&[f64]> {
        match self {
            CalibrationData::Univariate { values, .. } => Ok(values),
            CalibrationData::RealizedVolatility { rv, .. } => Ok(rv),
            _ => Err(CalibrationError::InvalidData(
                "Expected univariate or realized-volatility data".to_string(),
            )
            .into()),
        }
    }

    pub fn len(&self) -> usize {
        match self {
            CalibrationData::Univariate { values, .. } => values.len(),
            CalibrationData::Multivariate { rows, .. } => rows.len(),
            CalibrationData::Options { observations, .. } => observations.len(),
            CalibrationData::YieldCurve { observations, .. } => observations.len(),
            CalibrationData::RealizedVolatility { rv, .. } => rv.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn validate(&self) -> Result<()> {
        if self.is_empty() {
            return Err(CalibrationError::InvalidData("Data cannot be empty".to_string()).into());
        }
        match self {
            CalibrationData::Univariate { values, .. } => {
                if values.iter().any(|v| !v.is_finite()) {
                    return Err(CalibrationError::InvalidData(
                        "Univariate data contains non-finite values".to_string(),
                    )
                    .into());
                }
            }
            CalibrationData::Multivariate { columns, rows, .. } => {
                if columns.is_empty() {
                    return Err(CalibrationError::InvalidData(
                        "Multivariate columns cannot be empty".to_string(),
                    )
                    .into());
                }
                for (i, r) in rows.iter().enumerate() {
                    if r.len() != columns.len() {
                        return Err(CalibrationError::InvalidData(format!(
                            "Row {i} has length {}, expected {}",
                            r.len(),
                            columns.len()
                        ))
                        .into());
                    }
                    if r.iter().any(|v| !v.is_finite()) {
                        return Err(CalibrationError::InvalidData(format!(
                            "Row {i} contains non-finite values"
                        ))
                        .into());
                    }
                }
            }
            CalibrationData::Options { observations, .. } => {
                for (i, o) in observations.iter().enumerate() {
                    if !o.spot.is_finite()
                        || o.spot <= 0.0
                        || !o.strike.is_finite()
                        || o.strike <= 0.0
                        || !o.maturity.is_finite()
                        || o.maturity <= 0.0
                    {
                        return Err(CalibrationError::InvalidData(format!(
                            "Invalid option observation at index {i}"
                        ))
                        .into());
                    }
                }
            }
            CalibrationData::YieldCurve { observations, .. } => {
                for (i, y) in observations.iter().enumerate() {
                    if !y.maturity.is_finite() || y.maturity <= 0.0 || !y.rate.is_finite() {
                        return Err(CalibrationError::InvalidData(format!(
                            "Invalid yield observation at index {i}"
                        ))
                        .into());
                    }
                }
            }
            CalibrationData::RealizedVolatility { rv, .. } => {
                if rv.iter().any(|&v| !v.is_finite() || v <= 0.0) {
                    return Err(CalibrationError::InvalidData(
                        "Realized volatility must be finite and > 0".to_string(),
                    )
                    .into());
                }
            }
        }
        Ok(())
    }
}

/// Numerical and execution options for calibration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CalibrationOptions {
    pub max_iterations: usize,
    pub tolerance: f64,
    pub gradient_tolerance: f64,
    pub seed: u64,
    pub parallel: bool,
    pub l2_penalty: f64,
}

impl Default for CalibrationOptions {
    fn default() -> Self {
        Self {
            max_iterations: 500,
            tolerance: 1e-8,
            gradient_tolerance: 1e-6,
            seed: 42,
            parallel: true,
            l2_penalty: 0.0,
        }
    }
}

/// Base model contract implemented by every calibratable model in Qalibrate.
pub trait CalibrationModel: Send + Sync {
    /// Canonical model identifier (e.g., `"garch(1,1)"`, `"heston"`, `"sabr"`).
    fn name(&self) -> &'static str;

    /// Human-readable description and parameterization summary.
    fn description(&self) -> &'static str;

    /// Parameter definitions, bounds, transforms, constraints, and default priors.
    fn parameter_space(&self) -> ParameterSpace;

    /// Validate model-specific invariants for a parameter vector.
    fn validate_parameters(&self, params: &[f64]) -> Result<()> {
        self.parameter_space().validate_values(params)?;
        Ok(())
    }

    /// Evaluate the default scalar objective (typically negative log-likelihood or weighted SSE).
    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        objective_kind: CalibrationObjective,
    ) -> Result<f64>;

    /// Optional analytical gradient of [`CalibrationModel::objective`] w.r.t. constrained `params`.
    fn gradient(
        &self,
        _params: &[f64],
        _data: &CalibrationData,
        _objective_kind: CalibrationObjective,
    ) -> Option<Result<Vec<f64>>> {
        None
    }

    /// Optional model metadata.
    fn metadata(&self) -> HashMap<String, String> {
        HashMap::new()
    }
}

/// Capability trait for models supporting exact or approximate log-likelihood evaluation.
pub trait LikelihoodModel: CalibrationModel {
    fn log_likelihood(&self, params: &[f64], data: &CalibrationData) -> Result<f64>;

    /// Per-observation log-likelihoods `log p(y_i | theta)` used for WAIC, PSIS-LOO, and sandwich SEs.
    fn pointwise_log_likelihood(
        &self,
        _params: &[f64],
        _data: &CalibrationData,
    ) -> Result<Vec<f64>> {
        Err(crate::error::ModelError::UnsupportedCapability {
            model: self.name().to_string(),
            capability: "pointwise_log_likelihood".to_string(),
        }
        .into())
    }
}

/// Capability trait for models supporting conditional variance & residual extraction (GARCH family).
pub trait ConditionalVarianceModel: LikelihoodModel {
    /// Compute conditional variance series `h_t` and standardized residuals `z_t = e_t / sqrt(h_t)`.
    fn conditional_variance(
        &self,
        params: &[f64],
        data: &CalibrationData,
    ) -> Result<(Vec<f64>, Vec<f64>)>;

    /// Forecast `horizon` steps ahead from the end of `data`.
    fn forecast_variance(
        &self,
        params: &[f64],
        data: &CalibrationData,
        horizon: usize,
    ) -> Result<Vec<f64>>;
}

/// Capability trait for models supporting forward simulation.
pub trait SimulationModel: CalibrationModel {
    fn simulate(&self, params: &[f64], n_steps: usize, seed: u64) -> Result<Vec<f64>>;
}

/// Capability trait for models with closed-form characteristic functions (Heston, Bates, Merton, Kou).
pub trait CharacteristicFunctionModel: CalibrationModel {
    /// Evaluate `E[exp(i * u * X_T)]` at real/complex frequency `u = (re, im)` and maturity `t`.
    fn characteristic_fn(&self, params: &[f64], u_re: f64, u_im: f64, t: f64)
        -> Result<(f64, f64)>;
}

/// Capability trait for models supporting theoretical moments (for MoM / GMM).
pub trait MomentModel: CalibrationModel {
    fn theoretical_moments(&self, params: &[f64]) -> Result<Vec<f64>>;
}

/// Capability trait for option pricing / implied volatility models.
pub trait PricingModel: CalibrationModel {
    fn price_option(&self, params: &[f64], obs: &OptionObservation) -> Result<f64>;
    fn implied_volatility(&self, params: &[f64], obs: &OptionObservation) -> Result<f64>;
}

/// Complete calibration problem combining model, observed data, parameter space, and options.
pub struct CalibrationProblem<M: CalibrationModel + ?Sized> {
    pub model: Arc<M>,
    pub data: CalibrationData,
    pub parameter_space: ParameterSpace,
    pub objective: CalibrationObjective,
    pub method: CalibrationMethod,
    pub options: CalibrationOptions,
}

impl<M: CalibrationModel + ?Sized> CalibrationProblem<M> {
    /// Construct and validate a [`CalibrationProblem`].
    pub fn new(model: Arc<M>, data: CalibrationData) -> Result<Self> {
        data.validate()?;
        let parameter_space = model.parameter_space();
        parameter_space.validate_values(&parameter_space.initial_values())?;
        Ok(Self {
            model,
            data,
            parameter_space,
            objective: CalibrationObjective::NegativeLogLikelihood,
            method: CalibrationMethod::Mle,
            options: CalibrationOptions::default(),
        })
    }

    pub fn with_parameter_space(mut self, space: ParameterSpace) -> Result<Self> {
        space.validate_values(&space.initial_values())?;
        self.parameter_space = space;
        Ok(self)
    }

    pub fn with_objective(mut self, objective: CalibrationObjective) -> Self {
        self.objective = objective;
        self
    }

    pub fn with_method(mut self, method: CalibrationMethod) -> Self {
        self.method = method;
        self
    }

    pub fn with_options(mut self, options: CalibrationOptions) -> Self {
        self.options = options;
        self
    }

    /// Evaluate the objective on constrained `params`, enforcing bounds and optional L2 penalty.
    pub fn evaluate(&self, params: &[f64]) -> Result<f64> {
        self.parameter_space.validate_values(params)?;
        let raw = self.model.objective(params, &self.data, self.objective)?;
        if !raw.is_finite() {
            return Err(crate::error::EstimationError::InvalidObjective(
                "Objective evaluated to non-finite value".to_string(),
            )
            .into());
        }
        if self.options.l2_penalty > 0.0 {
            let penalty: f64 = params.iter().map(|&x| x * x).sum::<f64>() * self.options.l2_penalty;
            Ok(raw + penalty)
        } else {
            Ok(raw)
        }
    }
}

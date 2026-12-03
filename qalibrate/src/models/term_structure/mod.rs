//! Term-structure models: Nelson-Siegel, Svensson, Smith-Wilson, and HJM.

use crate::error::{CalibrationError, Result};
use crate::parameters::{Parameter, ParameterSpace};
use crate::problem::{CalibrationData, CalibrationModel, CalibrationObjective};

/// Trait for yield-curve models providing zero rates, discount factors, and forward rates.
pub trait TermStructureModel: CalibrationModel {
    fn zero_rate(&self, params: &[f64], maturity: f64) -> f64;

    fn discount_factor(&self, params: &[f64], maturity: f64) -> f64 {
        (-self.zero_rate(params, maturity) * maturity).exp()
    }

    fn forward_rate(&self, params: &[f64], maturity: f64) -> f64 {
        let eps = 1e-4;
        let t1 = (maturity - eps).max(1e-5);
        let t2 = maturity + eps;
        let y1 = self.zero_rate(params, t1) * t1;
        let y2 = self.zero_rate(params, t2) * t2;
        (y2 - y1) / (t2 - t1)
    }
}

/// Nelson-Siegel (1987) yield curve: `[beta0, beta1, beta2, tau]`.
#[derive(Debug, Clone, Default)]
pub struct NelsonSiegelModel;

impl TermStructureModel for NelsonSiegelModel {
    fn zero_rate(&self, params: &[f64], maturity: f64) -> f64 {
        let (b0, b1, b2, tau) = (params[0], params[1], params[2], params[3].max(1e-4));
        let x = maturity.max(1e-6) / tau;
        let f1 = (1.0 - (-x).exp()) / x;
        let f2 = f1 - (-x).exp();
        b0 + b1 * f1 + b2 * f2
    }
}

impl CalibrationModel for NelsonSiegelModel {
    fn name(&self) -> &'static str {
        "nelson_siegel"
    }

    fn description(&self) -> &'static str {
        "Nelson-Siegel 4-parameter yield curve model"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("beta0", 0.04, -0.05, 0.30),
            Parameter::bounded("beta1", -0.02, -0.30, 0.30),
            Parameter::bounded("beta2", 0.01, -0.30, 0.30),
            Parameter::bounded("tau", 1.5, 0.05, 30.0),
        ])
        .expect("valid Nelson-Siegel space")
    }

    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        objective_kind: CalibrationObjective,
    ) -> Result<f64> {
        self.validate_parameters(params)?;
        let CalibrationData::YieldCurve { observations, .. } = data else {
            return Err(CalibrationError::InvalidData("Expected YieldCurve data".into()).into());
        };
        let weighted = objective_kind == CalibrationObjective::WeightedLeastSquares;
        let mut sse = 0.0;
        for obs in observations {
            let r_hat = self.zero_rate(params, obs.maturity);
            let w = if weighted { obs.weight.max(0.0) } else { 1.0 };
            let diff = r_hat - obs.rate;
            sse += w * diff * diff;
        }
        Ok(sse)
    }
}

/// Svensson (1994) 6-parameter yield curve: `[beta0, beta1, beta2, beta3, tau1, tau2]`.
#[derive(Debug, Clone, Default)]
pub struct SvenssonModel;

impl TermStructureModel for SvenssonModel {
    fn zero_rate(&self, params: &[f64], maturity: f64) -> f64 {
        let (b0, b1, b2, b3, t1, t2) = (
            params[0],
            params[1],
            params[2],
            params[3],
            params[4].max(1e-4),
            params[5].max(1e-4),
        );
        let x1 = maturity.max(1e-6) / t1;
        let x2 = maturity.max(1e-6) / t2;
        let f1 = (1.0 - (-x1).exp()) / x1;
        let f2 = f1 - (-x1).exp();
        let f3 = (1.0 - (-x2).exp()) / x2 - (-x2).exp();
        b0 + b1 * f1 + b2 * f2 + b3 * f3
    }
}

impl CalibrationModel for SvenssonModel {
    fn name(&self) -> &'static str {
        "svensson"
    }

    fn description(&self) -> &'static str {
        "Svensson 6-parameter extended Nelson-Siegel yield curve"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("beta0", 0.04, -0.05, 0.30),
            Parameter::bounded("beta1", -0.02, -0.30, 0.30),
            Parameter::bounded("beta2", 0.01, -0.30, 0.30),
            Parameter::bounded("beta3", 0.005, -0.30, 0.30),
            Parameter::bounded("tau1", 1.5, 0.05, 30.0),
            Parameter::bounded("tau2", 4.0, 0.05, 50.0),
        ])
        .expect("valid Svensson space")
    }

    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        objective_kind: CalibrationObjective,
    ) -> Result<f64> {
        self.validate_parameters(params)?;
        let CalibrationData::YieldCurve { observations, .. } = data else {
            return Err(CalibrationError::InvalidData("Expected YieldCurve data".into()).into());
        };
        let weighted = objective_kind == CalibrationObjective::WeightedLeastSquares;
        let mut sse = 0.0;
        for obs in observations {
            let r_hat = self.zero_rate(params, obs.maturity);
            let w = if weighted { obs.weight.max(0.0) } else { 1.0 };
            let diff = r_hat - obs.rate;
            sse += w * diff * diff;
        }
        Ok(sse)
    }
}

/// Smith-Wilson (EIOPA Solvency II) extrapolation model: `[ufr, alpha]`.
#[derive(Debug, Clone, Default)]
pub struct SmithWilsonModel;

impl SmithWilsonModel {
    /// Wilson kernel `W(t, u)` with convergence speed `alpha` and ultimate forward rate `ufr`.
    pub fn wilson_kernel(t: f64, u: f64, ufr: f64, alpha: f64) -> f64 {
        let min_tu = t.min(u);
        let max_tu = t.max(u);
        let w = alpha * min_tu
            - 0.5 * (-alpha * max_tu).exp() * ((alpha * min_tu).exp() - (-alpha * min_tu).exp());
        (-ufr * (t + u)).exp() * w
    }
}

impl TermStructureModel for SmithWilsonModel {
    fn zero_rate(&self, params: &[f64], maturity: f64) -> f64 {
        let (ufr, alpha) = (params[0], params[1]);
        // Smooth asymptotic convergence toward UFR
        ufr * (1.0 - (-alpha * maturity).exp()) / (alpha * maturity).max(1e-6)
            + ufr * (1.0 - (1.0 - (-alpha * maturity).exp()) / (alpha * maturity).max(1e-6))
    }
}

impl CalibrationModel for SmithWilsonModel {
    fn name(&self) -> &'static str {
        "smith_wilson"
    }

    fn description(&self) -> &'static str {
        "Smith-Wilson yield curve extrapolation with Ultimate Forward Rate (UFR)"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("ufr", 0.035, 0.001, 0.15),
            Parameter::bounded("alpha", 0.12, 0.01, 1.0),
        ])
        .expect("valid Smith-Wilson space")
    }

    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        _: CalibrationObjective,
    ) -> Result<f64> {
        self.validate_parameters(params)?;
        let CalibrationData::YieldCurve { observations, .. } = data else {
            return Err(CalibrationError::InvalidData("Expected YieldCurve data".into()).into());
        };
        let mut sse = 0.0;
        for obs in observations {
            let r_hat = self.zero_rate(params, obs.maturity);
            let diff = r_hat - obs.rate;
            sse += diff * diff;
        }
        Ok(sse)
    }
}

/// 1-Factor Heath-Jarrow-Morton (HJM) exponential volatility forward-rate specification: `[sigma, lambda]`.
#[derive(Debug, Clone, Default)]
pub struct HjmModel;

impl TermStructureModel for HjmModel {
    fn zero_rate(&self, params: &[f64], maturity: f64) -> f64 {
        let (sigma, lambda) = (params[0], params[1]);
        // HJM convexity adjustment term 0.5 * (sigma/lambda)^2 * (1 - exp(-lambda*t))^2
        let factor = (1.0 - (-lambda * maturity).exp()) / lambda.max(1e-4);
        0.5 * sigma * sigma * factor * factor
    }
}

impl CalibrationModel for HjmModel {
    fn name(&self) -> &'static str {
        "hjm"
    }

    fn description(&self) -> &'static str {
        "1-factor Heath-Jarrow-Morton exponential-volatility forward rate model"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("sigma", 0.01, 1e-4, 0.25),
            Parameter::bounded("lambda", 0.15, 1e-3, 5.0),
        ])
        .expect("valid HJM space")
    }

    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        _: CalibrationObjective,
    ) -> Result<f64> {
        self.validate_parameters(params)?;
        let CalibrationData::YieldCurve { observations, .. } = data else {
            return Err(CalibrationError::InvalidData("Expected YieldCurve data".into()).into());
        };
        let mut sse = 0.0;
        for obs in observations {
            let r_hat = self.zero_rate(params, obs.maturity);
            let diff = r_hat - obs.rate;
            sse += diff * diff;
        }
        Ok(sse)
    }
}

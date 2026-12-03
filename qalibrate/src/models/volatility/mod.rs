//! Conditional volatility models: GARCH(1,1), EGARCH, GJR-GARCH, FIGARCH, HAR-RV.

use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::Pcg64;
use quantcore::rng::Rng;

use crate::error::{CalibrationError, Result};
use crate::parameters::{Parameter, ParameterConstraint, ParameterSpace};
use crate::problem::{
    CalibrationData, CalibrationModel, CalibrationObjective, ConditionalVarianceModel,
    LikelihoodModel, SimulationModel,
};

fn gaussian_arch_nll(returns: &[f64], variances: &[f64]) -> (f64, Vec<f64>) {
    let mut nll = 0.0;
    let mut pw = Vec::with_capacity(returns.len());
    let half_ln2pi = 0.5 * (2.0 * std::f64::consts::PI).ln();
    for (&r, &h) in returns.iter().zip(variances.iter()) {
        let h_safe = h.max(1e-12);
        let ll_t = -half_ln2pi - 0.5 * h_safe.ln() - 0.5 * (r * r) / h_safe;
        nll -= ll_t;
        pw.push(ll_t);
    }
    (nll, pw)
}

/// GARCH(1,1): `h_t = omega + alpha * r_{t-1}^2 + beta * h_{t-1}`
#[derive(Debug, Clone, Default)]
pub struct Garch11;

impl Garch11 {
    fn variance_series(&self, params: &[f64], returns: &[f64]) -> Vec<f64> {
        let (omega, alpha, beta) = (params[0], params[1], params[2]);
        let n = returns.len();
        let mean_r2 = returns.iter().map(|&r| r * r).sum::<f64>() / n.max(1) as f64;
        let denom = (1.0 - alpha - beta).max(1e-4);
        let mut h = Vec::with_capacity(n);
        let mut h_prev = (omega / denom).max(mean_r2).max(1e-10);
        for t in 0..n {
            if t > 0 {
                h_prev =
                    (omega + alpha * returns[t - 1] * returns[t - 1] + beta * h_prev).max(1e-12);
            }
            h.push(h_prev);
        }
        h
    }
}

impl CalibrationModel for Garch11 {
    fn name(&self) -> &'static str {
        "garch(1,1)"
    }

    fn description(&self) -> &'static str {
        "GARCH(1,1) conditional volatility model"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::positive("omega", 1e-5),
            Parameter::bounded("alpha", 0.08, 1e-6, 0.999),
            Parameter::bounded("beta", 0.85, 1e-6, 0.999),
        ])
        .expect("valid GARCH(1,1) space")
        .with_constraint(ParameterConstraint::SumLessThan {
            names: vec!["alpha".into(), "beta".into()],
            max_sum: 0.9999,
        })
    }

    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        _objective_kind: CalibrationObjective,
    ) -> Result<f64> {
        let ll = self.log_likelihood(params, data)?;
        Ok(-ll)
    }
}

impl LikelihoodModel for Garch11 {
    fn log_likelihood(&self, params: &[f64], data: &CalibrationData) -> Result<f64> {
        self.validate_parameters(params)?;
        let r = data.as_univariate()?;
        let h = self.variance_series(params, r);
        Ok(-gaussian_arch_nll(r, &h).0)
    }

    fn pointwise_log_likelihood(&self, params: &[f64], data: &CalibrationData) -> Result<Vec<f64>> {
        self.validate_parameters(params)?;
        let r = data.as_univariate()?;
        let h = self.variance_series(params, r);
        Ok(gaussian_arch_nll(r, &h).1)
    }
}

impl ConditionalVarianceModel for Garch11 {
    fn conditional_variance(
        &self,
        params: &[f64],
        data: &CalibrationData,
    ) -> Result<(Vec<f64>, Vec<f64>)> {
        self.validate_parameters(params)?;
        let r = data.as_univariate()?;
        let h = self.variance_series(params, r);
        let z = r
            .iter()
            .zip(h.iter())
            .map(|(&ri, &hi)| ri / hi.sqrt())
            .collect();
        Ok((h, z))
    }

    fn forecast_variance(
        &self,
        params: &[f64],
        data: &CalibrationData,
        horizon: usize,
    ) -> Result<Vec<f64>> {
        self.validate_parameters(params)?;
        let r = data.as_univariate()?;
        let h = self.variance_series(params, r);
        let (omega, alpha, beta) = (params[0], params[1], params[2]);
        let mut cur = *h.last().unwrap_or(&omega);
        let last_r2 = r.last().map(|&v| v * v).unwrap_or(cur);
        let mut out = Vec::with_capacity(horizon);
        for step in 0..horizon {
            cur = if step == 0 {
                omega + alpha * last_r2 + beta * cur
            } else {
                omega + (alpha + beta) * cur
            };
            out.push(cur);
        }
        Ok(out)
    }
}

impl SimulationModel for Garch11 {
    fn simulate(&self, params: &[f64], n_steps: usize, seed: u64) -> Result<Vec<f64>> {
        self.validate_parameters(params)?;
        let (omega, alpha, beta) = (params[0], params[1], params[2]);
        let mut rng = Pcg64::seed_from_u64(seed);
        let std_norm = Normal::new(0.0, 1.0).expect("valid N(0,1)");
        let mut h = (omega / (1.0 - alpha - beta).max(1e-4)).max(1e-10);
        let mut out = Vec::with_capacity(n_steps);
        for _ in 0..n_steps {
            let z = std_norm.sample(&mut rng);
            let r = h.sqrt() * z;
            out.push(r);
            h = (omega + alpha * r * r + beta * h).max(1e-12);
        }
        Ok(out)
    }
}

/// EGARCH(1,1): `ln(h_t) = omega + alpha*(|z_{t-1}| - sqrt(2/pi)) + gamma*z_{t-1} + beta*ln(h_{t-1})`
#[derive(Debug, Clone, Default)]
pub struct Egarch11;

impl Egarch11 {
    fn variance_series(&self, params: &[f64], returns: &[f64]) -> Vec<f64> {
        let (omega, alpha, gamma, beta) = (params[0], params[1], params[2], params[3]);
        let n = returns.len();
        let var0 = (returns.iter().map(|&r| r * r).sum::<f64>() / n.max(1) as f64).max(1e-10);
        let mut log_h = var0.ln();
        let mut h = Vec::with_capacity(n);
        let e_abs_z = (2.0 / std::f64::consts::PI).sqrt();
        for t in 0..n {
            if t > 0 {
                let prev_h = log_h.clamp(-30.0, 10.0).exp();
                let z = returns[t - 1] / prev_h.sqrt();
                log_h = omega + alpha * (z.abs() - e_abs_z) + gamma * z + beta * log_h;
            }
            h.push(log_h.clamp(-30.0, 10.0).exp());
        }
        h
    }
}

impl CalibrationModel for Egarch11 {
    fn name(&self) -> &'static str {
        "egarch(1,1)"
    }
    fn description(&self) -> &'static str {
        "Exponential GARCH(1,1) with asymmetric shock response"
    }
    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::free("omega", -0.2),
            Parameter::free("alpha", 0.15),
            Parameter::free("gamma", -0.05),
            Parameter::bounded("beta", 0.92, -0.999, 0.999),
        ])
        .expect("valid EGARCH space")
    }
    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        _: CalibrationObjective,
    ) -> Result<f64> {
        Ok(-self.log_likelihood(params, data)?)
    }
}

impl LikelihoodModel for Egarch11 {
    fn log_likelihood(&self, params: &[f64], data: &CalibrationData) -> Result<f64> {
        self.validate_parameters(params)?;
        let r = data.as_univariate()?;
        Ok(-gaussian_arch_nll(r, &self.variance_series(params, r)).0)
    }
}

/// GJR-GARCH(1,1): `h_t = omega + (alpha + gamma * I_{r<0}) * r_{t-1}^2 + beta * h_{t-1}`
#[derive(Debug, Clone, Default)]
pub struct GjrGarch11;

impl GjrGarch11 {
    fn variance_series(&self, params: &[f64], returns: &[f64]) -> Vec<f64> {
        let (omega, alpha, gamma, beta) = (params[0], params[1], params[2], params[3]);
        let n = returns.len();
        let var0 = (returns.iter().map(|&r| r * r).sum::<f64>() / n.max(1) as f64).max(1e-10);
        let mut h = Vec::with_capacity(n);
        let mut h_prev = var0;
        for t in 0..n {
            if t > 0 {
                let ind = if returns[t - 1] < 0.0 { 1.0 } else { 0.0 };
                h_prev = (omega + (alpha + gamma * ind) * returns[t - 1].powi(2) + beta * h_prev)
                    .max(1e-12);
            }
            h.push(h_prev);
        }
        h
    }
}

impl CalibrationModel for GjrGarch11 {
    fn name(&self) -> &'static str {
        "gjr_garch(1,1)"
    }
    fn description(&self) -> &'static str {
        "Glosten-Jagannathan-Runkle asymmetric GARCH(1,1)"
    }
    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::positive("omega", 1e-5),
            Parameter::bounded("alpha", 0.05, 1e-6, 0.99),
            Parameter::bounded("gamma", 0.08, 0.0, 0.99),
            Parameter::bounded("beta", 0.85, 1e-6, 0.999),
        ])
        .expect("valid GJR-GARCH space")
    }
    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        _: CalibrationObjective,
    ) -> Result<f64> {
        Ok(-self.log_likelihood(params, data)?)
    }
}

impl LikelihoodModel for GjrGarch11 {
    fn log_likelihood(&self, params: &[f64], data: &CalibrationData) -> Result<f64> {
        self.validate_parameters(params)?;
        let r = data.as_univariate()?;
        Ok(-gaussian_arch_nll(r, &self.variance_series(params, r)).0)
    }
}

/// Truncated FIGARCH(1,d,1) for long-memory volatility.
#[derive(Debug, Clone)]
pub struct Figarch {
    pub truncation_lags: usize,
}

impl Default for Figarch {
    fn default() -> Self {
        Self {
            truncation_lags: 50,
        }
    }
}

impl Figarch {
    fn variance_series(&self, params: &[f64], returns: &[f64]) -> Vec<f64> {
        let (omega, d, phi, beta) = (params[0], params[1], params[2], params[3]);
        let m = self.truncation_lags.max(10);
        // Compute ARCH(inf) weights lambda_k recursively
        let mut delta = vec![0.0_f64; m + 1];
        delta[1] = d;
        for k in 2..=m {
            delta[k] = delta[k - 1] * ((k as f64 - 1.0 - d) / k as f64);
        }
        let mut lambda = vec![0.0_f64; m + 1];
        lambda[1] = phi - beta + d;
        for k in 2..=m {
            lambda[k] = beta * lambda[k - 1] + delta[k] - phi * delta[k - 1];
        }

        let n = returns.len();
        let var0 = (returns.iter().map(|&r| r * r).sum::<f64>() / n.max(1) as f64).max(1e-10);
        let mut h = Vec::with_capacity(n);
        for t in 0..n {
            let mut val = omega;
            for k in 1..=m {
                let r2 = if t >= k { returns[t - k].powi(2) } else { var0 };
                val += lambda[k].max(0.0) * r2;
            }
            h.push(val.max(1e-12));
        }
        h
    }
}

impl CalibrationModel for Figarch {
    fn name(&self) -> &'static str {
        "figarch(1,d,1)"
    }
    fn description(&self) -> &'static str {
        "Fractionally Integrated GARCH(1,d,1) with truncated lag expansion"
    }
    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::positive("omega", 1e-5),
            Parameter::bounded("d", 0.35, 0.01, 0.99),
            Parameter::bounded("phi", 0.15, 0.0, 0.95),
            Parameter::bounded("beta", 0.45, 0.0, 0.95),
        ])
        .expect("valid FIGARCH space")
    }
    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        _: CalibrationObjective,
    ) -> Result<f64> {
        Ok(-self.log_likelihood(params, data)?)
    }
}

impl LikelihoodModel for Figarch {
    fn log_likelihood(&self, params: &[f64], data: &CalibrationData) -> Result<f64> {
        self.validate_parameters(params)?;
        let r = data.as_univariate()?;
        Ok(-gaussian_arch_nll(r, &self.variance_series(params, r)).0)
    }
}

/// Heterogeneous Autoregressive Realized Volatility (HAR-RV) model (Corsi 2009).
#[derive(Debug, Clone, Default)]
pub struct HarRv;

impl HarRv {
    fn sse(&self, params: &[f64], rv: &[f64]) -> Result<f64> {
        if rv.len() <= 22 {
            return Err(CalibrationError::InvalidData(
                "HAR-RV requires > 22 realized volatility observations".to_string(),
            )
            .into());
        }
        let (b0, bd, bw, bm) = (params[0], params[1], params[2], params[3]);
        let mut sse = 0.0;
        for t in 22..rv.len() {
            let rv_d = rv[t - 1];
            let rv_w = rv[(t - 5)..t].iter().sum::<f64>() / 5.0;
            let rv_m = rv[(t - 22)..t].iter().sum::<f64>() / 22.0;
            let pred = b0 + bd * rv_d + bw * rv_w + bm * rv_m;
            let err = rv[t] - pred;
            sse += err * err;
        }
        Ok(sse)
    }
}

impl CalibrationModel for HarRv {
    fn name(&self) -> &'static str {
        "har_rv"
    }
    fn description(&self) -> &'static str {
        "Heterogeneous Autoregressive Realized Volatility (daily/weekly/monthly)"
    }
    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::free("beta_0", 0.001),
            Parameter::bounded("beta_d", 0.35, 0.0, 1.5),
            Parameter::bounded("beta_w", 0.35, 0.0, 1.5),
            Parameter::bounded("beta_m", 0.25, 0.0, 1.5),
        ])
        .expect("valid HAR-RV space")
    }
    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        _: CalibrationObjective,
    ) -> Result<f64> {
        self.validate_parameters(params)?;
        let rv = data.as_univariate()?;
        self.sse(params, rv)
    }
}

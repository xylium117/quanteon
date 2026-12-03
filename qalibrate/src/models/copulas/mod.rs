//! Copula models: Gaussian, Student-t, Clayton, Gumbel, Frank, and Pair-Copula Vine.

use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::{Pcg64, Rng};

use crate::error::{CalibrationError, Result};
use crate::models::common::norm_cdf;
use crate::parameters::{Parameter, ParameterSpace};
use crate::problem::{CalibrationData, CalibrationModel, CalibrationObjective, LikelihoodModel};

/// Inverse standard normal CDF (Acklam rational approximation) for pseudo-observations `u in (0,1)`.
pub fn norm_ppf(p: f64) -> f64 {
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    const A: [f64; 6] = [
        -3.969683028665376e+01,
        2.209460984245205e+02,
        -2.759285104469687e+02,
        1.383_577_518_672_69e2,
        -3.066479806614716e+01,
        2.506628277459239e+00,
    ];
    const B: [f64; 5] = [
        -5.447609879822406e+01,
        1.615858368580409e+02,
        -1.556989798598866e+02,
        6.680131188771972e+01,
        -1.328068155288572e+01,
    ];
    const C: [f64; 6] = [
        -7.784894002430293e-03,
        -3.223964580411365e-01,
        -2.400758277161838e+00,
        -2.549732539343734e+00,
        4.374664141464968e+00,
        2.938163982698783e+00,
    ];
    const D: [f64; 4] = [
        7.784695709041462e-03,
        3.224671290700398e-01,
        2.445134137142996e+00,
        3.754408661907416e+00,
    ];
    let plow = 0.02425;
    let phigh = 1.0 - plow;
    if p < plow {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if p <= phigh {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    }
}

fn extract_bivariate_u(data: &CalibrationData) -> Result<Vec<(f64, f64)>> {
    let CalibrationData::Multivariate { rows, .. } = data else {
        return Err(
            CalibrationError::InvalidData("Copulas require Multivariate data".into()).into(),
        );
    };
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        if r.len() < 2 {
            return Err(
                CalibrationError::InvalidData("Copula requires >= 2 columns".into()).into(),
            );
        }
        out.push((r[0].clamp(1e-6, 1.0 - 1e-6), r[1].clamp(1e-6, 1.0 - 1e-6)));
    }
    Ok(out)
}

/// Trait for bivariate copula families (CDF, log-density, tail dependence, sampling).
pub trait BivariateCopula: CalibrationModel + LikelihoodModel {
    fn log_density(&self, params: &[f64], u: f64, v: f64) -> f64;
    fn cdf(&self, params: &[f64], u: f64, v: f64) -> f64;
    fn tail_dependence(&self, params: &[f64]) -> (f64, f64); // (lower, upper)
}

/// Bivariate Gaussian copula: `[rho]`.
#[derive(Debug, Clone, Default)]
pub struct GaussianCopula;

impl GaussianCopula {
    pub fn sample(&self, rho: f64, n: usize, seed: u64) -> Vec<(f64, f64)> {
        let mut rng = Pcg64::seed_from_u64(seed);
        let norm = Normal::new(0.0, 1.0).expect("valid N(0,1)");
        let orth = (1.0 - rho * rho).max(0.0).sqrt();
        (0..n)
            .map(|_| {
                let z1 = norm.sample(&mut rng);
                let z2 = rho * z1 + orth * norm.sample(&mut rng);
                (norm_cdf(z1), norm_cdf(z2))
            })
            .collect()
    }
}

impl CalibrationModel for GaussianCopula {
    fn name(&self) -> &'static str {
        "gaussian_copula"
    }
    fn description(&self) -> &'static str {
        "Bivariate Gaussian copula"
    }
    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![Parameter::bounded("rho", 0.5, -0.999, 0.999)])
            .expect("valid Gaussian copula space")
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

impl LikelihoodModel for GaussianCopula {
    fn log_likelihood(&self, params: &[f64], data: &CalibrationData) -> Result<f64> {
        self.validate_parameters(params)?;
        let uv = extract_bivariate_u(data)?;
        Ok(uv
            .iter()
            .map(|&(u, v)| self.log_density(params, u, v))
            .sum())
    }
}

impl BivariateCopula for GaussianCopula {
    fn log_density(&self, params: &[f64], u: f64, v: f64) -> f64 {
        let rho = params[0];
        let x = norm_ppf(u);
        let y = norm_ppf(v);
        let r2 = rho * rho;
        let one_m_r2 = (1.0 - r2).max(1e-9);
        -0.5 * one_m_r2.ln() - (r2 * (x * x + y * y) - 2.0 * rho * x * y) / (2.0 * one_m_r2)
    }
    fn cdf(&self, _params: &[f64], u: f64, v: f64) -> f64 {
        // Frechet-Hoeffding midpoint approximation for scalar query
        (u * v).min(u.min(v))
    }
    fn tail_dependence(&self, _params: &[f64]) -> (f64, f64) {
        (0.0, 0.0)
    }
}

/// Bivariate Student-t copula: `[rho, df]`.
#[derive(Debug, Clone, Default)]
pub struct StudentTCopula;

impl CalibrationModel for StudentTCopula {
    fn name(&self) -> &'static str {
        "student_t_copula"
    }
    fn description(&self) -> &'static str {
        "Bivariate Student-t copula with symmetric tail dependence"
    }
    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("rho", 0.5, -0.999, 0.999),
            Parameter::bounded("df", 6.0, 2.05, 100.0),
        ])
        .expect("valid Student-t copula space")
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

impl LikelihoodModel for StudentTCopula {
    fn log_likelihood(&self, params: &[f64], data: &CalibrationData) -> Result<f64> {
        self.validate_parameters(params)?;
        let uv = extract_bivariate_u(data)?;
        Ok(uv
            .iter()
            .map(|&(u, v)| self.log_density(params, u, v))
            .sum())
    }
}

impl BivariateCopula for StudentTCopula {
    fn log_density(&self, params: &[f64], u: f64, v: f64) -> f64 {
        let (rho, nu) = (params[0], params[1]);
        let x = norm_ppf(u);
        let y = norm_ppf(v);
        let r2 = rho * rho;
        let one_m_r2 = (1.0 - r2).max(1e-9);
        let q = (x * x - 2.0 * rho * x * y + y * y) / one_m_r2;
        -0.5 * one_m_r2.ln() - 0.5 * (nu + 2.0) * (1.0 + q / nu).ln()
            + 0.5 * (nu + 1.0) * ((1.0 + x * x / nu).ln() + (1.0 + y * y / nu).ln())
    }
    fn cdf(&self, _params: &[f64], u: f64, v: f64) -> f64 {
        (u * v).min(u.min(v))
    }
    fn tail_dependence(&self, params: &[f64]) -> (f64, f64) {
        let (rho, nu) = (params[0], params[1]);
        let arg = -((nu + 1.0) * (1.0 - rho) / (1.0 + rho).max(1e-9)).sqrt();
        let lam = 2.0 * norm_cdf(arg);
        (lam, lam)
    }
}

/// Clayton Archimedean copula (lower tail dependence): `[theta > 0]`.
#[derive(Debug, Clone, Default)]
pub struct ClaytonCopula;

impl CalibrationModel for ClaytonCopula {
    fn name(&self) -> &'static str {
        "clayton_copula"
    }
    fn description(&self) -> &'static str {
        "Clayton copula with lower tail dependence"
    }
    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![Parameter::bounded("theta", 1.5, 1e-3, 50.0)])
            .expect("valid Clayton space")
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

impl LikelihoodModel for ClaytonCopula {
    fn log_likelihood(&self, params: &[f64], data: &CalibrationData) -> Result<f64> {
        self.validate_parameters(params)?;
        let uv = extract_bivariate_u(data)?;
        Ok(uv
            .iter()
            .map(|&(u, v)| self.log_density(params, u, v))
            .sum())
    }
}

impl BivariateCopula for ClaytonCopula {
    fn log_density(&self, params: &[f64], u: f64, v: f64) -> f64 {
        let t = params[0];
        (1.0 + t).ln()
            - (1.0 + t) * (u.ln() + v.ln())
            - (2.0 + 1.0 / t) * (u.powf(-t) + v.powf(-t) - 1.0).max(1e-12).ln()
    }
    fn cdf(&self, params: &[f64], u: f64, v: f64) -> f64 {
        let t = params[0];
        (u.powf(-t) + v.powf(-t) - 1.0).max(0.0).powf(-1.0 / t)
    }
    fn tail_dependence(&self, params: &[f64]) -> (f64, f64) {
        (2.0_f64.powf(-1.0 / params[0]), 0.0)
    }
}

/// Gumbel Archimedean copula (upper tail dependence): `[theta >= 1]`.
#[derive(Debug, Clone, Default)]
pub struct GumbelCopula;

impl CalibrationModel for GumbelCopula {
    fn name(&self) -> &'static str {
        "gumbel_copula"
    }
    fn description(&self) -> &'static str {
        "Gumbel copula with upper tail dependence"
    }
    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![Parameter::bounded("theta", 1.5, 1.001, 50.0)])
            .expect("valid Gumbel space")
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

impl LikelihoodModel for GumbelCopula {
    fn log_likelihood(&self, params: &[f64], data: &CalibrationData) -> Result<f64> {
        self.validate_parameters(params)?;
        let uv = extract_bivariate_u(data)?;
        Ok(uv
            .iter()
            .map(|&(u, v)| self.log_density(params, u, v))
            .sum())
    }
}

impl BivariateCopula for GumbelCopula {
    fn log_density(&self, params: &[f64], u: f64, v: f64) -> f64 {
        let t = params[0];
        let lu = -u.ln();
        let lv = -v.ln();
        let s = lu.powf(t) + lv.powf(t);
        let a = s.powf(1.0 / t);
        let cdf_val = (-a).exp().max(1e-300);
        cdf_val.ln()
            + (t - 1.0) * (lu.ln() + lv.ln())
            + (1.0 / t - 2.0) * s.ln()
            + (a + t - 1.0).ln()
            - u.ln()
            - v.ln()
    }
    fn cdf(&self, params: &[f64], u: f64, v: f64) -> f64 {
        let t = params[0];
        (-((-u.ln()).powf(t) + (-v.ln()).powf(t)).powf(1.0 / t)).exp()
    }
    fn tail_dependence(&self, params: &[f64]) -> (f64, f64) {
        (0.0, 2.0 - 2.0_f64.powf(1.0 / params[0]))
    }
}

/// Frank Archimedean copula (symmetric, zero tail dependence): `[theta != 0]`.
#[derive(Debug, Clone, Default)]
pub struct FrankCopula;

impl CalibrationModel for FrankCopula {
    fn name(&self) -> &'static str {
        "frank_copula"
    }
    fn description(&self) -> &'static str {
        "Frank Archimedean copula"
    }
    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![Parameter::bounded("theta", 3.0, -40.0, 40.0)])
            .expect("valid Frank space")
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

impl LikelihoodModel for FrankCopula {
    fn log_likelihood(&self, params: &[f64], data: &CalibrationData) -> Result<f64> {
        self.validate_parameters(params)?;
        let uv = extract_bivariate_u(data)?;
        Ok(uv
            .iter()
            .map(|&(u, v)| self.log_density(params, u, v))
            .sum())
    }
}

impl BivariateCopula for FrankCopula {
    fn log_density(&self, params: &[f64], u: f64, v: f64) -> f64 {
        let t = params[0];
        if t.abs() < 1e-6 {
            return 0.0;
        }
        let et = (-t).exp();
        let eu = (-t * u).exp();
        let ev = (-t * v).exp();
        let num = t * (1.0 - et) * (-t * (u + v)).exp();
        let den = (1.0 - et - (1.0 - eu) * (1.0 - ev)).powi(2).max(1e-300);
        (num.abs() / den).max(1e-300).ln()
    }
    fn cdf(&self, params: &[f64], u: f64, v: f64) -> f64 {
        let t = params[0];
        if t.abs() < 1e-6 {
            return u * v;
        }
        let num = ((-t * u).exp() - 1.0) * ((-t * v).exp() - 1.0);
        let den = (-t).exp() - 1.0;
        -(1.0 / t) * (1.0 + num / den).max(1e-12).ln()
    }
    fn tail_dependence(&self, _params: &[f64]) -> (f64, f64) {
        (0.0, 0.0)
    }
}

/// Modular C-Vine pair-copula decomposition for `d`-dimensional dependence.
#[derive(Debug, Clone)]
pub struct VineCopula {
    pub dimension: usize,
}

impl Default for VineCopula {
    fn default() -> Self {
        Self { dimension: 3 }
    }
}

impl VineCopula {
    /// Evaluate simplified pair-copula log-likelihood over adjacent pairs `(j, j+1)` using Gaussian pair copulas.
    pub fn pair_copula_log_likelihood(&self, rhos: &[f64], rows: &[Vec<f64>]) -> f64 {
        let gc = GaussianCopula;
        let mut total = 0.0;
        for row in rows {
            for (pair_idx, &rho) in rhos.iter().enumerate() {
                if pair_idx + 1 < row.len() {
                    total += gc.log_density(&[rho], row[pair_idx], row[pair_idx + 1]);
                }
            }
        }
        total
    }
}

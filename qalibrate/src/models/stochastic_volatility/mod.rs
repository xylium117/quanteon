//! Stochastic volatility models: Heston, Bates, SABR, 3/2, and Rough Volatility.

use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::{Pcg64, Rng};

use crate::error::{CalibrationError, Result};
use crate::models::common::{bs_implied_vol, option_calibration_objective, price_from_cf, C64};
use crate::models::jump_diffusion::merton_jump_cf;
use crate::parameters::{Parameter, ParameterSpace};
use crate::problem::{
    CalibrationData, CalibrationModel, CalibrationObjective, CharacteristicFunctionModel,
    OptionObservation, PricingModel, SimulationModel,
};

/// Shared Heston log-spot characteristic function (Albrecher et al. 2007 Little Heston Trap).
pub fn heston_cf(params: &[f64], u_re: f64, u_im: f64, t: f64) -> (f64, f64) {
    let (kappa, theta, sigma, rho, v0) = (params[0], params[1], params[2], params[3], params[4]);
    let u = C64::new(u_re, u_im);
    let iu = C64::new(-u.im, u.re);
    let sig2 = sigma * sigma;

    let alpha_term = iu.scale(rho * sigma).c_sub(C64::new(kappa, 0.0));
    let d_sq = alpha_term
        .c_mul(alpha_term)
        .c_add(u.c_mul(u).c_add(iu).scale(sig2));
    let d = d_sq.sqrt();

    let minus_alpha = C64::new(kappa, 0.0).c_sub(iu.scale(rho * sigma));
    let g = minus_alpha.c_sub(d).c_div(minus_alpha.c_add(d));
    let exp_dt = d.scale(-t).exp();

    let one = C64::new(1.0, 0.0);
    let c_term = minus_alpha
        .c_sub(d)
        .scale(t)
        .c_sub(
            one.c_sub(g.c_mul(exp_dt))
                .c_div(one.c_sub(g))
                .ln()
                .scale(2.0),
        )
        .scale((kappa * theta) / sig2);

    let d_term = minus_alpha
        .c_sub(d)
        .scale(1.0 / sig2)
        .c_mul(one.c_sub(exp_dt).c_div(one.c_sub(g.c_mul(exp_dt))));

    let cf = c_term.c_add(d_term.scale(v0)).exp();
    (cf.re, cf.im)
}

/// Heston stochastic volatility model: `[kappa, theta, sigma, rho, v0]`.
#[derive(Debug, Clone, Default)]
pub struct HestonModel;

impl HestonModel {
    /// Returns `2 * kappa * theta - sigma^2` (> 0 satisfies Feller condition).
    pub fn feller_margin(params: &[f64]) -> f64 {
        2.0 * params[0] * params[1] - params[2] * params[2]
    }
}

impl CalibrationModel for HestonModel {
    fn name(&self) -> &'static str {
        "heston"
    }

    fn description(&self) -> &'static str {
        "Heston (1993) stochastic volatility model"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("kappa", 2.0, 1e-3, 25.0),
            Parameter::bounded("theta", 0.04, 1e-4, 2.0),
            Parameter::bounded("sigma", 0.35, 1e-3, 3.0),
            Parameter::bounded("rho", -0.6, -0.999, 0.999),
            Parameter::bounded("v0", 0.04, 1e-4, 2.0),
        ])
        .expect("valid Heston space")
    }

    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        objective_kind: CalibrationObjective,
    ) -> Result<f64> {
        self.validate_parameters(params)?;
        let CalibrationData::Options { observations, .. } = data else {
            return Err(CalibrationError::InvalidData("Expected Options data".into()).into());
        };
        let weighted = objective_kind == CalibrationObjective::WeightedLeastSquares;
        option_calibration_objective(observations, weighted, |obs| {
            let model_v = if obs.implied_vol.is_some() && obs.market_price.is_none() {
                self.implied_volatility(params, obs)?
            } else {
                self.price_option(params, obs)?
            };
            let target = obs
                .market_price
                .or(obs.implied_vol)
                .ok_or_else(|| CalibrationError::InvalidData("Missing option target".into()))?;
            Ok((model_v, target))
        })
    }
}

impl CharacteristicFunctionModel for HestonModel {
    fn characteristic_fn(
        &self,
        params: &[f64],
        u_re: f64,
        u_im: f64,
        t: f64,
    ) -> Result<(f64, f64)> {
        Ok(heston_cf(params, u_re, u_im, t))
    }
}

impl PricingModel for HestonModel {
    fn price_option(&self, params: &[f64], obs: &OptionObservation) -> Result<f64> {
        price_from_cf(obs, |ur, ui| {
            self.characteristic_fn(params, ur, ui, obs.maturity)
        })
    }

    fn implied_volatility(&self, params: &[f64], obs: &OptionObservation) -> Result<f64> {
        let p = self.price_option(params, obs)?;
        bs_implied_vol(obs, p)
    }
}

impl SimulationModel for HestonModel {
    fn simulate(&self, params: &[f64], n_steps: usize, seed: u64) -> Result<Vec<f64>> {
        self.validate_parameters(params)?;
        let (kappa, theta, sigma, rho, v0) =
            (params[0], params[1], params[2], params[3], params[4]);
        let dt = 1.0 / 252.0;
        let mut rng = Pcg64::seed_from_u64(seed);
        let norm = Normal::new(0.0, 1.0).expect("valid N(0,1)");
        let mut v = v0;
        let mut out = Vec::with_capacity(n_steps);
        let corr_orth = (1.0 - rho * rho).max(0.0).sqrt();
        for _ in 0..n_steps {
            let z1 = norm.sample(&mut rng);
            let z2 = rho * z1 + corr_orth * norm.sample(&mut rng);
            let v_pos = v.max(0.0);
            let r = -0.5 * v_pos * dt + (v_pos * dt).sqrt() * z1;
            v = (v_pos + kappa * (theta - v_pos) * dt + sigma * (v_pos * dt).sqrt() * z2).max(1e-8);
            out.push(r);
        }
        Ok(out)
    }
}

/// Bates (1996) model: Heston stochastic volatility + Merton log-normal jumps.
/// Parameters: `[kappa, theta, sigma, rho, v0, lambda, mu_j, sigma_j]`.
#[derive(Debug, Clone, Default)]
pub struct BatesModel;

impl CalibrationModel for BatesModel {
    fn name(&self) -> &'static str {
        "bates"
    }

    fn description(&self) -> &'static str {
        "Bates (1996) stochastic volatility with Merton jumps"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("kappa", 2.0, 1e-3, 25.0),
            Parameter::bounded("theta", 0.04, 1e-4, 2.0),
            Parameter::bounded("sigma", 0.35, 1e-3, 3.0),
            Parameter::bounded("rho", -0.6, -0.999, 0.999),
            Parameter::bounded("v0", 0.04, 1e-4, 2.0),
            Parameter::bounded("lambda", 0.3, 1e-6, 20.0),
            Parameter::bounded("mu_j", -0.05, -1.0, 1.0),
            Parameter::bounded("sigma_j", 0.15, 1e-4, 2.0),
        ])
        .expect("valid Bates space")
    }

    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        objective_kind: CalibrationObjective,
    ) -> Result<f64> {
        self.validate_parameters(params)?;
        let CalibrationData::Options { observations, .. } = data else {
            return Err(CalibrationError::InvalidData("Expected Options data".into()).into());
        };
        let weighted = objective_kind == CalibrationObjective::WeightedLeastSquares;
        option_calibration_objective(observations, weighted, |obs| {
            let p = self.price_option(params, obs)?;
            let target = obs
                .market_price
                .ok_or_else(|| CalibrationError::InvalidData("Missing market_price".into()))?;
            Ok((p, target))
        })
    }
}

impl CharacteristicFunctionModel for BatesModel {
    fn characteristic_fn(
        &self,
        params: &[f64],
        u_re: f64,
        u_im: f64,
        t: f64,
    ) -> Result<(f64, f64)> {
        let (h_re, h_im) = heston_cf(&params[..5], u_re, u_im, t);
        let h_cf = C64::new(h_re, h_im);
        let j_cf = merton_jump_cf(C64::new(u_re, u_im), params[5], params[6], params[7], t);
        let prod = h_cf.c_mul(j_cf);
        Ok((prod.re, prod.im))
    }
}

impl PricingModel for BatesModel {
    fn price_option(&self, params: &[f64], obs: &OptionObservation) -> Result<f64> {
        price_from_cf(obs, |ur, ui| {
            self.characteristic_fn(params, ur, ui, obs.maturity)
        })
    }

    fn implied_volatility(&self, params: &[f64], obs: &OptionObservation) -> Result<f64> {
        let p = self.price_option(params, obs)?;
        bs_implied_vol(obs, p)
    }
}

/// SABR stochastic volatility model (Hagan et al. 2002): `[alpha, beta, rho, nu]`.
#[derive(Debug, Clone, Default)]
pub struct SabrModel;

impl SabrModel {
    /// Hagan et al. (2002) implied volatility approximation with stable ATM limit.
    pub fn hagan_iv(params: &[f64], forward: f64, strike: f64, t: f64) -> f64 {
        let (alpha, beta, rho, nu) = (params[0], params[1], params[2], params[3]);
        let one_minus_beta = 1.0 - beta;
        if (forward - strike).abs() < 1e-8 * forward {
            let f_pow = forward.powf(one_minus_beta);
            let term1 = (one_minus_beta * one_minus_beta * alpha * alpha) / (24.0 * f_pow * f_pow);
            let term2 = (rho * beta * nu * alpha) / (4.0 * f_pow);
            let term3 = ((2.0 - 3.0 * rho * rho) * nu * nu) / 24.0;
            return (alpha / f_pow) * (1.0 + (term1 + term2 + term3) * t);
        }

        let fk = forward * strike;
        let fk_pow = fk.powf(0.5 * one_minus_beta);
        let log_fk = (forward / strike).ln();
        let z = (nu / alpha) * fk_pow * log_fk;
        let x_z = (((1.0 - 2.0 * rho * z + z * z).sqrt() + z - rho) / (1.0 - rho)).ln();
        let z_over_x = if x_z.abs() < 1e-12 { 1.0 } else { z / x_z };

        let denom_corr = 1.0
            + (one_minus_beta * one_minus_beta * log_fk * log_fk) / 24.0
            + (one_minus_beta.powi(4) * log_fk.powi(4)) / 1920.0;
        let t_corr = 1.0
            + ((one_minus_beta * one_minus_beta * alpha * alpha)
                / (24.0 * fk.powf(one_minus_beta))
                + (rho * beta * nu * alpha) / (4.0 * fk_pow)
                + ((2.0 - 3.0 * rho * rho) * nu * nu) / 24.0)
                * t;
        (alpha / (fk_pow * denom_corr)) * z_over_x * t_corr
    }
}

impl CalibrationModel for SabrModel {
    fn name(&self) -> &'static str {
        "sabr"
    }

    fn description(&self) -> &'static str {
        "SABR stochastic volatility model (Hagan implied volatility)"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("alpha", 0.2, 1e-4, 5.0),
            Parameter::bounded("beta", 0.5, 0.0, 1.0),
            Parameter::bounded("rho", -0.3, -0.999, 0.999),
            Parameter::bounded("nu", 0.4, 1e-4, 5.0),
        ])
        .expect("valid SABR space")
    }

    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        objective_kind: CalibrationObjective,
    ) -> Result<f64> {
        self.validate_parameters(params)?;
        let CalibrationData::Options { observations, .. } = data else {
            return Err(CalibrationError::InvalidData("Expected Options data".into()).into());
        };
        let weighted = objective_kind == CalibrationObjective::WeightedLeastSquares;
        option_calibration_objective(observations, weighted, |obs| {
            let iv = self.implied_volatility(params, obs)?;
            let target = obs
                .implied_vol
                .ok_or_else(|| CalibrationError::InvalidData("Missing implied_vol".into()))?;
            Ok((iv, target))
        })
    }
}

impl PricingModel for SabrModel {
    fn price_option(&self, params: &[f64], obs: &OptionObservation) -> Result<f64> {
        let iv = self.implied_volatility(params, obs)?;
        Ok(crate::models::common::bs_price(
            obs.spot,
            obs.strike,
            obs.maturity,
            obs.rate,
            obs.dividend_yield,
            iv,
            obs.is_call,
        ))
    }

    fn implied_volatility(&self, params: &[f64], obs: &OptionObservation) -> Result<f64> {
        let forward = obs.spot * ((obs.rate - obs.dividend_yield) * obs.maturity).exp();
        Ok(Self::hagan_iv(params, forward, obs.strike, obs.maturity))
    }
}

/// 3/2 Stochastic Volatility model: `dv = kappa * v * (theta - v) dt + sigma * v^{3/2} dW`.
/// Parameters: `[kappa, theta, sigma, rho, v0]`.
#[derive(Debug, Clone, Default)]
pub struct ThreeHalvesModel;

impl CalibrationModel for ThreeHalvesModel {
    fn name(&self) -> &'static str {
        "three_halves"
    }

    fn description(&self) -> &'static str {
        "3/2 stochastic volatility model (Euler-Maruyama simulation & moment objective)"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("kappa", 2.0, 1e-3, 25.0),
            Parameter::bounded("theta", 0.05, 1e-4, 2.0),
            Parameter::bounded("sigma", 0.5, 1e-3, 5.0),
            Parameter::bounded("rho", -0.6, -0.999, 0.999),
            Parameter::bounded("v0", 0.04, 1e-4, 2.0),
        ])
        .expect("valid 3/2 space")
    }

    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        _: CalibrationObjective,
    ) -> Result<f64> {
        self.validate_parameters(params)?;
        let r = data.as_univariate()?;
        let n = r.len() as f64;
        let emp_var = r.iter().map(|&x| x * x).sum::<f64>() / n;
        let theo_var = params[1] / 252.0;
        let diff = emp_var - theo_var;
        Ok(diff * diff * 1e6)
    }
}

impl SimulationModel for ThreeHalvesModel {
    fn simulate(&self, params: &[f64], n_steps: usize, seed: u64) -> Result<Vec<f64>> {
        self.validate_parameters(params)?;
        let (kappa, theta, sigma, rho, v0) =
            (params[0], params[1], params[2], params[3], params[4]);
        let dt = 1.0 / 252.0;
        let mut rng = Pcg64::seed_from_u64(seed);
        let norm = Normal::new(0.0, 1.0).expect("valid N(0,1)");
        let mut v = v0;
        let mut out = Vec::with_capacity(n_steps);
        let corr_orth = (1.0 - rho * rho).max(0.0).sqrt();
        for _ in 0..n_steps {
            let z1 = norm.sample(&mut rng);
            let z2 = rho * z1 + corr_orth * norm.sample(&mut rng);
            let vp = v.max(1e-8);
            let r = -0.5 * vp * dt + (vp * dt).sqrt() * z1;
            v = (vp + kappa * vp * (theta - vp) * dt + sigma * vp.powf(1.5) * dt.sqrt() * z2)
                .max(1e-8);
            out.push(r);
        }
        Ok(out)
    }
}

/// Rough Volatility (rBergomi-inspired power-law kernel approximation): `[hurst, eta, rho, xi0]`.
#[derive(Debug, Clone, Default)]
pub struct RoughVolatilityModel;

impl CalibrationModel for RoughVolatilityModel {
    fn name(&self) -> &'static str {
        "rough_volatility"
    }

    fn description(&self) -> &'static str {
        "Rough volatility model with truncated power-law fractional Brownian motion approximation"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("hurst", 0.12, 0.02, 0.49),
            Parameter::bounded("eta", 1.5, 0.05, 5.0),
            Parameter::bounded("rho", -0.7, -0.999, 0.999),
            Parameter::bounded("xi0", 0.04, 1e-4, 1.0),
        ])
        .expect("valid Rough Volatility space")
    }

    fn objective(
        &self,
        params: &[f64],
        data: &CalibrationData,
        _: CalibrationObjective,
    ) -> Result<f64> {
        self.validate_parameters(params)?;
        let rv = data.as_univariate()?;
        let mean_rv = rv.iter().sum::<f64>() / rv.len().max(1) as f64;
        let diff = mean_rv - params[3];
        Ok(diff * diff * 1e6)
    }
}

impl SimulationModel for RoughVolatilityModel {
    fn simulate(&self, params: &[f64], n_steps: usize, seed: u64) -> Result<Vec<f64>> {
        self.validate_parameters(params)?;
        let (hurst, eta, rho, xi0) = (params[0], params[1], params[2], params[3]);
        let dt = 1.0 / 252.0;
        let mut rng = Pcg64::seed_from_u64(seed);
        let norm = Normal::new(0.0, 1.0).expect("valid N(0,1)");
        let corr_orth = (1.0 - rho * rho).max(0.0).sqrt();

        let mut drivers = Vec::with_capacity(n_steps);
        let mut out = Vec::with_capacity(n_steps);
        for t in 0..n_steps {
            let z1 = norm.sample(&mut rng);
            let z2 = rho * z1 + corr_orth * norm.sample(&mut rng);
            drivers.push(z2);
            // Riemann-Liouville power-law kernel convolution
            let mut w_h = 0.0;
            let lookback = t.min(64);
            for k in 0..=lookback {
                let lag_t = (k as f64 + 0.5) * dt;
                w_h += lag_t.powf(hurst - 0.5) * drivers[t - k] * dt.sqrt();
            }
            let var_t = xi0
                * (eta * w_h - 0.5 * eta * eta * ((t + 1) as f64 * dt).powf(2.0 * hurst))
                    .clamp(-10.0, 10.0)
                    .exp();
            out.push(-0.5 * var_t * dt + (var_t * dt).sqrt() * z1);
        }
        Ok(out)
    }
}

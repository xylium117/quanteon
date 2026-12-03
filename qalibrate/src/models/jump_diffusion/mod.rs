//! Jump-diffusion models: Merton (Gaussian jumps) and Kou (double-exponential jumps).

use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::{Pcg64, Rng};

use crate::error::{CalibrationError, Result};
use crate::models::common::{bs_implied_vol, option_calibration_objective, price_from_cf, C64};
use crate::parameters::{Parameter, ParameterSpace};
use crate::problem::{
    CalibrationData, CalibrationModel, CalibrationObjective, CharacteristicFunctionModel,
    OptionObservation, PricingModel, SimulationModel,
};

/// Shared Merton jump characteristic exponent `E[exp(iu J)] - 1`.
pub fn merton_jump_cf(u: C64, lambda: f64, mu_j: f64, sigma_j: f64, t: f64) -> C64 {
    let iu = C64::new(-u.im, u.re); // i * u
    let u2 = u.c_mul(u);
    let jump_term = iu
        .scale(mu_j)
        .c_sub(u2.scale(0.5 * sigma_j * sigma_j))
        .exp()
        .c_sub(C64::new(1.0, 0.0));
    let kappa = (mu_j + 0.5 * sigma_j * sigma_j).exp() - 1.0;
    jump_term.c_sub(iu.scale(kappa)).scale(lambda * t).exp()
}

/// Merton jump-diffusion model: `[sigma, lambda, mu_j, sigma_j]`.
#[derive(Debug, Clone, Default)]
pub struct MertonJumpDiffusion;

impl CalibrationModel for MertonJumpDiffusion {
    fn name(&self) -> &'static str {
        "merton_jump_diffusion"
    }

    fn description(&self) -> &'static str {
        "Merton jump-diffusion with log-normal jump sizes"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("sigma", 0.2, 1e-4, 2.5),
            Parameter::bounded("lambda", 0.5, 1e-6, 20.0),
            Parameter::bounded("mu_j", -0.05, -1.0, 1.0),
            Parameter::bounded("sigma_j", 0.15, 1e-4, 2.0),
        ])
        .expect("valid Merton space")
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
            let target = obs.market_price.ok_or_else(|| {
                CalibrationError::InvalidData("Missing market_price in OptionObservation".into())
            })?;
            Ok((p, target))
        })
    }
}

impl CharacteristicFunctionModel for MertonJumpDiffusion {
    fn characteristic_fn(
        &self,
        params: &[f64],
        u_re: f64,
        u_im: f64,
        t: f64,
    ) -> Result<(f64, f64)> {
        let (sigma, lambda, mu_j, sigma_j) = (params[0], params[1], params[2], params[3]);
        let u = C64::new(u_re, u_im);
        let iu = C64::new(-u.im, u.re);
        let u2 = u.c_mul(u);
        let diff_cf = iu
            .scale(-0.5 * sigma * sigma * t)
            .c_sub(u2.scale(0.5 * sigma * sigma * t))
            .exp();
        let jump_cf = merton_jump_cf(u, lambda, mu_j, sigma_j, t);
        let total = diff_cf.c_mul(jump_cf);
        Ok((total.re, total.im))
    }
}

impl PricingModel for MertonJumpDiffusion {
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

impl SimulationModel for MertonJumpDiffusion {
    fn simulate(&self, params: &[f64], n_steps: usize, seed: u64) -> Result<Vec<f64>> {
        self.validate_parameters(params)?;
        let (sigma, lambda, mu_j, sigma_j) = (params[0], params[1], params[2], params[3]);
        let dt = 1.0 / 252.0;
        let mut rng = Pcg64::seed_from_u64(seed);
        let norm = Normal::new(0.0, 1.0).expect("valid N(0,1)");
        let kappa = (mu_j + 0.5 * sigma_j * sigma_j).exp() - 1.0;

        let mut out = Vec::with_capacity(n_steps);
        for _ in 0..n_steps {
            let z = norm.sample(&mut rng);
            let jump = if rng.next_f64() < lambda * dt {
                mu_j + sigma_j * norm.sample(&mut rng)
            } else {
                0.0
            };
            let ret = (-lambda * kappa - 0.5 * sigma * sigma) * dt + sigma * dt.sqrt() * z + jump;
            out.push(ret);
        }
        Ok(out)
    }
}

/// Kou double-exponential jump-diffusion: `[sigma, lambda, p_up, eta1, eta2]`.
#[derive(Debug, Clone, Default)]
pub struct KouJumpDiffusion;

impl CalibrationModel for KouJumpDiffusion {
    fn name(&self) -> &'static str {
        "kou_jump_diffusion"
    }

    fn description(&self) -> &'static str {
        "Kou double-exponential jump-diffusion model"
    }

    fn parameter_space(&self) -> ParameterSpace {
        ParameterSpace::new(vec![
            Parameter::bounded("sigma", 0.2, 1e-4, 2.5),
            Parameter::bounded("lambda", 0.5, 1e-6, 20.0),
            Parameter::bounded("p_up", 0.4, 1e-4, 1.0 - 1e-4),
            Parameter::bounded("eta1", 10.0, 1.05, 100.0),
            Parameter::bounded("eta2", 8.0, 0.1, 100.0),
        ])
        .expect("valid Kou space")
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
            let target = obs.market_price.ok_or_else(|| {
                CalibrationError::InvalidData("Missing market_price in OptionObservation".into())
            })?;
            Ok((p, target))
        })
    }
}

impl CharacteristicFunctionModel for KouJumpDiffusion {
    fn characteristic_fn(
        &self,
        params: &[f64],
        u_re: f64,
        u_im: f64,
        t: f64,
    ) -> Result<(f64, f64)> {
        let (sigma, lambda, p_up, eta1, eta2) =
            (params[0], params[1], params[2], params[3], params[4]);
        let u = C64::new(u_re, u_im);
        let iu = C64::new(-u.im, u.re);
        let u2 = u.c_mul(u);

        let term1 = C64::new(eta1, 0.0)
            .c_div(C64::new(eta1, 0.0).c_sub(iu))
            .scale(p_up);
        let term2 = C64::new(eta2, 0.0)
            .c_div(C64::new(eta2, 0.0).c_add(iu))
            .scale(1.0 - p_up);
        let jump_mgf = term1.c_add(term2).c_sub(C64::new(1.0, 0.0));
        let kappa = p_up * eta1 / (eta1 - 1.0) + (1.0 - p_up) * eta2 / (eta2 + 1.0) - 1.0;

        let exponent = iu
            .scale(-lambda * kappa * t - 0.5 * sigma * sigma * t)
            .c_sub(u2.scale(0.5 * sigma * sigma * t))
            .c_add(jump_mgf.scale(lambda * t));
        let res = exponent.exp();
        Ok((res.re, res.im))
    }
}

impl PricingModel for KouJumpDiffusion {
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

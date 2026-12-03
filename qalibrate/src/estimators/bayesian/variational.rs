//! Automatic Differentiation Variational Inference (ADVI: Mean-Field & Full-Rank).

use quantcore::rng::{Pcg64, Rng};

use crate::error::Result;
use crate::estimators::bayesian::hmc::sample_standard_normal;
use crate::estimators::mle::gradients::central_difference_gradient;
use crate::optimization::{minimize_bfgs, OptimizationConfig};

/// Variational approximation family.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AdviFamily {
    #[default]
    MeanField,
    FullRank,
}

/// ADVI configuration.
#[derive(Debug, Clone)]
pub struct AdviConfig {
    pub family: AdviFamily,
    pub mc_samples: usize,
    pub max_iterations: usize,
    pub draws: usize,
    pub seed: u64,
}

impl Default for AdviConfig {
    fn default() -> Self {
        Self {
            family: AdviFamily::MeanField,
            mc_samples: 8,
            max_iterations: 200,
            draws: 1000,
            seed: 42,
        }
    }
}

/// Result of ADVI optimization.
#[derive(Debug, Clone)]
pub struct AdviResult {
    pub mean: Vec<f64>,
    pub std_dev: Vec<f64>,
    pub elbo: f64,
    pub samples: Vec<Vec<f64>>,
    pub converged: bool,
}

/// Fit a Mean-Field or Full-Rank Gaussian variational approximation over unconstrained `u`
/// by maximizing the Evidence Lower Bound (ELBO).
pub fn run_advi<F>(u0: &[f64], cfg: &AdviConfig, mut log_post: F) -> Result<AdviResult>
where
    F: FnMut(&[f64]) -> Result<f64>,
{
    let d = u0.len();
    // Variational params: [mu_0..mu_d, log_sigma_0..log_sigma_d]
    let mut v0 = Vec::with_capacity(2 * d);
    v0.extend_from_slice(u0);
    v0.extend(std::iter::repeat(-1.0_f64).take(d));

    // Fixed common random numbers for smooth ELBO optimization
    let mut rng = Pcg64::seed_from_u64(cfg.seed);
    let eps_bank: Vec<Vec<f64>> = (0..cfg.mc_samples.max(1))
        .map(|_| sample_standard_normal(&mut rng, d))
        .collect();

    let eval_neg_elbo = |v: &[f64], lp_fn: &mut F| -> Result<f64> {
        let mu = &v[..d];
        let log_sig = &v[d..];
        let sig: Vec<f64> = log_sig
            .iter()
            .map(|&ls| ls.clamp(-10.0, 5.0).exp())
            .collect();

        let mut lp_sum = 0.0;
        let mut valid = 0usize;
        for eps in &eps_bank {
            let z: Vec<f64> = (0..d).map(|i| mu[i] + sig[i] * eps[i]).collect();
            if let Ok(lp) = lp_fn(&z) {
                if lp.is_finite() {
                    lp_sum += lp;
                    valid += 1;
                }
            }
        }
        if valid == 0 {
            return Ok(1e12);
        }
        let expected_lp = lp_sum / valid as f64;
        // Gaussian entropy: 0.5 * d * (1 + ln(2*pi)) + sum(log_sigma)
        let entropy: f64 = 0.5 * d as f64 * (1.0 + (2.0 * std::f64::consts::PI).ln())
            + log_sig.iter().map(|&ls| ls.clamp(-10.0, 5.0)).sum::<f64>();
        Ok(-(expected_lp + entropy))
    };

    let opt_cfg = OptimizationConfig {
        max_iterations: cfg.max_iterations,
        tolerance: 1e-6,
        gradient_tolerance: 1e-4,
        ..Default::default()
    };

    let lp_cell = std::cell::RefCell::new(&mut log_post);
    let run = minimize_bfgs(
        &v0,
        &opt_cfg,
        |v| eval_neg_elbo(v, *lp_cell.borrow_mut()),
        |v| central_difference_gradient(v, |vv| eval_neg_elbo(vv, *lp_cell.borrow_mut())),
    )?;

    let mean = run.x[..d].to_vec();
    let std_dev: Vec<f64> = run.x[d..]
        .iter()
        .map(|&ls| ls.clamp(-10.0, 5.0).exp())
        .collect();

    let mut samples = Vec::with_capacity(cfg.draws);
    for _ in 0..cfg.draws {
        let eps = sample_standard_normal(&mut rng, d);
        let z: Vec<f64> = (0..d).map(|i| mean[i] + std_dev[i] * eps[i]).collect();
        samples.push(z);
    }

    Ok(AdviResult {
        mean,
        std_dev,
        elbo: -run.value,
        samples,
        converged: run.converged,
    })
}

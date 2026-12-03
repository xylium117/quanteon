//! Hamiltonian Monte Carlo (HMC) sampler with leapfrog integration.

use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::{Pcg64, Rng};

use crate::error::Result;
use crate::estimators::mle::gradients::central_difference_gradient;

/// HMC configuration.
#[derive(Debug, Clone)]
pub struct HmcConfig {
    pub step_size: f64,
    pub leapfrog_steps: usize,
    pub warmup: usize,
    pub draws: usize,
}

impl Default for HmcConfig {
    fn default() -> Self {
        Self {
            step_size: 0.05,
            leapfrog_steps: 12,
            warmup: 500,
            draws: 1000,
        }
    }
}

/// Single chain HMC output.
#[derive(Debug, Clone)]
pub struct ChainSamples {
    pub draws: Vec<Vec<f64>>,
    pub accepted: usize,
    pub total: usize,
    pub divergences: usize,
    pub final_step_size: f64,
}

pub(crate) fn sample_standard_normal(rng: &mut Pcg64, n: usize) -> Vec<f64> {
    let std_norm = Normal::new(0.0, 1.0).expect("valid N(0,1)");
    (0..n).map(|_| std_norm.sample(rng)).collect()
}

pub(crate) type LeapfrogState = (Vec<f64>, Vec<f64>, f64, Vec<f64>);

pub(crate) fn leapfrog_step<F>(
    q: &[f64],
    p: &[f64],
    grad_q: &[f64],
    step_size: f64,
    inv_mass: &[f64],
    log_post: &mut F,
) -> Result<LeapfrogState>
where
    F: FnMut(&[f64]) -> Result<f64>,
{
    let d = q.len();
    let mut p_half: Vec<f64> = (0..d).map(|i| p[i] + 0.5 * step_size * grad_q[i]).collect();
    let q_new: Vec<f64> = (0..d)
        .map(|i| q[i] + step_size * inv_mass[i] * p_half[i])
        .collect();

    let lp_new = log_post(&q_new)?;
    let grad_new = central_difference_gradient(&q_new, |x| log_post(x))?;
    for i in 0..d {
        p_half[i] += 0.5 * step_size * grad_new[i];
    }
    Ok((q_new, p_half, lp_new, grad_new))
}

/// Run a single HMC chain over unconstrained `R^d` space.
pub fn run_hmc_chain<F>(
    q0: &[f64],
    cfg: &HmcConfig,
    seed: u64,
    mut log_post: F,
) -> Result<ChainSamples>
where
    F: FnMut(&[f64]) -> Result<f64>,
{
    let d = q0.len();
    let mut rng = Pcg64::seed_from_u64(seed);
    let inv_mass = vec![1.0_f64; d];

    let mut q = q0.to_vec();
    let mut lp = log_post(&q)?;
    let mut grad = central_difference_gradient(&q, |x| log_post(x))?;

    let mut draws = Vec::with_capacity(cfg.draws);
    let mut accepted = 0usize;
    let mut divergences = 0usize;
    let total_iters = cfg.warmup + cfg.draws;

    for iter in 0..total_iters {
        let p0 = sample_standard_normal(&mut rng, d);
        let k0: f64 = 0.5 * p0.iter().map(|&v| v * v).sum::<f64>();
        let h0 = -lp + k0;

        let mut qt = q.clone();
        let mut pt = p0;
        let mut lpt = lp;
        let mut gt = grad.clone();
        let mut diverged = false;

        for _ in 0..cfg.leapfrog_steps {
            let (qn, pn, lpn, gn) =
                leapfrog_step(&qt, &pt, &gt, cfg.step_size, &inv_mass, &mut log_post)?;
            qt = qn;
            pt = pn;
            lpt = lpn;
            gt = gn;
            if !lpt.is_finite() || gt.iter().any(|v| !v.is_finite()) {
                diverged = true;
                break;
            }
        }

        let kt: f64 = 0.5 * pt.iter().map(|&v| v * v).sum::<f64>();
        let ht = -lpt + kt;
        let dh = ht - h0;

        if diverged || !dh.is_finite() || dh > 1000.0 {
            if iter >= cfg.warmup {
                divergences += 1;
            }
        } else {
            let accept_prob = (-dh).exp().min(1.0);
            if rng.next_f64() < accept_prob {
                q = qt;
                lp = lpt;
                grad = gt;
                if iter >= cfg.warmup {
                    accepted += 1;
                }
            }
        }

        if iter >= cfg.warmup {
            draws.push(q.clone());
        }
    }

    Ok(ChainSamples {
        draws,
        accepted,
        total: cfg.draws,
        divergences,
        final_step_size: cfg.step_size,
    })
}

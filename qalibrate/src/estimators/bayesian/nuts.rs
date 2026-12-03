//! No-U-Turn Sampler (NUTS) with dual averaging step-size adaptation and diagonal mass matrix.

use quantcore::rng::{Pcg64, Rng};

use crate::error::Result;
use crate::estimators::bayesian::hmc::{leapfrog_step, sample_standard_normal, ChainSamples};
use crate::estimators::mle::gradients::central_difference_gradient;

/// NUTS sampler configuration.
#[derive(Debug, Clone)]
pub struct NutsConfig {
    pub initial_step_size: f64,
    pub target_accept: f64,
    pub max_tree_depth: usize,
    pub warmup: usize,
    pub draws: usize,
}

impl Default for NutsConfig {
    fn default() -> Self {
        Self {
            initial_step_size: 0.1,
            target_accept: 0.8,
            max_tree_depth: 8,
            warmup: 400,
            draws: 800,
        }
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

fn u_turn(q_plus: &[f64], q_minus: &[f64], p_plus: &[f64], p_minus: &[f64]) -> bool {
    let diff: Vec<f64> = q_plus
        .iter()
        .zip(q_minus.iter())
        .map(|(a, b)| a - b)
        .collect();
    dot(&diff, p_minus) < 0.0 || dot(&diff, p_plus) < 0.0
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn build_tree<F>(
    q: &[f64],
    p: &[f64],
    grad: &[f64],
    log_u: f64,
    v: f64,
    j: usize,
    eps: f64,
    h0: f64,
    inv_mass: &[f64],
    rng: &mut Pcg64,
    log_post: &mut F,
) -> Result<(
    Vec<f64>,
    Vec<f64>,
    Vec<f64>,
    Vec<f64>,
    Vec<f64>,
    Vec<f64>,
    Vec<f64>,
    f64,
    Vec<f64>,
    usize,
    bool,
    f64,
    usize,
)>
where
    F: FnMut(&[f64]) -> Result<f64>,
{
    if j == 0 {
        let (q_p, p_p, lp_p, g_p) = leapfrog_step(q, p, grad, v * eps, inv_mass, log_post)?;
        let kin = 0.5
            * p_p
                .iter()
                .zip(inv_mass.iter())
                .map(|(pi, mi)| pi * pi * mi)
                .sum::<f64>();
        let h_new = -lp_p + kin;
        let valid = lp_p.is_finite() && h_new.is_finite();
        let n_p = if valid && log_u <= -h_new { 1 } else { 0 };
        let s_p = valid && (log_u < -h_new + 1000.0);
        let alpha = if valid {
            (-h_new + h0).exp().min(1.0)
        } else {
            0.0
        };
        return Ok((
            q_p.clone(),
            p_p.clone(),
            g_p.clone(),
            q_p.clone(),
            p_p.clone(),
            g_p.clone(),
            q_p,
            lp_p,
            g_p,
            n_p,
            s_p,
            alpha,
            1,
        ));
    }

    let (
        mut q_minus,
        mut p_minus,
        mut g_minus,
        mut q_plus,
        mut p_plus,
        mut g_plus,
        mut q_prop,
        mut lp_prop,
        mut g_prop,
        mut n_prop,
        mut s_prop,
        mut alpha,
        mut n_alpha,
    ) = build_tree(
        q,
        p,
        grad,
        log_u,
        v,
        j - 1,
        eps,
        h0,
        inv_mass,
        rng,
        log_post,
    )?;

    if s_prop {
        let (
            qm2,
            pm2,
            gm2,
            qp2,
            pp2,
            gp2,
            q_prop2,
            lp_prop2,
            g_prop2,
            n_prop2,
            s_prop2,
            alpha2,
            n_alpha2,
        ) = if v < 0.0 {
            build_tree(
                &q_minus,
                &p_minus,
                &g_minus,
                log_u,
                v,
                j - 1,
                eps,
                h0,
                inv_mass,
                rng,
                log_post,
            )?
        } else {
            build_tree(
                &q_plus,
                &p_plus,
                &g_plus,
                log_u,
                v,
                j - 1,
                eps,
                h0,
                inv_mass,
                rng,
                log_post,
            )?
        };

        if v < 0.0 {
            q_minus = qm2;
            p_minus = pm2;
            g_minus = gm2;
        } else {
            q_plus = qp2;
            p_plus = pp2;
            g_plus = gp2;
        }

        let total_n = n_prop + n_prop2;
        if total_n > 0 && rng.next_f64() < (n_prop2 as f64 / total_n as f64) {
            q_prop = q_prop2;
            lp_prop = lp_prop2;
            g_prop = g_prop2;
        }
        alpha += alpha2;
        n_alpha += n_alpha2;
        n_prop = total_n;
        s_prop = s_prop2 && !u_turn(&q_plus, &q_minus, &p_plus, &p_minus);
    }

    Ok((
        q_minus, p_minus, g_minus, q_plus, p_plus, g_plus, q_prop, lp_prop, g_prop, n_prop, s_prop,
        alpha, n_alpha,
    ))
}

/// Run a single NUTS chain with dual-averaging step-size adaptation.
pub fn run_nuts_chain<F>(
    q0: &[f64],
    cfg: &NutsConfig,
    seed: u64,
    mut log_post: F,
) -> Result<ChainSamples>
where
    F: FnMut(&[f64]) -> Result<f64>,
{
    let d = q0.len();
    let mut rng = Pcg64::seed_from_u64(seed);
    let mut inv_mass = vec![1.0_f64; d];

    let mut q = q0.to_vec();
    let mut lp = log_post(&q)?;
    let mut grad = central_difference_gradient(&q, |x| log_post(x))?;

    // Dual averaging state (Hoffman & Gelman 2014)
    let mut eps = cfg.initial_step_size;
    let mu = (10.0 * eps).ln();
    let mut eps_bar = 1.0_f64;
    let mut h_bar = 0.0_f64;
    let gamma = 0.05;
    let t0 = 10.0;
    let kappa = 0.75;

    let mut warmup_samples: Vec<Vec<f64>> = Vec::with_capacity(cfg.warmup);
    let mut draws = Vec::with_capacity(cfg.draws);
    let mut accepted = 0usize;
    let mut divergences = 0usize;

    for m in 1..=(cfg.warmup + cfg.draws) {
        let p_std = sample_standard_normal(&mut rng, d);
        let p0: Vec<f64> = (0..d).map(|i| p_std[i] / inv_mass[i].sqrt()).collect();
        let k0 = 0.5
            * p0.iter()
                .zip(inv_mass.iter())
                .map(|(pi, mi)| pi * pi * mi)
                .sum::<f64>();
        let h0 = -lp + k0;
        let log_u = -h0 + rng.next_f64().max(1e-15).ln();

        let mut q_minus = q.clone();
        let mut p_minus = p0.clone();
        let mut g_minus = grad.clone();
        let mut q_plus = q.clone();
        let mut p_plus = p0;
        let mut g_plus = grad.clone();
        let mut q_curr = q.clone();
        let mut lp_curr = lp;
        let mut g_curr = grad.clone();

        let mut n = 1usize;
        let mut s = true;
        let mut j = 0usize;
        let mut alpha_sum = 0.0;
        let mut n_alpha = 0usize;
        let mut proposal_accepted = false;

        while s && j < cfg.max_tree_depth {
            let v = if rng.next_f64() < 0.5 { -1.0 } else { 1.0 };
            let (
                qm2,
                pm2,
                gm2,
                qp2,
                pp2,
                gp2,
                q_prime,
                lp_prime,
                g_prime,
                n_prime,
                s_prime,
                a2,
                na2,
            ) = if v < 0.0 {
                build_tree(
                    &q_minus,
                    &p_minus,
                    &g_minus,
                    log_u,
                    v,
                    j,
                    eps,
                    h0,
                    &inv_mass,
                    &mut rng,
                    &mut log_post,
                )?
            } else {
                build_tree(
                    &q_plus,
                    &p_plus,
                    &g_plus,
                    log_u,
                    v,
                    j,
                    eps,
                    h0,
                    &inv_mass,
                    &mut rng,
                    &mut log_post,
                )?
            };

            if v < 0.0 {
                q_minus = qm2;
                p_minus = pm2;
                g_minus = gm2;
            } else {
                q_plus = qp2;
                p_plus = pp2;
                g_plus = gp2;
            }

            if s_prime && n_prime > 0 && rng.next_f64() < (n_prime as f64 / n.max(1) as f64) {
                q_curr = q_prime;
                lp_curr = lp_prime;
                g_curr = g_prime;
                proposal_accepted = true;
            }

            alpha_sum += a2;
            n_alpha += na2;
            n += n_prime;
            s = s_prime && !u_turn(&q_plus, &q_minus, &p_plus, &p_minus);
            j += 1;
        }

        if !s && j == 1 && m > cfg.warmup {
            divergences += 1;
        }

        q = q_curr;
        lp = lp_curr;
        grad = g_curr;

        if m <= cfg.warmup {
            warmup_samples.push(q.clone());
            let stat = if n_alpha > 0 {
                alpha_sum / n_alpha as f64
            } else {
                0.0
            };
            let w = 1.0 / (m as f64 + t0);
            h_bar = (1.0 - w) * h_bar + w * (cfg.target_accept - stat);
            eps = (mu - (m as f64).sqrt() / gamma * h_bar)
                .exp()
                .clamp(1e-5, 2.0);
            let m_pow = (m as f64).powf(-kappa);
            eps_bar = (m_pow * eps.ln() + (1.0 - m_pow) * eps_bar.ln()).exp();

            // Adapt diagonal mass matrix at midpoint of warmup
            if m == cfg.warmup / 2 && warmup_samples.len() >= 20 {
                for i in 0..d {
                    let mean_i = warmup_samples.iter().map(|v| v[i]).sum::<f64>()
                        / warmup_samples.len() as f64;
                    let var_i = warmup_samples
                        .iter()
                        .map(|v| (v[i] - mean_i).powi(2))
                        .sum::<f64>()
                        / (warmup_samples.len() - 1) as f64;
                    inv_mass[i] = var_i.clamp(1e-3, 100.0);
                }
            }
            if m == cfg.warmup {
                eps = eps_bar;
            }
        } else {
            if proposal_accepted {
                accepted += 1;
            }
            draws.push(q.clone());
        }
    }

    Ok(ChainSamples {
        draws,
        accepted,
        total: cfg.draws,
        divergences,
        final_step_size: eps,
    })
}

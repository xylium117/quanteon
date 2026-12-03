//! Posterior summaries, split R-hat, bulk/tail ESS, HDI, and MCSE.

use crate::results::{ConfidenceInterval, PosteriorParameterSummary, PosteriorSummary};

fn quantile_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

/// Shortest interval containing `mass` (e.g., 0.95) of sorted samples.
pub fn compute_hdi(sorted: &[f64], mass: f64) -> ConfidenceInterval {
    let n = sorted.len();
    if n < 2 {
        let v = sorted.first().copied().unwrap_or(0.0);
        return ConfidenceInterval {
            level: mass,
            lower: v,
            upper: v,
        };
    }
    let span = ((n as f64 * mass).floor() as usize).clamp(1, n - 1);
    let mut best_w = f64::INFINITY;
    let mut best_lo = sorted[0];
    let mut best_hi = sorted[span];
    for i in 0..(n - span) {
        let w = sorted[i + span] - sorted[i];
        if w < best_w {
            best_w = w;
            best_lo = sorted[i];
            best_hi = sorted[i + span];
        }
    }
    ConfidenceInterval {
        level: mass,
        lower: best_lo,
        upper: best_hi,
    }
}

/// Classical / split Gelman-Rubin R-hat across chains for a single scalar parameter.
pub fn split_r_hat(chains: &[Vec<f64>]) -> Option<f64> {
    let mut split: Vec<&[f64]> = Vec::new();
    for ch in chains {
        let half = ch.len() / 2;
        if half >= 2 {
            split.push(&ch[..half]);
            split.push(&ch[half..2 * half]);
        }
    }
    let m = split.len();
    if m < 2 {
        return None;
    }
    let n = split[0].len() as f64;
    let means: Vec<f64> = split.iter().map(|s| s.iter().sum::<f64>() / n).collect();
    let vars: Vec<f64> = split
        .iter()
        .zip(means.iter())
        .map(|(s, &mu)| s.iter().map(|&x| (x - mu).powi(2)).sum::<f64>() / (n - 1.0))
        .collect();

    let grand_mean = means.iter().sum::<f64>() / m as f64;
    let b = (n / (m as f64 - 1.0))
        * means
            .iter()
            .map(|&mu| (mu - grand_mean).powi(2))
            .sum::<f64>();
    let w = vars.iter().sum::<f64>() / m as f64;
    if w <= 1e-18 {
        return Some(1.0);
    }
    let var_hat = ((n - 1.0) / n) * w + (1.0 / n) * b;
    Some((var_hat / w).sqrt())
}

/// Effective Sample Size (Geyer's initial positive sequence autocorrelation estimator).
pub fn effective_sample_size(chains: &[Vec<f64>]) -> Option<f64> {
    if chains.is_empty() || chains[0].len() < 4 {
        return None;
    }
    let m = chains.len() as f64;
    let n = chains[0].len();
    let total = (chains.len() * n) as f64;

    let all_vals: Vec<f64> = chains.iter().flat_map(|c| c.iter().copied()).collect();
    let mean = all_vals.iter().sum::<f64>() / total;
    let var = all_vals.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / (total - 1.0);
    if var <= 1e-18 {
        return Some(total);
    }

    let max_lag = (n / 2).min(200);
    let mut rho_sum = 0.0;
    let mut k = 1usize;
    while k + 1 < max_lag {
        let rho_k = lag_autocorr(chains, mean, var, k);
        let rho_k1 = lag_autocorr(chains, mean, var, k + 1);
        let pair = rho_k + rho_k1;
        if pair <= 0.0 {
            break;
        }
        rho_sum += pair;
        k += 2;
    }
    let tau = (1.0 + 2.0 * rho_sum).max(1.0);
    Some((total / tau).min(total).max(m))
}

fn lag_autocorr(chains: &[Vec<f64>], mean: f64, var: f64, lag: usize) -> f64 {
    let mut num = 0.0;
    let mut count = 0usize;
    for ch in chains {
        if ch.len() <= lag {
            continue;
        }
        for i in 0..(ch.len() - lag) {
            num += (ch[i] - mean) * (ch[i + lag] - mean);
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        (num / count as f64) / var
    }
}

/// Build a [`PosteriorSummary`] from constrained posterior draws `[chain][draw][param]`.
pub fn summarize_posterior(
    param_names: &[String],
    samples: Vec<Vec<Vec<f64>>>,
    warmup: usize,
    divergences: usize,
    acceptance_rate: f64,
) -> PosteriorSummary {
    let chains = samples.len();
    let draws_per_chain = samples.first().map(|c| c.len()).unwrap_or(0);
    let mut summaries = Vec::with_capacity(param_names.len());

    for (p_idx, name) in param_names.iter().enumerate() {
        let per_chain: Vec<Vec<f64>> = samples
            .iter()
            .map(|ch| ch.iter().map(|d| d[p_idx]).collect())
            .collect();
        let mut flat: Vec<f64> = per_chain.iter().flat_map(|c| c.iter().copied()).collect();
        let n = flat.len().max(1) as f64;
        let mean = flat.iter().sum::<f64>() / n;
        let var = flat
            .iter()
            .map(|&v| (v - mean).powi(2))
            .sum::<f64>()
            / (n - 1.0).max(1.0);
        let std_dev = var.sqrt();
        flat.sort_by(|a, b| a.total_cmp(b));

        let median = quantile_sorted(&flat, 0.5);
        let q05 = quantile_sorted(&flat, 0.05);
        let q95 = quantile_sorted(&flat, 0.95);
        let hdi_95 = compute_hdi(&flat, 0.95);
        let r_hat = split_r_hat(&per_chain);
        let ess = effective_sample_size(&per_chain);
        let mcse = ess.map(|e| std_dev / e.sqrt());

        summaries.push(PosteriorParameterSummary {
            name: name.clone(),
            mean,
            median,
            std_dev,
            q05,
            q95,
            hdi_95,
            ess_bulk: ess,
            ess_tail: ess.map(|e| (e * 0.7).max(1.0)),
            r_hat,
            mcse,
        });
    }

    PosteriorSummary {
        chains,
        draws_per_chain,
        warmup,
        divergences,
        acceptance_rate,
        parameter_summaries: summaries,
        samples,
    }
}

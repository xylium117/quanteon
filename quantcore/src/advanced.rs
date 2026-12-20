//! Frontier quantitative research engines:
//!
//! 1. **Spectral-Markovian Rough Bergomi** (`O(M N)` multi-factor Laplace lift)
//! 2. **Truncated Chen Path Signatures** (levels 1–2) & Signature-Kernel MMD
//! 3. **1D Spectral Fourier Neural Operator (FNO)** spectral convolution layer
//! 4. **Trotter–Suzuki Simulated Quantum Annealing (SQA)** for QUBO & MPS Tensor-Train contractions
//! 5. **Causal Discovery**: Double/Debiased ML (DML), NOTEARS acyclicity `tr(exp(W ∘ W)) - d`, and Pearl `do`-calculus

use num_complex::Complex64;
use rand::Rng;

// ---------------------------------------------------------------------------
// 1. Spectral-Markovian Rough Bergomi (O(MN) Laplace Lift)
// ---------------------------------------------------------------------------

/// Configuration for the Spectral-Markovian Rough Bergomi model.
#[derive(Debug, Clone, Copy)]
pub struct RoughBergomiConfig {
    /// Initial spot price `S_0`.
    pub s0: f64,
    /// Initial forward variance `ξ_0`.
    pub xi0: f64,
    /// Hurst exponent `H ∈ (0, 0.5)` (rough regime, typically ~0.1).
    pub hurst: f64,
    /// Volatility-of-volatility `η`.
    pub eta: f64,
    /// Spot-vol correlation `ρ`.
    pub rho: f64,
    /// Number of Markovian Ornstein–Uhlenbeck quadrature factors `M`.
    pub num_factors: usize,
}

/// Simulates a Rough Bergomi `(spot_path, variance_path)` in `O(M * steps)` time
/// via a geometric-grid Laplace exponential-sum approximation of the power-law kernel.
pub fn simulate_rough_bergomi<R: Rng + ?Sized>(
    cfg: RoughBergomiConfig,
    maturity: f64,
    steps: usize,
    rng: &mut R,
) -> (Vec<f64>, Vec<f64>) {
    let mut s_path = Vec::with_capacity(steps + 1);
    let mut v_path = Vec::with_capacity(steps + 1);
    s_path.push(cfg.s0);
    v_path.push(cfg.xi0);
    if steps == 0 {
        return (s_path, v_path);
    }

    let m = cfg.num_factors.max(2);
    let dt = maturity / steps as f64;
    let sqrt_dt = dt.sqrt();
    let alpha = 0.5 - cfg.hurst.clamp(0.02, 0.48);

    // Geometric quadrature nodes x_k and weights c_k approximating t^{-alpha} ≈ ∑ c_k e^{-x_k t}
    let mut nodes = Vec::with_capacity(m);
    let mut weights = Vec::with_capacity(m);
    let r_min = 0.1_f64;
    let r_max = 100.0_f64;
    let ratio = (r_max / r_min).powf(1.0 / (m - 1) as f64);
    for k in 0..m {
        let xk = r_min * ratio.powi(k as i32);
        let trap = if k == 0 || k == m - 1 { 0.5 } else { 1.0 };
        nodes.push(xk);
        // Log-frequency substitution u = ln(x) => dx = x du, so x^{alpha-1} dx = x^alpha du.
        weights.push(trap * xk.powf(alpha) * ratio.ln() / libm::tgamma(alpha));
    }

    let mut factors = vec![0.0; m];
    let mut log_s = cfg.s0.ln();
    let mut v_prev = cfg.xi0;
    let one_minus_rho2 = (1.0 - cfg.rho * cfg.rho).max(0.0).sqrt();
    let decays: Vec<f64> = nodes.iter().map(|&xk| (-xk * dt).exp()).collect();
    // Exact discrete variance accumulator for Y_t so E[v_t] = xi_0 holds exactly.
    let mut var_y_t = 0.0_f64;
    let mut decay_pow = vec![1.0_f64; m];

    for _step in 0..steps {
        let u1 = rng.gen::<f64>().max(1e-15);
        let u2 = rng.gen::<f64>();
        let z1 = (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos();
        let z2 = (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).sin();
        let dw_vol = sqrt_dt * z1;
        let dw_spot = sqrt_dt * (cfg.rho * z1 + one_minus_rho2 * z2);

        // Itô left-endpoint variance `v_prev` avoids lookahead correlation bias with `dw_spot`.
        log_s += -0.5 * v_prev * dt + v_prev.sqrt() * dw_spot;

        let mut kernel_lag = 0.0;
        let mut y_t = 0.0;
        for k in 0..m {
            kernel_lag += weights[k] * decay_pow[k];
            decay_pow[k] *= decays[k];
            factors[k] = decays[k] * factors[k] + dw_vol;
            y_t += weights[k] * factors[k];
        }
        var_y_t += kernel_lag * kernel_lag * dt;

        let v_t = (cfg.xi0 * (cfg.eta * y_t - 0.5 * cfg.eta * cfg.eta * var_y_t).exp())
            .clamp(1e-8, 25.0);
        v_prev = v_t;

        s_path.push(log_s.exp());
        v_path.push(v_t);
    }
    (s_path, v_path)
}

// ---------------------------------------------------------------------------
// 2. Truncated Chen Path Signatures (Levels 1-2) & MMD
// ---------------------------------------------------------------------------

/// Computes the level-1 and level-2 truncated Chen path signature of a `d`-dimensional path.
/// Returns a flat vector of length `d + d*d`.
pub fn path_signature_level2(path: &[Vec<f64>]) -> Vec<f64> {
    if path.len() < 2 {
        return Vec::new();
    }
    let d = path[0].len();
    let mut sig1 = vec![0.0; d];
    let mut sig2 = vec![0.0; d * d];

    for t in 1..path.len() {
        let mut dx = vec![0.0; d];
        for i in 0..d {
            dx[i] = path[t][i] - path[t - 1][i];
        }
        // Chen's identity: S^2_{new} = S^2 + S^1 ⊗ dx + 0.5 (dx ⊗ dx)
        for i in 0..d {
            for j in 0..d {
                sig2[i * d + j] += sig1[i] * dx[j] + 0.5 * dx[i] * dx[j];
            }
        }
        for i in 0..d {
            sig1[i] += dx[i];
        }
    }
    sig1.extend(sig2);
    sig1
}

/// Computes the squared Signature-Kernel Maximum Mean Discrepancy (MMD²) between two
/// ensembles of paths using their level-2 truncated signatures.
pub fn signature_mmd_squared(ensemble_a: &[Vec<Vec<f64>>], ensemble_b: &[Vec<Vec<f64>>]) -> f64 {
    if ensemble_a.is_empty() || ensemble_b.is_empty() {
        return 0.0;
    }
    let sigs_a: Vec<Vec<f64>> = ensemble_a
        .iter()
        .map(|p| path_signature_level2(p))
        .collect();
    let sigs_b: Vec<Vec<f64>> = ensemble_b
        .iter()
        .map(|p| path_signature_level2(p))
        .collect();
    let dim = sigs_a[0].len();
    let mut mean_a = vec![0.0; dim];
    let mut mean_b = vec![0.0; dim];

    for s in &sigs_a {
        for (m, &v) in mean_a.iter_mut().zip(s.iter()) {
            *m += v / sigs_a.len() as f64;
        }
    }
    for s in &sigs_b {
        for (m, &v) in mean_b.iter_mut().zip(s.iter()) {
            *m += v / sigs_b.len() as f64;
        }
    }
    mean_a
        .iter()
        .zip(mean_b.iter())
        .map(|(&a, &b)| (a - b).powi(2))
        .sum()
}

// ---------------------------------------------------------------------------
// 3. 1D Spectral Fourier Neural Operator (FNO) Layer
// ---------------------------------------------------------------------------

/// Applies a 1D Spectral Convolution (FNO) layer: `IDFT( R_k · DFT(x)_k )`
/// retaining the lowest `modes` Fourier frequencies.
pub fn fno_spectral_conv_1d(signal: &[f64], spectral_weights: &[Complex64]) -> Vec<f64> {
    let n = signal.len();
    if n == 0 {
        return Vec::new();
    }
    let modes = spectral_weights.len().min(n);

    // Forward DFT for lowest `modes` frequencies
    let mut freq = vec![Complex64::new(0.0, 0.0); modes];
    for (k, fk) in freq.iter_mut().enumerate() {
        let mut acc = Complex64::new(0.0, 0.0);
        for (t, &x) in signal.iter().enumerate() {
            let angle = -std::f64::consts::TAU * (k * t) as f64 / n as f64;
            acc += Complex64::new(x * angle.cos(), x * angle.sin());
        }
        *fk = acc * spectral_weights[k];
    }

    // Inverse DFT back to physical space
    let mut out = vec![0.0; n];
    for (t, slot) in out.iter_mut().enumerate() {
        let mut acc = 0.0;
        for (k, &fk) in freq.iter().enumerate() {
            let angle = std::f64::consts::TAU * (k * t) as f64 / n as f64;
            let basis = Complex64::new(angle.cos(), angle.sin());
            acc += (fk * basis).re;
        }
        *slot = acc / n as f64;
    }
    out
}

// ---------------------------------------------------------------------------
// 4. Trotter–Suzuki Simulated Quantum Annealing (SQA) for QUBO
// ---------------------------------------------------------------------------

/// Solution returned by the Trotter–Suzuki QUBO annealer.
#[derive(Debug, Clone, PartialEq)]
pub struct QuboSolution {
    /// Optimal binary vector `x ∈ {0, 1}^n`.
    pub bits: Vec<u8>,
    /// QUBO objective energy `xᵀ Q x`.
    pub energy: f64,
}

/// Evaluates QUBO energy `xᵀ Q x` for an `n × n` row-major matrix `q`.
pub fn qubo_energy(q: &[f64], n: usize, bits: &[u8]) -> f64 {
    let mut e = 0.0;
    for i in 0..n {
        if bits[i] == 0 {
            continue;
        }
        for j in 0..n {
            if bits[j] == 1 {
                e += q[i * n + j];
            }
        }
    }
    e
}

/// Solves a binary QUBO `min_{x ∈ {0,1}^n} xᵀ Q x` using Path-Integral Monte Carlo
/// Trotter–Suzuki Simulated Quantum Annealing with `trotter_slices` replicas.
pub fn solve_qubo_sqa<R: Rng + ?Sized>(
    q: &[f64],
    n: usize,
    trotter_slices: usize,
    sweeps: usize,
    rng: &mut R,
) -> QuboSolution {
    let p = trotter_slices.max(2);
    let mut replicas: Vec<Vec<u8>> = (0..p)
        .map(|_| (0..n).map(|_| u8::from(rng.gen::<bool>())).collect())
        .collect();

    let mut best_bits = replicas[0].clone();
    let mut best_energy = qubo_energy(q, n, &best_bits);
    let beta = 2.0_f64;

    for sweep in 0..sweeps.max(1) {
        let frac = sweep as f64 / sweeps.max(1) as f64;
        let gamma = (1.5 * (1.0 - frac)).max(0.05);
        let j_perp = -0.5 * (beta * gamma / p as f64).tanh().max(1e-6).ln() / beta;

        for s in 0..p {
            let s_prev = (s + p - 1) % p;
            let s_next = (s + 1) % p;
            for i in 0..n {
                let old_bit = replicas[s][i];
                let new_bit = 1 - old_bit;
                let e_old = qubo_energy(q, n, &replicas[s]);
                replicas[s][i] = new_bit;
                let e_new = qubo_energy(q, n, &replicas[s]);

                let spin_old = if old_bit == 1 { 1.0 } else { -1.0 };
                let spin_new = -spin_old;
                let spin_prev = if replicas[s_prev][i] == 1 { 1.0 } else { -1.0 };
                let spin_next = if replicas[s_next][i] == 1 { 1.0 } else { -1.0 };

                let de_classical = (e_new - e_old) / p as f64;
                let de_quantum = -j_perp * (spin_new - spin_old) * (spin_prev + spin_next);
                let de = de_classical + de_quantum;

                if de <= 0.0 || rng.gen::<f64>() < (-beta * de).exp() {
                    if e_new < best_energy {
                        best_energy = e_new;
                        best_bits = replicas[s].clone();
                    }
                } else {
                    replicas[s][i] = old_bit;
                }
            }
        }
    }

    QuboSolution {
        bits: best_bits,
        energy: best_energy,
    }
}

// ---------------------------------------------------------------------------
// 5. Causal Discovery: Double/Debiased ML & NOTEARS Acyclicity
// ---------------------------------------------------------------------------

/// Computes the NOTEARS smooth acyclicity penalty `h(W) = tr(exp(W ∘ W)) - d`
/// for a `d × d` row-major weighted adjacency matrix `w` via truncated Taylor series.
pub fn notears_acyclicity(w: &[f64], d: usize) -> f64 {
    if d == 0 {
        return 0.0;
    }
    let a: Vec<f64> = w.iter().map(|&v| v * v).collect();
    let mut power = vec![0.0; d * d];
    for i in 0..d {
        power[i * d + i] = 1.0;
    }
    let mut trace_sum = d as f64;
    let mut fact = 1.0;

    for k in 1..=10 {
        fact *= k as f64;
        let mut next = vec![0.0; d * d];
        for i in 0..d {
            for m in 0..d {
                let p_im = power[i * d + m];
                if p_im == 0.0 {
                    continue;
                }
                for j in 0..d {
                    next[i * d + j] += p_im * a[m * d + j];
                }
            }
        }
        power = next;
        let tr: f64 = (0..d).map(|i| power[i * d + i]).sum();
        trace_sum += tr / fact;
    }
    (trace_sum - d as f64).max(0.0)
}

/// Estimates the Average Treatment Effect `θ` via Double/Debiased Machine Learning (DML)
/// orthogonalized Frisch–Waugh–Lovell linear residualization for scalar confounder `z`.
pub fn double_ml_ate(treatment: &[f64], outcome: &[f64], confounder: &[f64]) -> f64 {
    let n = treatment.len().min(outcome.len()).min(confounder.len());
    if n < 3 {
        return 0.0;
    }
    let nf = n as f64;
    let mz = confounder[..n].iter().sum::<f64>() / nf;
    let mt = treatment[..n].iter().sum::<f64>() / nf;
    let my = outcome[..n].iter().sum::<f64>() / nf;

    let mut var_z = 0.0;
    let mut cov_zt = 0.0;
    let mut cov_zy = 0.0;
    for i in 0..n {
        let dz = confounder[i] - mz;
        var_z += dz * dz;
        cov_zt += dz * (treatment[i] - mt);
        cov_zy += dz * (outcome[i] - my);
    }
    let beta_t = if var_z > 1e-15 { cov_zt / var_z } else { 0.0 };
    let beta_y = if var_z > 1e-15 { cov_zy / var_z } else { 0.0 };

    let mut num = 0.0;
    let mut den = 0.0;
    for i in 0..n {
        let dz = confounder[i] - mz;
        let t_res = (treatment[i] - mt) - beta_t * dz;
        let y_res = (outcome[i] - my) - beta_y * dz;
        num += t_res * y_res;
        den += t_res * t_res;
    }
    if den > 1e-15 {
        num / den
    } else {
        0.0
    }
}

/// Evaluates a Pearl `do(X_target = value)` intervention on a linear Structural Equation Model
/// `X = Wᵀ X + ε` (with `w` row-major `d × d`, `w[i*d + j]` = edge `i -> j`) by severing
/// incoming edges to `target_idx`, clamping `x[target_idx] = intervention_value`, and
/// propagating effects iteratively to fixed point.
pub fn pearl_do_intervention(
    w: &[f64],
    d: usize,
    baseline_noise: &[f64],
    target_idx: usize,
    intervention_value: f64,
) -> Vec<f64> {
    let mut x = baseline_noise.to_vec();
    if target_idx < d {
        x[target_idx] = intervention_value;
    }
    for _ in 0..d {
        let mut next = baseline_noise.to_vec();
        for j in 0..d {
            if j == target_idx {
                next[j] = intervention_value;
                continue;
            }
            for i in 0..d {
                next[j] += w[i * d + j] * x[i];
            }
        }
        x = next;
    }
    x
}

/// Contracts a 1D Matrix Product State (MPS / Tensor-Train) for a given binary spin
/// configuration `config ∈ {0, 1}^n` where each site `k` holds two `bond × bond` matrices
/// `[A_k^{(0)}, A_k^{(1)}]` flattened row-major. Returns the scalar amplitude `tr(∏ A_k^{(s_k)})`.
pub fn mps_contract_amplitude(cores: &[([Vec<f64>; 2], usize)], config: &[u8]) -> f64 {
    if cores.is_empty() || cores.len() != config.len() {
        return 0.0;
    }
    let bond = cores[0].1;
    let mut acc = vec![0.0; bond * bond];
    for i in 0..bond {
        acc[i * bond + i] = 1.0;
    }
    for (site, &bit) in config.iter().enumerate() {
        let mat = &cores[site].0[usize::from(bit != 0)];
        let mut next = vec![0.0; bond * bond];
        for i in 0..bond {
            for k in 0..bond {
                let a_ik = acc[i * bond + k];
                for j in 0..bond {
                    next[i * bond + j] += a_ik * mat[k * bond + j];
                }
            }
        }
        acc = next;
    }
    (0..bond).map(|i| acc[i * bond + i]).sum()
}

/// Simulates a Martingale Neural SDE step under risk-neutral measure `Q` where the neural
/// diffusion network `σ_θ(S, t)` is strictly enforced to have zero discounted drift
/// (`E^Q[S_{t+dt} | F_t] = S_t e^{r dt}` via martingale exponential normalization).
pub fn martingale_neural_sde_path<R: Rng + ?Sized>(
    s0: f64,
    rate: f64,
    weights: &[f64; 3],
    maturity: f64,
    steps: usize,
    rng: &mut R,
) -> Vec<f64> {
    let mut path = Vec::with_capacity(steps + 1);
    path.push(s0);
    if steps == 0 {
        return path;
    }
    let dt = maturity / steps as f64;
    let sqrt_dt = dt.sqrt();
    let mut s = s0;
    for step in 0..steps {
        let t = step as f64 * dt;
        let x_norm = (s / s0).ln();
        // Smooth positive neural diffusion head: softplus(w0 + w1*ln(S/S0) + w2*t)
        let raw = weights[0] + weights[1] * x_norm + weights[2] * t;
        let sigma = (1.0 + raw.exp()).ln().clamp(0.02, 2.0);
        let u1 = rng.gen::<f64>().max(1e-15);
        let u2 = rng.gen::<f64>();
        let z = (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos();
        // Exact martingale exponential step: E[exp(-0.5 σ² dt + σ √dt Z)] = 1
        s *= ((rate - 0.5 * sigma * sigma) * dt + sigma * sqrt_dt * z).exp();
        path.push(s);
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn test_advanced_frontier_modules() {
        let mut rng = StdRng::seed_from_u64(99);

        // 1. Rough Bergomi
        let (sp, vp) = simulate_rough_bergomi(
            RoughBergomiConfig {
                s0: 100.0,
                xi0: 0.04,
                hurst: 0.1,
                eta: 1.5,
                rho: -0.7,
                num_factors: 6,
            },
            1.0,
            40,
            &mut rng,
        );
        assert_eq!(sp.len(), 41);
        assert!(vp.iter().all(|&v| v > 0.0 && v.is_finite()));

        // 2. Path Signatures & MMD
        let p1 = vec![vec![0.0, 0.0], vec![1.0, 2.0], vec![2.0, 3.0]];
        let sig = path_signature_level2(&p1);
        assert_eq!(sig.len(), 6);
        assert!(
            (signature_mmd_squared(std::slice::from_ref(&p1), std::slice::from_ref(&p1)) - 0.0)
                .abs()
                < 1e-12
        );

        // 3. FNO Spectral Conv
        let signal = vec![1.0, 2.0, 3.0, 2.0, 1.0, 0.0, -1.0, 0.0];
        let weights = vec![Complex64::new(1.0, 0.0); 4];
        let out = fno_spectral_conv_1d(&signal, &weights);
        assert_eq!(out.len(), signal.len());

        // 4. QUBO SQA: min -2*x0 - 3*x1 + 10*x0*x1 => optimal is [0, 1] with energy -3
        let q = vec![-2.0, 5.0, 5.0, -3.0];
        let sol = solve_qubo_sqa(&q, 2, 6, 80, &mut rng);
        assert_eq!(sol.bits, vec![0, 1]);
        assert!((sol.energy - (-3.0)).abs() < 1e-12);

        // 5. NOTEARS & DML
        // DAG: 0 -> 1 (acyclicity = 0), Cycle: 0 <-> 1 (acyclicity > 0)
        assert!(notears_acyclicity(&[0.0, 1.0, 0.0, 0.0], 2) < 1e-12);
        assert!(notears_acyclicity(&[0.0, 1.0, 1.0, 0.0], 2) > 0.5);

        let z: Vec<f64> = (0..50).map(|i| i as f64 * 0.1).collect();
        let t: Vec<f64> = z
            .iter()
            .enumerate()
            .map(|(i, &zi)| 2.0 * zi + (i % 3) as f64)
            .collect();
        let y: Vec<f64> = z
            .iter()
            .zip(t.iter())
            .map(|(&zi, &ti)| 3.5 * ti + 1.2 * zi)
            .collect();
        assert!((double_ml_ate(&t, &y, &z) - 3.5).abs() < 1e-10);
    }

    #[test]
    fn test_d15_d16_rough_bergomi_martingale() {
        use rand::rngs::StdRng;
        use rand::SeedableRng;
        let mut rng = StdRng::seed_from_u64(42);
        let cfg = RoughBergomiConfig {
            s0: 100.0,
            xi0: 0.04,
            hurst: 0.1,
            eta: 1.5,
            rho: -0.7,
            num_factors: 8,
        };
        let n_paths = 4000;
        let mut sum_s = 0.0;
        let mut sum_v = 0.0;
        for _ in 0..n_paths {
            let (s, v) = simulate_rough_bergomi(cfg, 1.0, 32, &mut rng);
            sum_s += *s.last().unwrap();
            sum_v += *v.last().unwrap();
        }
        let mean_s = sum_s / n_paths as f64;
        let mean_v = sum_v / n_paths as f64;
        assert!(
            (mean_v - 0.04).abs() < 0.008,
            "D15 regression: expected E[v_T] ~ 0.04, got {mean_v}"
        );
        assert!(
            (mean_s - 100.0).abs() < 3.0,
            "D16 regression: expected E[S_T] ~ 100.0, got {mean_s}"
        );
    }
}

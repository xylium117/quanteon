//! Exact Stochastic Differential Equation (SDE) simulation & rough volatility.
//!
//! Implements exact transition-density samplers matching `@quanteon/core/engine`:
//! - Exact Geometric Brownian Motion (GBM)
//! - Exact Cox–Ingersoll–Ross (CIR) via non-central chi-square sampling
//! - Broadie–Kaya / QE-exact Heston stochastic volatility
//! - Fractional Brownian Motion (fBm) & Rough Volatility via Cholesky factorization

use rand::Rng;

#[inline]
fn sample_standard_normal<R: Rng + ?Sized>(rng: &mut R) -> f64 {
    let u1 = rng.gen::<f64>().max(1e-15);
    let u2 = rng.gen::<f64>();
    (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
}

fn sample_poisson<R: Rng + ?Sized>(lambda: f64, rng: &mut R) -> f64 {
    if lambda <= 0.0 {
        return 0.0;
    }
    if lambda < 30.0 {
        let l = (-lambda).exp();
        let mut k = 0u64;
        let mut p = 1.0;
        loop {
            k += 1;
            p *= rng.gen::<f64>();
            if p <= l {
                return (k - 1) as f64;
            }
        }
    } else {
        // Normal approximation for large lambda
        (lambda + lambda.sqrt() * sample_standard_normal(rng))
            .round()
            .max(0.0)
    }
}

/// Exact Geometric Brownian Motion parameters.
#[derive(Debug, Clone, Copy)]
pub struct ExactGbm {
    /// Initial asset price `S_0`.
    pub s0: f64,
    /// Annualized drift `μ`.
    pub drift: f64,
    /// Annualized volatility `σ`.
    pub vol: f64,
}

impl ExactGbm {
    /// Simulates a single exact GBM path over `steps` uniform increments of total horizon `maturity`.
    pub fn sample_path<R: Rng + ?Sized>(
        &self,
        maturity: f64,
        steps: usize,
        rng: &mut R,
    ) -> Vec<f64> {
        let mut path = Vec::with_capacity(steps + 1);
        path.push(self.s0);
        if steps == 0 {
            return path;
        }
        let dt = maturity / steps as f64;
        let drift_dt = (self.drift - 0.5 * self.vol * self.vol) * dt;
        let vol_sqrt_dt = self.vol * dt.sqrt();
        let mut s = self.s0;
        for _ in 0..steps {
            let z = sample_standard_normal(rng);
            s *= (drift_dt + vol_sqrt_dt * z).exp();
            path.push(s);
        }
        path
    }
}

/// Exact Cox–Ingersoll–Ross (CIR) square-root diffusion parameters:
/// `dv_t = κ(θ - v_t)dt + ξ√v_t dW_t`.
#[derive(Debug, Clone, Copy)]
pub struct ExactCir {
    /// Initial variance `v_0`.
    pub v0: f64,
    /// Mean-reversion speed `κ`.
    pub kappa: f64,
    /// Long-run variance `θ`.
    pub theta: f64,
    /// Volatility of variance `ξ`.
    pub xi: f64,
}

impl ExactCir {
    /// Samples exact `v_{t+dt}` from the scaled non-central chi-square distribution
    /// using the Poisson-mixture representation `χ²(d + 2N)` with `N ~ Poisson(λ/2)`.
    pub fn sample_next<R: Rng + ?Sized>(&self, v_t: f64, dt: f64, rng: &mut R) -> f64 {
        let e = (-self.kappa * dt).exp();
        let c = self.xi * self.xi * (1.0 - e) / (4.0 * self.kappa);
        if c <= 1e-18 {
            return (self.theta + (v_t - self.theta) * e).max(0.0);
        }
        let df = 4.0 * self.kappa * self.theta / (self.xi * self.xi);
        let lambda = 4.0 * self.kappa * e * v_t.max(0.0) / (self.xi * self.xi * (1.0 - e));

        let n = if lambda > 0.0 {
            sample_poisson(0.5 * lambda, rng)
        } else {
            0.0
        };
        let chi2 = sample_chi_square(df + 2.0 * n, rng);
        (c * chi2).max(0.0)
    }

    /// Simulates an exact CIR variance path over `steps` increments.
    pub fn sample_path<R: Rng + ?Sized>(
        &self,
        maturity: f64,
        steps: usize,
        rng: &mut R,
    ) -> Vec<f64> {
        let mut path = Vec::with_capacity(steps + 1);
        path.push(self.v0);
        if steps == 0 {
            return path;
        }
        let dt = maturity / steps as f64;
        let mut v = self.v0;
        for _ in 0..steps {
            v = self.sample_next(v, dt, rng);
            path.push(v);
        }
        path
    }
}

/// Samples a central chi-square random variable with `df > 0` degrees of freedom
/// using Marsaglia–Tsang gamma sampling.
fn sample_chi_square<R: Rng + ?Sized>(df: f64, rng: &mut R) -> f64 {
    if df <= 0.0 {
        return 0.0;
    }
    let shape = 0.5 * df;
    2.0 * sample_gamma(shape, rng)
}

fn sample_gamma<R: Rng + ?Sized>(shape: f64, rng: &mut R) -> f64 {
    if shape < 1.0 {
        let u: f64 = rng.gen::<f64>().max(1e-16);
        return sample_gamma(shape + 1.0, rng) * u.powf(1.0 / shape);
    }
    let d = shape - 1.0 / 3.0;
    let c = 1.0 / (9.0 * d).sqrt();
    loop {
        let x = sample_standard_normal(rng);
        let v = 1.0 + c * x;
        if v <= 0.0 {
            continue;
        }
        let v3 = v * v * v;
        let u: f64 = rng.gen();
        if u < 1.0 - 0.0331 * (x * x) * (x * x) {
            return d * v3;
        }
        if u.ln() < 0.5 * x * x + d * (1.0 - v3 + v3.ln()) {
            return d * v3;
        }
    }
}

/// Broadie–Kaya / exact-CIR Heston stochastic volatility model.
#[derive(Debug, Clone, Copy)]
pub struct HestonModel {
    /// Initial spot price `S_0`.
    pub s0: f64,
    /// Risk-free drift `r`.
    pub rate: f64,
    /// Spot-variance correlation `ρ ∈ [-1, 1]`.
    pub rho: f64,
    /// Underlying CIR variance process.
    pub cir: ExactCir,
}

impl HestonModel {
    /// Simulates coupled `(spot_path, variance_path)` using exact CIR transitions
    /// and trapezoidal integrated variance conditioning (Broadie–Kaya approximation).
    pub fn sample_path<R: Rng + ?Sized>(
        &self,
        maturity: f64,
        steps: usize,
        rng: &mut R,
    ) -> (Vec<f64>, Vec<f64>) {
        let mut s_path = Vec::with_capacity(steps + 1);
        let mut v_path = Vec::with_capacity(steps + 1);
        s_path.push(self.s0);
        v_path.push(self.cir.v0);
        if steps == 0 {
            return (s_path, v_path);
        }

        let dt = maturity / steps as f64;
        let mut log_s = self.s0.ln();
        let mut v = self.cir.v0;
        let one_minus_rho2 = (1.0 - self.rho * self.rho).max(0.0);

        for _ in 0..steps {
            let v_next = self.cir.sample_next(v, dt, rng);
            let int_v = 0.5 * (v + v_next) * dt;
            let k0 =
                self.rate * dt - (self.rho / self.cir.xi) * self.cir.kappa * self.cir.theta * dt;
            let k1 = (self.rho * self.cir.kappa / self.cir.xi - 0.5) * int_v;
            let k2 = (self.rho / self.cir.xi) * (v_next - v);
            let std = (one_minus_rho2 * int_v).max(0.0).sqrt();
            let z = sample_standard_normal(rng);
            log_s += k0 + k1 + k2 + std * z;
            v = v_next;
            s_path.push(log_s.exp());
            v_path.push(v);
        }
        (s_path, v_path)
    }
}

/// Generates an exact fractional Brownian motion (fBm) path with Hurst parameter `H ∈ (0, 1)`
/// via Cholesky decomposition of the covariance matrix `Cov(B^H_s, B^H_t) = 0.5 (s^{2H} + t^{2H} - |t-s|^{2H})`.
pub fn sample_fbm_cholesky<R: Rng + ?Sized>(
    hurst: f64,
    maturity: f64,
    steps: usize,
    rng: &mut R,
) -> Vec<f64> {
    let mut path = vec![0.0; steps + 1];
    if steps == 0 {
        return path;
    }
    let dt = maturity / steps as f64;
    let two_h = 2.0 * hurst.clamp(0.01, 0.99);

    let mut l = vec![0.0; steps * steps];
    for i in 0..steps {
        let ti = (i + 1) as f64 * dt;
        for j in 0..=i {
            let tj = (j + 1) as f64 * dt;
            let cov = 0.5 * (ti.powf(two_h) + tj.powf(two_h) - (ti - tj).abs().powf(two_h));
            let mut sum = 0.0;
            for k in 0..j {
                sum += l[i * steps + k] * l[j * steps + k];
            }
            if i == j {
                l[i * steps + j] = (cov - sum).max(1e-18).sqrt();
            } else {
                l[i * steps + j] = (cov - sum) / l[j * steps + j];
            }
        }
    }

    let z: Vec<f64> = (0..steps).map(|_| sample_standard_normal(rng)).collect();
    for i in 0..steps {
        let mut val = 0.0;
        for j in 0..=i {
            val += l[i * steps + j] * z[j];
        }
        path[i + 1] = val;
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn test_exact_gbm_and_cir_and_heston() {
        let mut rng = StdRng::seed_from_u64(42);
        let gbm = ExactGbm {
            s0: 100.0,
            drift: 0.05,
            vol: 0.2,
        };
        let path = gbm.sample_path(1.0, 50, &mut rng);
        assert_eq!(path.len(), 51);
        assert!(path.iter().all(|&x| x > 0.0 && x.is_finite()));

        let cir = ExactCir {
            v0: 0.04,
            kappa: 2.0,
            theta: 0.04,
            xi: 0.3,
        };
        let v_path = cir.sample_path(1.0, 50, &mut rng);
        assert_eq!(v_path.len(), 51);
        assert!(v_path.iter().all(|&v| v >= 0.0 && v.is_finite()));

        let heston = HestonModel {
            s0: 100.0,
            rate: 0.05,
            rho: -0.7,
            cir,
        };
        let (sp, vp) = heston.sample_path(1.0, 50, &mut rng);
        assert_eq!(sp.len(), 51);
        assert_eq!(vp.len(), 51);
        assert!(sp.iter().all(|&x| x > 0.0 && x.is_finite()));

        let fbm = sample_fbm_cholesky(0.15, 1.0, 32, &mut rng);
        assert_eq!(fbm.len(), 33);
        assert_eq!(fbm[0], 0.0);
    }
}

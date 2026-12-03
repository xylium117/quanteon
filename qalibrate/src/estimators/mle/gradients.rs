//! Numerical gradients (central finite differences), Hessians, and gradient validation.

use nalgebra::DMatrix;

use crate::error::Result;

/// Compute central finite-difference gradient of `f` at `x`.
pub fn central_difference_gradient<F>(x: &[f64], mut f: F) -> Result<Vec<f64>>
where
    F: FnMut(&[f64]) -> Result<f64>,
{
    let n = x.len();
    let mut grad = vec![0.0_f64; n];
    let mut x_work = x.to_vec();

    for i in 0..n {
        let h = 1e-6 * (1.0 + x[i].abs());
        x_work[i] = x[i] + h;
        let fp = f(&x_work)?;
        x_work[i] = x[i] - h;
        let fm = f(&x_work)?;
        x_work[i] = x[i];
        grad[i] = (fp - fm) / (2.0 * h);
    }
    Ok(grad)
}

/// Compute central finite-difference Hessian matrix of `f` at `x`.
pub fn finite_difference_hessian<F>(x: &[f64], mut f: F) -> Result<DMatrix<f64>>
where
    F: FnMut(&[f64]) -> Result<f64>,
{
    let n = x.len();
    let mut hess = DMatrix::zeros(n, n);
    let f0 = f(x)?;
    let mut x_work = x.to_vec();

    let hs: Vec<f64> = x.iter().map(|&xi| 1e-4 * (1.0 + xi.abs())).collect();

    for i in 0..n {
        let hi = hs[i];
        x_work[i] = x[i] + hi;
        let fp = f(&x_work)?;
        x_work[i] = x[i] - hi;
        let fm = f(&x_work)?;
        x_work[i] = x[i];
        hess[(i, i)] = (fp - 2.0 * f0 + fm) / (hi * hi);

        for j in (i + 1)..n {
            let hj = hs[j];
            x_work[i] = x[i] + hi;
            x_work[j] = x[j] + hj;
            let fpp = f(&x_work)?;

            x_work[j] = x[j] - hj;
            let fpm = f(&x_work)?;

            x_work[i] = x[i] - hi;
            x_work[j] = x[j] + hj;
            let fmp = f(&x_work)?;

            x_work[j] = x[j] - hj;
            let fmm = f(&x_work)?;

            x_work[i] = x[i];
            x_work[j] = x[j];

            let val = (fpp - fpm - fmp + fmm) / (4.0 * hi * hj);
            hess[(i, j)] = val;
            hess[(j, i)] = val;
        }
    }

    Ok(hess)
}

/// Compare an analytical gradient against central finite differences; returns max relative error.
pub fn check_gradient<F>(x: &[f64], analytical: &[f64], f: F) -> Result<f64>
where
    F: FnMut(&[f64]) -> Result<f64>,
{
    let numeric = central_difference_gradient(x, f)?;
    let mut max_err = 0.0_f64;
    for (&a, &num) in analytical.iter().zip(numeric.iter()) {
        let denom = 1.0_f64.max(a.abs()).max(num.abs());
        max_err = max_err.max((a - num).abs() / denom);
    }
    Ok(max_err)
}

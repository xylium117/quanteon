//! Standard errors, observed Fisher information, sandwich covariance, and bootstrap.

use nalgebra::DMatrix;

use crate::error::{EstimationError, Result};
use crate::estimators::mle::gradients::finite_difference_hessian;

/// Invert a symmetric Hessian matrix, falling back to SVD pseudoinverse if ill-conditioned.
pub fn invert_hessian(hessian: &DMatrix<f64>) -> Result<DMatrix<f64>> {
    let n = hessian.nrows();
    if n == 0 {
        return Ok(DMatrix::zeros(0, 0));
    }
    let sym = (hessian + hessian.transpose()) * 0.5;
    if let Some(chol) = sym.clone().cholesky() {
        return Ok(chol.inverse());
    }
    let svd = sym.svd(true, true);
    svd.pseudo_inverse(1e-10)
        .map_err(|e| EstimationError::SingularHessian(e.to_string()).into())
}

/// Compute covariance matrix and standard errors from observed Hessian of NLL.
pub fn hessian_standard_errors<F>(x: &[f64], f: F) -> Result<(Vec<Vec<f64>>, Vec<f64>)>
where
    F: FnMut(&[f64]) -> Result<f64>,
{
    let hess = finite_difference_hessian(x, f)?;
    let cov = invert_hessian(&hess)?;
    let n = cov.nrows();
    let mut mat = vec![vec![0.0_f64; n]; n];
    let mut se = vec![0.0_f64; n];
    for i in 0..n {
        se[i] = cov[(i, i)].max(0.0).sqrt();
        for j in 0..n {
            mat[i][j] = cov[(i, j)];
        }
    }
    Ok((mat, se))
}

/// Compute Huber-White sandwich covariance `H^{-1} * (sum_i g_i g_i^T) * H^{-1}`.
pub fn sandwich_covariance(
    hessian: &DMatrix<f64>,
    observation_scores: &[Vec<f64>],
) -> Result<(Vec<Vec<f64>>, Vec<f64>)> {
    let n = hessian.nrows();
    if n == 0 || observation_scores.is_empty() {
        return Err(EstimationError::SingularHessian(
            "Empty Hessian or observation scores".to_string(),
        )
        .into());
    }
    let h_inv = invert_hessian(hessian)?;
    let mut meat = DMatrix::zeros(n, n);
    for g in observation_scores {
        for i in 0..n {
            for j in 0..n {
                meat[(i, j)] += g[i] * g[j];
            }
        }
    }
    let cov = &h_inv * meat * &h_inv;
    let mut mat = vec![vec![0.0_f64; n]; n];
    let mut se = vec![0.0_f64; n];
    for i in 0..n {
        se[i] = cov[(i, i)].max(0.0).sqrt();
        for j in 0..n {
            mat[i][j] = cov[(i, j)];
        }
    }
    Ok((mat, se))
}

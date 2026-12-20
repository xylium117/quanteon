//! Reference `O(N)` Thomas algorithm (TDMA) for tridiagonal linear systems.
//!
//! Standard textbook Gaussian elimination without pivoting for strictly or
//! irreducibly diagonally dominant tridiagonal systems `A x = d`:
//! `a[i] * x[i-1] + b[i] * x[i] + c[i] * x[i+1] = d[i]`.

/// Solves a tridiagonal linear system in `O(N)` time using pre-allocated scratch buffers.
///
/// # Layout
/// - `sub`: sub-diagonal of length `n` (`sub[0]` is ignored)
/// - `diag`: main diagonal of length `n`
/// - `sup`: super-diagonal of length `n` (`sup[n-1]` is ignored)
/// - `rhs`: right-hand side of length `n`
/// - `c_prime`, `d_prime`: scratch buffers of length `n`
/// - `out`: solution vector of length `n`
///
/// # Errors
/// Returns an error if slice lengths do not match or a near-zero pivot is encountered.
pub fn thomas_solve_in_place(
    sub: &[f64],
    diag: &[f64],
    sup: &[f64],
    rhs: &[f64],
    c_prime: &mut [f64],
    d_prime: &mut [f64],
    out: &mut [f64],
) -> Result<(), &'static str> {
    let n = diag.len();
    if n == 0 {
        return Ok(());
    }
    if sub.len() != n
        || sup.len() != n
        || rhs.len() != n
        || c_prime.len() != n
        || d_prime.len() != n
        || out.len() != n
    {
        return Err("thomas_solve_in_place: mismatched slice lengths");
    }

    let mut pivot = diag[0];
    if !pivot.is_finite() || pivot.abs() < 1e-30 {
        return Err("thomas_solve_in_place: zero or non-finite initial pivot");
    }
    c_prime[0] = sup[0] / pivot;
    d_prime[0] = rhs[0] / pivot;

    for i in 1..n {
        pivot = diag[i] - sub[i] * c_prime[i - 1];
        if !pivot.is_finite() || pivot.abs() < 1e-30 {
            return Err("thomas_solve_in_place: zero or non-finite pivot");
        }
        let inv = 1.0 / pivot;
        if i + 1 < n {
            c_prime[i] = sup[i] * inv;
        } else {
            c_prime[i] = 0.0;
        }
        d_prime[i] = (rhs[i] - sub[i] * d_prime[i - 1]) * inv;
    }

    out[n - 1] = d_prime[n - 1];
    for i in (0..n - 1).rev() {
        out[i] = d_prime[i] - c_prime[i] * out[i + 1];
    }
    Ok(())
}

/// Allocating convenience wrapper around [`thomas_solve_in_place`].
pub fn thomas_solve(
    sub: &[f64],
    diag: &[f64],
    sup: &[f64],
    rhs: &[f64],
) -> Result<Vec<f64>, &'static str> {
    let n = diag.len();
    let mut c_prime = vec![0.0; n];
    let mut d_prime = vec![0.0; n];
    let mut out = vec![0.0; n];
    thomas_solve_in_place(sub, diag, sup, rhs, &mut c_prime, &mut d_prime, &mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_thomas_matches_known_solution() {
        // [ 4 -1  0  0 ] [x0]   [3]
        // [-1  4 -1  0 ] [x1] = [2]
        // [ 0 -1  4 -1 ] [x2]   [2]
        // [ 0  0 -1  4 ] [x3]   [3]
        // Exact solution: x = [1, 1, 1, 1]
        let sub = [0.0, -1.0, -1.0, -1.0];
        let diag = [4.0, 4.0, 4.0, 4.0];
        let sup = [-1.0, -1.0, -1.0, 0.0];
        let rhs = [3.0, 2.0, 2.0, 3.0];
        let x = thomas_solve(&sub, &diag, &sup, &rhs).unwrap();
        for &xi in &x {
            assert!((xi - 1.0).abs() < 1e-14);
        }
    }
}

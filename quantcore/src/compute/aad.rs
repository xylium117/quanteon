//! Reverse-mode Adjoint Algorithmic Differentiation (AAD).
//!
//! Provides a lightweight tape-based reverse-mode automatic differentiation
//! engine for computing exact first-order sensitivities (Greeks) in a single
//! backward sweep regardless of the number of input parameters.

use std::f64::consts::FRAC_2_SQRT_PI;

/// Index of a node on the AAD computation tape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdVar {
    /// Node index inside the owning [`Tape`].
    pub id: usize,
    /// Primal floating-point value evaluated during the forward pass.
    pub value: f64,
}

#[derive(Debug, Clone, Copy)]
enum TapeOp {
    Leaf,
    Add(usize, usize),
    Sub(usize, usize),
    Mul(usize, usize),
    Div(usize, usize),
    Scale(usize, f64),
    Exp(usize),
    Ln(usize),
    Sqrt(usize),
    Powf(usize, f64),
    MaxZero(usize),
    NormCdf(usize),
}

#[derive(Debug, Clone, Copy)]
struct TapeNode {
    value: f64,
    op: TapeOp,
}

/// Tape recording primal operations for reverse-mode AAD.
#[derive(Debug, Default, Clone)]
pub struct Tape {
    nodes: Vec<TapeNode>,
}

impl Tape {
    /// Creates an empty computation tape.
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    /// Creates a tape with pre-allocated node capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(capacity),
        }
    }

    /// Clears all recorded nodes while retaining allocated memory.
    pub fn clear(&mut self) {
        self.nodes.clear();
    }

    /// Returns the number of nodes recorded on the tape.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Returns `true` if no nodes are recorded.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    fn push(&mut self, value: f64, op: TapeOp) -> AdVar {
        let id = self.nodes.len();
        self.nodes.push(TapeNode { value, op });
        AdVar { id, value }
    }

    /// Registers an independent input variable (leaf node).
    pub fn var(&mut self, value: f64) -> AdVar {
        self.push(value, TapeOp::Leaf)
    }

    /// Adds two variables: `a + b`.
    pub fn add(&mut self, a: AdVar, b: AdVar) -> AdVar {
        self.push(a.value + b.value, TapeOp::Add(a.id, b.id))
    }

    /// Subtracts two variables: `a - b`.
    pub fn sub(&mut self, a: AdVar, b: AdVar) -> AdVar {
        self.push(a.value - b.value, TapeOp::Sub(a.id, b.id))
    }

    /// Multiplies two variables: `a * b`.
    pub fn mul(&mut self, a: AdVar, b: AdVar) -> AdVar {
        self.push(a.value * b.value, TapeOp::Mul(a.id, b.id))
    }

    /// Divides two variables: `a / b`.
    pub fn div(&mut self, a: AdVar, b: AdVar) -> AdVar {
        self.push(a.value / b.value, TapeOp::Div(a.id, b.id))
    }

    /// Scales a variable by a constant: `c * a`.
    pub fn scale(&mut self, a: AdVar, c: f64) -> AdVar {
        self.push(a.value * c, TapeOp::Scale(a.id, c))
    }

    /// Exponential function: `exp(a)`.
    pub fn exp(&mut self, a: AdVar) -> AdVar {
        self.push(a.value.exp(), TapeOp::Exp(a.id))
    }

    /// Natural logarithm: `ln(a)`.
    pub fn ln(&mut self, a: AdVar) -> AdVar {
        self.push(a.value.ln(), TapeOp::Ln(a.id))
    }

    /// Square root: `sqrt(a)`.
    pub fn sqrt(&mut self, a: AdVar) -> AdVar {
        self.push(a.value.sqrt(), TapeOp::Sqrt(a.id))
    }

    /// Power with constant exponent: `a^p`.
    pub fn powf(&mut self, a: AdVar, p: f64) -> AdVar {
        self.push(a.value.powf(p), TapeOp::Powf(a.id, p))
    }

    /// Positive part (ReLU / call payoff): `max(a, 0)`.
    pub fn max_zero(&mut self, a: AdVar) -> AdVar {
        self.push(a.value.max(0.0), TapeOp::MaxZero(a.id))
    }

    /// Standard normal cumulative distribution function `Φ(a)`.
    pub fn norm_cdf(&mut self, a: AdVar) -> AdVar {
        let cdf = 0.5 * (1.0 + libm::erf(a.value / std::f64::consts::SQRT_2));
        self.push(cdf, TapeOp::NormCdf(a.id))
    }

    /// Executes the reverse-mode adjoint sweep starting from `output`, returning
    /// the vector of adjoints `∂output / ∂node_i` for every node on the tape.
    pub fn backward(&self, output: AdVar) -> Vec<f64> {
        let mut adj = vec![0.0; self.nodes.len()];
        if output.id >= self.nodes.len() {
            return adj;
        }
        adj[output.id] = 1.0;

        for i in (0..=output.id).rev() {
            let g = adj[i];
            if g == 0.0 {
                continue;
            }
            let node = self.nodes[i];
            match node.op {
                TapeOp::Leaf => {}
                TapeOp::Add(a, b) => {
                    adj[a] += g;
                    adj[b] += g;
                }
                TapeOp::Sub(a, b) => {
                    adj[a] += g;
                    adj[b] -= g;
                }
                TapeOp::Mul(a, b) => {
                    adj[a] += g * self.nodes[b].value;
                    adj[b] += g * self.nodes[a].value;
                }
                TapeOp::Div(a, b) => {
                    let bv = self.nodes[b].value;
                    adj[a] += g / bv;
                    adj[b] -= g * self.nodes[a].value / (bv * bv);
                }
                TapeOp::Scale(a, c) => {
                    adj[a] += g * c;
                }
                TapeOp::Exp(a) => {
                    adj[a] += g * node.value;
                }
                TapeOp::Ln(a) => {
                    adj[a] += g / self.nodes[a].value;
                }
                TapeOp::Sqrt(a) => {
                    adj[a] += g / (2.0 * node.value.max(1e-30));
                }
                TapeOp::Powf(a, p) => {
                    adj[a] += g * p * self.nodes[a].value.powf(p - 1.0);
                }
                TapeOp::MaxZero(a) => {
                    if self.nodes[a].value > 0.0 {
                        adj[a] += g;
                    }
                }
                TapeOp::NormCdf(a) => {
                    let x = self.nodes[a].value;
                    let pdf =
                        0.5 * FRAC_2_SQRT_PI / std::f64::consts::SQRT_2 * (-0.5 * x * x).exp();
                    adj[a] += g * pdf;
                }
            }
        }
        adj
    }
}

/// First-order European option sensitivities computed via reverse-mode AAD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AadGreeks {
    /// Option present value.
    pub price: f64,
    /// `∂V / ∂S`
    pub delta: f64,
    /// `∂V / ∂σ`
    pub vega: f64,
    /// `∂V / ∂r`
    pub rho: f64,
    /// `-∂V / ∂T` (calendar theta)
    pub theta: f64,
}

/// Computes exact Black-Scholes European call price and Greeks in a single
/// reverse-mode AAD sweep.
pub fn black_scholes_call_aad(
    spot: f64,
    strike: f64,
    rate: f64,
    vol: f64,
    maturity: f64,
) -> AadGreeks {
    let mut tape = Tape::with_capacity(32);
    let s = tape.var(spot);
    let k = tape.var(strike);
    let r = tape.var(rate);
    let sigma = tape.var(vol);
    let t = tape.var(maturity);

    let sqrt_t = tape.sqrt(t);
    let vol_sqrt_t = tape.mul(sigma, sqrt_t);
    let s_over_k = tape.div(s, k);
    let ln_sk = tape.ln(s_over_k);
    let sigma2 = tape.mul(sigma, sigma);
    let half_sigma2 = tape.scale(sigma2, 0.5);
    let r_plus_half = tape.add(r, half_sigma2);
    let drift_t = tape.mul(r_plus_half, t);
    let num = tape.add(ln_sk, drift_t);
    let d1 = tape.div(num, vol_sqrt_t);
    let d2 = tape.sub(d1, vol_sqrt_t);

    let nd1 = tape.norm_cdf(d1);
    let nd2 = tape.norm_cdf(d2);
    let rt = tape.mul(r, t);
    let neg_rt = tape.scale(rt, -1.0);
    let disc = tape.exp(neg_rt);
    let k_disc = tape.mul(k, disc);
    let term1 = tape.mul(s, nd1);
    let term2 = tape.mul(k_disc, nd2);
    let price = tape.sub(term1, term2);

    let adj = tape.backward(price);
    AadGreeks {
        price: price.value,
        delta: adj[s.id],
        vega: adj[sigma.id],
        rho: adj[r.id],
        theta: -adj[t.id],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_black_scholes_aad_matches_finite_difference() {
        let s = 100.0;
        let k = 100.0;
        let r = 0.05;
        let sigma = 0.2;
        let t = 1.0;

        let g = black_scholes_call_aad(s, k, r, sigma, t);
        let eps = 1e-6;

        let fd_delta = (black_scholes_call_aad(s + eps, k, r, sigma, t).price
            - black_scholes_call_aad(s - eps, k, r, sigma, t).price)
            / (2.0 * eps);
        let fd_vega = (black_scholes_call_aad(s, k, r, sigma + eps, t).price
            - black_scholes_call_aad(s, k, r, sigma - eps, t).price)
            / (2.0 * eps);
        let fd_rho = (black_scholes_call_aad(s, k, r + eps, sigma, t).price
            - black_scholes_call_aad(s, k, r - eps, sigma, t).price)
            / (2.0 * eps);

        assert!((g.price - 10.45058357).abs() < 1e-5);
        assert!((g.delta - fd_delta).abs() < 1e-6);
        assert!((g.vega - fd_vega).abs() < 1e-5);
        assert!((g.rho - fd_rho).abs() < 1e-5);
    }
}

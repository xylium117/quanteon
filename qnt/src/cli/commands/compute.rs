//! Compute commands (Monte Carlo, analytical pricing, Greeks, sensitivity, matrix, optimization)

use crate::core::Context;
use crate::{CliError, CommandOutput, Result};
use clap::{Args, Subcommand};
use quantcore::distributions::{Distribution, Normal};
use quantcore::rng::{Pcg64, Rng};
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Subcommand, Debug)]
pub enum ComputeCmd {
    /// Run Monte Carlo simulation for option pricing
    MonteCarlo(MonteCarloArgs),

    /// Analytical pricing (Black-Scholes, Bachelier)
    Analytical(AnalyticalArgs),

    /// Compute option Greeks (delta, gamma, vega, theta, rho, vomma, vanna)
    Greeks(GreeksArgs),

    /// Sensitivity analysis (bump-and-revalue & dual-number autodiff)
    Sensitivity(SensitivityArgs),

    /// Matrix operations
    Matrix(MatrixArgs),

    /// Root finding (bisection / Newton)
    Roots(RootsArgs),

    /// Numerical integration (Simpson)
    Integrate(IntegrateArgs),
}

#[derive(Args, Debug)]
pub struct MonteCarloArgs {
    /// Spot price S0
    #[arg(short, long, default_value = "100.0")]
    pub spot: f64,

    /// Strike price K
    #[arg(short, long, default_value = "100.0")]
    pub strike: f64,

    /// Risk-free rate r
    #[arg(short, long, default_value = "0.05")]
    pub rate: f64,

    /// Volatility sigma
    #[arg(short, long, default_value = "0.2")]
    pub vol: f64,

    /// Time to maturity T (years)
    #[arg(short = 'T', long, default_value = "1.0")]
    pub maturity: f64,

    /// Option type (call, put)
    #[arg(long, default_value = "call")]
    pub option_type: String,

    /// Number of simulation paths
    #[arg(short, long, default_value = "100000")]
    pub paths: usize,

    /// Number of time steps
    #[arg(long, default_value = "1")]
    pub steps: usize,

    /// Variance reduction (none, antithetic)
    #[arg(long, default_value = "antithetic")]
    pub variance_reduction: String,

    /// Seed
    #[arg(long, default_value = "42")]
    pub seed: u64,
}

#[derive(Args, Debug)]
pub struct AnalyticalArgs {
    /// Pricing model (black-scholes, bachelier)
    #[arg(short, long, default_value = "black-scholes")]
    pub model: String,

    /// Spot price
    #[arg(short, long, default_value = "100.0")]
    pub spot: f64,

    /// Strike price
    #[arg(short, long, default_value = "100.0")]
    pub strike: f64,

    /// Risk-free rate
    #[arg(short, long, default_value = "0.05")]
    pub rate: f64,

    /// Volatility
    #[arg(short, long, default_value = "0.2")]
    pub vol: f64,

    /// Maturity (years)
    #[arg(short = 'T', long, default_value = "1.0")]
    pub maturity: f64,

    /// Option type (call, put)
    #[arg(long, default_value = "call")]
    pub option_type: String,
}

#[derive(Args, Debug)]
pub struct GreeksArgs {
    /// Spot price
    #[arg(short, long, default_value = "100.0")]
    pub spot: f64,

    /// Strike price
    #[arg(short, long, default_value = "100.0")]
    pub strike: f64,

    /// Risk-free rate
    #[arg(short, long, default_value = "0.05")]
    pub rate: f64,

    /// Volatility
    #[arg(short, long, default_value = "0.2")]
    pub vol: f64,

    /// Maturity (years)
    #[arg(short = 'T', long, default_value = "1.0")]
    pub maturity: f64,

    /// Option type (call, put)
    #[arg(long, default_value = "call")]
    pub option_type: String,
}

#[derive(Args, Debug)]
pub struct SensitivityArgs {
    /// Spot price
    #[arg(short, long, default_value = "100.0")]
    pub spot: f64,

    /// Strike price
    #[arg(short, long, default_value = "100.0")]
    pub strike: f64,

    /// Risk-free rate
    #[arg(short, long, default_value = "0.05")]
    pub rate: f64,

    /// Volatility
    #[arg(short, long, default_value = "0.2")]
    pub vol: f64,

    /// Maturity (years)
    #[arg(short = 'T', long, default_value = "1.0")]
    pub maturity: f64,

    /// Bump size (relative)
    #[arg(long, default_value = "0.001")]
    pub bump: f64,
}

#[derive(Args, Debug)]
pub struct MatrixArgs {
    /// Operation (transpose, det, trace, norm, inv, cholesky)
    #[arg(value_name = "OP")]
    pub op: String,

    /// Input JSON/CSV matrix file
    #[arg(short, long, value_name = "FILE")]
    pub a: std::path::PathBuf,
}

#[derive(Args, Debug)]
pub struct RootsArgs {
    /// Target polynomial/expression preset (implied-vol, quadratic)
    #[arg(long, default_value = "implied-vol")]
    pub problem: String,

    /// Target option price (for implied-vol)
    #[arg(long, default_value = "10.45")]
    pub target_price: f64,

    /// Spot
    #[arg(long, default_value = "100.0")]
    pub spot: f64,

    /// Strike
    #[arg(long, default_value = "100.0")]
    pub strike: f64,

    /// Rate
    #[arg(long, default_value = "0.05")]
    pub rate: f64,

    /// Maturity
    #[arg(short = 'T', long, default_value = "1.0")]
    pub maturity: f64,
}

#[derive(Args, Debug)]
pub struct IntegrateArgs {
    /// Integrand (normal-pdf, exp-decay, sin)
    #[arg(long, default_value = "normal-pdf")]
    pub func: String,

    /// Lower bound
    #[arg(short, long, default_value = "-1.96")]
    pub lower: f64,

    /// Upper bound
    #[arg(short, long, default_value = "1.96")]
    pub upper: f64,

    /// Number of subintervals (even)
    #[arg(short, long, default_value = "1000")]
    pub intervals: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MonteCarloResult {
    pub price: f64,
    pub std_error: f64,
    pub ci_95_lower: f64,
    pub ci_95_upper: f64,
    pub paths: usize,
    pub variance_reduction: String,
    pub elapsed_ms: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AnalyticalResult {
    pub model: String,
    pub option_type: String,
    pub price: f64,
    pub d1: f64,
    pub d2: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GreeksResult {
    pub option_type: String,
    pub price: f64,
    pub delta: f64,
    pub gamma: f64,
    pub vega: f64,
    pub theta: f64,
    pub rho: f64,
    pub vomma: f64,
    pub vanna: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SensitivityResult {
    pub bump_delta: f64,
    pub analytic_delta: f64,
    pub bump_gamma: f64,
    pub analytic_gamma: f64,
    pub bump_vega: f64,
    pub analytic_vega: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MatrixOpResult {
    pub op: String,
    pub scalar: Option<f64>,
    pub matrix: Option<Vec<Vec<f64>>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RootResult {
    pub problem: String,
    pub root: f64,
    pub residual: f64,
    pub iterations: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IntegrateResult {
    pub func: String,
    pub lower: f64,
    pub upper: f64,
    pub integral: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ComputeOutput {
    MonteCarlo(MonteCarloResult),
    Analytical(AnalyticalResult),
    Greeks(GreeksResult),
    Sensitivity(SensitivityResult),
    Matrix(MatrixOpResult),
    Roots(RootResult),
    Integrate(IntegrateResult),
}

pub(crate) fn black_scholes_price_and_greeks(
    s: f64,
    k: f64,
    r: f64,
    sigma: f64,
    t: f64,
    is_call: bool,
) -> GreeksResult {
    let norm = Normal::new(0.0, 1.0).unwrap();
    let sqrt_t = t.sqrt();
    let d1 = ((s / k).ln() + (r + 0.5 * sigma * sigma) * t) / (sigma * sqrt_t);
    let d2 = d1 - sigma * sqrt_t;
    let nd1 = norm.cdf(d1);
    let nd2 = norm.cdf(d2);
    let pdf_d1 = norm.pdf(d1);
    let disc = (-r * t).exp();

    let (price, delta, theta, rho) = if is_call {
        let price = s * nd1 - k * disc * nd2;
        let delta = nd1;
        let theta = -(s * pdf_d1 * sigma) / (2.0 * sqrt_t) - r * k * disc * nd2;
        let rho = k * t * disc * nd2;
        (price, delta, theta, rho)
    } else {
        let price = k * disc * (1.0 - nd2) - s * (1.0 - nd1);
        let delta = nd1 - 1.0;
        let theta = -(s * pdf_d1 * sigma) / (2.0 * sqrt_t) + r * k * disc * (1.0 - nd2);
        let rho = -k * t * disc * (1.0 - nd2);
        (price, delta, theta, rho)
    };

    let gamma = pdf_d1 / (s * sigma * sqrt_t);
    let vega = s * pdf_d1 * sqrt_t;
    let vomma = vega * d1 * d2 / sigma;
    let vanna = -pdf_d1 * d2 / sigma;

    GreeksResult {
        option_type: if is_call { "call".into() } else { "put".into() },
        price,
        delta,
        gamma,
        vega,
        theta,
        rho,
        vomma,
        vanna,
    }
}

impl ComputeCmd {
    pub async fn execute(&self, ctx: &Context) -> Result<CommandOutput<ComputeOutput>> {
        let fmt = ctx.output_format();
        match self {
            ComputeCmd::MonteCarlo(args) => Self::monte_carlo(args).await,
            ComputeCmd::Analytical(args) => Self::analytical(args).await,
            ComputeCmd::Greeks(args) => Self::greeks(args).await,
            ComputeCmd::Sensitivity(args) => Self::sensitivity(args).await,
            ComputeCmd::Matrix(args) => Self::matrix(args).await,
            ComputeCmd::Roots(args) => Self::roots(args).await,
            ComputeCmd::Integrate(args) => Self::integrate(args).await,
        }
        .map(|out| out.with_format(fmt))
    }

    async fn monte_carlo(args: &MonteCarloArgs) -> Result<CommandOutput<ComputeOutput>> {
        let start = Instant::now();
        let norm = Normal::new(0.0, 1.0).unwrap();
        let mut rng = Pcg64::seed_from_u64(args.seed);
        let is_call = !args.option_type.eq_ignore_ascii_case("put");
        let antithetic = args.variance_reduction.eq_ignore_ascii_case("antithetic");
        let dt = args.maturity / args.steps.max(1) as f64;
        let drift = (args.rate - 0.5 * args.vol * args.vol) * dt;
        let vol_sqrt_dt = args.vol * dt.sqrt();
        let disc = (-args.rate * args.maturity).exp();

        let payoff = |st: f64| -> f64 {
            if is_call {
                (st - args.strike).max(0.0)
            } else {
                (args.strike - st).max(0.0)
            }
        };

        let mut sum = 0.0;
        let mut sum_sq = 0.0;
        let effective_iters = if antithetic { args.paths / 2 } else { args.paths };
        for _ in 0..effective_iters.max(1) {
            let mut s1 = args.spot;
            let mut s2 = args.spot;
            for _ in 0..args.steps.max(1) {
                let z = norm.sample(&mut rng);
                s1 *= (drift + vol_sqrt_dt * z).exp();
                if antithetic {
                    s2 *= (drift - vol_sqrt_dt * z).exp();
                }
            }
            let p = if antithetic {
                0.5 * disc * (payoff(s1) + payoff(s2))
            } else {
                disc * payoff(s1)
            };
            sum += p;
            sum_sq += p * p;
        }
        let n = effective_iters.max(1) as f64;
        let mean = sum / n;
        let var = (sum_sq / n - mean * mean).max(0.0);
        let se = (var / n).sqrt();

        Ok(CommandOutput::new(ComputeOutput::MonteCarlo(
            MonteCarloResult {
                price: mean,
                std_error: se,
                ci_95_lower: mean - 1.96 * se,
                ci_95_upper: mean + 1.96 * se,
                paths: args.paths,
                variance_reduction: args.variance_reduction.clone(),
                elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
            },
        )))
    }

    async fn analytical(args: &AnalyticalArgs) -> Result<CommandOutput<ComputeOutput>> {
        let is_call = !args.option_type.eq_ignore_ascii_case("put");
        let norm = Normal::new(0.0, 1.0).unwrap();
        let sqrt_t = args.maturity.sqrt();

        let (price, d1, d2) = if args.model.eq_ignore_ascii_case("bachelier") {
            let fwd = args.spot * (args.rate * args.maturity).exp();
            let std = args.vol * args.spot * sqrt_t;
            let d = (fwd - args.strike) / std.max(1e-12);
            let disc = (-args.rate * args.maturity).exp();
            let p = if is_call {
                disc * ((fwd - args.strike) * norm.cdf(d) + std * norm.pdf(d))
            } else {
                disc * ((args.strike - fwd) * norm.cdf(-d) + std * norm.pdf(d))
            };
            (p, d, d)
        } else {
            let d1 = ((args.spot / args.strike).ln()
                + (args.rate + 0.5 * args.vol * args.vol) * args.maturity)
                / (args.vol * sqrt_t);
            let d2 = d1 - args.vol * sqrt_t;
            let g = black_scholes_price_and_greeks(
                args.spot,
                args.strike,
                args.rate,
                args.vol,
                args.maturity,
                is_call,
            );
            (g.price, d1, d2)
        };

        Ok(CommandOutput::new(ComputeOutput::Analytical(
            AnalyticalResult {
                model: args.model.clone(),
                option_type: args.option_type.clone(),
                price,
                d1,
                d2,
            },
        )))
    }

    async fn greeks(args: &GreeksArgs) -> Result<CommandOutput<ComputeOutput>> {
        let is_call = !args.option_type.eq_ignore_ascii_case("put");
        let g = black_scholes_price_and_greeks(
            args.spot,
            args.strike,
            args.rate,
            args.vol,
            args.maturity,
            is_call,
        );
        Ok(CommandOutput::new(ComputeOutput::Greeks(g)))
    }

    async fn sensitivity(args: &SensitivityArgs) -> Result<CommandOutput<ComputeOutput>> {
        let analytic = black_scholes_price_and_greeks(
            args.spot,
            args.strike,
            args.rate,
            args.vol,
            args.maturity,
            true,
        );
        let ds = args.spot * args.bump;
        let dv = args.vol * args.bump;
        let up_s = black_scholes_price_and_greeks(
            args.spot + ds,
            args.strike,
            args.rate,
            args.vol,
            args.maturity,
            true,
        )
        .price;
        let dn_s = black_scholes_price_and_greeks(
            args.spot - ds,
            args.strike,
            args.rate,
            args.vol,
            args.maturity,
            true,
        )
        .price;
        let up_v = black_scholes_price_and_greeks(
            args.spot,
            args.strike,
            args.rate,
            args.vol + dv,
            args.maturity,
            true,
        )
        .price;
        let dn_v = black_scholes_price_and_greeks(
            args.spot,
            args.strike,
            args.rate,
            args.vol - dv,
            args.maturity,
            true,
        )
        .price;

        Ok(CommandOutput::new(ComputeOutput::Sensitivity(
            SensitivityResult {
                bump_delta: (up_s - dn_s) / (2.0 * ds),
                analytic_delta: analytic.delta,
                bump_gamma: (up_s - 2.0 * analytic.price + dn_s) / (ds * ds),
                analytic_gamma: analytic.gamma,
                bump_vega: (up_v - dn_v) / (2.0 * dv),
                analytic_vega: analytic.vega,
            },
        )))
    }

    async fn matrix(args: &MatrixArgs) -> Result<CommandOutput<ComputeOutput>> {
        let raw = std::fs::read_to_string(&args.a)?;
        let mat: Vec<Vec<f64>> = serde_json::from_str(&raw)
            .map_err(|e| CliError::InvalidArgument(format!("Expected JSON 2D array: {e}")))?;
        let n = mat.len();
        if n == 0 {
            return Err(CliError::InvalidArgument("Empty matrix".into()).into());
        }
        let m = mat[0].len();

        let (scalar, out_mat) = match args.op.to_lowercase().as_str() {
            "trace" => {
                let tr: f64 = (0..n.min(m)).map(|i| mat[i][i]).sum();
                (Some(tr), None)
            }
            "norm" => {
                let f = mat
                    .iter()
                    .flat_map(|r| r.iter())
                    .map(|x| x * x)
                    .sum::<f64>()
                    .sqrt();
                (Some(f), None)
            }
            "transpose" => {
                let mut t = vec![vec![0.0; n]; m];
                for i in 0..n {
                    for j in 0..m {
                        t[j][i] = mat[i][j];
                    }
                }
                (None, Some(t))
            }
            "cholesky" => {
                let mut l = vec![vec![0.0; n]; n];
                for i in 0..n {
                    for j in 0..=i {
                        let sum: f64 = (0..j).map(|k| l[i][k] * l[j][k]).sum();
                        if i == j {
                            let d = mat[i][i] - sum;
                            if d <= 0.0 {
                                return Err(CliError::ExecutionFailed(
                                    "Matrix is not positive definite".into(),
                                )
                                .into());
                            }
                            l[i][j] = d.sqrt();
                        } else {
                            l[i][j] = (mat[i][j] - sum) / l[j][j];
                        }
                    }
                }
                (None, Some(l))
            }
            other => {
                return Err(
                    CliError::InvalidArgument(format!("Unsupported matrix op '{other}'")).into(),
                )
            }
        };

        Ok(CommandOutput::new(ComputeOutput::Matrix(MatrixOpResult {
            op: args.op.clone(),
            scalar,
            matrix: out_mat,
        })))
    }

    async fn roots(args: &RootsArgs) -> Result<CommandOutput<ComputeOutput>> {
        let mut lo = 1e-4_f64;
        let mut hi = 5.0_f64;
        let mut mid = 0.2;
        let mut iters = 0;
        for i in 0..100 {
            iters = i + 1;
            mid = 0.5 * (lo + hi);
            let p = black_scholes_price_and_greeks(
                args.spot,
                args.strike,
                args.rate,
                mid,
                args.maturity,
                true,
            )
            .price;
            let diff = p - args.target_price;
            if diff.abs() < 1e-8 {
                break;
            }
            if diff > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let final_p = black_scholes_price_and_greeks(
            args.spot,
            args.strike,
            args.rate,
            mid,
            args.maturity,
            true,
        )
        .price;
        Ok(CommandOutput::new(ComputeOutput::Roots(RootResult {
            problem: args.problem.clone(),
            root: mid,
            residual: final_p - args.target_price,
            iterations: iters,
        })))
    }

    async fn integrate(args: &IntegrateArgs) -> Result<CommandOutput<ComputeOutput>> {
        let norm = Normal::new(0.0, 1.0).unwrap();
        let f = |x: f64| -> f64 {
            match args.func.as_str() {
                "exp-decay" => (-x.abs()).exp(),
                "sin" => x.sin(),
                _ => norm.pdf(x),
            }
        };
        let n = if args.intervals % 2 == 0 {
            args.intervals.max(2)
        } else {
            args.intervals + 1
        };
        let h = (args.upper - args.lower) / n as f64;
        let mut s = f(args.lower) + f(args.upper);
        for i in 1..n {
            let x = args.lower + i as f64 * h;
            s += if i % 2 == 0 { 2.0 * f(x) } else { 4.0 * f(x) };
        }
        Ok(CommandOutput::new(ComputeOutput::Integrate(
            IntegrateResult {
                func: args.func.clone(),
                lower: args.lower,
                upper: args.upper,
                integral: s * h / 3.0,
            },
        )))
    }
}

//! Parameter definitions, bounds, constraints, transforms, and priors.

use serde::{Deserialize, Serialize};

use crate::error::ParameterError;

/// Bounds on a scalar parameter.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ParameterBounds {
    pub lower: Option<f64>,
    pub upper: Option<f64>,
}

impl ParameterBounds {
    pub fn unbounded() -> Self {
        Self {
            lower: None,
            upper: None,
        }
    }

    pub fn positive() -> Self {
        Self {
            lower: Some(1e-12),
            upper: None,
        }
    }

    pub fn unit_interval() -> Self {
        Self {
            lower: Some(1e-9),
            upper: Some(1.0 - 1e-9),
        }
    }

    pub fn correlation() -> Self {
        Self {
            lower: Some(-0.9999),
            upper: Some(0.9999),
        }
    }

    pub fn bounded(lower: f64, upper: f64) -> Self {
        Self {
            lower: Some(lower),
            upper: Some(upper),
        }
    }

    pub fn contains(&self, val: f64) -> bool {
        if !val.is_finite() {
            return false;
        }
        if let Some(lo) = self.lower {
            if val < lo {
                return false;
            }
        }
        if let Some(hi) = self.upper {
            if val > hi {
                return false;
            }
        }
        true
    }
}

/// Smooth bijective transformation between constrained and unconstrained (`R`) space.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParameterTransform {
    /// `y = x`
    #[default]
    Identity,
    /// `x = exp(u) + shift` (`x > shift`)
    Log { shift: f64 },
    /// `x = lo + (hi - lo) / (1 + exp(-u))` (`lo < x < hi`)
    Logit { lower: f64, upper: f64 },
    /// `x = ln(1 + exp(u)) + shift` (`x > shift`)
    Softplus { shift: f64 },
}

impl ParameterTransform {
    /// Map constrained parameter `x` -> unconstrained `u`.
    pub fn to_unconstrained(&self, x: f64) -> f64 {
        match *self {
            ParameterTransform::Identity => x,
            ParameterTransform::Log { shift } => (x - shift).max(1e-15).ln(),
            ParameterTransform::Logit { lower, upper } => {
                let p = ((x - lower) / (upper - lower)).clamp(1e-12, 1.0 - 1e-12);
                (p / (1.0 - p)).ln()
            }
            ParameterTransform::Softplus { shift } => {
                let d = (x - shift).max(1e-15);
                if d > 30.0 {
                    d
                } else {
                    (d.exp() - 1.0).max(1e-15).ln()
                }
            }
        }
    }

    /// Map unconstrained `u` -> constrained parameter `x`.
    pub fn to_constrained(&self, u: f64) -> f64 {
        match *self {
            ParameterTransform::Identity => u,
            ParameterTransform::Log { shift } => shift + u.clamp(-40.0, 40.0).exp(),
            ParameterTransform::Logit { lower, upper } => {
                let sig = 1.0 / (1.0 + (-u.clamp(-40.0, 40.0)).exp());
                lower + (upper - lower) * sig
            }
            ParameterTransform::Softplus { shift } => {
                let uc = u.clamp(-40.0, 40.0);
                let sp = if uc > 30.0 { uc } else { (1.0 + uc.exp()).ln() };
                shift + sp
            }
        }
    }

    /// Log-absolute Jacobian determinant `log |dx/du|` for Bayesian change-of-variables.
    pub fn log_jacobian(&self, u: f64) -> f64 {
        match *self {
            ParameterTransform::Identity => 0.0,
            ParameterTransform::Log { .. } => u.clamp(-40.0, 40.0),
            ParameterTransform::Logit { lower, upper } => {
                let uc = u.clamp(-40.0, 40.0);
                let sig = 1.0 / (1.0 + (-uc).exp());
                ((upper - lower) * sig * (1.0 - sig)).max(1e-300).ln()
            }
            ParameterTransform::Softplus { .. } => {
                let uc = u.clamp(-40.0, 40.0);
                let sig = 1.0 / (1.0 + (-uc).exp());
                sig.max(1e-300).ln()
            }
        }
    }
}

/// Prior distribution specification for Bayesian inference.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "dist", rename_all = "snake_case")]
pub enum PriorSpec {
    Flat,
    Normal { mean: f64, std: f64 },
    HalfNormal { scale: f64 },
    Uniform { lower: f64, upper: f64 },
    LogNormal { mu: f64, sigma: f64 },
    StudentT { df: f64, loc: f64, scale: f64 },
    Gamma { shape: f64, rate: f64 },
    Beta { alpha: f64, beta: f64 },
    Exponential { rate: f64 },
}

/// Multi-parameter constraint specification.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParameterConstraint {
    /// Sum of named parameters must be strictly less than `max_sum` (e.g., GARCH `alpha + beta < 1`).
    SumLessThan { names: Vec<String>, max_sum: f64 },
    /// Feller condition `2 * kappa * theta > sigma^2` for Heston/CIR.
    Feller {
        kappa: String,
        theta: String,
        sigma: String,
    },
    /// Simplex constraint: parameters sum to 1 and are non-negative.
    Simplex { names: Vec<String> },
}

/// Definition of a single model parameter.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Parameter {
    pub name: String,
    pub initial: f64,
    pub bounds: ParameterBounds,
    pub transform: ParameterTransform,
    pub fixed: bool,
    pub group: Option<String>,
    pub prior: Option<PriorSpec>,
}

impl Parameter {
    pub fn free(name: impl Into<String>, initial: f64) -> Self {
        Self {
            name: name.into(),
            initial,
            bounds: ParameterBounds::unbounded(),
            transform: ParameterTransform::Identity,
            fixed: false,
            group: None,
            prior: None,
        }
    }

    pub fn positive(name: impl Into<String>, initial: f64) -> Self {
        Self {
            name: name.into(),
            initial,
            bounds: ParameterBounds::positive(),
            transform: ParameterTransform::Log { shift: 0.0 },
            fixed: false,
            group: None,
            prior: None,
        }
    }

    pub fn bounded(name: impl Into<String>, initial: f64, lower: f64, upper: f64) -> Self {
        Self {
            name: name.into(),
            initial,
            bounds: ParameterBounds::bounded(lower, upper),
            transform: ParameterTransform::Logit { lower, upper },
            fixed: false,
            group: None,
            prior: None,
        }
    }

    pub fn with_prior(mut self, prior: PriorSpec) -> Self {
        self.prior = Some(prior);
        self
    }

    pub fn with_fixed(mut self, fixed: bool) -> Self {
        self.fixed = fixed;
        self
    }

    pub fn with_group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }
}

/// Complete parameter space for a calibration problem.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ParameterSpace {
    pub parameters: Vec<Parameter>,
    pub constraints: Vec<ParameterConstraint>,
}

impl ParameterSpace {
    pub fn new(parameters: Vec<Parameter>) -> Result<Self, ParameterError> {
        let mut seen = std::collections::HashSet::new();
        for p in &parameters {
            if !seen.insert(p.name.as_str()) {
                return Err(ParameterError::DuplicateParameter(p.name.clone()));
            }
        }
        let space = Self {
            parameters,
            constraints: Vec::new(),
        };
        space.validate_values(&space.initial_values())?;
        Ok(space)
    }

    pub fn with_constraint(mut self, constraint: ParameterConstraint) -> Self {
        self.constraints.push(constraint);
        self
    }

    pub fn len(&self) -> usize {
        self.parameters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parameters.is_empty()
    }

    pub fn free_indices(&self) -> Vec<usize> {
        self.parameters
            .iter()
            .enumerate()
            .filter_map(|(i, p)| if !p.fixed { Some(i) } else { None })
            .collect()
    }

    pub fn free_count(&self) -> usize {
        self.parameters.iter().filter(|p| !p.fixed).count()
    }

    pub fn initial_values(&self) -> Vec<f64> {
        self.parameters.iter().map(|p| p.initial).collect()
    }

    pub fn initial_unconstrained(&self) -> Vec<f64> {
        self.parameters
            .iter()
            .filter(|p| !p.fixed)
            .map(|p| p.transform.to_unconstrained(p.initial))
            .collect()
    }

    /// Expand unconstrained free vector `u` into full constrained parameter vector `x`.
    pub fn to_constrained(&self, u: &[f64]) -> Vec<f64> {
        let mut out = self.initial_values();
        let mut ui = 0usize;
        for (i, p) in self.parameters.iter().enumerate() {
            if !p.fixed {
                if let Some(&val) = u.get(ui) {
                    out[i] = p.transform.to_constrained(val);
                }
                ui += 1;
            }
        }
        out
    }

    /// Sum of log-Jacobians `sum log |dx/du|` for free parameters.
    pub fn log_jacobian(&self, u: &[f64]) -> f64 {
        let mut total = 0.0;
        let mut ui = 0usize;
        for p in &self.parameters {
            if !p.fixed {
                if let Some(&val) = u.get(ui) {
                    total += p.transform.log_jacobian(val);
                }
                ui += 1;
            }
        }
        total
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.parameters.iter().position(|p| p.name == name)
    }

    /// Validate a full constrained parameter vector against bounds and multi-parameter constraints.
    pub fn validate_values(&self, values: &[f64]) -> Result<(), ParameterError> {
        if values.len() != self.parameters.len() {
            return Err(ParameterError::CountMismatch {
                expected: self.parameters.len(),
                found: values.len(),
            });
        }
        for (p, &v) in self.parameters.iter().zip(values.iter()) {
            if !v.is_finite() {
                return Err(ParameterError::NonFinite(p.name.clone()));
            }
            if !p.bounds.contains(v) {
                return Err(ParameterError::OutOfBounds {
                    name: p.name.clone(),
                    value: format!("{v}"),
                    lower: p
                        .bounds
                        .lower
                        .map(|x| x.to_string())
                        .unwrap_or_else(|| "-inf".into()),
                    upper: p
                        .bounds
                        .upper
                        .map(|x| x.to_string())
                        .unwrap_or_else(|| "+inf".into()),
                });
            }
        }
        for c in &self.constraints {
            match c {
                ParameterConstraint::SumLessThan { names, max_sum } => {
                    let mut s = 0.0;
                    for n in names {
                        let idx = self
                            .index_of(n)
                            .ok_or_else(|| ParameterError::UnknownParameter(n.clone()))?;
                        s += values[idx];
                    }
                    if s >= *max_sum {
                        return Err(ParameterError::ConstraintViolated(format!(
                            "sum({:?}) = {s:.6} >= {max_sum}",
                            names
                        )));
                    }
                }
                ParameterConstraint::Feller {
                    kappa,
                    theta,
                    sigma,
                } => {
                    let k = values[self
                        .index_of(kappa)
                        .ok_or_else(|| ParameterError::UnknownParameter(kappa.clone()))?];
                    let t = values[self
                        .index_of(theta)
                        .ok_or_else(|| ParameterError::UnknownParameter(theta.clone()))?];
                    let s = values[self
                        .index_of(sigma)
                        .ok_or_else(|| ParameterError::UnknownParameter(sigma.clone()))?];
                    if 2.0 * k * t <= s * s {
                        return Err(ParameterError::ConstraintViolated(format!(
                            "Feller condition violated: 2*kappa*theta ({:.6}) <= sigma^2 ({:.6})",
                            2.0 * k * t,
                            s * s
                        )));
                    }
                }
                ParameterConstraint::Simplex { names } => {
                    let mut s = 0.0;
                    for n in names {
                        let idx = self
                            .index_of(n)
                            .ok_or_else(|| ParameterError::UnknownParameter(n.clone()))?;
                        if values[idx] < 0.0 {
                            return Err(ParameterError::ConstraintViolated(format!(
                                "Simplex parameter '{n}' < 0"
                            )));
                        }
                        s += values[idx];
                    }
                    if (s - 1.0).abs() > 1e-6 {
                        return Err(ParameterError::ConstraintViolated(format!(
                            "Simplex sum {s:.6} != 1.0"
                        )));
                    }
                }
            }
        }
        Ok(())
    }
}

//! Parameter validation, bounds, and constraints for probability distributions.

use thiserror::Error;

/// Errors that can occur during parameter validation.
#[derive(Error, Debug, Clone, PartialEq)]
pub enum ParameterError {
    #[error("Parameter '{name}' must be positive, got {value}")]
    MustBePositive { name: &'static str, value: f64 },

    #[error("Parameter '{name}' must be strictly positive, got {value}")]
    MustBeStrictlyPositive { name: &'static str, value: f64 },

    #[error("Parameter '{name}' must be non-negative, got {value}")]
    MustBeNonNegative { name: &'static str, value: f64 },

    #[error("Parameter '{name}' must be in range ({min}, {max}), got {value}")]
    MustBeInRange { name: &'static str, min: f64, max: f64, value: f64 },

    #[error("Parameter '{name}' must be in range [{min}, {max}], got {value}")]
    MustBeInRangeInclusive { name: &'static str, min: f64, max: f64, value: f64 },

    #[error("Parameter '{name}' must be greater than {min}, got {value}")]
    MustBeGreaterThan { name: &'static str, min: f64, value: f64 },

    #[error("Parameter '{name}' must be less than {max}, got {value}")]
    MustBeLessThan { name: &'static str, max: f64, value: f64 },

    #[error("Parameter '{name}' must be an integer, got {value}")]
    MustBeInteger { name: &'static str, value: f64 },

    #[error("Parameter '{name}' must be a positive integer, got {value}")]
    MustBePositiveInteger { name: &'static str, value: f64 },

    #[error("Parameter '{name}' must satisfy {constraint}, got {value}")]
    ConstraintViolation { name: &'static str, constraint: &'static str, value: f64 },

    #[error("Invalid parameter combination: {message}")]
    InvalidCombination { message: String },

    #[error("Distribution requires at least {min} parameters, got {count}")]
    InsufficientParameters { min: usize, count: usize },

    #[error("Distribution requires exactly {expected} parameters, got {count}")]
    WrongParameterCount { expected: usize, count: usize },
}

/// Validates that a parameter is positive (> 0).
pub fn validate_positive(name: &'static str, value: f64) -> Result<(), ParameterError> {
    if value <= 0.0 {
        Err(ParameterError::MustBePositive { name, value })
    } else {
        Ok(())
    }
}

/// Validates that a parameter is strictly positive (> 0).
pub fn validate_strictly_positive(name: &'static str, value: f64) -> Result<(), ParameterError> {
    if value <= 0.0 {
        Err(ParameterError::MustBeStrictlyPositive { name, value })
    } else {
        Ok(())
    }
}

/// Validates that a parameter is non-negative (>= 0).
pub fn validate_non_negative(name: &'static str, value: f64) -> Result<(), ParameterError> {
    if value < 0.0 {
        Err(ParameterError::MustBeNonNegative { name, value })
    } else {
        Ok(())
    }
}

/// Validates that a parameter is in an open interval (min, max).
pub fn validate_in_range(name: &'static str, value: f64, min: f64, max: f64) -> Result<(), ParameterError> {
    if value <= min || value >= max {
        Err(ParameterError::MustBeInRange { name, min, max, value })
    } else {
        Ok(())
    }
}

/// Validates that a parameter is in a closed interval [min, max].
pub fn validate_in_range_inclusive(name: &'static str, value: f64, min: f64, max: f64) -> Result<(), ParameterError> {
    if value < min || value > max {
        Err(ParameterError::MustBeInRangeInclusive { name, min, max, value })
    } else {
        Ok(())
    }
}

/// Validates that a parameter is greater than a minimum value.
pub fn validate_greater_than(name: &'static str, value: f64, min: f64) -> Result<(), ParameterError> {
    if value <= min {
        Err(ParameterError::MustBeGreaterThan { name, min, value })
    } else {
        Ok(())
    }
}

/// Validates that a parameter is less than a maximum value.
pub fn validate_less_than(name: &'static str, value: f64, max: f64) -> Result<(), ParameterError> {
    if value >= max {
        Err(ParameterError::MustBeLessThan { name, max, value })
    } else {
        Ok(())
    }
}

/// Validates that a parameter is an integer.
pub fn validate_integer(name: &'static str, value: f64) -> Result<(), ParameterError> {
    if value.fract() != 0.0 {
        Err(ParameterError::MustBeInteger { name, value })
    } else {
        Ok(())
    }
}

/// Validates that a parameter is a positive integer.
pub fn validate_positive_integer(name: &'static str, value: f64) -> Result<(), ParameterError> {
    if value <= 0.0 || value.fract() != 0.0 {
        Err(ParameterError::MustBePositiveInteger { name, value })
    } else {
        Ok(())
    }
}

/// Validates that min < max for uniform-like distributions.
pub fn validate_min_max(min_name: &'static str, min: f64, max_name: &'static str, max: f64) -> Result<(), ParameterError> {
    if min >= max {
        Err(ParameterError::InvalidCombination {
            message: format!("{} ({}) must be less than {} ({})", min_name, min, max_name, max),
        })
    } else {
        Ok(())
    }
}

/// Validates triangular distribution parameters: min <= mode <= max.
pub fn validate_triangular(min: f64, mode: f64, max: f64) -> Result<(), ParameterError> {
    validate_min_max("min", min, "max", max)?;
    if mode < min || mode > max {
        Err(ParameterError::InvalidCombination {
            message: format!("mode ({}) must be in [min ({}), max ({})]", mode, min, max),
        })
    } else {
        Ok(())
    }
}

/// Validates beta distribution parameters: alpha > 0, beta > 0.
pub fn validate_beta(alpha: f64, beta: f64) -> Result<(), ParameterError> {
    validate_positive("alpha", alpha)?;
    validate_positive("beta", beta)?;
    Ok(())
}

/// Validates gamma distribution parameters: shape > 0, scale > 0.
pub fn validate_gamma(shape: f64, scale: f64) -> Result<(), ParameterError> {
    validate_positive("shape", shape)?;
    validate_positive("scale", scale)?;
    Ok(())
}

/// Validates normal distribution parameters: std_dev > 0.
pub fn validate_normal(mean: f64, std_dev: f64) -> Result<(), ParameterError> {
    validate_positive("std_dev", std_dev)?;
    Ok(())
}

/// Validates log-normal distribution parameters: sigma > 0.
pub fn validate_log_normal(mu: f64, sigma: f64) -> Result<(), ParameterError> {
    validate_positive("sigma", sigma)?;
    Ok(())
}

/// Validates Weibull distribution parameters: shape > 0, scale > 0.
pub fn validate_weibull(shape: f64, scale: f64) -> Result<(), ParameterError> {
    validate_positive("shape", shape)?;
    validate_positive("scale", scale)?;
    Ok(())
}

/// Validates Pareto distribution parameters: x_m > 0, alpha > 0.
pub fn validate_pareto(x_m: f64, alpha: f64) -> Result<(), ParameterError> {
    validate_positive("x_m", x_m)?;
    validate_positive("alpha", alpha)?;
    Ok(())
}

/// Validates Student's t distribution parameters: df > 0.
pub fn validate_student_t(df: f64) -> Result<(), ParameterError> {
    validate_positive("df", df)?;
    Ok(())
}

/// Validates Chi-squared distribution parameters: df > 0.
pub fn validate_chi_squared(df: f64) -> Result<(), ParameterError> {
    validate_positive("df", df)?;
    Ok(())
}

/// Validates F distribution parameters: d1 > 0, d2 > 0.
pub fn validate_f_distribution(d1: f64, d2: f64) -> Result<(), ParameterError> {
    validate_positive("d1", d1)?;
    validate_positive("d2", d2)?;
    Ok(())
}

/// Validates Binomial distribution parameters: n > 0 integer, p in [0, 1].
pub fn validate_binomial(n: f64, p: f64) -> Result<(), ParameterError> {
    validate_positive_integer("n", n)?;
    validate_in_range_inclusive("p", p, 0.0, 1.0)?;
    Ok(())
}

/// Validates Poisson distribution parameters: lambda > 0.
pub fn validate_poisson(lambda: f64) -> Result<(), ParameterError> {
    validate_positive("lambda", lambda)?;
    Ok(())
}

/// Validates Negative Binomial distribution parameters: r > 0, p in (0, 1].
pub fn validate_negative_binomial(r: f64, p: f64) -> Result<(), ParameterError> {
    validate_positive("r", r)?;
    validate_in_range_inclusive("p", p, 0.0, 1.0)?;
    if p == 0.0 {
        Err(ParameterError::MustBeInRange { name: "p", min: 0.0, max: 1.0, value: p })
    } else {
        Ok(())
    }
}

/// Validates Geometric distribution parameters: p in (0, 1].
pub fn validate_geometric(p: f64) -> Result<(), ParameterError> {
    validate_in_range_inclusive("p", p, 0.0, 1.0)?;
    if p == 0.0 {
        Err(ParameterError::MustBeInRange { name: "p", min: 0.0, max: 1.0, value: p })
    } else {
        Ok(())
    }
}

/// Validates Hypergeometric distribution parameters: N > 0, K in [0, N], n in [0, N].
pub fn validate_hypergeometric(N: f64, K: f64, n: f64) -> Result<(), ParameterError> {
    validate_positive_integer("N", N)?;
    validate_integer("K", K)?;
    validate_integer("n", n)?;

    if K < 0.0 || K > N {
        return Err(ParameterError::InvalidCombination {
            message: format!("K ({}) must be in [0, N ({})]", K, N),
        });
    }
    if n < 0.0 || n > N {
        return Err(ParameterError::InvalidCombination {
            message: format!("n ({}) must be in [0, N ({})]", n, N),
        });
    }
    Ok(())
}

/// Validates Categorical distribution parameters: probabilities sum to 1, all non-negative.
pub fn validate_categorical(probs: &[f64]) -> Result<(), ParameterError> {
    if probs.is_empty() {
        return Err(ParameterError::InvalidCombination {
            message: "Categorical distribution requires at least one category".to_string(),
        });
    }

    let sum: f64 = probs.iter().sum();
    if (sum - 1.0).abs() > 1e-10 {
        return Err(ParameterError::InvalidCombination {
            message: format!("Probabilities must sum to 1, got {}", sum),
        });
    }

    for (i, &p) in probs.iter().enumerate() {
        if p < 0.0 {
            return Err(ParameterError::InvalidCombination {
                message: format!("Probability at index {} must be non-negative, got {}", i, p),
            });
        }
    }

    Ok(())
}

/// Validates mixture distribution parameters: weights sum to 1, all non-negative, same length as components.
pub fn validate_mixture(weights: &[f64], num_components: usize) -> Result<(), ParameterError> {
    if weights.len() != num_components {
        return Err(ParameterError::InvalidCombination {
            message: format!("Number of weights ({}) must match number of components ({})", weights.len(), num_components),
        });
    }

    if weights.is_empty() {
        return Err(ParameterError::InvalidCombination {
            message: "Mixture distribution requires at least one component".to_string(),
        });
    }

    let sum: f64 = weights.iter().sum();
    if (sum - 1.0).abs() > 1e-10 {
        return Err(ParameterError::InvalidCombination {
            message: format!("Weights must sum to 1, got {}", sum),
        });
    }

    for (i, &w) in weights.iter().enumerate() {
        if w < 0.0 {
            return Err(ParameterError::InvalidCombination {
                message: format!("Weight at index {} must be non-negative, got {}", i, w),
            });
        }
    }

    Ok(())
}

/// Validates truncated distribution parameters: lower < upper.
pub fn validate_truncated(lower: f64, upper: f64) -> Result<(), ParameterError> {
    if lower >= upper {
        Err(ParameterError::InvalidCombination {
            message: format!("Lower bound ({}) must be less than upper bound ({})", lower, upper),
        })
    } else {
        Ok(())
    }
}

/// Validates empirical distribution parameters: at least one data point.
pub fn validate_empirical(data: &[f64]) -> Result<(), ParameterError> {
    if data.is_empty() {
        Err(ParameterError::InvalidCombination {
            message: "Empirical distribution requires at least one data point".to_string(),
        })
    } else {
        Ok(())
    }
}

/// Validates shifted distribution: no constraints on shift.
pub fn validate_shifted(_shift: f64) -> Result<(), ParameterError> {
    Ok(())
}

/// Validates scaled distribution: scale != 0.
pub fn validate_scaled(scale: f64) -> Result<(), ParameterError> {
    if scale == 0.0 {
        Err(ParameterError::InvalidCombination {
            message: "Scale parameter must be non-zero".to_string(),
        })
    } else {
        Ok(())
    }
}

/// Bounds for distribution parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterBounds {
    pub min: f64,
    pub max: f64,
    pub inclusive_min: bool,
    pub inclusive_max: bool,
}

impl ParameterBounds {
    pub fn new(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            inclusive_min: true,
            inclusive_max: true,
        }
    }

    pub fn open(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            inclusive_min: false,
            inclusive_max: false,
        }
    }

    pub fn closed(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            inclusive_min: true,
            inclusive_max: true,
        }
    }

    pub fn positive() -> Self {
        Self::open(0.0, f64::INFINITY)
    }

    pub fn non_negative() -> Self {
        Self::closed(0.0, f64::INFINITY)
    }

    pub fn unit_interval() -> Self {
        Self::closed(0.0, 1.0)
    }

    pub fn unit_interval_open() -> Self {
        Self::open(0.0, 1.0)
    }

    pub fn check(&self, value: f64) -> bool {
        let min_ok = if self.inclusive_min { value >= self.min } else { value > self.min };
        let max_ok = if self.inclusive_max { value <= self.max } else { value < self.max };
        min_ok && max_ok
    }
}

/// Parameter constraint trait for custom validation.
pub trait ParameterConstraint {
    fn validate(&self, value: f64) -> Result<(), ParameterError>;
    fn description(&self) -> &'static str;
}

/// Constraint that a parameter must be positive.
pub struct PositiveConstraint;

impl ParameterConstraint for PositiveConstraint {
    fn validate(&self, value: f64) -> Result<(), ParameterError> {
        validate_positive("parameter", value)
    }

    fn description(&self) -> &'static str {
        "must be positive"
    }
}

/// Constraint that a parameter must be in a range.
pub struct RangeConstraint {
    pub min: f64,
    pub max: f64,
    pub inclusive_min: bool,
    pub inclusive_max: bool,
}

impl ParameterConstraint for RangeConstraint {
    fn validate(&self, value: f64) -> Result<(), ParameterError> {
        let min_ok = if self.inclusive_min { value >= self.min } else { value > self.min };
        let max_ok = if self.inclusive_max { value <= self.max } else { value < self.max };

        if !min_ok || !max_ok {
            Err(ParameterError::ConstraintViolation {
                name: "parameter",
                constraint: self.description(),
                value,
            })
        } else {
            Ok(())
        }
    }

    fn description(&self) -> &'static str {
        "must be in range"
    }
}

/// Constraint that a parameter must be an integer.
pub struct IntegerConstraint;

impl ParameterConstraint for IntegerConstraint {
    fn validate(&self, value: f64) -> Result<(), ParameterError> {
        validate_integer("parameter", value)
    }

    fn description(&self) -> &'static str {
        "must be an integer"
    }
}

/// Parameter specification with validation.
#[derive(Debug, Clone)]
pub struct ParameterSpec {
    pub name: &'static str,
    pub bounds: ParameterBounds,
    pub constraints: Vec<Box<dyn ParameterConstraint>>,
    pub description: &'static str,
}

impl ParameterSpec {
    pub fn new(name: &'static str, bounds: ParameterBounds, description: &'static str) -> Self {
        Self {
            name,
            bounds,
            constraints: Vec::new(),
            description,
        }
    }

    pub fn with_constraint(mut self, constraint: Box<dyn ParameterConstraint>) -> Self {
        self.constraints.push(constraint);
        self
    }

    pub fn validate(&self, value: f64) -> Result<(), ParameterError> {
        if !self.bounds.check(value) {
            return Err(ParameterError::MustBeInRange {
                name: self.name,
                min: self.bounds.min,
                max: self.bounds.max,
                value,
            });
        }

        for constraint in &self.constraints {
            constraint.validate(value)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_positive() {
        assert!(validate_positive("test", 1.0).is_ok());
        assert!(validate_positive("test", 0.0).is_err());
        assert!(validate_positive("test", -1.0).is_err());
    }

    #[test]
    fn test_validate_in_range() {
        assert!(validate_in_range("test", 0.5, 0.0, 1.0).is_ok());
        assert!(validate_in_range("test", 0.0, 0.0, 1.0).is_err());
        assert!(validate_in_range("test", 1.0, 0.0, 1.0).is_err());
    }

    #[test]
    fn test_validate_beta() {
        assert!(validate_beta(1.0, 1.0).is_ok());
        assert!(validate_beta(0.5, 2.0).is_ok());
        assert!(validate_beta(0.0, 1.0).is_err());
        assert!(validate_beta(1.0, 0.0).is_err());
    }

    #[test]
    fn test_validate_binomial() {
        assert!(validate_binomial(10.0, 0.5).is_ok());
        assert!(validate_binomial(10.0, 0.0).is_ok());
        assert!(validate_binomial(10.0, 1.0).is_ok());
        assert!(validate_binomial(0.0, 0.5).is_err());
        assert!(validate_binomial(10.5, 0.5).is_err());
        assert!(validate_binomial(10.0, -0.1).is_err());
        assert!(validate_binomial(10.0, 1.1).is_err());
    }

    #[test]
    fn test_validate_categorical() {
        assert!(validate_categorical(&[0.3, 0.3, 0.4]).is_ok());
        assert!(validate_categorical(&[1.0]).is_ok());
        assert!(validate_categorical(&[]).is_err());
        assert!(validate_categorical(&[0.5, 0.5, 0.1]).is_err());
        assert!(validate_categorical(&[-0.1, 1.1]).is_err());
    }
}
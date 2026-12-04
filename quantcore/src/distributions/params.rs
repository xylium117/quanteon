//! Parameter validation utilities for probability distributions.
//!
//! This module provides types and functions for validating distribution parameters
//! and fitting data, ensuring numerical stability and correctness.

use crate::distributions::errors::{ParameterError, ParameterResult};

/// Trait for validating a single parameter value.
///
/// This trait provides a unified interface for parameter validation with
/// descriptive error messages.
pub trait ValidateParameter {
    /// Validate a parameter value.
    ///
    /// # Arguments
    /// * `name` - The name of the parameter (for error messages)
    /// * `value` - The value to validate
    ///
    /// # Returns
    /// * `Ok(())` if the value is valid
    /// * `Err(ParameterError)` if the value is invalid
    fn validate(&self, name: &'static str, value: f64) -> ParameterResult<()>;
}

/// Validator for strictly positive parameters (> 0).
///
/// Used for parameters like standard deviation, rate, scale, shape, etc.
/// that must be strictly greater than zero.
#[derive(Debug, Clone, Copy, Default)]
pub struct Positive;

impl ValidateParameter for Positive {
    fn validate(&self, name: &'static str, value: f64) -> ParameterResult<()> {
        if !value.is_finite() {
            return Err(ParameterError::NotFinite { name, value });
        }
        if value <= 0.0 {
            return Err(ParameterError::OutOfBounds {
                name,
                constraint: "> 0",
                value,
            });
        }
        Ok(())
    }
}

/// Validator for non-negative parameters (>= 0).
#[derive(Debug, Clone, Copy, Default)]
pub struct NonNegative;

impl ValidateParameter for NonNegative {
    fn validate(&self, name: &'static str, value: f64) -> ParameterResult<()> {
        if !value.is_finite() {
            return Err(ParameterError::NotFinite { name, value });
        }
        if value < 0.0 {
            return Err(ParameterError::OutOfBounds {
                name,
                constraint: ">= 0",
                value,
            });
        }
        Ok(())
    }
}

/// Validator for parameters in the unit interval (0, 1).
#[derive(Debug, Clone, Copy, Default)]
pub struct UnitInterval;

impl ValidateParameter for UnitInterval {
    fn validate(&self, name: &'static str, value: f64) -> ParameterResult<()> {
        if !value.is_finite() {
            return Err(ParameterError::NotFinite { name, value });
        }
        if !(0.0 < value && value < 1.0) {
            return Err(ParameterError::OutOfBounds {
                name,
                constraint: "in (0, 1)",
                value,
            });
        }
        Ok(())
    }
}

/// Validator for parameters in the closed unit interval [0, 1].
#[derive(Debug, Clone, Copy, Default)]
pub struct UnitIntervalClosed;

impl ValidateParameter for UnitIntervalClosed {
    fn validate(&self, name: &'static str, value: f64) -> ParameterResult<()> {
        if !value.is_finite() {
            return Err(ParameterError::NotFinite { name, value });
        }
        if !(0.0..=1.0).contains(&value) {
            return Err(ParameterError::OutOfBounds {
                name,
                constraint: "in [0, 1]",
                value,
            });
        }
        Ok(())
    }
}

/// Validator for integer parameters.
#[derive(Debug, Clone, Copy, Default)]
pub struct Integer;

impl ValidateParameter for Integer {
    fn validate(&self, name: &'static str, value: f64) -> ParameterResult<()> {
        if !value.is_finite() {
            return Err(ParameterError::NotFinite { name, value });
        }
        if value.fract() != 0.0 {
            return Err(ParameterError::NotInteger { name, value });
        }
        Ok(())
    }
}

/// Validator for positive integer parameters (> 0).
#[derive(Debug, Clone, Copy, Default)]
pub struct PositiveInteger;

impl ValidateParameter for PositiveInteger {
    fn validate(&self, name: &'static str, value: f64) -> ParameterResult<()> {
        if !value.is_finite() {
            return Err(ParameterError::NotFinite { name, value });
        }
        if value <= 0.0 || value.fract() != 0.0 {
            return Err(ParameterError::OutOfBounds {
                name,
                constraint: "positive integer",
                value,
            });
        }
        Ok(())
    }
}

/// Validate that the first value is strictly less than the second.
///
/// Used for ordered parameters like Uniform(min, max) where min < max.
///
/// # Arguments
/// * `name1` - Name of the first parameter
/// * `value1` - First value
/// * `name2` - Name of the second parameter
/// * `value2` - Second value
///
/// # Errors
/// Returns `ParameterError::InvalidCombination` if value1 >= value2 or if either is not finite.
pub fn validate_ordered(
    name1: &'static str,
    value1: f64,
    name2: &'static str,
    value2: f64,
) -> ParameterResult<()> {
    if !value1.is_finite() {
        return Err(ParameterError::NotFinite {
            name: name1,
            value: value1,
        });
    }
    if !value2.is_finite() {
        return Err(ParameterError::NotFinite {
            name: name2,
            value: value2,
        });
    }
    if value1 >= value2 {
        return Err(ParameterError::InvalidCombination {
            message: format!("{} ({}) must be < {} ({})", name1, value1, name2, value2),
        });
    }
    Ok(())
}

/// Validate that the first value is less than or equal to the second.
pub fn validate_ordered_inclusive(
    name1: &'static str,
    value1: f64,
    name2: &'static str,
    value2: f64,
) -> ParameterResult<()> {
    if !value1.is_finite() {
        return Err(ParameterError::NotFinite {
            name: name1,
            value: value1,
        });
    }
    if !value2.is_finite() {
        return Err(ParameterError::NotFinite {
            name: name2,
            value: value2,
        });
    }
    if value1 > value2 {
        return Err(ParameterError::InvalidCombination {
            message: format!("{} ({}) must be <= {} ({})", name1, value1, name2, value2),
        });
    }
    Ok(())
}

/// Validate data for distribution fitting.
///
/// Checks that the data slice has at least the minimum required number of samples,
/// all values are finite, and an optional predicate holds for all values.
///
/// # Arguments
/// * `data` - The data slice to validate
/// * `min_samples` - Minimum number of samples required
/// * `predicate` - Optional predicate that each value must satisfy
///
/// # Errors
/// Returns `ParameterError::InsufficientData` if data is too short,
/// `ParameterError::NotFinite` if any value is NaN or infinite,
/// or `ParameterError::UnsupportedData` if the predicate fails.
pub fn validate_fit_data(
    data: &[f64],
    min_samples: usize,
    predicate: Option<&dyn Fn(f64) -> bool>,
) -> ParameterResult<()> {
    if data.len() < min_samples {
        return Err(ParameterError::InsufficientData {
            min: min_samples,
            actual: data.len(),
        });
    }

    for &x in data.iter() {
        if !x.is_finite() {
            return Err(ParameterError::NotFinite {
                name: "data",
                value: x,
            });
        }
        if let Some(pred) = predicate {
            if !pred(x) {
                return Err(ParameterError::UnsupportedData {
                    message: format!("data value {} is outside distribution support", x),
                });
            }
        }
    }

    Ok(())
}

/// Validate that all values in a slice are finite.
pub fn validate_finite(data: &[f64], name: &'static str) -> ParameterResult<()> {
    for &x in data.iter() {
        if !x.is_finite() {
            return Err(ParameterError::NotFinite { name, value: x });
        }
    }
    Ok(())
}

/// Validate multiple parameters at once, collecting all errors.
///
/// Useful for validating several parameters together and reporting all errors
/// rather than stopping at the first one.
pub fn validate_all(
    validations: &[(&'static str, f64, &dyn ValidateParameter)],
) -> ParameterResult<()> {
    let mut errors = Vec::new();
    for (name, value, validator) in validations {
        if let Err(e) = validator.validate(name, *value) {
            errors.push(e);
        }
    }
    if errors.is_empty() {
        Ok(())
    } else if errors.len() == 1 {
        Err(errors.into_iter().next().unwrap())
    } else {
        Err(ParameterError::Multiple {
            message: errors
                .into_iter()
                .map(|e| e.to_string())
                .collect::<Vec<_>>()
                .join("; "),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::distributions::errors::ParameterError;

    #[test]
    fn test_positive_validator() {
        let validator = Positive;
        assert!(validator.validate("test", 1.0).is_ok());
        assert!(validator.validate("test", 0.0001).is_ok());
        assert!(validator.validate("test", 0.0).is_err());
        assert!(validator.validate("test", -1.0).is_err());
        assert!(validator.validate("test", f64::NAN).is_err());
        assert!(validator.validate("test", f64::INFINITY).is_err());
    }

    #[test]
    fn test_non_negative_validator() {
        let validator = NonNegative;
        assert!(validator.validate("test", 0.0).is_ok());
        assert!(validator.validate("test", 1.0).is_ok());
        assert!(validator.validate("test", -0.1).is_err());
    }

    #[test]
    fn test_unit_interval_validator() {
        let validator = UnitInterval;
        assert!(validator.validate("test", 0.5).is_ok());
        assert!(validator.validate("test", 0.001).is_ok());
        assert!(validator.validate("test", 0.999).is_ok());
        assert!(validator.validate("test", 0.0).is_err());
        assert!(validator.validate("test", 1.0).is_err());
        assert!(validator.validate("test", -0.1).is_err());
        assert!(validator.validate("test", 1.1).is_err());
    }

    #[test]
    fn test_unit_interval_closed_validator() {
        let validator = UnitIntervalClosed;
        assert!(validator.validate("test", 0.0).is_ok());
        assert!(validator.validate("test", 1.0).is_ok());
        assert!(validator.validate("test", 0.5).is_ok());
        assert!(validator.validate("test", -0.1).is_err());
        assert!(validator.validate("test", 1.1).is_err());
    }

    #[test]
    fn test_integer_validator() {
        let validator = Integer;
        assert!(validator.validate("test", 1.0).is_ok());
        assert!(validator.validate("test", 0.0).is_ok());
        assert!(validator.validate("test", -5.0).is_ok());
        assert!(validator.validate("test", 1.5).is_err());
        assert!(validator.validate("test", f64::NAN).is_err());
    }

    #[test]
    fn test_positive_integer_validator() {
        let validator = PositiveInteger;
        assert!(validator.validate("test", 1.0).is_ok());
        assert!(validator.validate("test", 100.0).is_ok());
        assert!(validator.validate("test", 0.0).is_err());
        assert!(validator.validate("test", -1.0).is_err());
        assert!(validator.validate("test", 1.5).is_err());
    }

    #[test]
    fn test_validate_ordered() {
        assert!(validate_ordered("min", 0.0, "max", 1.0).is_ok());
        assert!(validate_ordered("min", -5.0, "max", 5.0).is_ok());
        assert!(validate_ordered("min", 1.0, "max", 1.0).is_err());
        assert!(validate_ordered("min", 2.0, "max", 1.0).is_err());
        assert!(validate_ordered("min", f64::NAN, "max", 1.0).is_err());
        assert!(validate_ordered("min", 0.0, "max", f64::INFINITY).is_err());
    }

    #[test]
    fn test_validate_ordered_inclusive() {
        assert!(validate_ordered_inclusive("min", 0.0, "max", 1.0).is_ok());
        assert!(validate_ordered_inclusive("min", 1.0, "max", 1.0).is_ok());
        assert!(validate_ordered_inclusive("min", 2.0, "max", 1.0).is_err());
    }

    #[test]
    fn test_validate_fit_data() {
        // Valid data
        assert!(validate_fit_data(&[1.0, 2.0, 3.0], 2, None).is_ok());

        // Too few samples
        assert!(validate_fit_data(&[1.0], 2, None).is_err());

        // NaN in data
        assert!(validate_fit_data(&[1.0, f64::NAN, 3.0], 2, None).is_err());

        // Infinite in data
        assert!(validate_fit_data(&[1.0, f64::INFINITY, 3.0], 2, None).is_err());

        // Predicate check
        let pred = |x: f64| x > 0.0;
        assert!(validate_fit_data(&[1.0, 2.0, 3.0], 2, Some(&pred)).is_ok());
        assert!(validate_fit_data(&[1.0, -2.0, 3.0], 2, Some(&pred)).is_err());
    }

    #[test]
    fn test_validate_finite() {
        assert!(validate_finite(&[1.0, 2.0, 3.0], "test").is_ok());
        assert!(validate_finite(&[1.0, f64::NAN, 3.0], "test").is_err());
        assert!(validate_finite(&[1.0, f64::INFINITY, 3.0], "test").is_err());
    }

    #[test]
    fn test_validate_all() {
        let validations = [
            ("a", 1.0, &Positive as &dyn ValidateParameter),
            ("b", 2.0, &Positive as &dyn ValidateParameter),
        ];
        assert!(validate_all(&validations).is_ok());

        let validations = [
            ("a", -1.0, &Positive as &dyn ValidateParameter),
            ("b", -2.0, &Positive as &dyn ValidateParameter),
        ];
        let result = validate_all(&validations);
        assert!(result.is_err());
        match result {
            Err(ParameterError::Multiple { message }) => {
                assert!(message.contains("a"));
                assert!(message.contains("b"));
            }
            _ => panic!("Expected Multiple error"),
        }
    }
}

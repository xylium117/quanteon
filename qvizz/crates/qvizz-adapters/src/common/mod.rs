//! Shared validation and conversion helpers for `qvizz-adapters`.

use qvizz_core::error::AdapterError;

/// Validate that a slice is non-empty.
pub fn ensure_non_empty<T>(slice: &[T], name: &str) -> Result<(), AdapterError> {
    if slice.is_empty() {
        return Err(AdapterError::InvalidSource(format!(
            "'{name}' cannot be empty"
        )));
    }
    Ok(())
}

/// Validate that two slices have identical length.
pub fn ensure_same_len<A, B>(
    a: &[A],
    b: &[B],
    label_a: &str,
    label_b: &str,
) -> Result<(), AdapterError> {
    if a.len() != b.len() {
        return Err(AdapterError::InvalidSource(format!(
            "Length mismatch between '{label_a}' ({}) and '{label_b}' ({})",
            a.len(),
            b.len()
        )));
    }
    Ok(())
}

/// Validate that at least one finite value exists in `values`.
pub fn ensure_has_finite(values: &[f64], name: &str) -> Result<(), AdapterError> {
    ensure_non_empty(values, name)?;
    if !values.iter().any(|v| v.is_finite()) {
        return Err(AdapterError::InvalidSource(format!(
            "'{name}' contains no finite values"
        )));
    }
    Ok(())
}

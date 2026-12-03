//! Shared backend helpers: XML escaping, fallback resolution, and capability checks.

use qvizz_core::backend::{Backend, BackendKind, BackendSelection, FallbackPolicy};
use qvizz_core::chart::RenderSpec;
use qvizz_core::error::BackendError;
use qvizz_core::registry::BackendRegistry;

/// Escape special XML/HTML characters for safe SVG and HTML text rendering.
pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Resolve a backend from `registry` applying [`FallbackPolicy`] explicitly.
pub fn resolve_backend<'a>(
    registry: &'a BackendRegistry,
    requested: BackendKind,
    spec: &RenderSpec,
    policy: &FallbackPolicy,
) -> Result<(&'a dyn Backend, BackendSelection), BackendError> {
    if let Ok(b) = registry.get(requested) {
        if b.validate_spec(spec).is_ok() {
            return Ok((
                b.as_ref(),
                BackendSelection {
                    requested,
                    selected: requested,
                    fallback_reason: None,
                },
            ));
        }
    }

    match policy {
        FallbackPolicy::Strict => Err(BackendError::Unavailable(format!(
            "Requested backend '{}' is unavailable or does not support '{}'",
            requested.as_str(),
            spec.chart_type.as_str()
        ))),
        FallbackPolicy::FallbackChain(chain) => {
            for &candidate in chain {
                if let Ok(b) = registry.get(candidate) {
                    if b.validate_spec(spec).is_ok() {
                        return Ok((
                            b.as_ref(),
                            BackendSelection {
                                requested,
                                selected: candidate,
                                fallback_reason: Some(format!(
                                    "Requested backend '{}' unavailable or unsupported for '{}'; fell back to '{}'",
                                    requested.as_str(),
                                    spec.chart_type.as_str(),
                                    candidate.as_str()
                                )),
                            },
                        ));
                    }
                }
            }
            Err(BackendError::FallbackFailed(format!(
                "No fallback backend in chain could render '{}'",
                spec.chart_type.as_str()
            )))
        }
    }
}

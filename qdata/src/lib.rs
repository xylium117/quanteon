//! Quanteon Data Ingestion Layer
//!
//! Market data providers, time-series storage, validation, and unified data access.

pub mod config;
pub mod error;
pub mod providers;
pub mod storage;
pub mod types;
pub mod validation;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_structure() {
        // Verify modules compile
    }
}
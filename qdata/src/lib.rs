//! QData - Market data ingestion layer
//!
//! Provides unified access to market data from multiple providers with
//! built-in validation, storage, and caching.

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
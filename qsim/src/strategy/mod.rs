//! Strategy framework for backtesting

pub mod examples;
pub mod position_sizing;
pub mod risk_management;

use crate::engine::parallel::ParameterSweep;
use crate::types::*;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Strategy factory trait for creating parameterized strategies
pub trait StrategyFactory: Send + Sync {
    fn create(&self, params: &HashMap<String, f64>) -> Box<dyn Strategy>;
    fn param_space(&self) -> Vec<ParameterSweep>;
    fn name(&self) -> &str;
}

/// Base strategy with common functionality
pub struct BaseStrategy {
    parameters: HashMap<String, f64>,
    position_sizer: Option<Box<dyn PositionSizer>>,
    risk_manager: Option<Box<dyn RiskManager>>,
}

impl BaseStrategy {
    pub fn new(_name: String) -> Self {
        Self {
            parameters: HashMap::new(),
            position_sizer: None,
            risk_manager: None,
        }
    }

    pub fn with_param(mut self, key: String, value: f64) -> Self {
        self.parameters.insert(key, value);
        self
    }

    pub fn with_position_sizer(mut self, sizer: Box<dyn PositionSizer>) -> Self {
        self.position_sizer = Some(sizer);
        self
    }

    pub fn with_risk_manager(mut self, manager: Box<dyn RiskManager>) -> Self {
        self.risk_manager = Some(manager);
        self
    }

    pub fn get_param(&self, key: &str) -> Option<f64> {
        self.parameters.get(key).copied()
    }

    pub fn set_param(&mut self, key: String, value: f64) {
        self.parameters.insert(key, value);
    }

    /// Calculate position size using position sizer
    pub fn calculate_position_size(
        &self,
        signal: &StrategySignal,
        portfolio: &PortfolioState,
        price: f64,
    ) -> f64 {
        if let Some(ref sizer) = self.position_sizer {
            sizer.size_position(signal, portfolio, price, &self.parameters)
        } else {
            // Default: fixed fractional (1% of equity)
            portfolio.total_value * 0.01 / price
        }
    }

    /// Apply risk management to orders
    pub fn apply_risk_management(&self, orders: &mut Vec<Order>, portfolio: &PortfolioState) {
        if let Some(ref manager) = self.risk_manager {
            manager.filter_orders(orders, portfolio, &self.parameters);
        }
    }
}

/// Strategy signal for order generation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategySignal {
    pub timestamp: DateTime<Utc>,
    pub symbol: String,
    pub signal_type: SignalType,
    pub strength: f64,
    pub target_weight: Option<f64>,
    pub target_price: Option<f64>,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignalType {
    Buy,
    Sell,
    CloseLong,
    CloseShort,
    Rebalance,
    StopLoss,
    TakeProfit,
    Custom,
}

/// Position sizing trait
pub trait PositionSizer: Send + Sync {
    fn size_position(
        &self,
        signal: &StrategySignal,
        portfolio: &PortfolioState,
        price: f64,
        params: &HashMap<String, f64>,
    ) -> f64;
}

/// Risk management trait
pub trait RiskManager: Send + Sync {
    fn filter_orders(
        &self,
        orders: &mut Vec<Order>,
        portfolio: &PortfolioState,
        params: &HashMap<String, f64>,
    );
}

/// Factory for creating strategies from configuration
pub struct StrategyFactoryRegistry {
    factories: HashMap<String, Box<dyn StrategyFactory>>,
}

impl StrategyFactoryRegistry {
    pub fn new() -> Self {
        Self {
            factories: HashMap::new(),
        }
    }

    pub fn register(&mut self, name: String, factory: Box<dyn StrategyFactory>) {
        self.factories.insert(name, factory);
    }

    pub fn create(&self, name: &str, params: &HashMap<String, f64>) -> Option<Box<dyn Strategy>> {
        self.factories.get(name).map(|f| f.create(params))
    }

    pub fn get_factory(&self, name: &str) -> Option<&dyn StrategyFactory> {
        self.factories.get(name).map(|f| f.as_ref())
    }

    pub fn list_strategies(&self) -> Vec<String> {
        self.factories.keys().cloned().collect()
    }
}

impl Default for StrategyFactoryRegistry {
    fn default() -> Self {
        let mut registry = Self::new();

        // Register built-in strategies
        registry.register(
            "momentum".to_string(),
            Box::new(examples::MomentumStrategyFactory),
        );
        registry.register(
            "mean_reversion".to_string(),
            Box::new(examples::MeanReversionStrategyFactory),
        );
        registry.register(
            "trend_following".to_string(),
            Box::new(examples::TrendFollowingStrategyFactory),
        );

        registry
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base_strategy() {
        let strategy = BaseStrategy::new("test".to_string())
            .with_param("lookback".to_string(), 20.0)
            .with_param("threshold".to_string(), 2.0);

        assert_eq!(strategy.get_param("lookback"), Some(20.0));
        assert_eq!(strategy.get_param("threshold"), Some(2.0));
    }

    #[test]
    fn test_registry() {
        let registry = StrategyFactoryRegistry::default();
        let strategies = registry.list_strategies();
        assert!(strategies.contains(&"momentum".to_string()));
        assert!(strategies.contains(&"mean_reversion".to_string()));
        assert!(strategies.contains(&"trend_following".to_string()));
    }
}

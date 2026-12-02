//! Risk management for strategies

use crate::strategy::RiskManager;
use crate::types::{Order, OrderType, PortfolioState, Side};
use std::collections::HashMap;

/// Stop loss risk manager
pub struct StopLossManager {
    pub stop_loss_pct: f64,
    pub trailing: bool,
    pub trail_pct: f64,
}

impl StopLossManager {
    pub fn new(stop_loss_pct: f64) -> Self {
        Self {
            stop_loss_pct: stop_loss_pct.clamp(0.0, 1.0),
            trailing: false,
            trail_pct: 0.0,
        }
    }

    pub fn trailing(mut self, trail_pct: f64) -> Self {
        self.trailing = true;
        self.trail_pct = trail_pct.clamp(0.0, 1.0);
        self
    }
}

impl RiskManager for StopLossManager {
    fn filter_orders(
        &self,
        orders: &mut Vec<Order>,
        portfolio: &PortfolioState,
        _params: &HashMap<String, f64>,
    ) {
        for order in orders.iter_mut() {
            if let Some(position) = portfolio.positions.get(&order.symbol) {
                let stop_price = if position.is_long() {
                    position.avg_cost * (1.0 - self.stop_loss_pct)
                } else if position.is_short() {
                    position.avg_cost * (1.0 + self.stop_loss_pct)
                } else {
                    continue;
                };

                // Check if order would trigger stop loss
                let would_trigger = match order.side {
                    Side::Sell if position.is_long() => {
                        order.order_type.is_market_or_limit_below(stop_price)
                    }
                    Side::Buy if position.is_short() => {
                        order.order_type.is_market_or_limit_above(stop_price)
                    }
                    _ => false,
                };

                if would_trigger {
                    // Convert to stop loss order
                    order.order_type = OrderType::Stop { price: stop_price };
                }
            }
        }
    }
}

/// Take profit risk manager
pub struct TakeProfitManager {
    pub take_profit_pct: f64,
}

impl TakeProfitManager {
    pub fn new(take_profit_pct: f64) -> Self {
        Self {
            take_profit_pct: take_profit_pct.clamp(0.0, 10.0),
        }
    }
}

impl RiskManager for TakeProfitManager {
    fn filter_orders(
        &self,
        orders: &mut Vec<Order>,
        portfolio: &PortfolioState,
        _params: &HashMap<String, f64>,
    ) {
        for order in orders.iter_mut() {
            if let Some(position) = portfolio.positions.get(&order.symbol) {
                let target_price = if position.is_long() {
                    position.avg_cost * (1.0 + self.take_profit_pct)
                } else if position.is_short() {
                    position.avg_cost * (1.0 - self.take_profit_pct)
                } else {
                    continue;
                };

                let would_trigger = match order.side {
                    Side::Sell if position.is_long() => {
                        order.order_type.is_market_or_limit_above(target_price)
                    }
                    Side::Buy if position.is_short() => {
                        order.order_type.is_market_or_limit_below(target_price)
                    }
                    _ => false,
                };

                if would_trigger {
                    order.order_type = OrderType::Limit {
                        price: target_price,
                    };
                }
            }
        }
    }
}

/// Maximum position size risk manager
pub struct MaxPositionManager {
    pub max_position_pct: f64,
    pub max_sector_pct: f64,
    pub sector_map: HashMap<String, String>,
}

impl MaxPositionManager {
    pub fn new(max_position_pct: f64) -> Self {
        Self {
            max_position_pct: max_position_pct.clamp(0.0, 1.0),
            max_sector_pct: 1.0,
            sector_map: HashMap::new(),
        }
    }

    pub fn with_sector_limit(mut self, max_sector_pct: f64) -> Self {
        self.max_sector_pct = max_sector_pct.clamp(0.0, 1.0);
        self
    }

    pub fn with_sector_map(mut self, map: HashMap<String, String>) -> Self {
        self.sector_map = map;
        self
    }
}

impl RiskManager for MaxPositionManager {
    fn filter_orders(
        &self,
        orders: &mut Vec<Order>,
        portfolio: &PortfolioState,
        _params: &HashMap<String, f64>,
    ) {
        let total_value = portfolio.total_value.max(1.0);

        // Calculate current sector exposures
        let mut sector_exposure: HashMap<String, f64> = HashMap::new();
        for (symbol, position) in &portfolio.positions {
            if let Some(sector) = self.sector_map.get(symbol) {
                *sector_exposure.entry(sector.clone()).or_insert(0.0) +=
                    position.market_value.abs();
            }
        }

        for order in orders.iter_mut() {
            let order_value = order.remaining_quantity()
                * portfolio
                    .positions
                    .get(&order.symbol)
                    .map(|p| p.last_price)
                    .unwrap_or(100.0);
            let projected_pct = order_value / total_value;

            // Check position limit
            if let Some(position) = portfolio.positions.get(&order.symbol) {
                let _current_pct = position.market_value.abs() / total_value;
                let side_mult = match order.side {
                    Side::Buy => 1.0,
                    Side::Sell => -1.0,
                };
                let projected_position_pct =
                    (position.quantity + side_mult * order.remaining_quantity()).abs()
                        * position.last_price
                        / total_value;

                if projected_position_pct > self.max_position_pct {
                    // Reduce order size
                    let max_qty =
                        (self.max_position_pct * total_value / position.last_price).floor();
                    let current_qty = position.quantity.abs();
                    let available = (max_qty - current_qty).max(0.0);
                    order.quantity = available.min(order.quantity);
                }
            } else if projected_pct > self.max_position_pct {
                // New position - check limit
                let max_qty = (self.max_position_pct * total_value
                    / portfolio
                        .positions
                        .get(&order.symbol)
                        .map(|p| p.last_price)
                        .unwrap_or(100.0))
                .floor();
                order.quantity = order.quantity.min(max_qty);
            }

            // Check sector limit
            if let Some(sector) = self.sector_map.get(&order.symbol) {
                let current_sector = sector_exposure.get(sector).copied().unwrap_or(0.0);
                let projected_sector = (current_sector + order_value) / total_value;

                if projected_sector > self.max_sector_pct {
                    let available = (self.max_sector_pct * total_value - current_sector).max(0.0);
                    let max_qty = (available
                        / portfolio
                            .positions
                            .get(&order.symbol)
                            .map(|p| p.last_price)
                            .unwrap_or(100.0))
                    .floor();
                    order.quantity = order.quantity.min(max_qty);
                }
            }
        }

        // Remove zero-quantity orders
        orders.retain(|o| o.quantity > 0.0);
    }
}

/// Drawdown control risk manager
pub struct DrawdownManager {
    pub max_drawdown_pct: f64,
    pub reduce_at_pct: f64, // Start reducing position at this drawdown
    pub stop_at_pct: f64,   // Stop trading at this drawdown
}

impl DrawdownManager {
    pub fn new(max_drawdown_pct: f64) -> Self {
        Self {
            max_drawdown_pct: max_drawdown_pct.clamp(0.0, 1.0),
            reduce_at_pct: max_drawdown_pct * 0.5,
            stop_at_pct: max_drawdown_pct * 0.8,
        }
    }

    pub fn with_thresholds(mut self, reduce_at: f64, stop_at: f64) -> Self {
        self.reduce_at_pct = reduce_at.clamp(0.0, 1.0);
        self.stop_at_pct = stop_at.clamp(0.0, 1.0);
        self
    }
}

impl RiskManager for DrawdownManager {
    fn filter_orders(
        &self,
        orders: &mut Vec<Order>,
        portfolio: &PortfolioState,
        _params: &HashMap<String, f64>,
    ) {
        let current_dd = portfolio.total_pnl / portfolio.total_value.max(1.0);

        if current_dd < -self.stop_at_pct {
            // Stop all new trades
            orders.clear();
            return;
        }

        if current_dd < -self.reduce_at_pct {
            // Reduce position sizes proportionally
            let reduction = 1.0
                - (current_dd.abs() - self.reduce_at_pct) / (self.stop_at_pct - self.reduce_at_pct);
            for order in orders.iter_mut() {
                order.quantity *= reduction.max(0.0);
            }
            orders.retain(|o| o.quantity > 0.0);
        }
    }
}

/// Correlation risk manager - limit correlated positions
pub struct CorrelationManager {
    pub max_correlation: f64,
    pub lookback_days: usize,
    pub correlation_matrix: HashMap<(String, String), f64>,
}

impl CorrelationManager {
    pub fn new(max_correlation: f64) -> Self {
        Self {
            max_correlation: max_correlation.clamp(-1.0, 1.0),
            lookback_days: 60,
            correlation_matrix: HashMap::new(),
        }
    }

    pub fn with_correlations(mut self, matrix: HashMap<(String, String), f64>) -> Self {
        self.correlation_matrix = matrix;
        self
    }
}

impl RiskManager for CorrelationManager {
    fn filter_orders(
        &self,
        orders: &mut Vec<Order>,
        portfolio: &PortfolioState,
        _params: &HashMap<String, f64>,
    ) {
        for order in orders.iter_mut() {
            let mut max_corr: f64 = 0.0;

            for (symbol, position) in &portfolio.positions {
                if position.is_flat() {
                    continue;
                }

                let corr = self
                    .correlation_matrix
                    .get(&(order.symbol.clone(), symbol.clone()))
                    .or_else(|| {
                        self.correlation_matrix
                            .get(&(symbol.clone(), order.symbol.clone()))
                    })
                    .copied()
                    .unwrap_or(0.0);

                max_corr = max_corr.max(corr.abs());
            }

            if max_corr > self.max_correlation {
                // Reduce position size based on correlation
                let reduction =
                    1.0 - (max_corr - self.max_correlation) / (1.0 - self.max_correlation);
                order.quantity *= reduction.max(0.0);
            }
        }

        orders.retain(|o| o.quantity > 0.0);
    }
}

/// Volatility risk manager - reduce size when volatility spikes
pub struct VolatilityManager {
    pub max_volatility: f64,
    pub current_volatility: f64,
    pub reduction_factor: f64,
}

impl VolatilityManager {
    pub fn new(max_volatility: f64) -> Self {
        Self {
            max_volatility: max_volatility.max(0.0),
            current_volatility: 0.0,
            reduction_factor: 0.5,
        }
    }

    pub fn update_volatility(&mut self, vol: f64) {
        self.current_volatility = vol.max(0.0);
    }
}

impl RiskManager for VolatilityManager {
    fn filter_orders(
        &self,
        orders: &mut Vec<Order>,
        _portfolio: &PortfolioState,
        _params: &HashMap<String, f64>,
    ) {
        if self.current_volatility > self.max_volatility {
            let reduction =
                (self.max_volatility / self.current_volatility * self.reduction_factor).min(1.0);
            for order in orders.iter_mut() {
                order.quantity *= reduction;
            }
            orders.retain(|o| o.quantity > 0.0);
        }
    }
}

/// Composite risk manager - combines multiple risk managers
pub struct CompositeRiskManager {
    managers: Vec<Box<dyn RiskManager>>,
}

impl CompositeRiskManager {
    pub fn new() -> Self {
        Self {
            managers: Vec::new(),
        }
    }

    pub fn add_manager(mut self, manager: Box<dyn RiskManager>) -> Self {
        self.managers.push(manager);
        self
    }
}

impl Default for CompositeRiskManager {
    fn default() -> Self {
        Self::new()
    }
}

impl RiskManager for CompositeRiskManager {
    fn filter_orders(
        &self,
        orders: &mut Vec<Order>,
        portfolio: &PortfolioState,
        params: &HashMap<String, f64>,
    ) {
        for manager in &self.managers {
            manager.filter_orders(orders, portfolio, params);
            if orders.is_empty() {
                break;
            }
        }
    }
}

/// Extension trait for OrderType
trait OrderTypeExt {
    fn is_market_or_limit_below(&self, price: f64) -> bool;
    fn is_market_or_limit_above(&self, price: f64) -> bool;
}

impl OrderTypeExt for crate::types::OrderType {
    fn is_market_or_limit_below(&self, price: f64) -> bool {
        match self {
            crate::types::OrderType::Market => true,
            crate::types::OrderType::Limit { price: limit_price } => *limit_price <= price,
            crate::types::OrderType::Stop { price: stop_price } => *stop_price <= price,
            crate::types::OrderType::StopLimit {
                stop_price,
                limit_price,
            } => *stop_price <= price || *limit_price <= price,
        }
    }

    fn is_market_or_limit_above(&self, price: f64) -> bool {
        match self {
            crate::types::OrderType::Market => true,
            crate::types::OrderType::Limit { price: limit_price } => *limit_price >= price,
            crate::types::OrderType::Stop { price: stop_price } => *stop_price >= price,
            crate::types::OrderType::StopLimit {
                stop_price,
                limit_price,
            } => *stop_price >= price || *limit_price >= price,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strategy::RiskManager;
    use crate::types::{
        Order, OrderStatus, OrderType, PortfolioState, Position, Side, TimeInForce,
    };
    use chrono::Utc;
    use std::collections::HashMap;
    use uuid::Uuid;

    fn create_test_portfolio() -> PortfolioState {
        let mut p = PortfolioState::new(1_000_000.0);
        let mut pos = Position::new("AAPL".to_string());
        pos.quantity = 100.0;
        pos.avg_cost = 150.0;
        pos.last_price = 155.0;
        pos.market_value = 15500.0;
        p.positions.insert("AAPL".to_string(), pos);
        p
    }

    fn create_test_order(side: Side, qty: f64, order_type: OrderType) -> Order {
        Order {
            id: Uuid::new_v4(),
            backtest_id: crate::types::BacktestId::new(),
            symbol: "AAPL".to_string(),
            side,
            order_type,
            quantity: qty,
            filled_quantity: 0.0,
            avg_fill_price: 0.0,
            status: OrderStatus::New,
            time_in_force: TimeInForce::Day,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            strategy_id: None,
            metadata: HashMap::new(),
        }
    }

    #[test]
    fn test_stop_loss() {
        let manager = StopLossManager::new(0.05); // 5% stop loss
        let portfolio = create_test_portfolio();
        let mut orders = vec![create_test_order(Side::Sell, 50.0, OrderType::Market)];

        manager.filter_orders(&mut orders, &portfolio, &HashMap::new());

        // Should convert to stop order at 150 * 0.95 = 142.5
        assert!(
            matches!(orders[0].order_type, OrderType::Stop { price } if (price - 142.5).abs() < 0.01)
        );
    }

    #[test]
    fn test_max_position() {
        let manager = MaxPositionManager::new(0.02); // 2% max position
        let portfolio = create_test_portfolio();
        // Current position is 1.55% of portfolio, can add 0.45%
        let mut orders = vec![create_test_order(Side::Buy, 1000.0, OrderType::Market)]; // Would be 15% position

        manager.filter_orders(&mut orders, &portfolio, &HashMap::new());

        // Should be reduced to fit within 2% limit
        assert!(orders[0].quantity < 1000.0);
    }

    #[test]
    fn test_drawdown_manager() {
        let manager = DrawdownManager::new(0.10); // 10% max DD
        let mut portfolio = create_test_portfolio();
        portfolio.total_pnl = -80_000.0; // 8% drawdown

        let mut orders = vec![create_test_order(Side::Buy, 100.0, OrderType::Market)];

        manager.filter_orders(&mut orders, &portfolio, &HashMap::new());

        // At 8% DD (between reduce_at 5% and stop_at 8%), should reduce
        assert!(orders[0].quantity < 100.0);
    }

    #[test]
    fn test_composite_manager() {
        let manager = CompositeRiskManager::new()
            .add_manager(Box::new(StopLossManager::new(0.05)))
            .add_manager(Box::new(MaxPositionManager::new(0.02)));

        let portfolio = create_test_portfolio();
        let mut orders = vec![create_test_order(Side::Sell, 50.0, OrderType::Market)];

        manager.filter_orders(&mut orders, &portfolio, &HashMap::new());

        // Should apply both stop loss and position limit
        assert!(!orders.is_empty());
    }
}

//! Portfolio management for backtesting

use crate::types::*;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::warn;

/// Portfolio manager with positions, cash, and risk controls
pub struct Portfolio {
    config: BacktestConfig,
    state: PortfolioState,
    transaction_history: Vec<Fill>,
    order_history: Vec<Order>,
    risk_metrics: RiskMetrics,
    daily_stats: DailyStats,
}

/// Risk metrics tracked intraday
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RiskMetrics {
    pub max_leverage: f64,
    pub max_drawdown: f64,
    pub max_position_pct: f64,
    pub max_sector_pct: f64,
    pub current_leverage: f64,
    pub current_drawdown: f64,
    pub var_95: f64,
    pub var_99: f64,
    pub expected_shortfall: f64,
}

/// Daily statistics
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DailyStats {
    pub date: String,
    pub start_value: f64,
    pub end_value: f64,
    pub daily_pnl: f64,
    pub daily_return: f64,
    pub trades: usize,
    pub volume: f64,
    pub commission: f64,
    pub slippage: f64,
    pub max_leverage: f64,
    pub max_drawdown: f64,
}

impl Portfolio {
    pub fn new(initial_capital: f64, config: BacktestConfig) -> Self {
        let mut state = PortfolioState::new(initial_capital);
        state.timestamp = config.start_date;

        Self {
            config,
            state,
            transaction_history: Vec::new(),
            order_history: Vec::new(),
            risk_metrics: RiskMetrics::default(),
            daily_stats: DailyStats::default(),
        }
    }

    pub fn current_state(&self) -> PortfolioState {
        self.state.clone()
    }

    pub fn update_market_values(&mut self, prices: &HashMap<String, f64>) {
        let _prev_value = self.state.total_value;
        self.state.update_market_values(prices);

        // Update risk metrics
        self.risk_metrics.current_leverage = self.state.leverage;
        self.risk_metrics.max_leverage = self.risk_metrics.max_leverage.max(self.state.leverage);

        // Update drawdown
        let peak = self.daily_stats.start_value.max(self.state.total_value);
        let drawdown = (peak - self.state.total_value) / peak;
        self.risk_metrics.current_drawdown = drawdown;
        self.risk_metrics.max_drawdown = self.risk_metrics.max_drawdown.max(drawdown);

        // Update position/sector limits
        self.update_position_limits();
    }

    fn update_position_limits(&mut self) {
        if self.state.total_value <= 0.0 {
            return;
        }

        let mut max_pos_pct: f64 = 0.0;
        for position in self.state.positions.values() {
            let pct = position.market_value.abs() / self.state.total_value;
            max_pos_pct = max_pos_pct.max(pct);
        }
        self.risk_metrics.max_position_pct = max_pos_pct;
    }

    pub fn check_risk_limits(&self, order: &Order) -> bool {
        // Check max leverage
        let projected_leverage = self.project_leverage(order);
        if projected_leverage > self.config.max_leverage {
            warn!(
                "Order rejected: would exceed max leverage {:.2} > {:.2}",
                projected_leverage, self.config.max_leverage
            );
            return false;
        }

        // Check position limit
        if let Some(position) = self.state.positions.get(&order.symbol) {
            let projected_qty = position.quantity
                + match order.side {
                    Side::Buy => order.remaining_quantity(),
                    Side::Sell => -order.remaining_quantity(),
                };
            let projected_value = projected_qty.abs() * position.last_price;
            let projected_pct = projected_value / self.state.total_value.max(1.0);

            if projected_pct > self.config.position_limit_pct {
                warn!(
                    "Order rejected: position limit exceeded {:.2}% > {:.2}%",
                    projected_pct * 100.0,
                    self.config.position_limit_pct * 100.0
                );
                return false;
            }
        }

        // Check shorting enabled
        if order.side == Side::Sell {
            let current_qty = self
                .state
                .positions
                .get(&order.symbol)
                .map(|p| p.quantity)
                .unwrap_or(0.0);
            let projected_qty = current_qty - order.remaining_quantity();

            if projected_qty < 0.0 && !self.config.enable_shorting {
                warn!("Order rejected: shorting not enabled");
                return false;
            }
        }

        // Check margin
        if !self.check_margin(order) {
            warn!("Order rejected: insufficient margin");
            return false;
        }

        true
    }

    fn project_leverage(&self, order: &Order) -> f64 {
        let order_value = order.remaining_quantity()
            * self
                .state
                .positions
                .get(&order.symbol)
                .map(|p| p.last_price)
                .unwrap_or(100.0);

        let current_gross: f64 = self
            .state
            .positions
            .values()
            .map(|p| p.market_value.abs())
            .sum();
        let projected_gross = current_gross + order_value;
        let projected_net = self.state.total_value;

        if projected_net > 0.0 {
            projected_gross / projected_net
        } else {
            f64::INFINITY
        }
    }

    fn check_margin(&self, order: &Order) -> bool {
        let required_margin = order.remaining_quantity()
            * self
                .state
                .positions
                .get(&order.symbol)
                .map(|p| p.last_price)
                .unwrap_or(100.0)
            * self.config.margin_requirement;

        self.state.cash >= required_margin
    }

    pub fn apply_fill(&mut self, fill: &Fill) {
        let position = self
            .state
            .positions
            .entry(fill.symbol.clone())
            .or_insert_with(|| Position::new(fill.symbol.clone()));

        let prev_qty = position.quantity;
        let prev_cost = position.avg_cost * prev_qty;

        match fill.side {
            Side::Buy => {
                position.quantity += fill.quantity;
                position.avg_cost = if position.quantity > 0.0 {
                    (prev_cost + fill.price * fill.quantity + fill.commission) / position.quantity
                } else {
                    fill.price
                };
            }
            Side::Sell => {
                position.quantity -= fill.quantity;
                if position.quantity > 0.0 {
                    // Reduce long position - realize P&L on sold portion
                    let _sold_pct = fill.quantity / prev_qty;
                    position.realized_pnl +=
                        (fill.price - position.avg_cost) * fill.quantity - fill.commission;
                } else if position.quantity < 0.0 {
                    // Increasing short position
                    position.avg_cost = if position.quantity < 0.0 {
                        (prev_cost.abs() + fill.price * fill.quantity + fill.commission)
                            / position.quantity.abs()
                    } else {
                        fill.price
                    };
                } else {
                    // Flat to short
                    position.avg_cost = fill.price;
                    position.realized_pnl -= fill.commission;
                }
            }
        }

        position.last_price = fill.price;
        position.market_value = position.quantity * fill.price;
        position.unrealized_pnl = (fill.price - position.avg_cost) * position.quantity;
        position.last_update = fill.timestamp;

        // Update cash
        let cash_change = match fill.side {
            Side::Buy => -(fill.price * fill.quantity + fill.commission),
            Side::Sell => fill.price * fill.quantity - fill.commission,
        };
        self.state.cash += cash_change;

        // Record transaction
        self.transaction_history.push(fill.clone());

        // Update state timestamp
        self.state.timestamp = fill.timestamp;

        // Recalculate total value
        self.recalculate_totals();
    }

    fn recalculate_totals(&mut self) {
        self.state.total_value = self.state.cash;
        self.state.total_pnl = 0.0;

        for position in self.state.positions.values_mut() {
            position.market_value = position.quantity * position.last_price;
            position.unrealized_pnl = (position.last_price - position.avg_cost) * position.quantity;
            self.state.total_value += position.market_value;
            self.state.total_pnl += position.unrealized_pnl + position.realized_pnl;
        }

        // Leverage
        let gross: f64 = self
            .state
            .positions
            .values()
            .map(|p| p.market_value.abs())
            .sum();
        if self.state.total_value > 0.0 {
            self.state.leverage = gross / self.state.total_value;
        }
    }

    pub fn get_position(&self, symbol: &str) -> Option<&Position> {
        self.state.positions.get(symbol)
    }

    pub fn get_cash(&self) -> f64 {
        self.state.cash
    }

    pub fn get_total_value(&self) -> f64 {
        self.state.total_value
    }

    pub fn get_total_pnl(&self) -> f64 {
        self.state.total_pnl
    }

    pub fn get_leverage(&self) -> f64 {
        self.state.leverage
    }

    pub fn get_positions(&self) -> &HashMap<String, Position> {
        &self.state.positions
    }

    pub fn transaction_history(&self) -> &[Fill] {
        &self.transaction_history
    }

    pub fn order_history(&self) -> &[Order] {
        &self.order_history
    }

    pub fn risk_metrics(&self) -> &RiskMetrics {
        &self.risk_metrics
    }

    pub fn daily_stats(&self) -> &DailyStats {
        &self.daily_stats
    }

    pub fn end_of_day(&mut self, date: DateTime<Utc>) {
        // Finalize daily stats
        self.daily_stats.end_value = self.state.total_value;
        self.daily_stats.daily_pnl = self.daily_stats.end_value - self.daily_stats.start_value;
        self.daily_stats.daily_return = if self.daily_stats.start_value > 0.0 {
            self.daily_stats.daily_pnl / self.daily_stats.start_value
        } else {
            0.0
        };
        self.daily_stats.date = date.format("%Y-%m-%d").to_string();

        // Reset for next day
        self.daily_stats.start_value = self.state.total_value;
        self.daily_stats.trades = 0;
        self.daily_stats.volume = 0.0;
        self.daily_stats.commission = 0.0;
        self.daily_stats.slippage = 0.0;
        self.daily_stats.max_leverage = 0.0;
        self.daily_stats.max_drawdown = 0.0;
    }

    pub fn start_of_day(&mut self, value: f64) {
        self.daily_stats.start_value = value;
    }

    pub fn record_trade(&mut self, commission: f64, slippage: f64, volume: f64) {
        self.daily_stats.trades += 1;
        self.daily_stats.commission += commission;
        self.daily_stats.slippage += slippage;
        self.daily_stats.volume += volume;
        self.daily_stats.max_leverage = self.daily_stats.max_leverage.max(self.state.leverage);
        self.daily_stats.max_drawdown = self
            .daily_stats
            .max_drawdown
            .max(self.risk_metrics.current_drawdown);
    }

    /// Calculate portfolio variance for risk metrics
    pub fn calculate_variance(&self, covariance: &HashMap<(String, String), f64>) -> f64 {
        let mut variance = 0.0;
        let symbols: Vec<_> = self.state.positions.keys().cloned().collect();

        for (i, s1) in symbols.iter().enumerate() {
            let pos1 = self.state.positions.get(s1).unwrap();
            let w1 = pos1.market_value / self.state.total_value.max(1.0);

            for (j, s2) in symbols.iter().enumerate() {
                let pos2 = self.state.positions.get(s2).unwrap();
                let w2 = pos2.market_value / self.state.total_value.max(1.0);

                let cov = if i == j {
                    covariance
                        .get(&(s1.clone(), s2.clone()))
                        .copied()
                        .unwrap_or(0.0)
                } else {
                    covariance
                        .get(&(s1.clone(), s2.clone()))
                        .or_else(|| covariance.get(&(s2.clone(), s1.clone())))
                        .copied()
                        .unwrap_or(0.0)
                };

                variance += w1 * w2 * cov;
            }
        }

        variance
    }

    /// Get portfolio weights
    pub fn weights(&self) -> HashMap<String, f64> {
        let mut weights = HashMap::new();
        let total = self.state.total_value.max(1.0);

        for (symbol, position) in &self.state.positions {
            weights.insert(symbol.clone(), position.market_value / total);
        }

        weights
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BacktestConfig, Order, OrderStatus, OrderType, Side, TimeInForce};
    use chrono::Utc;
    use uuid::Uuid;

    fn create_test_portfolio() -> Portfolio {
        let config = BacktestConfig::default();
        Portfolio::new(1_000_000.0, config)
    }

    fn create_test_fill(symbol: &str, side: Side, qty: f64, price: f64) -> Fill {
        Fill {
            id: Uuid::new_v4(),
            order_id: Uuid::new_v4(),
            symbol: symbol.to_string(),
            side,
            quantity: qty,
            price,
            commission: 1.0,
            timestamp: Utc::now(),
            liquidity: LiquidityFlag::Taker,
        }
    }

    #[test]
    fn test_buy_fill() {
        let mut portfolio = create_test_portfolio();
        let fill = create_test_fill("AAPL", Side::Buy, 100.0, 150.0);

        portfolio.apply_fill(&fill);

        let pos = portfolio.get_position("AAPL").unwrap();
        assert_eq!(pos.quantity, 100.0);
        assert_eq!(pos.avg_cost, 150.01); // price + commission/quantity
        assert!(portfolio.get_cash() < 1_000_000.0);
    }

    #[test]
    fn test_sell_fill() {
        let mut portfolio = create_test_portfolio();

        // Buy first
        let buy = create_test_fill("AAPL", Side::Buy, 100.0, 150.0);
        portfolio.apply_fill(&buy);

        // Sell partial
        let sell = create_test_fill("AAPL", Side::Sell, 50.0, 160.0);
        portfolio.apply_fill(&sell);

        let pos = portfolio.get_position("AAPL").unwrap();
        assert_eq!(pos.quantity, 50.0);
        assert!(pos.realized_pnl > 0.0); // Profit on sale
    }

    #[test]
    fn test_short_sell() {
        let config = BacktestConfig {
            enable_shorting: true,
            ..Default::default()
        };
        let mut portfolio = Portfolio::new(1_000_000.0, config);

        let fill = create_test_fill("AAPL", Side::Sell, 100.0, 150.0);
        portfolio.apply_fill(&fill);

        let pos = portfolio.get_position("AAPL").unwrap();
        assert_eq!(pos.quantity, -100.0);
        assert!(pos.is_short());
    }

    #[test]
    fn test_risk_limits() {
        let config = BacktestConfig {
            max_leverage: 1.0,
            position_limit_pct: 0.1, // 10% max per position
            ..Default::default()
        };
        let portfolio = Portfolio::new(1_000_000.0, config);

        // Order that would exceed position limit
        let order = Order {
            id: Uuid::new_v4(),
            backtest_id: BacktestId::new(),
            symbol: "AAPL".to_string(),
            side: Side::Buy,
            order_type: OrderType::Market,
            quantity: 200_000.0, // Would be $30M position on $1M portfolio
            filled_quantity: 0.0,
            avg_fill_price: 0.0,
            status: OrderStatus::New,
            time_in_force: TimeInForce::Day,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            strategy_id: None,
            metadata: HashMap::new(),
        };

        assert!(!portfolio.check_risk_limits(&order));
    }
}

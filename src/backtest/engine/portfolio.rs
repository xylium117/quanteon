//! Portfolio Management for Backtesting
//!
//! Handles positions, cash, margin, mark-to-market, and risk checks
//! with multi-currency support and FX conversion.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{BacktestError, Bar, Currency, Fill, FxRate, FxRateTable, Order, OrderSide, OrderStatus, Position, Price, Quantity, Result, Symbol};

/// Portfolio holding positions and cash across multiple currencies
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Portfolio {
    /// Cash balances by currency
    cash: HashMap<Currency, f64>,
    /// Positions by symbol
    positions: HashMap<Symbol, Position>,
    /// Base currency for reporting
    base_currency: Currency,
    /// FX rate table for conversions
    fx_rates: Arc<RwLock<FxRateTable>>,
    /// Margin requirements
    margin_requirements: HashMap<Symbol, MarginRequirement>,
    /// Portfolio metadata
    metadata: PortfolioMetadata,
    /// Total realized P&L
    realized_pnl: f64,
    /// Total unrealized P&L (in base currency)
    unrealized_pnl: f64,
    /// Total fees paid
    total_fees: f64,
    /// Initial capital (in base currency)
    initial_capital: f64,
}

/// Position in a symbol
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub symbol: Symbol,
    pub quantity: Quantity,
    pub avg_entry_price: Price,
    pub current_price: Price,
    pub unrealized_pnl: f64,
    pub realized_pnl: f64,
    pub margin_used: f64,
    pub last_update: DateTime<Utc>,
}

impl Position {
    pub fn new(symbol: Symbol, quantity: Quantity, entry_price: Price) -> Self {
        let currency = entry_price.currency;
        Self {
            symbol,
            quantity,
            avg_entry_price: entry_price,
            current_price: entry_price,
            unrealized_pnl: 0.0,
            realized_pnl: 0.0,
            margin_used: 0.0,
            last_update: Utc::now(),
        }
    }

    pub fn market_value(&self) -> Price {
        Price::new(
            self.quantity.0 * self.current_price.amount,
            self.current_price.currency,
        )
    }

    pub fn update_price(&mut self, price: Price) {
        self.current_price = price;
        self.last_update = Utc::now();

        // Calculate unrealized P&L in position currency
        let price_diff = price.amount - self.avg_entry_price.amount;
        self.unrealized_pnl = self.quantity.0 * price_diff;
    }

    pub fn add_fill(&mut self, fill: &Fill) -> Result<()> {
        let fill_qty = fill.quantity.0;
        let fill_price = fill.price.amount;
        let fill_currency = fill.price.currency;

        // Verify currency matches
        if fill_currency != self.avg_entry_price.currency {
            return Err(BacktestError::ConfigError(
                "Fill currency mismatch".to_string(),
            ));
        }

        let current_qty = self.quantity.0;
        let new_qty = current_qty + fill_qty * if fill.side == OrderSide::Buy { 1.0 } else { -1.0 };

        if new_qty == 0.0 {
            // Position closed - realize all P&L
            self.realized_pnl += self.unrealized_pnl;
            self.unrealized_pnl = 0.0;
            self.quantity = Quantity(0.0);
        } else if (current_qty > 0.0 && new_qty > 0.0) || (current_qty < 0.0 && new_qty < 0.0) {
            // Same direction - update average entry price
            let total_cost = current_qty * self.avg_entry_price.amount + fill_qty * fill_price * if fill.side == OrderSide::Buy { 1.0 } else { -1.0 };
            self.avg_entry_price = Price::new(total_cost / new_qty, fill_currency);
            self.quantity = Quantity(new_qty);
        } else {
            // Direction change or partial close
            let closed_qty = current_qty.min(fill_qty).abs();
            let pnl_per_unit = if current_qty > 0.0 {
                fill_price - self.avg_entry_price.amount
            } else {
                self.avg_entry_price.amount - fill_price
            };
            self.realized_pnl += closed_qty * pnl_per_unit;
            self.quantity = Quantity(new_qty);

            if new_qty != 0.0 {
                // Remaining position keeps avg_entry_price or updates if flipped
                if new_qty * current_qty < 0.0 {
                    // Flipped direction
                    self.avg_entry_price = Price::new(fill_price, fill_currency);
                }
            }
        }

        self.last_update = Utc::now();
        Ok(())
    }

    pub fn is_long(&self) -> bool {
        self.quantity.0 > 0.0
    }

    pub fn is_short(&self) -> bool {
        self.quantity.0 < 0.0
    }

    pub fn is_flat(&self) -> bool {
        self.quantity.0 == 0.0
    }
}

/// Margin requirement for a symbol
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarginRequirement {
    pub symbol: Symbol,
    pub initial_margin_pct: f64,   // Percentage of position value
    pub maintenance_margin_pct: f64, // Percentage for maintenance
    pub currency: Currency,
}

impl Default for MarginRequirement {
    fn default() -> Self {
        Self {
            symbol: Symbol::new("DEFAULT"),
            initial_margin_pct: 0.5,   // 50%
            maintenance_margin_pct: 0.25, // 25%
            currency: Currency::USD,
        }
    }
}

/// Portfolio metadata
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PortfolioMetadata {
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Margin information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarginInfo {
    pub total_margin_used: f64,
    pub total_margin_available: f64,
    pub initial_margin_requirement: f64,
    pub maintenance_margin_requirement: f64,
    pub margin_call: bool,
    pub liquidation_risk: bool,
    pub by_symbol: HashMap<Symbol, SymbolMarginInfo>,
}

/// Margin info per symbol
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolMarginInfo {
    pub symbol: Symbol,
    pub position_value: f64,
    pub initial_margin: f64,
    pub maintenance_margin: f64,
    pub margin_used: f64,
}

/// Risk check result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskCheckResult {
    pub passed: bool,
    pub violations: Vec<RiskViolation>,
    pub warnings: Vec<String>,
    pub margin_info: MarginInfo,
}

/// Risk violation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskViolation {
    pub violation_type: RiskViolationType,
    pub symbol: Option<Symbol>,
    pub message: String,
    pub severity: ViolationSeverity,
    pub current_value: f64,
    pub limit_value: f64,
}

/// Risk violation types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskViolationType {
    MarginCall,
    LiquidationRisk,
    PositionLimit,
    ConcentrationLimit,
    LeverageLimit,
    DailyLossLimit,
    MaxDrawdown,
    Custom(u32),
}

/// Violation severity
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViolationSeverity {
    Warning,
    Error,
    Critical,
}

/// Portfolio configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioConfig {
    pub base_currency: Currency,
    pub initial_capital: f64,
    pub initial_cash: HashMap<Currency, f64>,
    pub margin_requirements: HashMap<Symbol, MarginRequirement>,
    pub max_leverage: f64,
    pub max_position_pct: f64,      // Max single position as % of portfolio
    pub max_concentration_pct: f64, // Max sector/concentration
    pub daily_loss_limit_pct: f64,
    pub max_drawdown_pct: f64,
    pub enable_margin: bool,
    pub margin_call_buffer_pct: f64, // Buffer before margin call (e.g., 0.1 = 10%)
}

impl Default for PortfolioConfig {
    fn default() -> Self {
        let mut initial_cash = HashMap::new();
        initial_cash.insert(Currency::USD, 100_000.0);

        Self {
            base_currency: Currency::USD,
            initial_capital: 100_000.0,
            initial_cash,
            margin_requirements: HashMap::new(),
            max_leverage: 2.0,
            max_position_pct: 0.2,      // 20%
            max_concentration_pct: 0.4, // 40%
            daily_loss_limit_pct: 0.05, // 5%
            max_drawdown_pct: 0.2,      // 20%
            enable_margin: true,
            margin_call_buffer_pct: 0.1, // 10%
        }
    }
}

impl Portfolio {
    /// Create a new portfolio with configuration
    pub fn new(config: PortfolioConfig, fx_rates: Arc<RwLock<FxRateTable>>) -> Self {
        let mut cash = config.initial_cash.clone();
        // Ensure base currency exists
        cash.entry(config.base_currency).or_insert(config.initial_capital);

        Self {
            cash,
            positions: HashMap::new(),
            base_currency: config.base_currency,
            fx_rates,
            margin_requirements: config.margin_requirements,
            metadata: PortfolioMetadata {
                created_at: Utc::now(),
                updated_at: Utc::now(),
                ..Default::default()
            },
            realized_pnl: 0.0,
            unrealized_pnl: 0.0,
            total_fees: 0.0,
            initial_capital: config.initial_capital,
        }
    }

    /// Create a simple portfolio with default config
    pub fn simple(initial_capital: f64, base_currency: Currency) -> Self {
        let config = PortfolioConfig {
            base_currency,
            initial_capital,
            ..Default::default()
        };
        Self::new(config, Arc::new(RwLock::new(FxRateTable::new())))
    }

    /// Get cash balance in a currency
    pub fn cash(&self, currency: Currency) -> f64 {
        *self.cash.get(&currency).unwrap_or(&0.0)
    }

    /// Get total cash in base currency
    pub fn total_cash_base(&self) -> f64 {
        let fx = self.fx_rates.read();
        self.cash.iter().fold(0.0, |acc, (curr, &amt)| {
            acc + fx.convert(amt, *curr, self.base_currency).unwrap_or(0.0)
        })
    }

    /// Get all cash balances
    pub fn all_cash(&self) -> &HashMap<Currency, f64> {
        &self.cash
    }

    /// Add cash (deposit)
    pub fn add_cash(&mut self, amount: f64, currency: Currency) -> Result<()> {
        if amount < 0.0 {
            return Err(BacktestError::InvalidOrder("Cannot add negative cash".to_string()));
        }
        *self.cash.entry(currency).or_insert(0.0) += amount;
        self.metadata.updated_at = Utc::now();
        Ok(())
    }

    /// Withdraw cash
    pub fn withdraw_cash(&mut self, amount: f64, currency: Currency) -> Result<()> {
        let available = self.cash(currency);
        if amount > available {
            return Err(BacktestError::InsufficientFunds {
                required: amount,
                available,
            });
        }
        self.cash.entry(currency).and_modify(|v| *v -= amount);
        self.metadata.updated_at = Utc::now();
        Ok(())
    }

    /// Get position for a symbol
    pub fn position(&self, symbol: &Symbol) -> Option<&Position> {
        self.positions.get(symbol)
    }

    /// Get mutable position
    pub fn position_mut(&mut self, symbol: &Symbol) -> Option<&mut Position> {
        self.positions.get_mut(symbol)
    }

    /// Get all positions
    pub fn positions(&self) -> &HashMap<Symbol, Position> {
        &self.positions
    }

    /// Get mutable positions
    pub fn positions_mut(&mut self) -> &mut HashMap<Symbol, Position> {
        &mut self.positions
    }

    /// Check if position exists
    pub fn has_position(&self, symbol: &Symbol) -> bool {
        self.positions.contains_key(symbol) && !self.positions[symbol].is_flat()
    }

    /// Get position quantity
    pub fn position_qty(&self, symbol: &Symbol) -> Quantity {
        self.positions.get(symbol).map(|p| p.quantity).unwrap_or(Quantity(0.0))
    }

    /// Update position from fill
    pub fn update_from_fill(&mut self, fill: &Fill) -> Result<()> {
        let symbol = &fill.symbol;

        // Update position
        let position = self.positions.entry(symbol.clone()).or_insert_with(|| {
            Position::new(symbol.clone(), fill.quantity, fill.price)
        });

        position.add_fill(fill)?;

        // Update cash for the fill
        let fill_cost = fill.quantity.0 * fill.price.amount;
        let commission = fill.commission;
        let total_cost = fill_cost + commission;

        // Determine cash currency from fill price
        let cash_currency = fill.price.currency;

        if fill.side == OrderSide::Buy {
            // Cash goes out
            self.withdraw_cash(total_cost, cash_currency)?;
        } else {
            // Cash comes in
            self.add_cash(fill_cost - commission, cash_currency)?;
        }

        // Track fees
        self.total_fees += commission;

        // Update position price to current market if available
        // (In practice, this would be updated by mark-to-market)

        self.metadata.updated_at = Utc::now();
        Ok(())
    }

    /// Mark-to-market: update all positions with current prices
    pub fn mark_to_market(&mut self, prices: &HashMap<Symbol, Price>) -> Result<()> {
        let fx = self.fx_rates.read();
        self.unrealized_pnl = 0.0;

        for (symbol, position) in &mut self.positions {
            if let Some(price) = prices.get(symbol) {
                position.update_price(*price);

                // Convert unrealized P&L to base currency
                let pnl_base = fx.convert(
                    position.unrealized_pnl,
                    position.current_price.currency,
                    self.base_currency,
                ).unwrap_or(0.0);

                self.unrealized_pnl += pnl_base;
            }
        }

        self.metadata.updated_at = Utc::now();
        Ok(())
    }

    /// Calculate total portfolio value in base currency
    pub fn total_value(&self) -> f64 {
        let fx = self.fx_rates.read();
        let cash_value = self.total_cash_base();

        let positions_value: f64 = self.positions.iter().fold(0.0, |acc, (_, pos)| {
            let mv = pos.market_value();
            acc + fx.convert(mv.amount, mv.currency, self.base_currency).unwrap_or(0.0)
        });

        cash_value + positions_value
    }

    /// Calculate total equity (value + unrealized P&L)
    pub fn total_equity(&self) -> f64 {
        self.total_value() // Already includes unrealized P&L in positions
    }

    /// Get realized P&L
    pub fn realized_pnl(&self) -> f64 {
        self.realized_pnl
    }

    /// Get unrealized P&L
    pub fn unrealized_pnl(&self) -> f64 {
        self.unrealized_pnl
    }

    /// Get total P&L
    pub fn total_pnl(&self) -> f64 {
        self.realized_pnl + self.unrealized_pnl
    }

    /// Get total fees
    pub fn total_fees(&self) -> f64 {
        self.total_fees
    }

    /// Get initial capital
    pub fn initial_capital(&self) -> f64 {
        self.initial_capital
    }

    /// Get return percentage
    pub fn return_pct(&self) -> f64 {
        if self.initial_capital == 0.0 {
            0.0
        } else {
            self.total_pnl() / self.initial_capital
        }
    }

    /// Calculate margin info
    pub fn margin_info(&self) -> MarginInfo {
        let fx = self.fx_rates.read();
        let mut by_symbol = HashMap::new();
        let mut total_initial = 0.0;
        let mut total_maintenance = 0.0;
        let mut total_used = 0.0;

        for (symbol, position) in &self.positions {
            if position.is_flat() {
                continue;
            }

            let requirement = self.margin_requirements.get(symbol).cloned().unwrap_or_default();
            let position_value = position.market_value().amount;
            let position_value_base = fx.convert(position_value, position.current_price.currency, self.base_currency).unwrap_or(0.0);

            let initial_margin = position_value_base * requirement.initial_margin_pct;
            let maintenance_margin = position_value_base * requirement.maintenance_margin_pct;

            total_initial += initial_margin;
            total_maintenance += maintenance_margin;
            total_used += position.margin_used;

            by_symbol.insert(symbol.clone(), SymbolMarginInfo {
                symbol: symbol.clone(),
                position_value: position_value_base,
                initial_margin,
                maintenance_margin,
                margin_used: position.margin_used,
            });
        }

        let total_cash_base = self.total_cash_base();
        let total_margin_available = total_cash_base - total_used;

        let equity = self.total_equity();
        let margin_call = equity < total_maintenance * (1.0 + 0.1); // 10% buffer
        let liquidation_risk = equity < total_maintenance;

        MarginInfo {
            total_margin_used: total_used,
            total_margin_available,
            initial_margin_requirement: total_initial,
            maintenance_margin_requirement: total_maintenance,
            margin_call,
            liquidation_risk,
            by_symbol,
        }
    }

    /// Check margin for a new order
    pub fn check_margin(&self, order: &Order, current_price: Price) -> Result<MarginCheckResult> {
        let fx = self.fx_rates.read();
        let order_value = order.quantity.0 * current_price.amount;
        let order_value_base = fx.convert(order_value, current_price.currency, self.base_currency).unwrap_or(0.0);

        let requirement = self.margin_requirements.get(&order.symbol).cloned().unwrap_or_default();
        let required_margin = order_value_base * requirement.initial_margin_pct;

        let margin_info = self.margin_info();
        let available = margin_info.total_margin_available;

        Ok(MarginCheckResult {
            sufficient: available >= required_margin,
            required_margin,
            available_margin: available,
            margin_after: available - required_margin,
        })
    }

    /// Perform comprehensive risk check
    pub fn risk_check(&self) -> RiskCheckResult {
        let mut violations = Vec::new();
        let mut warnings = Vec::new();
        let margin_info = self.margin_info();

        // Margin checks
        if margin_info.margin_call {
            violations.push(RiskViolation {
                violation_type: RiskViolationType::MarginCall,
                symbol: None,
                message: "Margin call triggered".to_string(),
                severity: ViolationSeverity::Critical,
                current_value: margin_info.total_margin_used,
                limit_value: margin_info.maintenance_margin_requirement,
            });
        }

        if margin_info.liquidation_risk {
            violations.push(RiskViolation {
                violation_type: RiskViolationType::LiquidationRisk,
                symbol: None,
                message: "Liquidation risk detected".to_string(),
                severity: ViolationSeverity::Critical,
                current_value: self.total_equity(),
                limit_value: margin_info.maintenance_margin_requirement,
            });
        }

        // Position size limits
        let equity = self.total_equity();
        for (symbol, position) in &self.positions {
            if position.is_flat() {
                continue;
            }

            let pos_value = position.market_value().amount;
            let pos_value_base = self.fx_rates.read().convert(
                pos_value,
                position.current_price.currency,
                self.base_currency,
            ).unwrap_or(0.0);

            let pct = pos_value_base / equity.max(1.0);

            if pct > 0.2 { // Default 20%
                violations.push(RiskViolation {
                    violation_type: RiskViolationType::PositionLimit,
                    symbol: Some(symbol.clone()),
                    message: format!("Position exceeds 20% limit: {:.1}%", pct * 100.0),
                    severity: ViolationSeverity::Error,
                    current_value: pct,
                    limit_value: 0.2,
                });
            }
        }

        // Daily loss limit
        let daily_pnl = self.realized_pnl + self.unrealized_pnl;
        let daily_loss_pct = -daily_pnl / self.initial_capital.max(1.0);
        if daily_loss_pct > 0.05 { // 5%
            violations.push(RiskViolation {
                violation_type: RiskViolationType::DailyLossLimit,
                symbol: None,
                message: format!("Daily loss limit exceeded: {:.1}%", daily_loss_pct * 100.0),
                severity: ViolationSeverity::Error,
                current_value: daily_loss_pct,
                limit_value: 0.05,
            });
        }

        let passed = violations.iter().all(|v| v.severity != ViolationSeverity::Critical && v.severity != ViolationSeverity::Error);

        RiskCheckResult {
            passed,
            violations,
            warnings,
            margin_info,
        }
    }

    /// Convert amount between currencies
    pub fn convert_currency(&self, amount: f64, from: Currency, to: Currency) -> Option<f64> {
        self.fx_rates.read().convert(amount, from, to)
    }

    /// Set FX rate
    pub fn set_fx_rate(&self, rate: FxRate) {
        self.fx_rates.write().set_rate(rate);
    }

    /// Get base currency
    pub fn base_currency(&self) -> Currency {
        self.base_currency
    }

    /// Reset portfolio to initial state
    pub fn reset(&mut self) {
        self.cash.clear();
        self.cash.insert(self.base_currency, self.initial_capital);
        self.positions.clear();
        self.realized_pnl = 0.0;
        self.unrealized_pnl = 0.0
    }
}

/// Margin check result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarginCheckResult {
    pub sufficient: bool,
    pub required_margin: f64,
    pub available_margin: f64,
    pub margin_after: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_portfolio_creation() {
        let portfolio = Portfolio::simple(100_000.0, Currency::USD);
        assert_eq!(portfolio.cash(Currency::USD), 100_000.0);
        assert_eq!(portfolio.total_value(), 100_000.0);
        assert_eq!(portfolio.initial_capital(), 100_000.0);
    }

    #[test]
    fn test_cash_operations() {
        let mut portfolio = Portfolio::simple(100_000.0, Currency::USD);

        portfolio.add_cash(50_000.0, Currency::USD).unwrap();
        assert_eq!(portfolio.cash(Currency::USD), 150_000.0);

        portfolio.withdraw_cash(25_000.0, Currency::USD).unwrap();
        assert_eq!(portfolio.cash(Currency::USD), 125_000.0);

        // Test insufficient funds
        let result = portfolio.withdraw_cash(200_000.0, Currency::USD);
        assert!(result.is_err());
    }

    #[test]
    fn test_position_management() {
        let mut portfolio = Portfolio::simple(100_000.0, Currency::USD);
        let symbol = Symbol::new("AAPL");
        let price = Price::new(150.0, Currency::USD);

        // Buy 100 shares
        let fill = Fill {
            order_id: 1,
            symbol: symbol.clone(),
            side: OrderSide::Buy,
            quantity: Quantity(100.0),
            price,
            timestamp: Utc::now(),
            commission: 1.0,
            slippage: 0.0,
        };

        portfolio.update_from_fill(&fill).unwrap();

        let position = portfolio.position(&symbol).unwrap();
        assert_eq!(position.quantity.0, 100.0);
        assert_eq!(position.avg_entry_price.amount, 150.0);
        assert!(position.is_long());

        // Cash should be reduced
        assert_eq!(portfolio.cash(Currency::USD), 100_000.0 - 150_00.0 - 1.0); // 100 * 150 + 1 commission
    }

    #[test]
    fn test_sell_position() {
        let mut portfolio = Portfolio::simple(100_000.0, Currency::USD);
        let symbol = Symbol::new("AAPL");
        let buy_price = Price::new(150.0, Currency::USD);
        let sell_price = Price::new(160.0, Currency::USD);

        // Buy 100 shares
        let buy_fill = Fill {
            order_id: 1,
            symbol: symbol.clone(),
            side: OrderSide::Buy,
            quantity: Quantity(100.0),
            price: buy_price,
            timestamp: Utc::now(),
            commission: 1.0,
            slippage: 0.0,
        };
        portfolio.update_from_fill(&buy_fill).unwrap();

        // Sell 50 shares
        let sell_fill = Fill {
            order_id: 2,
            symbol: symbol.clone(),
            side: OrderSide::Sell,
            quantity: Quantity(50.0),
            price: sell_price,
            timestamp: Utc::now(),
            commission: 1.0,
            slippage: 0.0,
        };
        portfolio.update_from_fill(&sell_fill).unwrap();

        let position = portfolio.position(&symbol).unwrap();
        assert_eq!(position.quantity.0, 50.0);
        assert_eq!(position.realized_pnl, 50.0 * (160.0 - 150.0) - 1.0); // 50 * 10 - commission

        // Cash should have increased from sale
        assert!(portfolio.cash(Currency::USD) > 100_000.0 - 150_00.0 - 1.0);
    }

    #[test]
    fn test_mark_to_market() {
        let mut portfolio = Portfolio::simple(100_000.0, Currency::USD);
        let symbol = Symbol::new("AAPL");
        let entry_price = Price::new(150.0, Currency::USD);

        let fill = Fill {
            order_id: 1,
            symbol: symbol.clone(),
            side: OrderSide::Buy,
            quantity: Quantity(100.0),
            price: entry_price,
            timestamp: Utc::now(),
            commission: 1.0,
            slippage: 0.0,
        };
        portfolio.update_from_fill(&fill).unwrap();

        // Mark to market at higher price
        let mut prices = HashMap::new();
        prices.insert(symbol.clone(), Price::new(160.0, Currency::USD));
        portfolio.mark_to_market(&prices).unwrap();

        let position = portfolio.position(&symbol).unwrap();
        assert_eq!(position.current_price.amount, 160.0);
        assert_eq!(position.unrealized_pnl, 100.0 * (160.0 - 150.0)); // 1000

        // Total equity should include unrealized P&L
        assert_eq!(portfolio.total_equity(), 100_000.0 + 1000.0 - 1.0); // initial + unrealized - commission
    }

    #[test]
    fn test_multi_currency() {
        let mut portfolio = Portfolio::simple(100_000.0, Currency::USD);

        // Add EUR cash
        portfolio.add_cash(50_000.0, Currency::EUR).unwrap();

        // Set FX rate: 1 EUR = 1.1 USD
        portfolio.set_fx_rate(FxRate {
            from: Currency::EUR,
            to: Currency::USD,
            rate: 1.1,
            timestamp: Utc::now(),
        });

        // Total cash in base (USD) should be 100,000 + 50,000 * 1.1 = 155,000
        assert!((portfolio.total_cash_base() - 155_000.0).abs() < 0.01);
    }

    #[test]
    fn test_margin_calculation() {
        let mut config = PortfolioConfig::default();
        config.enable_margin = true;
        config.margin_requirements.insert(
            Symbol::new("AAPL"),
            MarginRequirement {
                symbol: Symbol::new("AAPL"),
                initial_margin_pct: 0.5,
                maintenance_margin_pct: 0.25,
                currency: Currency::USD,
            },
        );

        let mut portfolio = Portfolio::new(config, Arc::new(RwLock::new(FxRateTable::new())));
        let symbol = Symbol::new("AAPL");

        // Buy $50,000 worth of AAPL
        let fill = Fill {
            order_id: 1,
            symbol: symbol.clone(),
            side: OrderSide::Buy,
            quantity: Quantity(100.0),
            price: Price::new(500.0, Currency::USD),
            timestamp: Utc::now(),
            commission: 1.0,
            slippage: 0.0,
        };
        portfolio.update_from_fill(&fill).unwrap();

        // Mark to market
        let mut prices = HashMap::new();
        prices.insert(symbol.clone(), Price::new(500.0, Currency::USD));
        portfolio.mark_to_market(&prices).unwrap();

        let margin = portfolio.margin_info();
        // Position value = 50,000, initial margin = 50% = 25,000
        assert!((margin.initial_margin_requirement - 25_000.0).abs() < 1.0);
        assert!((margin.maintenance_margin_requirement - 12_500.0).abs() < 1.0);
    }

    #[test]
    fn test_risk_check() {
        let mut portfolio = Portfolio::simple(100_000.0, Currency::USD);
        let symbol = Symbol::new("AAPL");

        // Buy large position
        let fill = Fill {
            order_id: 1,
            symbol: symbol.clone(),
            side: OrderSide::Buy,
            quantity: Quantity(1000.0),
            price: Price::new(200.0, Currency::USD),
            timestamp: Utc::now(),
            commission: 10.0,
            slippage: 0.0,
        };
        portfolio.update_from_fill(&fill).unwrap();

        // Mark to market - position is now worth 200,000 (2x initial capital)
        let mut prices = HashMap::new();
        prices.insert(symbol.clone(), Price::new(200.0, Currency::USD));
        portfolio.mark_to_market(&prices).unwrap();

        let risk = portfolio.risk_check();
        // Position is 200% of equity - should violate position limit
        assert!(!risk.passed);
        assert!(risk.violations.iter().any(|v| v.violation_type == RiskViolationType::PositionLimit));
    }
}
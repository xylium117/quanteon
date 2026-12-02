//! Execution models for order simulation

use crate::types::*;
use rand::Rng;
use uuid::Uuid;

/// Perfect execution - fills at next available price with no costs
pub struct PerfectExecution;

impl ExecutionModel for PerfectExecution {
    fn execute(
        &self,
        order: &Order,
        market_data: &MarketSnapshot,
        _portfolio: &PortfolioState,
    ) -> Vec<Fill> {
        let fill_price = market_data
            .last
            .or(market_data.bid)
            .or(market_data.ask)
            .unwrap_or(0.0);
        if fill_price <= 0.0 {
            return vec![];
        }

        vec![Fill {
            id: Uuid::new_v4(),
            order_id: order.id,
            symbol: order.symbol.clone(),
            side: order.side,
            quantity: order.remaining_quantity(),
            price: fill_price,
            commission: 0.0,
            timestamp: market_data.timestamp,
            liquidity: LiquidityFlag::Unknown,
        }]
    }

    fn estimate_slippage(&self, _order: &Order, _market_data: &MarketSnapshot) -> f64 {
        0.0
    }

    fn estimate_commission(&self, _order: &Order, _fill_price: f64, _fill_quantity: f64) -> f64 {
        0.0
    }
}

/// Next bar execution - fills at next bar's open price
pub struct NextBarExecution {
    pub use_open: bool,
}

impl NextBarExecution {
    pub fn new(use_open: bool) -> Self {
        Self { use_open }
    }
}

impl ExecutionModel for NextBarExecution {
    fn execute(
        &self,
        order: &Order,
        market_data: &MarketSnapshot,
        _portfolio: &PortfolioState,
    ) -> Vec<Fill> {
        let fill_price = if self.use_open {
            market_data
                .open
                .unwrap_or_else(|| market_data.last.unwrap_or(0.0))
        } else {
            market_data
                .last
                .unwrap_or_else(|| market_data.open.unwrap_or(0.0))
        };

        if fill_price <= 0.0 {
            return vec![];
        }

        vec![Fill {
            id: Uuid::new_v4(),
            order_id: order.id,
            symbol: order.symbol.clone(),
            side: order.side,
            quantity: order.remaining_quantity(),
            price: fill_price,
            commission: 0.0,
            timestamp: market_data.timestamp,
            liquidity: LiquidityFlag::Taker,
        }]
    }

    fn estimate_slippage(&self, _order: &Order, _market_data: &MarketSnapshot) -> f64 {
        0.0
    }

    fn estimate_commission(&self, _order: &Order, _fill_price: f64, _fill_quantity: f64) -> f64 {
        0.0
    }
}

/// VWAP execution with participation rate limiting
pub struct VWAPExecution {
    pub max_participation: f64,
    pub transaction_costs: TransactionCostModel,
}

impl VWAPExecution {
    pub fn new(max_participation: f64) -> Self {
        Self {
            max_participation,
            transaction_costs: TransactionCostModel::default(),
        }
    }

    pub fn with_costs(mut self, costs: TransactionCostModel) -> Self {
        self.transaction_costs = costs;
        self
    }
}

impl ExecutionModel for VWAPExecution {
    fn execute(
        &self,
        order: &Order,
        market_data: &MarketSnapshot,
        _portfolio: &PortfolioState,
    ) -> Vec<Fill> {
        let vwap = market_data
            .vwap
            .or(market_data.last)
            .or(market_data.bid)
            .or(market_data.ask)
            .unwrap_or(0.0);
        if vwap <= 0.0 {
            return vec![];
        }

        let volume = market_data.volume.unwrap_or(1.0);
        let max_qty = volume * self.max_participation;
        let fill_qty = order.remaining_quantity().min(max_qty);

        if fill_qty <= 0.0 {
            return vec![];
        }

        let slippage = self.estimate_slippage(order, market_data);
        let fill_price = vwap + slippage;
        let commission = self
            .transaction_costs
            .calculate_commission(fill_qty, fill_price, false);

        vec![Fill {
            id: Uuid::new_v4(),
            order_id: order.id,
            symbol: order.symbol.clone(),
            side: order.side,
            quantity: fill_qty,
            price: fill_price,
            commission,
            timestamp: market_data.timestamp,
            liquidity: LiquidityFlag::Taker,
        }]
    }

    fn estimate_slippage(&self, order: &Order, market_data: &MarketSnapshot) -> f64 {
        self.transaction_costs
            .calculate_slippage(order, market_data)
    }

    fn estimate_commission(&self, _order: &Order, fill_price: f64, fill_quantity: f64) -> f64 {
        self.transaction_costs
            .calculate_commission(fill_quantity, fill_price, false)
    }
}

/// Realistic execution with spread, market impact, and latency
pub struct RealisticExecution {
    pub transaction_costs: TransactionCostModel,
    pub latency_ms: u64,
    pub partial_fill_probability: f64,
    pub rejection_rate: f64,
}

impl RealisticExecution {
    pub fn new() -> Self {
        Self {
            transaction_costs: TransactionCostModel::default(),
            latency_ms: 50,
            partial_fill_probability: 0.1,
            rejection_rate: 0.001,
        }
    }

    pub fn with_costs(mut self, costs: TransactionCostModel) -> Self {
        self.transaction_costs = costs;
        self
    }

    pub fn with_latency(mut self, ms: u64) -> Self {
        self.latency_ms = ms;
        self
    }
}

impl Default for RealisticExecution {
    fn default() -> Self {
        Self::new()
    }
}

impl ExecutionModel for RealisticExecution {
    fn execute(
        &self,
        order: &Order,
        market_data: &MarketSnapshot,
        _portfolio: &PortfolioState,
    ) -> Vec<Fill> {
        let mut rng = rand::rng();
        // Check rejection
        if rng.random::<f64>() < self.rejection_rate {
            return vec![];
        }

        let (bid, ask) = match (market_data.bid, market_data.ask) {
            (Some(b), Some(a)) => (b, a),
            _ => return vec![],
        };

        if bid <= 0.0 || ask <= 0.0 || ask <= bid {
            return vec![];
        }

        let mid = (bid + ask) / 2.0;
        let spread = ask - bid;

        // Determine fill price based on order type and side
        let (fill_price, liquidity) = match (&order.order_type, order.side) {
            (OrderType::Market, Side::Buy) => (ask, LiquidityFlag::Taker),
            (OrderType::Market, Side::Sell) => (bid, LiquidityFlag::Taker),
            (OrderType::Limit { price }, Side::Buy) if *price >= ask => (ask, LiquidityFlag::Taker),
            (OrderType::Limit { price }, Side::Buy) if *price >= bid => {
                (*price, LiquidityFlag::Maker)
            }
            (OrderType::Limit { price }, Side::Sell) if *price <= bid => {
                (bid, LiquidityFlag::Taker)
            }
            (OrderType::Limit { price }, Side::Sell) if *price <= ask => {
                (*price, LiquidityFlag::Maker)
            }
            (OrderType::Stop { price }, Side::Buy) if *price >= ask => (ask, LiquidityFlag::Taker),
            (OrderType::Stop { price }, Side::Sell) if *price <= bid => (bid, LiquidityFlag::Taker),
            _ => return vec![], // Limit not reached, stop not triggered
        };

        // Calculate available volume
        let available_volume = match order.side {
            Side::Buy => market_data.ask_size.unwrap_or(f64::INFINITY),
            Side::Sell => market_data.bid_size.unwrap_or(f64::INFINITY),
        };

        let volume = market_data.volume.unwrap_or(available_volume);
        let max_participation = 0.25; // Max 25% of volume
        let max_qty = volume * max_participation;

        // Partial fill logic
        let mut fill_qty = order
            .remaining_quantity()
            .min(max_qty)
            .min(available_volume);
        if rng.random::<f64>() < self.partial_fill_probability && fill_qty > 1.0 {
            fill_qty *= rng.random::<f64>(); // Random partial fill
        }

        if fill_qty <= 0.0 {
            return vec![];
        }

        // Apply slippage (market impact)
        let participation_rate = fill_qty / volume.max(1.0);
        let impact = mid
            * self.transaction_costs.market_impact_coefficient
            * participation_rate.powf(self.transaction_costs.market_impact_exponent);
        let slippage = spread * 0.5 + impact;

        let final_price = match order.side {
            Side::Buy => fill_price + slippage,
            Side::Sell => fill_price - slippage,
        };

        let commission = self
            .transaction_costs
            .calculate_commission(fill_qty, final_price, false);

        vec![Fill {
            id: Uuid::new_v4(),
            order_id: order.id,
            symbol: order.symbol.clone(),
            side: order.side,
            quantity: fill_qty,
            price: final_price,
            commission,
            timestamp: market_data.timestamp
                + chrono::Duration::milliseconds(self.latency_ms as i64),
            liquidity,
        }]
    }

    fn estimate_slippage(&self, order: &Order, market_data: &MarketSnapshot) -> f64 {
        self.transaction_costs
            .calculate_slippage(order, market_data)
    }

    fn estimate_commission(&self, _order: &Order, fill_price: f64, fill_quantity: f64) -> f64 {
        self.transaction_costs
            .calculate_commission(fill_quantity, fill_price, false)
    }
}

/// Execution model factory
pub struct ExecutionModelFactory;

impl ExecutionModelFactory {
    pub fn create(
        model_type: ExecutionModelType,
        costs: TransactionCostModel,
    ) -> Box<dyn ExecutionModel> {
        match model_type {
            ExecutionModelType::Perfect => Box::new(PerfectExecution),
            ExecutionModelType::NextBar => Box::new(NextBarExecution::new(true)),
            ExecutionModelType::VWAP => Box::new(VWAPExecution::new(0.25).with_costs(costs)),
            ExecutionModelType::Realistic => Box::new(RealisticExecution::new().with_costs(costs)),
        }
    }
}

/// Slippage models for more sophisticated estimation
pub mod slippage {
    use crate::types::*;

    /// Almgren-Chriss market impact model
    pub fn almgren_chriss(
        volatility: f64,
        daily_volume: f64,
        order_size: f64,
        time_horizon: f64, // in days
        sigma: f64,        // volatility parameter
        eta: f64,          // temporary impact parameter
    ) -> f64 {
        // Permanent impact: sigma * volatility * (order_size / daily_volume)
        // Temporary impact: eta * volatility * sqrt(order_size / daily_volume / time_horizon)
        let participation = order_size / (daily_volume * time_horizon).max(1.0);
        let permanent = sigma * volatility * participation;
        let temporary = eta * volatility * participation.sqrt();
        permanent + temporary
    }

    /// Square-root market impact model
    pub fn square_root_impact(
        volatility: f64,
        adv: f64, // Average daily volume
        order_size: f64,
        spread: f64,
    ) -> f64 {
        let participation = order_size / adv.max(1.0);
        // Slippage = spread/2 + k * volatility * sqrt(participation)
        let k = 0.1; // Calibrated constant
        spread * 0.5 + k * volatility * participation.sqrt()
    }

    /// Linear market impact model
    pub fn linear_impact(order_size: f64, adv: f64, spread: f64, impact_coefficient: f64) -> f64 {
        let participation = order_size / adv.max(1.0);
        spread * 0.5 + impact_coefficient * participation
    }

    /// Volume-weighted slippage
    pub fn vwap_slippage(
        order: &Order,
        bars: &[MarketSnapshot],
        transaction_costs: &TransactionCostModel,
    ) -> f64 {
        if bars.is_empty() {
            return 0.0;
        }

        let total_volume: f64 = bars.iter().filter_map(|b| b.volume).sum();
        if total_volume <= 0.0 {
            return 0.0;
        }

        let participation = order.quantity / total_volume;
        let avg_spread: f64 = bars
            .iter()
            .filter_map(|b| match (b.bid, b.ask) {
                (Some(bid), Some(ask)) if ask > bid => Some(ask - bid),
                _ => None,
            })
            .sum::<f64>()
            / bars.len().max(1) as f64;

        let mid_price: f64 =
            bars.iter().filter_map(|b| b.last).sum::<f64>() / bars.len().max(1) as f64;

        avg_spread * 0.5
            + mid_price
                * transaction_costs.market_impact_coefficient
                * participation.powf(transaction_costs.market_impact_exponent)
    }
}

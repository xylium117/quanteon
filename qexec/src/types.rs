//! Core types for the backtesting engine

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Unique identifier for backtest runs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BacktestId(pub Uuid);

impl BacktestId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for BacktestId {
    fn default() -> Self {
        Self::new()
    }
}

/// Order side
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    Buy,
    Sell,
}

/// Order type
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum OrderType {
    Market,
    Limit { price: f64 },
    Stop { price: f64 },
    StopLimit { stop_price: f64, limit_price: f64 },
}

/// Time in force
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum TimeInForce {
    Day,
    GTC,                // Good Till Cancelled
    IOC,                // Immediate Or Cancel
    FOK,                // Fill Or Kill
    GTD(DateTime<Utc>), // Good Till Date
}

/// Order status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderStatus {
    New,
    PartiallyFilled,
    Filled,
    Cancelled,
    Rejected,
    Expired,
}

/// Order representation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: Uuid,
    pub backtest_id: BacktestId,
    pub symbol: String,
    pub side: Side,
    pub order_type: OrderType,
    pub quantity: f64,
    pub filled_quantity: f64,
    pub avg_fill_price: f64,
    pub status: OrderStatus,
    pub time_in_force: TimeInForce,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub strategy_id: Option<String>,
    pub metadata: HashMap<String, String>,
}

impl Order {
    pub fn new_market(backtest_id: BacktestId, symbol: String, side: Side, quantity: f64) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            backtest_id,
            symbol,
            side,
            order_type: OrderType::Market,
            quantity,
            filled_quantity: 0.0,
            avg_fill_price: 0.0,
            status: OrderStatus::New,
            time_in_force: TimeInForce::Day,
            created_at: now,
            updated_at: now,
            strategy_id: None,
            metadata: HashMap::new(),
        }
    }

    pub fn new_limit(
        backtest_id: BacktestId,
        symbol: String,
        side: Side,
        quantity: f64,
        price: f64,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            backtest_id,
            symbol,
            side,
            order_type: OrderType::Limit { price },
            quantity,
            filled_quantity: 0.0,
            avg_fill_price: 0.0,
            status: OrderStatus::New,
            time_in_force: TimeInForce::Day,
            created_at: now,
            updated_at: now,
            strategy_id: None,
            metadata: HashMap::new(),
        }
    }

    pub fn remaining_quantity(&self) -> f64 {
        self.quantity - self.filled_quantity
    }

    pub fn is_complete(&self) -> bool {
        matches!(
            self.status,
            OrderStatus::Filled
                | OrderStatus::Cancelled
                | OrderStatus::Rejected
                | OrderStatus::Expired
        )
    }
}

/// Fill/Execution representation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fill {
    pub id: Uuid,
    pub order_id: Uuid,
    pub symbol: String,
    pub side: Side,
    pub quantity: f64,
    pub price: f64,
    pub commission: f64,
    pub timestamp: DateTime<Utc>,
    pub liquidity: LiquidityFlag,
}

/// Liquidity flag for fill classification
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiquidityFlag {
    Maker,
    Taker,
    Unknown,
}

/// Portfolio position
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub symbol: String,
    pub quantity: f64,
    pub avg_cost: f64,
    pub market_value: f64,
    pub unrealized_pnl: f64,
    pub realized_pnl: f64,
    pub last_price: f64,
    pub last_update: DateTime<Utc>,
}

impl Position {
    pub fn new(symbol: String) -> Self {
        Self {
            symbol,
            quantity: 0.0,
            avg_cost: 0.0,
            market_value: 0.0,
            unrealized_pnl: 0.0,
            realized_pnl: 0.0,
            last_price: 0.0,
            last_update: Utc::now(),
        }
    }

    pub fn is_long(&self) -> bool {
        self.quantity > 0.0
    }

    pub fn is_short(&self) -> bool {
        self.quantity < 0.0
    }

    pub fn is_flat(&self) -> bool {
        self.quantity.abs() < f64::EPSILON
    }
}

/// Portfolio state at a point in time
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioState {
    pub timestamp: DateTime<Utc>,
    pub initial_capital: f64,
    pub cash: f64,
    pub positions: HashMap<String, Position>,
    pub total_value: f64,
    pub total_pnl: f64,
    pub daily_pnl: f64,
    pub leverage: f64,
}

impl PortfolioState {
    pub fn new(initial_cash: f64) -> Self {
        Self {
            timestamp: Utc::now(),
            initial_capital: initial_cash,
            cash: initial_cash,
            positions: HashMap::new(),
            total_value: initial_cash,
            total_pnl: 0.0,
            daily_pnl: 0.0,
            leverage: 0.0,
        }
    }

    pub fn update_market_values(&mut self, prices: &HashMap<String, f64>) {
        self.total_value = self.cash;
        self.total_pnl = 0.0;

        for (symbol, position) in &mut self.positions {
            if let Some(&price) = prices.get(symbol) {
                position.last_price = price;
                position.market_value = position.quantity * price;
                position.unrealized_pnl = (price - position.avg_cost) * position.quantity;
                self.total_value += position.market_value;
                self.total_pnl += position.unrealized_pnl + position.realized_pnl;
                position.last_update = Utc::now();
            }
        }

        // Calculate leverage
        let gross_exposure: f64 = self.positions.values().map(|p| p.market_value.abs()).sum();
        if self.total_value > 0.0 {
            self.leverage = gross_exposure / self.total_value;
        }
    }
}

/// Market data event for backtesting
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MarketEvent {
    Bar {
        symbol: String,
        timestamp: DateTime<Utc>,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
    },
    Tick {
        symbol: String,
        timestamp: DateTime<Utc>,
        price: f64,
        volume: f64,
        side: Option<Side>,
    },
    Quote {
        symbol: String,
        timestamp: DateTime<Utc>,
        bid: f64,
        bid_size: f64,
        ask: f64,
        ask_size: f64,
    },
    CorporateAction {
        symbol: String,
        timestamp: DateTime<Utc>,
        action_type: CorporateActionType,
        ratio: f64,
    },
}

/// Corporate action types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CorporateActionType {
    Split,
    Dividend,
    Merger,
    Spinoff,
    SymbolChange,
}

/// Execution model trait for simulating fills
pub trait ExecutionModel: Send + Sync {
    fn execute(
        &self,
        order: &Order,
        market_data: &MarketSnapshot,
        portfolio: &PortfolioState,
    ) -> Vec<Fill>;
    fn estimate_slippage(&self, order: &Order, market_data: &MarketSnapshot) -> f64;
    fn estimate_commission(&self, order: &Order, fill_price: f64, fill_quantity: f64) -> f64;
}

/// Market snapshot for execution simulation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketSnapshot {
    pub timestamp: DateTime<Utc>,
    pub symbol: String,
    pub bid: Option<f64>,
    pub ask: Option<f64>,
    pub last: Option<f64>,
    pub bid_size: Option<f64>,
    pub ask_size: Option<f64>,
    pub volume: Option<f64>,
    pub open: Option<f64>,
    pub high: Option<f64>,
    pub low: Option<f64>,
    pub vwap: Option<f64>,
}

/// Transaction cost model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionCostModel {
    pub commission_per_share: f64,
    pub commission_per_contract: f64,
    pub commission_min: f64,
    pub commission_max_pct: f64,
    pub spread_bps: f64,
    pub market_impact_coefficient: f64,
    pub market_impact_exponent: f64,
}

impl Default for TransactionCostModel {
    fn default() -> Self {
        Self {
            commission_per_share: 0.005,
            commission_per_contract: 1.0,
            commission_min: 1.0,
            commission_max_pct: 0.01,
            spread_bps: 10.0,
            market_impact_coefficient: 0.1,
            market_impact_exponent: 0.5,
        }
    }
}

impl TransactionCostModel {
    pub fn calculate_commission(&self, quantity: f64, price: f64, is_futures: bool) -> f64 {
        let notional = quantity.abs() * price;
        let commission = if is_futures {
            self.commission_per_contract * quantity.abs().ceil()
        } else {
            self.commission_per_share * quantity.abs()
        };
        commission
            .max(self.commission_min)
            .min(notional * self.commission_max_pct)
    }

    pub fn calculate_slippage(&self, order: &Order, snapshot: &MarketSnapshot) -> f64 {
        let mid_price = match (snapshot.bid, snapshot.ask) {
            (Some(bid), Some(ask)) => (bid + ask) / 2.0,
            (Some(last), None) | (None, Some(last)) => last,
            _ => return 0.0,
        };

        let spread = match (snapshot.bid, snapshot.ask) {
            (Some(bid), Some(ask)) if ask > bid => ask - bid,
            _ => mid_price * self.spread_bps / 10000.0,
        };

        let participation_rate = if let Some(vol) = snapshot.volume {
            if vol > 0.0 {
                order.quantity / vol
            } else {
                0.0
            }
        } else {
            0.0
        };

        let spread_cost = spread * 0.5; // Half spread
        let impact_cost = mid_price
            * self.market_impact_coefficient
            * participation_rate.powf(self.market_impact_exponent);

        let side_multiplier = match order.side {
            Side::Buy => 1.0,
            Side::Sell => -1.0,
        };

        side_multiplier * (spread_cost + impact_cost)
    }
}

/// Backtest configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestConfig {
    pub start_date: DateTime<Utc>,
    pub end_date: DateTime<Utc>,
    pub initial_capital: f64,
    pub base_currency: String,
    pub symbols: Vec<String>,
    pub benchmark_symbol: Option<String>,
    pub execution_model: ExecutionModelType,
    pub transaction_costs: TransactionCostModel,
    pub data_frequency: DataFrequency,
    pub warmup_period: Option<chrono::Duration>,
    pub max_leverage: f64,
    pub margin_requirement: f64,
    pub interest_rate: f64,
    pub borrow_rate: f64,
    pub enable_shorting: bool,
    pub position_limit_pct: f64,
    pub sector_limit_pct: f64,
    pub turnover_limit_pct: f64,
}

impl Default for BacktestConfig {
    fn default() -> Self {
        Self {
            start_date: Utc::now() - chrono::Duration::days(365),
            end_date: Utc::now(),
            initial_capital: 1_000_000.0,
            base_currency: "USD".to_string(),
            symbols: vec![],
            benchmark_symbol: None,
            execution_model: ExecutionModelType::Realistic,
            transaction_costs: TransactionCostModel::default(),
            data_frequency: DataFrequency::Daily,
            warmup_period: None,
            max_leverage: 1.0,
            margin_requirement: 0.5,
            interest_rate: 0.02,
            borrow_rate: 0.04,
            enable_shorting: false,
            position_limit_pct: 1.0,
            sector_limit_pct: 1.0,
            turnover_limit_pct: 1.0,
        }
    }
}

/// Execution model types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionModelType {
    /// Fill at next open/close
    NextBar,
    /// Fill at VWAP with slippage
    VWAP,
    /// Realistic with spread, impact, latency
    Realistic,
    /// Perfect execution (no costs)
    Perfect,
}

/// Data frequency
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataFrequency {
    Tick,
    Second,
    Minute,
    Hour,
    Daily,
}

/// Strategy trait for backtesting
pub trait Strategy: Send + Sync {
    fn on_start(&mut self, config: &BacktestConfig, portfolio: &PortfolioState);
    fn on_bar(&mut self, bar: &MarketEvent, portfolio: &PortfolioState) -> Vec<Order>;
    fn on_tick(&mut self, tick: &MarketEvent, portfolio: &PortfolioState) -> Vec<Order>;
    fn on_fill(&mut self, fill: &Fill, portfolio: &PortfolioState);
    fn on_end(&mut self, portfolio: &PortfolioState) -> BacktestResult;
    fn name(&self) -> &str;
    fn parameters(&self) -> HashMap<String, f64>;
}

/// Backtest results
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BacktestResult {
    pub backtest_id: BacktestId,
    pub config: BacktestConfig,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub total_return: f64,
    pub annualized_return: f64,
    pub volatility: f64,
    pub sharpe_ratio: f64,
    pub sortino_ratio: f64,
    pub calmar_ratio: f64,
    pub max_drawdown: f64,
    pub max_drawdown_duration: chrono::Duration,
    pub total_trades: usize,
    pub winning_trades: usize,
    pub losing_trades: usize,
    pub win_rate: f64,
    pub avg_win: f64,
    pub avg_loss: f64,
    pub profit_factor: f64,
    pub expectancy: f64,
    pub total_commission: f64,
    pub total_slippage: f64,
    pub total_turnover: f64,
    pub equity_curve: Vec<EquityPoint>,
    pub drawdown_curve: Vec<DrawdownPoint>,
    pub monthly_returns: HashMap<String, f64>,
    pub yearly_returns: HashMap<i32, f64>,
    pub rolling_sharpe: Vec<RollingMetric>,
    pub rolling_volatility: Vec<RollingMetric>,
    pub benchmark_comparison: Option<BenchmarkComparison>,
    pub positions_history: Vec<PortfolioSnapshot>,
    pub trade_log: Vec<TradeRecord>,
}

impl BacktestResult {
    /// Create a basic BacktestResult from a PortfolioState (for strategy on_end)
    pub fn from_portfolio(portfolio: &PortfolioState, backtest_id: BacktestId) -> Self {
        let total_return = if portfolio.initial_capital > 0.0 {
            (portfolio.total_value - portfolio.initial_capital) / portfolio.initial_capital
        } else {
            0.0
        };

        Self {
            backtest_id,
            config: BacktestConfig::default(),
            start_time: portfolio.timestamp,
            end_time: portfolio.timestamp,
            total_return,
            annualized_return: 0.0,
            volatility: 0.0,
            sharpe_ratio: 0.0,
            sortino_ratio: 0.0,
            calmar_ratio: 0.0,
            max_drawdown: 0.0,
            max_drawdown_duration: chrono::Duration::zero(),
            total_trades: 0,
            winning_trades: 0,
            losing_trades: 0,
            win_rate: 0.0,
            avg_win: 0.0,
            avg_loss: 0.0,
            profit_factor: 0.0,
            expectancy: 0.0,
            total_commission: 0.0,
            total_slippage: 0.0,
            total_turnover: 0.0,
            equity_curve: Vec::new(),
            drawdown_curve: Vec::new(),
            monthly_returns: HashMap::new(),
            yearly_returns: HashMap::new(),
            rolling_sharpe: Vec::new(),
            rolling_volatility: Vec::new(),
            benchmark_comparison: None,
            positions_history: Vec::new(),
            trade_log: Vec::new(),
        }
    }
}

/// Equity curve point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquityPoint {
    pub timestamp: DateTime<Utc>,
    pub equity: f64,
    pub cash: f64,
    pub positions_value: f64,
    pub leverage: f64,
}

/// Drawdown point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawdownPoint {
    pub timestamp: DateTime<Utc>,
    pub drawdown: f64,
    pub peak: f64,
    pub valley: f64,
    pub duration: chrono::Duration,
}

/// Rolling metric point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollingMetric {
    pub timestamp: DateTime<Utc>,
    pub value: f64,
    pub window: chrono::Duration,
}

/// Benchmark comparison
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkComparison {
    pub benchmark_return: f64,
    pub alpha: f64,
    pub beta: f64,
    pub information_ratio: f64,
    pub tracking_error: f64,
    pub correlation: f64,
    pub up_capture: f64,
    pub down_capture: f64,
}

/// Portfolio snapshot for history
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioSnapshot {
    pub timestamp: DateTime<Utc>,
    pub positions: HashMap<String, Position>,
    pub cash: f64,
    pub total_value: f64,
}

/// Individual trade record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeRecord {
    pub trade_id: Uuid,
    pub symbol: String,
    pub side: Side,
    pub entry_time: DateTime<Utc>,
    pub entry_price: f64,
    pub exit_time: Option<DateTime<Utc>>,
    pub exit_price: Option<f64>,
    pub quantity: f64,
    pub pnl: f64,
    pub commission: f64,
    pub slippage: f64,
    pub duration: Option<chrono::Duration>,
    pub return_pct: f64,
    pub mae: f64, // Maximum Adverse Excursion
    pub mfe: f64, // Maximum Favorable Excursion
}

impl TradeRecord {
    pub fn is_closed(&self) -> bool {
        self.exit_time.is_some()
    }

    pub fn is_long(&self) -> bool {
        matches!(self.side, Side::Buy)
    }
}

/// Performance metrics calculator
pub mod metrics {
    use super::*;
    use chrono::Duration;

    pub fn calculate_returns(equity_curve: &[EquityPoint]) -> Vec<f64> {
        equity_curve
            .windows(2)
            .map(|w| (w[1].equity - w[0].equity) / w[0].equity)
            .collect()
    }

    pub fn calculate_sharpe(returns: &[f64], risk_free: f64, periods_per_year: f64) -> f64 {
        if returns.is_empty() {
            return 0.0;
        }
        let mean = returns.iter().sum::<f64>() / returns.len() as f64;
        let std = (returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>()
            / (returns.len() - 1).max(1) as f64)
            .sqrt();
        if std > 0.0 {
            (mean - risk_free / periods_per_year) / std * periods_per_year.sqrt()
        } else {
            0.0
        }
    }

    pub fn calculate_sortino(returns: &[f64], risk_free: f64, periods_per_year: f64) -> f64 {
        if returns.is_empty() {
            return 0.0;
        }
        let mean = returns.iter().sum::<f64>() / returns.len() as f64;
        let downside_returns: Vec<f64> = returns.iter().filter(|&&r| r < 0.0).copied().collect();
        if downside_returns.is_empty() {
            return f64::INFINITY;
        }
        let downside_std = (downside_returns
            .iter()
            .map(|r| (r - mean).powi(2))
            .sum::<f64>()
            / downside_returns.len() as f64)
            .sqrt();
        if downside_std > 0.0 {
            (mean - risk_free / periods_per_year) / downside_std * periods_per_year.sqrt()
        } else {
            0.0
        }
    }

    pub fn calculate_max_drawdown(equity_curve: &[EquityPoint]) -> (f64, Duration) {
        let mut peak = 0.0;
        let mut max_dd = 0.0;
        let mut max_duration = Duration::zero();
        let mut peak_time = equity_curve
            .first()
            .map(|p| p.timestamp)
            .unwrap_or_else(Utc::now);

        for point in equity_curve {
            if point.equity > peak {
                peak = point.equity;
                peak_time = point.timestamp;
            }
            let dd = (peak - point.equity) / peak;
            if dd > max_dd {
                max_dd = dd;
                max_duration = point.timestamp - peak_time;
            }
        }

        (max_dd, max_duration)
    }

    pub fn calculate_calmar(annualized_return: f64, max_drawdown: f64) -> f64 {
        if max_drawdown > 0.0 {
            annualized_return / max_drawdown
        } else {
            0.0
        }
    }

    pub fn calculate_win_rate(trades: &[TradeRecord]) -> (f64, usize, usize) {
        let closed: Vec<_> = trades.iter().filter(|t| t.is_closed()).collect();
        if closed.is_empty() {
            return (0.0, 0, 0);
        }
        let winning = closed.iter().filter(|t| t.pnl > 0.0).count();
        let losing = closed.iter().filter(|t| t.pnl < 0.0).count();
        (winning as f64 / closed.len() as f64, winning, losing)
    }

    pub fn calculate_profit_factor(trades: &[TradeRecord]) -> f64 {
        let gross_profit: f64 = trades.iter().filter(|t| t.pnl > 0.0).map(|t| t.pnl).sum();
        let gross_loss: f64 = trades
            .iter()
            .filter(|t| t.pnl < 0.0)
            .map(|t| t.pnl.abs())
            .sum();
        if gross_loss > 0.0 {
            gross_profit / gross_loss
        } else if gross_profit > 0.0 {
            f64::INFINITY
        } else {
            0.0
        }
    }

    pub fn calculate_expectancy(trades: &[TradeRecord]) -> f64 {
        let closed: Vec<_> = trades.iter().filter(|t| t.is_closed()).collect();
        if closed.is_empty() {
            return 0.0;
        }
        let win_rate = closed.iter().filter(|t| t.pnl > 0.0).count() as f64 / closed.len() as f64;
        let avg_win: f64 = closed
            .iter()
            .filter(|t| t.pnl > 0.0)
            .map(|t| t.pnl)
            .sum::<f64>()
            / closed.iter().filter(|t| t.pnl > 0.0).count().max(1) as f64;
        let avg_loss: f64 = closed
            .iter()
            .filter(|t| t.pnl < 0.0)
            .map(|t| t.pnl.abs())
            .sum::<f64>()
            / closed.iter().filter(|t| t.pnl < 0.0).count().max(1) as f64;
        win_rate * avg_win - (1.0 - win_rate) * avg_loss
    }

    pub fn resample_to_monthly(equity_curve: &[EquityPoint]) -> HashMap<String, f64> {
        let mut monthly = HashMap::new();
        for point in equity_curve {
            let key = point.timestamp.format("%Y-%m").to_string();
            monthly.entry(key).or_insert(point.equity);
        }
        let mut sorted: Vec<_> = monthly.into_iter().collect();
        sorted.sort_by_key(|(k, _)| k.clone());
        let mut result = HashMap::new();
        let mut prev_equity = None;
        for (month, equity) in sorted {
            if let Some(prev) = prev_equity {
                result.insert(month, (equity - prev) / prev);
            }
            prev_equity = Some(equity);
        }
        result
    }

    pub fn rolling_sharpe(
        equity_curve: &[EquityPoint],
        window: Duration,
        risk_free: f64,
    ) -> Vec<RollingMetric> {
        let returns = calculate_returns(equity_curve);
        let periods_per_year = match window.num_days() {
            d if d >= 365 => 1.0,
            d if d >= 30 => 12.0,
            d if d >= 7 => 52.0,
            _ => 252.0,
        };
        let window_size = (window.num_days() as usize).max(1);

        returns
            .windows(window_size)
            .enumerate()
            .map(|(i, window_returns)| {
                let timestamp = equity_curve[i + window_size].timestamp;
                let value = calculate_sharpe(window_returns, risk_free, periods_per_year);
                RollingMetric {
                    timestamp,
                    value,
                    window,
                }
            })
            .collect()
    }
}

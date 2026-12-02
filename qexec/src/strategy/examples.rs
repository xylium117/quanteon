//! Example strategies for backtesting

use crate::engine::parallel::ParameterSweep;
use crate::strategy::{BaseStrategy, SignalType, StrategyFactory, StrategySignal};
use crate::types::*;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use uuid::Uuid;

/// Momentum strategy factory
pub struct MomentumStrategyFactory;

impl StrategyFactory for MomentumStrategyFactory {
    fn create(&self, params: &HashMap<String, f64>) -> Box<dyn Strategy> {
        Box::new(MomentumStrategy::new(params))
    }

    fn param_space(&self) -> Vec<ParameterSweep> {
        vec![
            ParameterSweep {
                param_name: "lookback".to_string(),
                values: vec![10.0, 20.0, 50.0, 100.0, 200.0],
                fixed_params: HashMap::new(),
            },
            ParameterSweep {
                param_name: "threshold".to_string(),
                values: vec![0.0, 0.01, 0.02, 0.05],
                fixed_params: HashMap::new(),
            },
            ParameterSweep {
                param_name: "holding_period".to_string(),
                values: vec![5.0, 10.0, 20.0, 60.0],
                fixed_params: HashMap::new(),
            },
        ]
    }

    fn name(&self) -> &str {
        "momentum"
    }
}

/// Momentum strategy - buy assets with positive momentum
pub struct MomentumStrategy {
    base: BaseStrategy,
    prices: HashMap<String, Vec<f64>>,
    lookback: usize,
    threshold: f64,
    holding_period: usize,
    entry_times: HashMap<String, DateTime<Utc>>,
}

impl MomentumStrategy {
    pub fn new(params: &HashMap<String, f64>) -> Self {
        let lookback = params.get("lookback").copied().unwrap_or(20.0) as usize;
        let threshold = params.get("threshold").copied().unwrap_or(0.0);
        let holding_period = params.get("holding_period").copied().unwrap_or(20.0) as usize;

        let mut base = BaseStrategy::new("momentum".to_string());
        base.parameters
            .insert("lookback".to_string(), lookback as f64);
        base.parameters.insert("threshold".to_string(), threshold);
        base.parameters
            .insert("holding_period".to_string(), holding_period as f64);

        Self {
            base,
            prices: HashMap::new(),
            lookback,
            threshold,
            holding_period,
            entry_times: HashMap::new(),
        }
    }
}

impl Strategy for MomentumStrategy {
    fn on_start(&mut self, _config: &BacktestConfig, _portfolio: &PortfolioState) {
        self.prices.clear();
        self.entry_times.clear();
    }

    fn on_bar(&mut self, bar: &MarketEvent, portfolio: &PortfolioState) -> Vec<Order> {
        let mut orders = Vec::new();

        if let MarketEvent::Bar {
            symbol,
            timestamp,
            close,
            ..
        } = bar
        {
            // Store price history
            let history = self.prices.entry(symbol.clone()).or_insert_with(Vec::new);
            history.push(*close);

            // Keep only needed history
            if history.len() > self.lookback + 1 {
                history.remove(0);
            }

            // Need enough history
            if history.len() < self.lookback {
                return orders;
            }

            // Calculate momentum (return over lookback period)
            let momentum = (history.last().unwrap() - history[history.len() - self.lookback])
                / history[history.len() - self.lookback];

            let position = portfolio.positions.get(symbol);
            let has_position = position.map(|p| !p.is_flat()).unwrap_or(false);

            // Entry logic
            if !has_position && momentum > self.threshold {
                let signal = StrategySignal {
                    timestamp: *timestamp,
                    symbol: symbol.clone(),
                    signal_type: SignalType::Buy,
                    strength: momentum.min(1.0).max(0.0),
                    target_weight: None,
                    target_price: None,
                    metadata: HashMap::new(),
                };

                if let Some(qty) = self.generate_order(&signal, portfolio, *close) {
                    orders.push(qty);
                    self.entry_times.insert(symbol.clone(), *timestamp);
                }
            }

            // Exit logic - holding period or momentum reversal
            if has_position {
                if let Some(entry_time) = self.entry_times.get(symbol) {
                    let held_days = (*timestamp - *entry_time).num_days();

                    if held_days >= self.holding_period as i64 || momentum < -self.threshold {
                        let signal = StrategySignal {
                            timestamp: *timestamp,
                            symbol: symbol.clone(),
                            signal_type: SignalType::CloseLong,
                            strength: 1.0,
                            target_weight: None,
                            target_price: None,
                            metadata: HashMap::new(),
                        };

                        if let Some(qty) = self.generate_order(&signal, portfolio, *close) {
                            orders.push(qty);
                            self.entry_times.remove(symbol);
                        }
                    }
                }
            }
        }

        orders
    }

    fn on_tick(&mut self, _tick: &MarketEvent, _portfolio: &PortfolioState) -> Vec<Order> {
        Vec::new()
    }

    fn on_fill(&mut self, _fill: &Fill, _portfolio: &PortfolioState) {}

    fn on_end(&mut self, portfolio: &PortfolioState) -> BacktestResult {
        // Generate result from portfolio analytics
        BacktestResult::from_portfolio(portfolio, BacktestId::new())
    }

    fn name(&self) -> &str {
        "momentum"
    }

    fn parameters(&self) -> HashMap<String, f64> {
        self.base.parameters.clone()
    }
}

impl MomentumStrategy {
    fn generate_order(
        &self,
        signal: &StrategySignal,
        portfolio: &PortfolioState,
        price: f64,
    ) -> Option<Order> {
        let qty = self.base.calculate_position_size(signal, portfolio, price);
        if qty <= 0.0 {
            return None;
        }

        Some(Order {
            id: Uuid::new_v4(),
            backtest_id: BacktestId::new(),
            symbol: signal.symbol.clone(),
            side: match signal.signal_type {
                SignalType::Buy => Side::Buy,
                SignalType::Sell | SignalType::CloseLong => Side::Sell,
                SignalType::CloseShort => Side::Buy,
                _ => return None,
            },
            order_type: OrderType::Market,
            quantity: qty.abs(),
            filled_quantity: 0.0,
            avg_fill_price: 0.0,
            status: OrderStatus::New,
            time_in_force: TimeInForce::Day,
            created_at: signal.timestamp,
            updated_at: signal.timestamp,
            strategy_id: Some(self.name().to_string()),
            metadata: HashMap::new(),
        })
    }
}

/// Mean reversion strategy factory
pub struct MeanReversionStrategyFactory;

impl StrategyFactory for MeanReversionStrategyFactory {
    fn create(&self, params: &HashMap<String, f64>) -> Box<dyn Strategy> {
        Box::new(MeanReversionStrategy::new(params))
    }

    fn param_space(&self) -> Vec<ParameterSweep> {
        vec![
            ParameterSweep {
                param_name: "lookback".to_string(),
                values: vec![10.0, 20.0, 50.0],
                fixed_params: HashMap::new(),
            },
            ParameterSweep {
                param_name: "z_threshold".to_string(),
                values: vec![1.5, 2.0, 2.5, 3.0],
                fixed_params: HashMap::new(),
            },
        ]
    }

    fn name(&self) -> &str {
        "mean_reversion"
    }
}

/// Mean reversion strategy - buy when price deviates below mean
pub struct MeanReversionStrategy {
    base: BaseStrategy,
    prices: HashMap<String, Vec<f64>>,
    lookback: usize,
    z_threshold: f64,
}

impl MeanReversionStrategy {
    pub fn new(params: &HashMap<String, f64>) -> Self {
        let lookback = params.get("lookback").copied().unwrap_or(20.0) as usize;
        let z_threshold = params.get("z_threshold").copied().unwrap_or(2.0);

        let mut base = BaseStrategy::new("mean_reversion".to_string());
        base.parameters
            .insert("lookback".to_string(), lookback as f64);
        base.parameters
            .insert("z_threshold".to_string(), z_threshold);

        Self {
            base,
            prices: HashMap::new(),
            lookback,
            z_threshold,
        }
    }

    fn calculate_zscore(&self, prices: &[f64]) -> f64 {
        if prices.len() < 2 {
            return 0.0;
        }
        let mean = prices.iter().sum::<f64>() / prices.len() as f64;
        let std = (prices.iter().map(|p| (p - mean).powi(2)).sum::<f64>()
            / (prices.len() - 1) as f64)
            .sqrt();
        if std > 0.0 {
            (prices.last().unwrap() - mean) / std
        } else {
            0.0
        }
    }
}

impl Strategy for MeanReversionStrategy {
    fn on_start(&mut self, _config: &BacktestConfig, _portfolio: &PortfolioState) {
        self.prices.clear();
    }

    fn on_bar(&mut self, bar: &MarketEvent, portfolio: &PortfolioState) -> Vec<Order> {
        let mut orders = Vec::new();

        if let MarketEvent::Bar {
            symbol,
            timestamp,
            close,
            ..
        } = bar
        {
            let history = self.prices.entry(symbol.clone()).or_insert_with(Vec::new);
            history.push(*close);

            if history.len() > self.lookback {
                history.remove(0);
            }

            if history.len() < self.lookback {
                return orders;
            }

            let history_clone = history.clone();
            let zscore = self.calculate_zscore(&history_clone);
            let position = portfolio.positions.get(symbol);
            let has_position = position.map(|p| !p.is_flat()).unwrap_or(false);

            // Buy when oversold (z < -threshold)
            if !has_position && zscore < -self.z_threshold {
                let signal = StrategySignal {
                    timestamp: *timestamp,
                    symbol: symbol.clone(),
                    signal_type: SignalType::Buy,
                    strength: (-zscore / self.z_threshold).min(2.0),
                    target_weight: None,
                    target_price: None,
                    metadata: HashMap::new(),
                };

                if let Some(qty) = self.generate_order(&signal, portfolio, *close) {
                    orders.push(qty);
                }
            }

            // Sell when overbought (z > threshold)
            if !has_position && zscore > self.z_threshold {
                let signal = StrategySignal {
                    timestamp: *timestamp,
                    symbol: symbol.clone(),
                    signal_type: SignalType::Sell,
                    strength: (zscore / self.z_threshold).min(2.0),
                    target_weight: None,
                    target_price: None,
                    metadata: HashMap::new(),
                };

                if let Some(qty) = self.generate_order(&signal, portfolio, *close) {
                    orders.push(qty);
                }
            }

            // Exit when reverting to mean (|z| < 0.5)
            if has_position && zscore.abs() < 0.5 {
                let signal = StrategySignal {
                    timestamp: *timestamp,
                    symbol: symbol.clone(),
                    signal_type: if position.unwrap().is_long() {
                        SignalType::CloseLong
                    } else {
                        SignalType::CloseShort
                    },
                    strength: 1.0,
                    target_weight: None,
                    target_price: None,
                    metadata: HashMap::new(),
                };

                if let Some(qty) = self.generate_order(&signal, portfolio, *close) {
                    orders.push(qty);
                }
            }
        }

        orders
    }

    fn on_tick(&mut self, _tick: &MarketEvent, _portfolio: &PortfolioState) -> Vec<Order> {
        Vec::new()
    }

    fn on_fill(&mut self, _fill: &Fill, _portfolio: &PortfolioState) {}

    fn on_end(&mut self, portfolio: &PortfolioState) -> BacktestResult {
        BacktestResult::from_portfolio(portfolio, BacktestId::new())
    }

    fn name(&self) -> &str {
        "mean_reversion"
    }

    fn parameters(&self) -> HashMap<String, f64> {
        self.base.parameters.clone()
    }
}

impl MeanReversionStrategy {
    fn generate_order(
        &self,
        signal: &StrategySignal,
        portfolio: &PortfolioState,
        price: f64,
    ) -> Option<Order> {
        let qty = self.base.calculate_position_size(signal, portfolio, price);
        if qty <= 0.0 {
            return None;
        }

        Some(Order {
            id: Uuid::new_v4(),
            backtest_id: BacktestId::new(),
            symbol: signal.symbol.clone(),
            side: match signal.signal_type {
                SignalType::Buy => Side::Buy,
                SignalType::Sell => Side::Sell,
                SignalType::CloseLong => Side::Sell,
                SignalType::CloseShort => Side::Buy,
                _ => return None,
            },
            order_type: OrderType::Market,
            quantity: qty.abs(),
            filled_quantity: 0.0,
            avg_fill_price: 0.0,
            status: OrderStatus::New,
            time_in_force: TimeInForce::Day,
            created_at: signal.timestamp,
            updated_at: signal.timestamp,
            strategy_id: Some(self.name().to_string()),
            metadata: HashMap::new(),
        })
    }
}

/// Trend following strategy factory
pub struct TrendFollowingStrategyFactory;

impl StrategyFactory for TrendFollowingStrategyFactory {
    fn create(&self, params: &HashMap<String, f64>) -> Box<dyn Strategy> {
        Box::new(TrendFollowingStrategy::new(params))
    }

    fn param_space(&self) -> Vec<ParameterSweep> {
        vec![
            ParameterSweep {
                param_name: "fast_ma".to_string(),
                values: vec![10.0, 20.0, 50.0],
                fixed_params: HashMap::new(),
            },
            ParameterSweep {
                param_name: "slow_ma".to_string(),
                values: vec![50.0, 100.0, 200.0],
                fixed_params: HashMap::new(),
            },
        ]
    }

    fn name(&self) -> &str {
        "trend_following"
    }
}

/// Trend following strategy - moving average crossover
pub struct TrendFollowingStrategy {
    base: BaseStrategy,
    prices: HashMap<String, Vec<f64>>,
    fast_ma: usize,
    slow_ma: usize,
    position_state: HashMap<String, PositionState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PositionState {
    Flat,
    Long,
    Short,
}

impl TrendFollowingStrategy {
    pub fn new(params: &HashMap<String, f64>) -> Self {
        let fast_ma = params.get("fast_ma").copied().unwrap_or(20.0) as usize;
        let slow_ma = params.get("slow_ma").copied().unwrap_or(50.0) as usize;

        let mut base = BaseStrategy::new("trend_following".to_string());
        base.parameters
            .insert("fast_ma".to_string(), fast_ma as f64);
        base.parameters
            .insert("slow_ma".to_string(), slow_ma as f64);

        Self {
            base,
            prices: HashMap::new(),
            fast_ma,
            slow_ma,
            position_state: HashMap::new(),
        }
    }

    fn calculate_ma(&self, prices: &[f64], period: usize) -> f64 {
        if prices.len() < period {
            return prices.iter().sum::<f64>() / prices.len() as f64;
        }
        prices[prices.len() - period..].iter().sum::<f64>() / period as f64
    }
}

impl Strategy for TrendFollowingStrategy {
    fn on_start(&mut self, _config: &BacktestConfig, _portfolio: &PortfolioState) {
        self.prices.clear();
        self.position_state.clear();
    }

    fn on_bar(&mut self, bar: &MarketEvent, portfolio: &PortfolioState) -> Vec<Order> {
        let mut orders = Vec::new();

        if let MarketEvent::Bar {
            symbol,
            timestamp,
            close,
            ..
        } = bar
        {
            let history = self.prices.entry(symbol.clone()).or_insert_with(Vec::new);
            history.push(*close);

            if history.len() > self.slow_ma {
                history.remove(0);
            }

            if history.len() < self.slow_ma {
                return orders;
            }

            let history_clone = history.clone();
            let fast = self.calculate_ma(&history_clone, self.fast_ma);
            let slow = self.calculate_ma(&history_clone, self.slow_ma);

            let current_state = self
                .position_state
                .get(symbol)
                .copied()
                .unwrap_or(PositionState::Flat);
            let position = portfolio.positions.get(symbol);
            let has_position = position.map(|p| !p.is_flat()).unwrap_or(false);

            // Golden cross - fast crosses above slow
            if fast > slow && current_state != PositionState::Long {
                let signal = StrategySignal {
                    timestamp: *timestamp,
                    symbol: symbol.clone(),
                    signal_type: if has_position && position.unwrap().is_short() {
                        SignalType::CloseShort
                    } else {
                        SignalType::Buy
                    },
                    strength: ((fast - slow) / slow).min(1.0).max(0.0),
                    target_weight: None,
                    target_price: None,
                    metadata: HashMap::new(),
                };

                if let Some(qty) = self.generate_order(&signal, portfolio, *close) {
                    orders.push(qty);
                    self.position_state
                        .insert(symbol.clone(), PositionState::Long);
                }
            }

            // Death cross - fast crosses below slow
            if fast < slow && current_state != PositionState::Short {
                let signal = StrategySignal {
                    timestamp: *timestamp,
                    symbol: symbol.clone(),
                    signal_type: if has_position && position.unwrap().is_long() {
                        SignalType::CloseLong
                    } else {
                        SignalType::Sell
                    },
                    strength: ((slow - fast) / slow).min(1.0).max(0.0),
                    target_weight: None,
                    target_price: None,
                    metadata: HashMap::new(),
                };

                if let Some(qty) = self.generate_order(&signal, portfolio, *close) {
                    orders.push(qty);
                    self.position_state
                        .insert(symbol.clone(), PositionState::Short);
                }
            }
        }

        orders
    }

    fn on_tick(&mut self, _tick: &MarketEvent, _portfolio: &PortfolioState) -> Vec<Order> {
        Vec::new()
    }

    fn on_fill(&mut self, _fill: &Fill, _portfolio: &PortfolioState) {}

    fn on_end(&mut self, portfolio: &PortfolioState) -> BacktestResult {
        BacktestResult::from_portfolio(portfolio, BacktestId::new())
    }

    fn name(&self) -> &str {
        "trend_following"
    }

    fn parameters(&self) -> HashMap<String, f64> {
        self.base.parameters.clone()
    }
}

impl TrendFollowingStrategy {
    fn generate_order(
        &self,
        signal: &StrategySignal,
        portfolio: &PortfolioState,
        price: f64,
    ) -> Option<Order> {
        let qty = self.base.calculate_position_size(signal, portfolio, price);
        if qty <= 0.0 {
            return None;
        }

        Some(Order {
            id: Uuid::new_v4(),
            backtest_id: BacktestId::new(),
            symbol: signal.symbol.clone(),
            side: match signal.signal_type {
                SignalType::Buy | SignalType::CloseShort => Side::Buy,
                SignalType::Sell | SignalType::CloseLong => Side::Sell,
                _ => return None,
            },
            order_type: OrderType::Market,
            quantity: qty.abs(),
            filled_quantity: 0.0,
            avg_fill_price: 0.0,
            status: OrderStatus::New,
            time_in_force: TimeInForce::Day,
            created_at: signal.timestamp,
            updated_at: signal.timestamp,
            strategy_id: Some(self.name().to_string()),
            metadata: HashMap::new(),
        })
    }
}

/// Buy and hold benchmark strategy
pub struct BuyAndHoldStrategy {
    symbols: Vec<String>,
    invested: HashMap<String, bool>,
}

impl BuyAndHoldStrategy {
    pub fn new(symbols: Vec<String>) -> Self {
        let mut invested = HashMap::new();
        for s in &symbols {
            invested.insert(s.clone(), false);
        }
        Self { symbols, invested }
    }
}

impl Strategy for BuyAndHoldStrategy {
    fn on_start(&mut self, _config: &BacktestConfig, _portfolio: &PortfolioState) {}

    fn on_bar(&mut self, bar: &MarketEvent, portfolio: &PortfolioState) -> Vec<Order> {
        let mut orders = Vec::new();

        if let MarketEvent::Bar {
            symbol,
            timestamp,
            close,
            ..
        } = bar
        {
            if self.symbols.contains(symbol) && !self.invested.get(symbol).copied().unwrap_or(false)
            {
                if portfolio
                    .positions
                    .get(symbol)
                    .map(|p| p.is_flat())
                    .unwrap_or(true)
                {
                    // Invest equally in each symbol
                    let allocation = portfolio.total_value / self.symbols.len() as f64;
                    let qty = (allocation / close).floor();

                    if qty > 0.0 {
                        orders.push(Order {
                            id: Uuid::new_v4(),
                            backtest_id: BacktestId::new(),
                            symbol: symbol.clone(),
                            side: Side::Buy,
                            order_type: OrderType::Market,
                            quantity: qty,
                            filled_quantity: 0.0,
                            avg_fill_price: 0.0,
                            status: OrderStatus::New,
                            time_in_force: TimeInForce::Day,
                            created_at: *timestamp,
                            updated_at: *timestamp,
                            strategy_id: Some(self.name().to_string()),
                            metadata: HashMap::new(),
                        });
                        self.invested.insert(symbol.clone(), true);
                    }
                }
            }
        }

        orders
    }

    fn on_tick(&mut self, _tick: &MarketEvent, _portfolio: &PortfolioState) -> Vec<Order> {
        Vec::new()
    }

    fn on_fill(&mut self, _fill: &Fill, _portfolio: &PortfolioState) {}

    fn on_end(&mut self, portfolio: &PortfolioState) -> BacktestResult {
        BacktestResult::from_portfolio(portfolio, BacktestId::new())
    }

    fn name(&self) -> &str {
        "buy_and_hold"
    }

    fn parameters(&self) -> HashMap<String, f64> {
        HashMap::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BacktestConfig, PortfolioState};
    use chrono::Utc;
    use std::collections::HashMap;

    #[test]
    fn test_momentum_strategy() {
        let params = HashMap::from([
            ("lookback".to_string(), 10.0),
            ("threshold".to_string(), 0.0),
            ("holding_period".to_string(), 5.0),
        ]);

        let mut strategy = MomentumStrategy::new(&params);
        let config = BacktestConfig::default();
        let portfolio = PortfolioState::new(100_000.0);

        strategy.on_start(&config, &portfolio);

        // Simulate bars with positive momentum
        for i in 0..15 {
            let bar = MarketEvent::Bar {
                symbol: "AAPL".to_string(),
                timestamp: Utc::now() + chrono::Duration::days(i),
                open: 100.0 + i as f64,
                high: 101.0 + i as f64,
                low: 99.0 + i as f64,
                close: 100.0 + i as f64,
                volume: 1_000_000.0,
            };

            let orders = strategy.on_bar(&bar, &portfolio);
            if i == 10 {
                // Should generate buy order after lookback
                assert!(!orders.is_empty());
            }
        }
    }

    #[test]
    fn test_mean_reversion_strategy() {
        let params = HashMap::from([
            ("lookback".to_string(), 10.0),
            ("z_threshold".to_string(), 2.0),
        ]);

        let mut strategy = MeanReversionStrategy::new(&params);
        let config = BacktestConfig::default();
        let portfolio = PortfolioState::new(100_000.0);

        strategy.on_start(&config, &portfolio);

        // Simulate bars with mean reversion pattern
        let prices = vec![
            100.0, 101.0, 102.0, 103.0, 104.0, 105.0, 106.0, 107.0, 108.0, 109.0, 95.0,
        ]; // Drop at end

        for (i, price) in prices.iter().enumerate() {
            let bar = MarketEvent::Bar {
                symbol: "AAPL".to_string(),
                timestamp: Utc::now() + chrono::Duration::days(i as i64),
                open: *price,
                high: price + 1.0,
                low: price - 1.0,
                close: *price,
                volume: 1_000_000.0,
            };

            let orders = strategy.on_bar(&bar, &portfolio);
            if i == prices.len() - 1 {
                // Should generate buy order on oversold
                assert!(!orders.is_empty());
            }
        }
    }

    #[test]
    fn test_trend_following_strategy() {
        let params = HashMap::from([("fast_ma".to_string(), 5.0), ("slow_ma".to_string(), 10.0)]);

        let mut strategy = TrendFollowingStrategy::new(&params);
        let config = BacktestConfig::default();
        let portfolio = PortfolioState::new(100_000.0);

        strategy.on_start(&config, &portfolio);

        // Simulate uptrend
        let mut order_generated = false;
        for i in 0..15 {
            let price = 100.0 + i as f64 * 2.0; // Strong uptrend
            let bar = MarketEvent::Bar {
                symbol: "AAPL".to_string(),
                timestamp: Utc::now() + chrono::Duration::days(i),
                open: price,
                high: price + 1.0,
                low: price - 1.0,
                close: price,
                volume: 1_000_000.0,
            };

            let orders = strategy.on_bar(&bar, &portfolio);
            if !orders.is_empty() {
                order_generated = true;
            }
        }
        // Should generate buy order after slow MA (first crossover at i=9)
        assert!(order_generated, "No orders generated during uptrend");
    }
}

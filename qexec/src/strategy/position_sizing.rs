//! Position sizing algorithms

use crate::strategy::{PositionSizer, StrategySignal};
use crate::types::PortfolioState;
use std::collections::HashMap;

/// Fixed fractional position sizing (e.g., 1% of equity per trade)
pub struct FixedFractionalSizer {
    pub fraction: f64,
    pub max_position_pct: f64,
}

impl FixedFractionalSizer {
    pub fn new(fraction: f64) -> Self {
        Self {
            fraction: fraction.clamp(0.0, 1.0),
            max_position_pct: 1.0,
        }
    }

    pub fn with_max_position(mut self, max_pct: f64) -> Self {
        self.max_position_pct = max_pct.clamp(0.0, 1.0);
        self
    }
}

impl PositionSizer for FixedFractionalSizer {
    fn size_position(
        &self,
        signal: &StrategySignal,
        portfolio: &PortfolioState,
        price: f64,
        _params: &HashMap<String, f64>,
    ) -> f64 {
        if price <= 0.0 {
            return 0.0;
        }

        let target_value = portfolio.total_value * self.fraction * signal.strength.abs();
        let max_value = portfolio.total_value * self.max_position_pct;
        let qty = (target_value.min(max_value) / price).floor();

        match signal.signal_type {
            crate::strategy::SignalType::Buy => qty,
            crate::strategy::SignalType::Sell => -qty,
            _ => 0.0,
        }
    }
}

/// Kelly criterion position sizing
pub struct KellySizer {
    pub win_rate: f64,
    pub avg_win: f64,
    pub avg_loss: f64,
    pub kelly_fraction: f64, // Fraction of Kelly to use (e.g., 0.5 for half-Kelly)
    pub max_position_pct: f64,
}

impl KellySizer {
    pub fn new(win_rate: f64, avg_win: f64, avg_loss: f64) -> Self {
        Self {
            win_rate: win_rate.clamp(0.0, 1.0),
            avg_win: avg_win.max(0.0),
            avg_loss: avg_loss.max(0.0),
            kelly_fraction: 0.5,
            max_position_pct: 1.0,
        }
    }

    pub fn with_fraction(mut self, fraction: f64) -> Self {
        self.kelly_fraction = fraction.clamp(0.0, 1.0);
        self
    }

    pub fn with_max_position(mut self, max_pct: f64) -> Self {
        self.max_position_pct = max_pct.clamp(0.0, 1.0);
        self
    }

    fn kelly_percentage(&self) -> f64 {
        if self.avg_loss <= 0.0 {
            return 0.0;
        }
        let b = self.avg_win / self.avg_loss;
        let p = self.win_rate;
        let q = 1.0 - p;
        (b * p - q) / b
    }
}

impl PositionSizer for KellySizer {
    fn size_position(
        &self,
        signal: &StrategySignal,
        portfolio: &PortfolioState,
        price: f64,
        _params: &HashMap<String, f64>,
    ) -> f64 {
        if price <= 0.0 {
            return 0.0;
        }

        let kelly_pct = (self.kelly_percentage() * self.kelly_fraction)
            .max(0.0)
            .min(1.0);
        let target_value = portfolio.total_value * kelly_pct * signal.strength.abs();
        let max_value = portfolio.total_value * self.max_position_pct;
        let qty = (target_value.min(max_value) / price).floor();

        match signal.signal_type {
            crate::strategy::SignalType::Buy => qty,
            crate::strategy::SignalType::Sell => -qty,
            _ => 0.0,
        }
    }
}

/// Volatility targeting position sizing
pub struct VolatilityTargetSizer {
    pub target_volatility: f64, // Annualized target volatility
    pub lookback_days: usize,
    pub max_leverage: f64,
    pub min_position_pct: f64,
    pub max_position_pct: f64,
}

impl VolatilityTargetSizer {
    pub fn new(target_volatility: f64) -> Self {
        Self {
            target_volatility: target_volatility.max(0.0),
            lookback_days: 20,
            max_leverage: 2.0,
            min_position_pct: 0.0,
            max_position_pct: 1.0,
        }
    }

    pub fn with_lookback(mut self, days: usize) -> Self {
        self.lookback_days = days.max(1);
        self
    }

    pub fn with_max_leverage(mut self, leverage: f64) -> Self {
        self.max_leverage = leverage.max(0.0);
        self
    }

    pub fn with_position_limits(mut self, min_pct: f64, max_pct: f64) -> Self {
        self.min_position_pct = min_pct.clamp(0.0, 1.0);
        self.max_position_pct = max_pct.clamp(0.0, 1.0);
        self
    }
}

impl PositionSizer for VolatilityTargetSizer {
    fn size_position(
        &self,
        signal: &StrategySignal,
        portfolio: &PortfolioState,
        price: f64,
        _params: &HashMap<String, f64>,
    ) -> f64 {
        if price <= 0.0 || portfolio.total_value <= 0.0 {
            return 0.0;
        }

        // Estimate current portfolio volatility from recent returns
        // In practice, would use a rolling window of returns
        let current_vol = estimate_portfolio_volatility(portfolio, self.lookback_days);

        if current_vol <= 0.0 {
            return 0.0;
        }

        // Scale position to target volatility
        let vol_scalar = (self.target_volatility / current_vol).min(self.max_leverage);
        let target_pct = (vol_scalar * signal.strength.abs())
            .clamp(self.min_position_pct, self.max_position_pct);

        let target_value = portfolio.total_value * target_pct;
        let qty = (target_value / price).floor();

        match signal.signal_type {
            crate::strategy::SignalType::Buy => qty,
            crate::strategy::SignalType::Sell => -qty,
            _ => 0.0,
        }
    }
}

/// Risk parity position sizing
pub struct RiskParitySizer {
    pub target_risk: f64, // Target portfolio risk (volatility)
    pub max_position_pct: f64,
    pub correlation_lookback: usize,
}

impl RiskParitySizer {
    pub fn new(target_risk: f64) -> Self {
        Self {
            target_risk: target_risk.max(0.0),
            max_position_pct: 1.0,
            correlation_lookback: 60,
        }
    }

    pub fn with_max_position(mut self, max_pct: f64) -> Self {
        self.max_position_pct = max_pct.clamp(0.0, 1.0);
        self
    }
}

impl PositionSizer for RiskParitySizer {
    fn size_position(
        &self,
        signal: &StrategySignal,
        portfolio: &PortfolioState,
        price: f64,
        _params: &HashMap<String, f64>,
    ) -> f64 {
        // Simplified: equal risk contribution per position
        // Full implementation would use covariance matrix

        if price <= 0.0 || portfolio.total_value <= 0.0 {
            return 0.0;
        }

        let n_positions = portfolio.positions.len().max(1) as f64;
        let risk_per_position = self.target_risk / n_positions.sqrt();

        // Estimate asset volatility (simplified)
        let asset_vol =
            estimate_asset_volatility(&signal.symbol, portfolio, self.correlation_lookback);
        if asset_vol <= 0.0 {
            return 0.0;
        }

        let target_pct = (risk_per_position / asset_vol).min(self.max_position_pct);
        let target_value = portfolio.total_value * target_pct * signal.strength.abs();
        let qty = (target_value / price).floor();

        match signal.signal_type {
            crate::strategy::SignalType::Buy => qty,
            crate::strategy::SignalType::Sell => -qty,
            _ => 0.0,
        }
    }
}

/// ATR-based position sizing
pub struct ATRSizer {
    pub atr_multiple: f64,
    pub risk_per_trade_pct: f64,
    pub atr_lookback: usize,
    pub max_position_pct: f64,
}

impl ATRSizer {
    pub fn new(atr_multiple: f64, risk_per_trade_pct: f64) -> Self {
        Self {
            atr_multiple: atr_multiple.max(0.0),
            risk_per_trade_pct: risk_per_trade_pct.clamp(0.0, 1.0),
            atr_lookback: 14,
            max_position_pct: 1.0,
        }
    }
}

impl PositionSizer for ATRSizer {
    fn size_position(
        &self,
        signal: &StrategySignal,
        portfolio: &PortfolioState,
        price: f64,
        _params: &HashMap<String, f64>,
    ) -> f64 {
        if price <= 0.0 || portfolio.total_value <= 0.0 {
            return 0.0;
        }

        // Get ATR for the symbol (would come from market data)
        let atr = estimate_atr(&signal.symbol, portfolio, self.atr_lookback);
        if atr <= 0.0 {
            return 0.0;
        }

        let risk_amount = portfolio.total_value * self.risk_per_trade_pct;
        let stop_distance = atr * self.atr_multiple;
        let qty = (risk_amount / stop_distance).floor();
        let max_qty = (portfolio.total_value * self.max_position_pct / price).floor();

        let final_qty = qty.min(max_qty);

        match signal.signal_type {
            crate::strategy::SignalType::Buy => final_qty,
            crate::strategy::SignalType::Sell => -final_qty,
            _ => 0.0,
        }
    }
}

/// Helper functions for volatility/ATR estimation
fn estimate_portfolio_volatility(_portfolio: &PortfolioState, _lookback: usize) -> f64 {
    // Simplified: return a reasonable default
    // In practice, would compute from portfolio returns history
    0.15 // 15% annualized
}

fn estimate_asset_volatility(_symbol: &str, _portfolio: &PortfolioState, _lookback: usize) -> f64 {
    // Simplified: return a reasonable default
    // In practice, would compute from asset returns history
    0.25 // 25% annualized
}

fn estimate_atr(_symbol: &str, _portfolio: &PortfolioState, _lookback: usize) -> f64 {
    // Simplified: return a reasonable default
    // In practice, would compute from market data (high-low ranges)
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strategy::StrategySignal;
    use crate::types::PortfolioState;
    use chrono::Utc;
    use std::collections::HashMap;

    fn create_test_portfolio() -> PortfolioState {
        let mut p = PortfolioState::new(1_000_000.0);
        p.positions.insert(
            "AAPL".to_string(),
            crate::types::Position::new("AAPL".to_string()),
        );
        p
    }

    fn create_test_signal(signal_type: crate::strategy::SignalType) -> StrategySignal {
        StrategySignal {
            timestamp: Utc::now(),
            symbol: "AAPL".to_string(),
            signal_type,
            strength: 1.0,
            target_weight: None,
            target_price: None,
            metadata: HashMap::new(),
        }
    }

    #[test]
    fn test_fixed_fractional() {
        let sizer = FixedFractionalSizer::new(0.01); // 1% per trade
        let portfolio = create_test_portfolio();
        let signal = create_test_signal(crate::strategy::SignalType::Buy);

        let qty = sizer.size_position(&signal, &portfolio, 150.0, &HashMap::new());
        assert!((qty - 66.0).abs() < 1.0); // 1% of 1M = 10k / 150 = 66.6 shares
    }

    #[test]
    fn test_kelly_sizer() {
        let sizer = KellySizer::new(0.55, 1.5, 1.0); // 55% win rate, 1.5:1 reward:risk
        let portfolio = create_test_portfolio();
        let signal = create_test_signal(crate::strategy::SignalType::Buy);

        let qty = sizer.size_position(&signal, &portfolio, 150.0, &HashMap::new());
        assert!(qty > 0.0);
    }

    #[test]
    fn test_volatility_target() {
        let sizer = VolatilityTargetSizer::new(0.10); // 10% target vol
        let portfolio = create_test_portfolio();
        let signal = create_test_signal(crate::strategy::SignalType::Buy);

        let qty = sizer.size_position(&signal, &portfolio, 150.0, &HashMap::new());
        assert!(qty > 0.0);
    }
}

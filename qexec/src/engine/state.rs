//! Backtest state management, checkpointing, and snapshots

use crate::types::*;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Complete backtest state for checkpointing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestState {
    pub backtest_id: BacktestId,
    pub start_time: DateTime<Utc>,
    pub current_time: DateTime<Utc>,
    pub portfolio_snapshots: Vec<PortfolioSnapshot>,
    pub fills: Vec<Fill>,
    pub orders: Vec<Order>,
    pub equity_curve: Vec<EquityPoint>,
    pub drawdown_curve: Vec<DrawdownPoint>,
    pub trade_log: Vec<TradeRecord>,
    pub daily_stats: Vec<DailyStats>,
    pub risk_events: Vec<RiskEvent>,
    pub custom_data: HashMap<String, Vec<u8>>,
}

/// Portfolio snapshot at a point in time
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioSnapshot {
    pub timestamp: DateTime<Utc>,
    pub cash: f64,
    pub positions: HashMap<String, Position>,
    pub total_value: f64,
    pub total_pnl: f64,
    pub leverage: f64,
    pub daily_pnl: f64,
}

/// Daily statistics snapshot
#[derive(Debug, Clone, Serialize, Deserialize)]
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

/// Risk event for monitoring
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskEvent {
    pub timestamp: DateTime<Utc>,
    pub event_type: RiskEventType,
    pub severity: RiskSeverity,
    pub message: String,
    pub symbol: Option<String>,
    pub value: f64,
    pub limit: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskEventType {
    LeverageBreach,
    PositionLimitBreach,
    SectorLimitBreach,
    DrawdownLimitBreach,
    MarginCall,
    OrderRejected,
    StopLossTriggered,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskSeverity {
    Info,
    Warning,
    Critical,
    Emergency,
}

impl BacktestState {
    pub fn new() -> Self {
        Self {
            backtest_id: BacktestId::new(),
            start_time: Utc::now(),
            current_time: Utc::now(),
            portfolio_snapshots: Vec::new(),
            fills: Vec::new(),
            orders: Vec::new(),
            equity_curve: Vec::new(),
            drawdown_curve: Vec::new(),
            trade_log: Vec::new(),
            daily_stats: Vec::new(),
            risk_events: Vec::new(),
            custom_data: HashMap::new(),
        }
    }

    pub fn record_snapshot(&mut self, time: DateTime<Utc>, portfolio: &PortfolioState) {
        let mut peak = portfolio.total_value;
        let mut max_dd: f64 = 0.0;

        // Calculate drawdown from equity curve
        for point in &self.equity_curve {
            if point.equity > peak {
                peak = point.equity;
            }
            let dd = (peak - point.equity) / peak;
            max_dd = max_dd.max(dd);
        }

        self.current_time = time;
        self.portfolio_snapshots.push(PortfolioSnapshot {
            timestamp: time,
            cash: portfolio.cash,
            positions: portfolio.positions.clone(),
            total_value: portfolio.total_value,
            total_pnl: portfolio.total_pnl,
            leverage: portfolio.leverage,
            daily_pnl: portfolio.daily_pnl,
        });

        self.equity_curve.push(EquityPoint {
            timestamp: time,
            equity: portfolio.total_value,
            cash: portfolio.cash,
            positions_value: portfolio.total_value - portfolio.cash,
            leverage: portfolio.leverage,
        });

        self.drawdown_curve.push(DrawdownPoint {
            timestamp: time,
            drawdown: max_dd,
            peak,
            valley: portfolio.total_value,
            duration: chrono::Duration::zero(), // Would need peak time tracking
        });
    }

    pub fn record_fill(&mut self, fill: &Fill) {
        self.fills.push(fill.clone());
    }

    pub fn record_order(&mut self, order: &Order) {
        self.orders.push(order.clone());
    }

    pub fn record_trade(&mut self, trade: TradeRecord) {
        self.trade_log.push(trade);
    }

    pub fn record_daily_stats(&mut self, stats: DailyStats) {
        self.daily_stats.push(stats);
    }

    pub fn record_risk_event(&mut self, event: RiskEvent) {
        self.risk_events.push(event);
    }

    pub fn set_custom_data(&mut self, key: String, data: Vec<u8>) {
        self.custom_data.insert(key, data);
    }

    pub fn get_custom_data(&self, key: &str) -> Option<&Vec<u8>> {
        self.custom_data.get(key)
    }

    /// Get latest portfolio snapshot
    pub fn latest_snapshot(&self) -> Option<&PortfolioSnapshot> {
        self.portfolio_snapshots.last()
    }

    /// Get equity at a specific time (interpolated)
    pub fn equity_at(&self, time: DateTime<Utc>) -> Option<f64> {
        self.equity_curve
            .iter()
            .rev()
            .find(|p| p.timestamp <= time)
            .map(|p| p.equity)
    }

    /// Get total number of trades
    pub fn total_trades(&self) -> usize {
        self.trade_log.len()
    }

    /// Get winning trades
    pub fn winning_trades(&self) -> usize {
        self.trade_log.iter().filter(|t| t.pnl > 0.0).count()
    }

    /// Get losing trades
    pub fn losing_trades(&self) -> usize {
        self.trade_log.iter().filter(|t| t.pnl < 0.0).count()
    }

    /// Win rate
    pub fn win_rate(&self) -> f64 {
        let total = self.total_trades();
        if total == 0 {
            0.0
        } else {
            self.winning_trades() as f64 / total as f64
        }
    }

    /// Total commission paid
    pub fn total_commission(&self) -> f64 {
        self.fills.iter().map(|f| f.commission).sum()
    }

    /// Total slippage (approximate)
    pub fn total_slippage(&self) -> f64 {
        self.trade_log.iter().map(|t| t.slippage).sum()
    }

    /// Serialize to bytes for checkpoint storage
    pub fn to_bytes(&self) -> Result<Vec<u8>, bincode::Error> {
        bincode::serialize(self)
    }

    /// Deserialize from bytes
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, bincode::Error> {
        bincode::deserialize(bytes)
    }

    /// Save checkpoint to file
    pub fn save_checkpoint(&self, path: &std::path::Path) -> std::io::Result<()> {
        let bytes = self
            .to_bytes()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(path, bytes)
    }

    /// Load checkpoint from file
    pub fn load_checkpoint(path: &std::path::Path) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        Self::from_bytes(&bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))
    }

    /// Compress state by removing old snapshots (keep every Nth)
    pub fn compress(&mut self, keep_every: usize) {
        if keep_every <= 1 {
            return;
        }

        let snapshots_len = self.portfolio_snapshots.len();
        let mut new_snapshots = Vec::new();
        for (i, snap) in self.portfolio_snapshots.drain(..).enumerate() {
            if i % keep_every == 0 || i == snapshots_len - 1 {
                new_snapshots.push(snap);
            }
        }
        self.portfolio_snapshots = new_snapshots;

        // Same for equity curve
        let equity_len = self.equity_curve.len();
        let mut new_equity = Vec::new();
        for (i, point) in self.equity_curve.drain(..).enumerate() {
            if i % keep_every == 0 || i == equity_len - 1 {
                new_equity.push(point);
            }
        }
        self.equity_curve = new_equity;
    }
}

impl Default for BacktestState {
    fn default() -> Self {
        Self::new()
    }
}

/// State manager for handling checkpoints and recovery
pub struct StateManager {
    checkpoint_dir: std::path::PathBuf,
    checkpoint_interval: usize, // Save every N snapshots
    max_checkpoints: usize,
    snapshots_since_checkpoint: usize,
}

impl StateManager {
    pub fn new(
        checkpoint_dir: std::path::PathBuf,
        interval: usize,
        max_checkpoints: usize,
    ) -> Self {
        std::fs::create_dir_all(&checkpoint_dir).ok();
        Self {
            checkpoint_dir,
            checkpoint_interval: interval,
            max_checkpoints,
            snapshots_since_checkpoint: 0,
        }
    }

    pub fn should_checkpoint(&mut self) -> bool {
        self.snapshots_since_checkpoint += 1;
        if self.snapshots_since_checkpoint >= self.checkpoint_interval {
            self.snapshots_since_checkpoint = 0;
            true
        } else {
            false
        }
    }

    pub fn save(&self, state: &BacktestState, suffix: &str) -> std::io::Result<()> {
        let filename = format!("checkpoint_{}_{}.bin", state.backtest_id.0, suffix);
        let path = self.checkpoint_dir.join(filename);
        state.save_checkpoint(&path)?;

        // Clean old checkpoints
        self.cleanup_old_checkpoints(&state.backtest_id.0)?;

        Ok(())
    }

    pub fn load_latest(&self, backtest_id: Uuid) -> std::io::Result<Option<BacktestState>> {
        let mut entries: Vec<_> = std::fs::read_dir(&self.checkpoint_dir)?
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with(&format!("checkpoint_{}_", backtest_id))
            })
            .collect();

        entries.sort_by_key(|e| e.file_name());

        if let Some(latest) = entries.last() {
            BacktestState::load_checkpoint(&latest.path()).map(Some)
        } else {
            Ok(None)
        }
    }

    fn cleanup_old_checkpoints(&self, backtest_id: &Uuid) -> std::io::Result<()> {
        let mut entries: Vec<_> = std::fs::read_dir(&self.checkpoint_dir)?
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with(&format!("checkpoint_{}_", backtest_id))
            })
            .collect();

        entries.sort_by_key(|e| e.file_name());

        while entries.len() > self.max_checkpoints {
            if let Some(old) = entries.first() {
                std::fs::remove_file(old.path())?;
                entries.remove(0);
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{PortfolioState, Position};
    use chrono::Utc;

    #[test]
    fn test_state_recording() {
        let mut state = BacktestState::new();
        let mut portfolio = PortfolioState::new(1_000_000.0);
        portfolio
            .positions
            .insert("AAPL".to_string(), Position::new("AAPL".to_string()));

        let time = Utc::now();
        state.record_snapshot(time, &portfolio);

        assert_eq!(state.portfolio_snapshots.len(), 1);
        assert_eq!(state.equity_curve.len(), 1);
        assert_eq!(state.drawdown_curve.len(), 1);
    }

    #[test]
    fn test_trade_tracking() {
        let mut state = BacktestState::new();

        let trade = TradeRecord {
            trade_id: Uuid::new_v4(),
            symbol: "AAPL".to_string(),
            side: Side::Buy,
            entry_time: Utc::now(),
            entry_price: 150.0,
            exit_time: Some(Utc::now() + chrono::Duration::days(1)),
            exit_price: Some(160.0),
            quantity: 100.0,
            pnl: 1000.0,
            commission: 1.0,
            slippage: 0.5,
            duration: Some(chrono::Duration::days(1)),
            return_pct: 0.066,
            mae: 0.0,
            mfe: 0.0,
        };

        state.record_trade(trade);
        assert_eq!(state.total_trades(), 1);
        assert_eq!(state.winning_trades(), 1);
        assert_eq!(state.losing_trades(), 0);
        assert!((state.win_rate() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_serialization() {
        let mut state = BacktestState::new();
        state.current_time = Utc::now();

        let bytes = state.to_bytes().unwrap();
        let restored = BacktestState::from_bytes(&bytes).unwrap();

        assert_eq!(restored.backtest_id, state.backtest_id);
    }
}

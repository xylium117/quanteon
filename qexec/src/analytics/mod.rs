//! Performance analytics for backtesting

pub mod attribution;
pub mod drawdown;
pub mod reporting;
pub mod returns;
pub mod risk;
pub mod rolling;
pub mod trades;

use crate::engine::state::BacktestState;
use crate::types::*;
use chrono::{Datelike, Duration};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Main analytics engine
pub struct AnalyticsEngine {
    config: AnalyticsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsConfig {
    pub risk_free_rate: f64,
    pub periods_per_year: f64,
    pub benchmark_symbol: Option<String>,
    pub rolling_window: Duration,
    pub calculate_attribution: bool,
}

impl Default for AnalyticsConfig {
    fn default() -> Self {
        Self {
            risk_free_rate: 0.02,
            periods_per_year: 252.0,
            benchmark_symbol: None,
            rolling_window: Duration::days(63), // ~3 months
            calculate_attribution: false,
        }
    }
}

impl AnalyticsEngine {
    pub fn new(config: AnalyticsConfig) -> Self {
        Self { config }
    }

    pub fn compute(&self, state: &BacktestState) -> AnalyticsResult {
        let equity_curve = &state.equity_curve;
        let returns = self.calculate_returns(equity_curve);

        let returns_analysis = returns::analyze(
            &returns,
            self.config.risk_free_rate,
            self.config.periods_per_year,
        );
        let risk_metrics = risk::analyze(
            &returns,
            &returns_analysis,
            self.config.risk_free_rate,
            self.config.periods_per_year,
        );
        let drawdown_analysis = drawdown::analyze(equity_curve);
        let trade_analysis = trades::analyze(&state.trade_log);
        let rolling_metrics = rolling::analyze(
            equity_curve,
            self.config.rolling_window,
            self.config.risk_free_rate,
            self.config.periods_per_year,
        );

        let attribution = if self.config.calculate_attribution {
            if let Some(benchmark) = &self.config.benchmark_symbol {
                attribution::analyze(equity_curve, benchmark)
            } else {
                None
            }
        } else {
            None
        };

        AnalyticsResult {
            returns: returns_analysis,
            risk: risk_metrics,
            drawdown: drawdown_analysis,
            trades: trade_analysis,
            rolling: rolling_metrics,
            attribution,
            monthly_returns: self.calculate_monthly_returns(equity_curve),
            yearly_returns: self.calculate_yearly_returns(equity_curve),
        }
    }

    fn calculate_returns(&self, equity_curve: &[EquityPoint]) -> Vec<f64> {
        equity_curve
            .windows(2)
            .map(|w| (w[1].equity - w[0].equity) / w[0].equity)
            .collect()
    }

    fn calculate_monthly_returns(&self, equity_curve: &[EquityPoint]) -> HashMap<String, f64> {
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

    fn calculate_yearly_returns(&self, equity_curve: &[EquityPoint]) -> HashMap<i32, f64> {
        let mut yearly = HashMap::new();
        for point in equity_curve {
            let year = point.timestamp.year();
            yearly.entry(year).or_insert(point.equity);
        }

        let mut sorted: Vec<_> = yearly.into_iter().collect();
        sorted.sort_by_key(|(y, _)| *y);

        let mut result = HashMap::new();
        let mut prev_equity = None;
        for (year, equity) in sorted {
            if let Some(prev) = prev_equity {
                result.insert(year, (equity - prev) / prev);
            }
            prev_equity = Some(equity);
        }
        result
    }

    pub fn generate_report(&self, result: &AnalyticsResult) -> String {
        reporting::generate_report(result)
    }
}

/// Complete analytics result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsResult {
    pub returns: returns::ReturnsAnalysis,
    pub risk: risk::RiskMetrics,
    pub drawdown: drawdown::DrawdownAnalysis,
    pub trades: trades::TradeAnalysis,
    pub rolling: rolling::RollingMetrics,
    pub attribution: Option<attribution::AttributionResult>,
    pub monthly_returns: HashMap<String, f64>,
    pub yearly_returns: HashMap<i32, f64>,
}

impl AnalyticsResult {
    pub fn summary(&self) -> String {
        format!(
            "Total Return: {:.2}%\n\
             Annualized Return: {:.2}%\n\
             Volatility: {:.2}%\n\
             Sharpe Ratio: {:.2}\n\
             Sortino Ratio: {:.2}\n\
             Calmar Ratio: {:.2}\n\
             Max Drawdown: {:.2}%\n\
             Win Rate: {:.2}%\n\
             Profit Factor: {:.2}\n\
             Total Trades: {}",
            self.returns.total_return * 100.0,
            self.returns.annualized_return * 100.0,
            self.returns.volatility * 100.0,
            self.risk.sharpe_ratio,
            self.risk.sortino_ratio,
            self.risk.calmar_ratio,
            self.drawdown.max_drawdown * 100.0,
            self.trades.win_rate * 100.0,
            self.trades.profit_factor,
            self.trades.total_trades
        )
    }
}

impl Default for AnalyticsEngine {
    fn default() -> Self {
        Self::new(AnalyticsConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::EquityPoint;
    use chrono::Utc;

    #[test]
    fn test_analytics_engine() {
        let mut equity_curve = Vec::new();
        let mut equity = 1_000_000.0;

        for i in 0..252 {
            equity *= 1.0 + 0.0005; // 0.05% daily return
            equity_curve.push(EquityPoint {
                timestamp: Utc::now() + chrono::Duration::days(i),
                equity,
                cash: 100_000.0,
                positions_value: equity - 100_000.0,
                leverage: 1.0,
            });
        }

        let mut state = crate::engine::state::BacktestState::new();
        state.equity_curve = equity_curve;

        let engine = AnalyticsEngine::default();
        let result = engine.compute(&state);

        assert!(result.returns.total_return > 0.0);
        assert!(result.risk.sharpe_ratio > 0.0);
    }
}

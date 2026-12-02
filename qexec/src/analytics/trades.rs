//! Trade analysis

use crate::types::{Side, TradeRecord};
use chrono::Duration;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeAnalysis {
    pub total_trades: usize,
    pub winning_trades: usize,
    pub losing_trades: usize,
    pub flat_trades: usize,
    pub win_rate: f64,
    pub loss_rate: f64,
    pub avg_win: f64,
    pub avg_loss: f64,
    pub largest_win: f64,
    pub largest_loss: f64,
    pub profit_factor: f64,
    pub expectancy: f64,
    pub avg_trade_duration: Duration,
    pub avg_bars_held: f64,
    pub max_consecutive_wins: usize,
    pub max_consecutive_losses: usize,
    pub total_commission: f64,
    pub total_slippage: f64,
    pub gross_profit: f64,
    pub gross_loss: f64,
    pub net_profit: f64,
    pub avg_r_multiple: f64,
    pub trades_by_symbol: HashMap<String, SymbolTradeStats>,
    pub trades_by_side: HashMap<Side, SideTradeStats>,
    pub monthly_pnl: HashMap<String, f64>,
    pub trade_distribution: TradeDistribution,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolTradeStats {
    pub symbol: String,
    pub total_trades: usize,
    pub winning_trades: usize,
    pub losing_trades: usize,
    pub win_rate: f64,
    pub net_pnl: f64,
    pub gross_profit: f64,
    pub gross_loss: f64,
    pub avg_win: f64,
    pub avg_loss: f64,
    pub profit_factor: f64,
    pub total_commission: f64,
    pub total_slippage: f64,
    pub avg_duration: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SideTradeStats {
    pub side: Side,
    pub total_trades: usize,
    pub winning_trades: usize,
    pub win_rate: f64,
    pub net_pnl: f64,
    pub avg_pnl: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeDistribution {
    pub pnl_percentiles: HashMap<u8, f64>,
    pub duration_percentiles: HashMap<u8, f64>,
    pub pnl_histogram: Vec<HistogramBin>,
    pub duration_histogram: Vec<HistogramBin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistogramBin {
    pub lower: f64,
    pub upper: f64,
    pub count: usize,
    pub frequency: f64,
}

pub fn analyze(trades: &[TradeRecord]) -> TradeAnalysis {
    if trades.is_empty() {
        return TradeAnalysis::default();
    }

    let mut winning = 0;
    let mut losing = 0;
    let mut flat = 0;
    let mut wins = Vec::new();
    let mut losses = Vec::new();
    let mut durations = Vec::new();
    let mut consecutive_wins = 0;
    let mut consecutive_losses = 0;
    let mut max_consecutive_wins = 0;
    let mut max_consecutive_losses = 0;
    let mut total_commission = 0.0;
    let mut total_slippage = 0.0;
    let mut by_symbol: HashMap<String, Vec<&TradeRecord>> = HashMap::new();
    let mut by_side: HashMap<Side, Vec<&TradeRecord>> = HashMap::new();
    let mut monthly_pnl: HashMap<String, f64> = HashMap::new();

    for trade in trades {
        let pnl = trade.pnl;

        if pnl > 0.0 {
            winning += 1;
            wins.push(pnl);
            consecutive_wins += 1;
            consecutive_losses = 0;
            max_consecutive_wins = max_consecutive_wins.max(consecutive_wins);
        } else if pnl < 0.0 {
            losing += 1;
            losses.push(pnl.abs());
            consecutive_losses += 1;
            consecutive_wins = 0;
            max_consecutive_losses = max_consecutive_losses.max(consecutive_losses);
        } else {
            flat += 1;
            consecutive_wins = 0;
            consecutive_losses = 0;
        }

        if let Some(duration) = trade.duration {
            durations.push(duration);
        }

        total_commission += trade.commission;
        total_slippage += trade.slippage;

        // By symbol
        by_symbol
            .entry(trade.symbol.clone())
            .or_default()
            .push(trade);

        // By side
        by_side.entry(trade.side).or_default().push(trade);

        // Monthly PnL (only for closed trades)
        if let Some(exit_time) = trade.exit_time {
            let month_key = exit_time.format("%Y-%m").to_string();
            *monthly_pnl.entry(month_key).or_insert(0.0) += pnl;
        }
    }

    let total_trades = trades.len();
    let win_rate = winning as f64 / total_trades as f64;
    let loss_rate = losing as f64 / total_trades as f64;

    let avg_win = if !wins.is_empty() {
        wins.iter().sum::<f64>() / wins.len() as f64
    } else {
        0.0
    };
    let avg_loss = if !losses.is_empty() {
        losses.iter().sum::<f64>() / losses.len() as f64
    } else {
        0.0
    };
    let largest_win = wins.iter().copied().fold(0.0, f64::max);
    let largest_loss = losses.iter().copied().fold(0.0, f64::max);

    let gross_profit: f64 = wins.iter().sum();
    let gross_loss: f64 = losses.iter().sum();
    let net_profit = gross_profit - gross_loss;

    let profit_factor = if gross_loss > 0.0 {
        gross_profit / gross_loss
    } else {
        f64::INFINITY
    };

    let expectancy = if total_trades > 0 {
        (win_rate * avg_win) - (loss_rate * avg_loss)
    } else {
        0.0
    };

    let avg_trade_duration = if !durations.is_empty() {
        let total: Duration = durations.iter().sum();
        total / durations.len() as i32
    } else {
        Duration::zero()
    };

    // R-multiple calculation (using average loss as risk unit)
    let avg_r_multiple = if avg_loss > 0.0 {
        wins.iter().map(|w| w / avg_loss).sum::<f64>() / wins.len().max(1) as f64
    } else {
        0.0
    };

    // By symbol stats
    let mut trades_by_symbol = HashMap::new();
    for (symbol, symbol_trades) in by_symbol {
        let swins: Vec<f64> = symbol_trades
            .iter()
            .filter(|t| t.pnl > 0.0)
            .map(|t| t.pnl)
            .collect();
        let slosses: Vec<f64> = symbol_trades
            .iter()
            .filter(|t| t.pnl < 0.0)
            .map(|t| t.pnl.abs())
            .collect();

        let s_gross_profit: f64 = swins.iter().sum();
        let s_gross_loss: f64 = slosses.iter().sum();
        let s_net = s_gross_profit - s_gross_loss;
        let s_total = symbol_trades.len();
        let s_winning = swins.len();

        let s_avg_win = if !swins.is_empty() {
            swins.iter().sum::<f64>() / swins.len() as f64
        } else {
            0.0
        };
        let s_avg_loss = if !slosses.is_empty() {
            slosses.iter().sum::<f64>() / slosses.len() as f64
        } else {
            0.0
        };
        let s_pf = if s_gross_loss > 0.0 {
            s_gross_profit / s_gross_loss
        } else {
            f64::INFINITY
        };

        let s_commission: f64 = symbol_trades.iter().map(|t| t.commission).sum();
        let s_slippage: f64 = symbol_trades.iter().map(|t| t.slippage).sum();

        let s_durations: Vec<Duration> = symbol_trades.iter().filter_map(|t| t.duration).collect();
        let s_avg_dur = if !s_durations.is_empty() {
            let total: Duration = s_durations.iter().sum();
            total / s_durations.len() as i32
        } else {
            Duration::zero()
        };

        trades_by_symbol.insert(
            symbol.clone(),
            SymbolTradeStats {
                symbol,
                total_trades: s_total,
                winning_trades: s_winning,
                losing_trades: slosses.len(),
                win_rate: s_winning as f64 / s_total as f64,
                net_pnl: s_net,
                gross_profit: s_gross_profit,
                gross_loss: s_gross_loss,
                avg_win: s_avg_win,
                avg_loss: s_avg_loss,
                profit_factor: s_pf,
                total_commission: s_commission,
                total_slippage: s_slippage,
                avg_duration: s_avg_dur,
            },
        );
    }

    // By side stats
    let mut trades_by_side = HashMap::new();
    for (side, side_trades) in by_side {
        let side_wins = side_trades.iter().filter(|t| t.pnl > 0.0).count();
        let side_net: f64 = side_trades.iter().map(|t| t.pnl).sum();
        let side_total = side_trades.len();

        trades_by_side.insert(
            side,
            SideTradeStats {
                side,
                total_trades: side_total,
                winning_trades: side_wins,
                win_rate: side_wins as f64 / side_total as f64,
                net_pnl: side_net,
                avg_pnl: if side_total > 0 {
                    side_net / side_total as f64
                } else {
                    0.0
                },
            },
        );
    }

    // Trade distribution
    let trade_distribution = create_distribution(
        &trades.iter().map(|t| t.pnl).collect::<Vec<_>>(),
        &durations
            .iter()
            .map(|d| d.num_seconds() as f64)
            .collect::<Vec<_>>(),
    );

    TradeAnalysis {
        total_trades,
        winning_trades: winning,
        losing_trades: losing,
        flat_trades: flat,
        win_rate,
        loss_rate,
        avg_win,
        avg_loss,
        largest_win,
        largest_loss,
        profit_factor,
        expectancy,
        avg_trade_duration,
        avg_bars_held: durations
            .iter()
            .map(|d| d.num_seconds() as f64)
            .sum::<f64>()
            / durations.len().max(1) as f64,
        max_consecutive_wins,
        max_consecutive_losses,
        total_commission,
        total_slippage,
        gross_profit,
        gross_loss,
        net_profit,
        avg_r_multiple,
        trades_by_symbol,
        trades_by_side,
        monthly_pnl,
        trade_distribution,
    }
}

fn create_distribution(pnls: &[f64], durations: &[f64]) -> TradeDistribution {
    let mut pnl_sorted = pnls.to_vec();
    pnl_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let mut dur_sorted = durations.to_vec();
    dur_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let mut pnl_percentiles = HashMap::new();
    for p in [1, 5, 10, 25, 50, 75, 90, 95, 99] {
        if !pnl_sorted.is_empty() {
            let idx = ((p as f64 / 100.0) * (pnl_sorted.len() - 1) as f64).round() as usize;
            pnl_percentiles.insert(p, pnl_sorted[idx.min(pnl_sorted.len() - 1)]);
        }
    }

    let mut duration_percentiles = HashMap::new();
    for p in [1, 5, 10, 25, 50, 75, 90, 95, 99] {
        if !dur_sorted.is_empty() {
            let idx = ((p as f64 / 100.0) * (dur_sorted.len() - 1) as f64).round() as usize;
            duration_percentiles.insert(p, dur_sorted[idx.min(dur_sorted.len() - 1)]);
        }
    }

    let pnl_histogram = create_histogram(&pnl_sorted, 20);
    let duration_histogram = create_histogram(&dur_sorted, 20);

    TradeDistribution {
        pnl_percentiles,
        duration_percentiles,
        pnl_histogram,
        duration_histogram,
    }
}

fn create_histogram(sorted: &[f64], bins: usize) -> Vec<HistogramBin> {
    if sorted.is_empty() {
        return Vec::new();
    }

    let min = sorted[0];
    let max = sorted[sorted.len() - 1];
    let range = max - min;

    if range <= 0.0 {
        return vec![HistogramBin {
            lower: min,
            upper: max,
            count: sorted.len(),
            frequency: 1.0,
        }];
    }

    let bin_width = range / bins as f64;
    let mut histogram = Vec::new();

    for i in 0..bins {
        let lower = min + i as f64 * bin_width;
        let upper = lower + bin_width;
        let count = sorted
            .iter()
            .filter(|&&v| v >= lower && (i == bins - 1 || v < upper))
            .count();

        histogram.push(HistogramBin {
            lower,
            upper,
            count,
            frequency: count as f64 / sorted.len() as f64,
        });
    }

    histogram
}

impl Default for TradeAnalysis {
    fn default() -> Self {
        Self {
            total_trades: 0,
            winning_trades: 0,
            losing_trades: 0,
            flat_trades: 0,
            win_rate: 0.0,
            loss_rate: 0.0,
            avg_win: 0.0,
            avg_loss: 0.0,
            largest_win: 0.0,
            largest_loss: 0.0,
            profit_factor: 0.0,
            expectancy: 0.0,
            avg_trade_duration: Duration::zero(),
            avg_bars_held: 0.0,
            max_consecutive_wins: 0,
            max_consecutive_losses: 0,
            total_commission: 0.0,
            total_slippage: 0.0,
            gross_profit: 0.0,
            gross_loss: 0.0,
            net_profit: 0.0,
            avg_r_multiple: 0.0,
            trades_by_symbol: HashMap::new(),
            trades_by_side: HashMap::new(),
            monthly_pnl: HashMap::new(),
            trade_distribution: TradeDistribution {
                pnl_percentiles: HashMap::new(),
                duration_percentiles: HashMap::new(),
                pnl_histogram: Vec::new(),
                duration_histogram: Vec::new(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Side, TradeRecord};
    use chrono::Utc;
    use uuid::Uuid;

    #[test]
    fn test_trade_analysis() {
        let base_time = Utc::now();
        let mut trades = Vec::new();

        // Winning trades
        for i in 0..5 {
            trades.push(TradeRecord {
                trade_id: Uuid::new_v4(),
                symbol: "AAPL".to_string(),
                side: Side::Buy,
                entry_time: base_time + Duration::days(i * 10),
                exit_time: Some(base_time + Duration::days(i * 10 + 5)),
                entry_price: 150.0,
                exit_price: Some(155.0),
                quantity: 100.0,
                pnl: 500.0,
                commission: 10.0,
                slippage: 5.0,
                duration: Some(Duration::days(5)),
                return_pct: 0.033,
                mae: 0.0,
                mfe: 0.0,
            });
        }

        // Losing trades
        for i in 5..8 {
            trades.push(TradeRecord {
                trade_id: Uuid::new_v4(),
                symbol: "AAPL".to_string(),
                side: Side::Buy,
                entry_time: base_time + Duration::days(i * 10),
                exit_time: Some(base_time + Duration::days(i * 10 + 3)),
                entry_price: 150.0,
                exit_price: Some(145.0),
                quantity: 100.0,
                pnl: -500.0,
                commission: 10.0,
                slippage: 5.0,
                duration: Some(Duration::days(3)),
                return_pct: -0.033,
                mae: 0.0,
                mfe: 0.0,
            });
        }

        let result = analyze(&trades);

        assert_eq!(result.total_trades, 8);
        assert_eq!(result.winning_trades, 5);
        assert_eq!(result.losing_trades, 3);
        assert!((result.win_rate - 0.625).abs() < 0.001);
        assert!(result.profit_factor > 1.0);
        assert!(result.avg_win > 0.0);
        assert!(result.avg_loss > 0.0);
        assert_eq!(result.max_consecutive_wins, 5);
        assert_eq!(result.max_consecutive_losses, 3);
    }

    #[test]
    fn test_empty_trades() {
        let result = analyze(&[]);
        assert_eq!(result.total_trades, 0);
        assert_eq!(result.win_rate, 0.0);
    }
}

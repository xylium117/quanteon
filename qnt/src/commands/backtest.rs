//! `qnt backtest` — Execution Microstructure, Routing & Validation (`qexec` + `qvizz`).

use crate::ui::{emit, render_qvizz_xy, sparkline, RunContext};
use crate::Result;
use clap::{Args, Subcommand};
use qexec::microstructure::{
    almgren_chriss_schedule, calibrate_square_root_impact, purged_kfold_splits, route_buy_order,
    walk_forward_splits, BookSide, OrderBook, RoutingPolicy, VenueQuote,
};
use qvizz::ChartType;
use serde::Serialize;
use std::path::PathBuf;

/// Event-driven execution & backtest validation commands (`qexec`).
#[derive(Subcommand, Debug)]
pub enum BacktestCmd {
    /// Simulate L2 FIFO price-time priority OrderBook matching
    Orderbook(OrderbookArgs),
    /// Compute Almgren-Chriss optimal execution trajectory & Square-Root impact calibration
    AlmgrenChriss(AlmgrenArgs),
    /// Run Multi-Venue Smart Order Routing across BestPrice, LowestCost, Fastest, SplitLiquidity
    Route(RouteArgs),
    /// Generate Walk-Forward and Purged K-Fold cross-validation splits
    Validate(ValidateArgs),
}

#[derive(Args, Debug)]
pub struct OrderbookArgs {
    #[arg(long, default_value = "120.0")]
    pub buy_qty: f64,
}

#[derive(Args, Debug)]
pub struct AlmgrenArgs {
    #[arg(long, default_value = "50000.0")]
    pub shares: f64,
    #[arg(long, default_value = "20")]
    pub intervals: usize,
    #[arg(long, default_value = "0.000001")]
    pub risk_aversion: f64,
    #[arg(long, default_value = "0.02")]
    pub vol: f64,
    #[arg(long)]
    pub plot: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct RouteArgs {
    #[arg(long, default_value = "85.0")]
    pub qty: f64,
}

#[derive(Args, Debug)]
pub struct ValidateArgs {
    #[arg(long, default_value = "250")]
    pub samples: usize,
    #[arg(long, default_value = "5")]
    pub folds: usize,
    #[arg(long, default_value = "5")]
    pub embargo: usize,
}

#[derive(Serialize)]
struct OrderbookOut {
    fills_count: usize,
    total_filled: f64,
    vwap: f64,
    remaining_best_ask: Option<f64>,
}

#[derive(Serialize)]
struct AlmgrenOut {
    intervals: usize,
    total_shares: f64,
    first_slice: f64,
    last_slice: f64,
    calibrated_impact_y: f64,
    calibrated_impact_delta: f64,
    schedule_sparkline: String,
    chart: Option<String>,
}

#[derive(Serialize)]
struct RouteOut {
    best_price_venue: String,
    fastest_venue: String,
    split_venues: usize,
    split_total_qty: f64,
}

#[derive(Serialize)]
struct ValidateOut {
    walk_forward_folds: usize,
    purged_kfold_folds: usize,
    embargo_bars: usize,
}

impl BacktestCmd {
    pub fn run(&self, ctx: &RunContext) -> Result<()> {
        match self {
            BacktestCmd::Orderbook(a) => {
                let mut book = OrderBook::new();
                book.submit_limit(1, BookSide::Sell, 100.0, 50.0);
                book.submit_limit(2, BookSide::Sell, 100.25, 60.0);
                book.submit_limit(3, BookSide::Sell, 100.5, 100.0);
                let fills = book.submit_market(BookSide::Buy, a.buy_qty);
                let total_filled: f64 = fills.iter().map(|f| f.quantity).sum();
                let notional: f64 = fills.iter().map(|f| f.price * f.quantity).sum();
                emit(
                    ctx,
                    &OrderbookOut {
                        fills_count: fills.len(),
                        total_filled,
                        vwap: if total_filled > 0.0 {
                            notional / total_filled
                        } else {
                            0.0
                        },
                        remaining_best_ask: book.best_ask(),
                    },
                )
            }
            BacktestCmd::AlmgrenChriss(a) => {
                let sched = almgren_chriss_schedule(
                    a.shares,
                    a.intervals,
                    a.risk_aversion,
                    a.vol,
                    0.01,
                    1.0,
                );
                let obs: Vec<(f64, f64)> = (1..=15)
                    .map(|i| {
                        let q = i as f64 * 0.01;
                        (q, 0.65 * q.powf(0.5))
                    })
                    .collect();
                let (y, delta) = calibrate_square_root_impact(&obs);

                let chart = if let Some(p) = &a.plot {
                    let xs: Vec<f64> = (1..=sched.len()).map(|i| i as f64).collect();
                    Some(render_qvizz_xy(
                        ctx,
                        p,
                        ChartType::Line,
                        "Almgren-Chriss Optimal Execution Schedule",
                        xs,
                        sched.clone(),
                        "Interval",
                        "Shares Executed",
                        "dark",
                    )?)
                } else {
                    None
                };

                emit(
                    ctx,
                    &AlmgrenOut {
                        intervals: sched.len(),
                        total_shares: sched.iter().sum(),
                        first_slice: sched.first().copied().unwrap_or(0.0),
                        last_slice: sched.last().copied().unwrap_or(0.0),
                        calibrated_impact_y: y,
                        calibrated_impact_delta: delta,
                        schedule_sparkline: sparkline(&sched, 30),
                        chart,
                    },
                )
            }
            BacktestCmd::Route(a) => {
                let venues = vec![
                    VenueQuote {
                        venue_id: "NASDAQ".into(),
                        ask_price: 100.00,
                        ask_size: 40.0,
                        fee_bps: 3.0,
                        latency_us: 120,
                    },
                    VenueQuote {
                        venue_id: "IEX".into(),
                        ask_price: 100.02,
                        ask_size: 60.0,
                        fee_bps: 0.9,
                        latency_us: 350,
                    },
                    VenueQuote {
                        venue_id: "BATS".into(),
                        ask_price: 100.04,
                        ask_size: 80.0,
                        fee_bps: 2.0,
                        latency_us: 45,
                    },
                ];
                let bp = route_buy_order(&venues, a.qty, RoutingPolicy::BestPrice);
                let fast = route_buy_order(&venues, a.qty, RoutingPolicy::Fastest);
                let split = route_buy_order(&venues, a.qty, RoutingPolicy::SplitLiquidity);
                emit(
                    ctx,
                    &RouteOut {
                        best_price_venue: bp
                            .first()
                            .map(|s| s.venue_id.clone())
                            .unwrap_or_default(),
                        fastest_venue: fast.first().map(|s| s.venue_id.clone()).unwrap_or_default(),
                        split_venues: split.len(),
                        split_total_qty: split.iter().map(|s| s.quantity).sum(),
                    },
                )
            }
            BacktestCmd::Validate(a) => {
                let wf =
                    walk_forward_splits(a.samples, a.samples / 2, a.samples / 5, a.samples / 10);
                let pkf = purged_kfold_splits(a.samples, a.folds, a.embargo);
                emit(
                    ctx,
                    &ValidateOut {
                        walk_forward_folds: wf.len(),
                        purged_kfold_folds: pkf.len(),
                        embargo_bars: a.embargo,
                    },
                )
            }
        }
    }
}

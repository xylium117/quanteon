//! Market microstructure, transaction costs, multi-venue routing, and purged cross-validation.
//!
//! Mirrors `@quanteon/backtest`:
//! - L2 FIFO price-time priority [`OrderBook`]
//! - Almgren–Chriss optimal execution trajectory & Square-Root market impact + per-venue calibration
//! - Multi-Venue Smart Order Router (`BestPrice`, `LowestCost`, `Fastest`, `SplitLiquidity`)
//! - Out-of-sample [`walk_forward_splits`] and [`purged_kfold_splits`] (López de Prado)

use std::collections::{BTreeMap, VecDeque};

// ---------------------------------------------------------------------------
// 1. L2 FIFO Price-Time Priority OrderBook
// ---------------------------------------------------------------------------

/// Side of an order book entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookSide {
    /// Buy / Bid side.
    Buy,
    /// Sell / Ask side.
    Sell,
}

/// Limit order resting in the L2 FIFO order book.
#[derive(Debug, Clone)]
pub struct BookOrder {
    /// Unique order ID.
    pub id: u64,
    /// Order side.
    pub side: BookSide,
    /// Limit price in integer ticks (`price * 10_000` for exact BTreeMap ordering).
    pub price_ticks: i64,
    /// Remaining open quantity.
    pub quantity: f64,
}

/// Trade fill produced by matching against the order book.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BookFill {
    /// Resting order ID that was matched.
    pub maker_id: u64,
    /// Execution price.
    pub price: f64,
    /// Filled quantity.
    pub quantity: f64,
}

const TICK_SCALE: f64 = 10_000.0;

/// Price-time priority (FIFO) L2 Limit Order Book.
#[derive(Debug, Default, Clone)]
pub struct OrderBook {
    bids: BTreeMap<i64, VecDeque<BookOrder>>,
    asks: BTreeMap<i64, VecDeque<BookOrder>>,
}

impl OrderBook {
    /// Creates an empty order book.
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    fn to_ticks(price: f64) -> i64 {
        (price * TICK_SCALE).round() as i64
    }

    #[inline]
    fn from_ticks(ticks: i64) -> f64 {
        ticks as f64 / TICK_SCALE
    }

    /// Returns the best bid price, if any.
    pub fn best_bid(&self) -> Option<f64> {
        self.bids.keys().next_back().map(|&t| Self::from_ticks(t))
    }

    /// Returns the best ask price, if any.
    pub fn best_ask(&self) -> Option<f64> {
        self.asks.keys().next().map(|&t| Self::from_ticks(t))
    }

    /// Returns the mid-price `(best_bid + best_ask) / 2`.
    pub fn mid_price(&self) -> Option<f64> {
        Some(0.5 * (self.best_bid()? + self.best_ask()?))
    }

    /// Submits a limit order: matches aggressively against crossing levels in FIFO order,
    /// then rests any remaining quantity on the book.
    pub fn submit_limit(
        &mut self,
        id: u64,
        side: BookSide,
        price: f64,
        mut qty: f64,
    ) -> Vec<BookFill> {
        let limit_ticks = Self::to_ticks(price);
        let mut fills = Vec::new();

        match side {
            BookSide::Buy => {
                while qty > 1e-12 {
                    let Some(&best_ask_ticks) = self.asks.keys().next() else {
                        break;
                    };
                    if best_ask_ticks > limit_ticks {
                        break;
                    }
                    let queue = self.asks.get_mut(&best_ask_ticks).unwrap();
                    while qty > 1e-12 {
                        if let Some(front) = queue.front_mut() {
                            let exec_qty = qty.min(front.quantity);
                            front.quantity -= exec_qty;
                            qty -= exec_qty;
                            fills.push(BookFill {
                                maker_id: front.id,
                                price: Self::from_ticks(best_ask_ticks),
                                quantity: exec_qty,
                            });
                            if front.quantity <= 1e-12 {
                                queue.pop_front();
                            }
                        } else {
                            break;
                        }
                    }
                    if queue.is_empty() {
                        self.asks.remove(&best_ask_ticks);
                    }
                }
                if qty > 1e-12 {
                    self.bids
                        .entry(limit_ticks)
                        .or_default()
                        .push_back(BookOrder {
                            id,
                            side,
                            price_ticks: limit_ticks,
                            quantity: qty,
                        });
                }
            }
            BookSide::Sell => {
                while qty > 1e-12 {
                    let Some(&best_bid_ticks) = self.bids.keys().next_back() else {
                        break;
                    };
                    if best_bid_ticks < limit_ticks {
                        break;
                    }
                    let queue = self.bids.get_mut(&best_bid_ticks).unwrap();
                    while qty > 1e-12 {
                        if let Some(front) = queue.front_mut() {
                            let exec_qty = qty.min(front.quantity);
                            front.quantity -= exec_qty;
                            qty -= exec_qty;
                            fills.push(BookFill {
                                maker_id: front.id,
                                price: Self::from_ticks(best_bid_ticks),
                                quantity: exec_qty,
                            });
                            if front.quantity <= 1e-12 {
                                queue.pop_front();
                            }
                        } else {
                            break;
                        }
                    }
                    if queue.is_empty() {
                        self.bids.remove(&best_bid_ticks);
                    }
                }
                if qty > 1e-12 {
                    self.asks
                        .entry(limit_ticks)
                        .or_default()
                        .push_back(BookOrder {
                            id,
                            side,
                            price_ticks: limit_ticks,
                            quantity: qty,
                        });
                }
            }
        }
        fills
    }

    /// Executes a market order sweeping across resting liquidity.
    pub fn submit_market(&mut self, side: BookSide, qty: f64) -> Vec<BookFill> {
        let extreme_price = match side {
            BookSide::Buy => 1e11,
            BookSide::Sell => 0.0,
        };
        let mut fills = self.submit_limit(0, side, extreme_price, qty);
        // Remove any unexecuted market remainder that rested
        match side {
            BookSide::Buy => {
                self.bids.remove(&Self::to_ticks(extreme_price));
            }
            BookSide::Sell => {
                self.asks.remove(&Self::to_ticks(extreme_price));
            }
        }
        fills.shrink_to_fit();
        fills
    }
}

// ---------------------------------------------------------------------------
// 2. Almgren–Chriss Optimal Execution & Square-Root Impact Calibration
// ---------------------------------------------------------------------------

/// Computes the Almgren–Chriss optimal liquidation trade schedule `n_k` over `intervals`
/// slices conserving total shares `∑ n_k = total_shares`.
pub fn almgren_chriss_schedule(
    total_shares: f64,
    intervals: usize,
    risk_aversion: f64,
    volatility: f64,
    temp_impact: f64,
    dt: f64,
) -> Vec<f64> {
    if intervals == 0 || total_shares <= 0.0 {
        return Vec::new();
    }
    if intervals == 1 {
        return vec![total_shares];
    }
    let kappa = ((risk_aversion * volatility * volatility) / temp_impact.max(1e-12)).sqrt();
    let t_total = intervals as f64 * dt;

    if kappa * t_total < 1e-6 {
        return vec![total_shares / intervals as f64; intervals];
    }

    let denom = (kappa * t_total).sinh();
    let mut trajectory = Vec::with_capacity(intervals + 1);
    for k in 0..=intervals {
        let t_rem = (intervals - k) as f64 * dt;
        trajectory.push(total_shares * (kappa * t_rem).sinh() / denom);
    }
    (0..intervals)
        .map(|k| (trajectory[k] - trajectory[k + 1]).max(0.0))
        .collect()
}

/// Calibrates the Square-Root market impact law `ΔP/P = Y * σ * (Q / V)^δ`
/// via log-log OLS on observed `(participation_rate, normalized_impact)` pairs.
/// Returns `(Y, delta)`.
pub fn calibrate_square_root_impact(observations: &[(f64, f64)]) -> (f64, f64) {
    let valid: Vec<(f64, f64)> = observations
        .iter()
        .filter(|&&(q_over_v, imp)| q_over_v > 0.0 && imp > 0.0)
        .map(|&(q, i)| (q.ln(), i.ln()))
        .collect();
    if valid.len() < 2 {
        return (0.5, 0.5);
    }
    let n = valid.len() as f64;
    let mx = valid.iter().map(|&(x, _)| x).sum::<f64>() / n;
    let my = valid.iter().map(|&(_, y)| y).sum::<f64>() / n;
    let mut sxx = 0.0;
    let mut sxy = 0.0;
    for &(x, y) in &valid {
        sxx += (x - mx) * (x - mx);
        sxy += (x - mx) * (y - my);
    }
    let delta = if sxx > 1e-15 {
        (sxy / sxx).clamp(0.1, 1.5)
    } else {
        0.5
    };
    let y_coeff = (my - delta * mx).exp();
    (y_coeff, delta)
}

// ---------------------------------------------------------------------------
// 3. Multi-Venue Smart Order Router
// ---------------------------------------------------------------------------

/// Routing policy for multi-venue execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutingPolicy {
    /// Route to the venue with the best top-of-book price.
    BestPrice,
    /// Route to the venue with the lowest fee + price cost.
    LowestCost,
    /// Route to the lowest-latency venue.
    Fastest,
    /// Split across venues sorted by best price to fill full liquidity.
    SplitLiquidity,
}

/// Execution venue snapshot.
#[derive(Debug, Clone)]
pub struct VenueQuote {
    /// Venue identifier (e.g., `"NASDAQ"`, `"BATS"`, `"IEX"`).
    pub venue_id: String,
    /// Best ask price.
    pub ask_price: f64,
    /// Available ask size.
    pub ask_size: f64,
    /// Taker fee in basis points.
    pub fee_bps: f64,
    /// One-way latency in microseconds.
    pub latency_us: u64,
}

/// Allocated slice sent to a single venue.
#[derive(Debug, Clone, PartialEq)]
pub struct VenueSlice {
    /// Target venue ID.
    pub venue_id: String,
    /// Quantity allocated.
    pub quantity: f64,
    /// Expected execution price.
    pub price: f64,
}

/// Routes a buy order of size `qty` across `venues` according to `policy`.
pub fn route_buy_order(venues: &[VenueQuote], qty: f64, policy: RoutingPolicy) -> Vec<VenueSlice> {
    if venues.is_empty() || qty <= 0.0 {
        return Vec::new();
    }
    let mut ranked: Vec<&VenueQuote> = venues.iter().filter(|v| v.ask_size > 0.0).collect();
    match policy {
        RoutingPolicy::BestPrice | RoutingPolicy::SplitLiquidity => {
            ranked.sort_by(|a, b| a.ask_price.total_cmp(&b.ask_price));
        }
        RoutingPolicy::LowestCost => {
            ranked.sort_by(|a, b| {
                let ca = a.ask_price * (1.0 + a.fee_bps * 1e-4);
                let cb = b.ask_price * (1.0 + b.fee_bps * 1e-4);
                ca.total_cmp(&cb)
            });
        }
        RoutingPolicy::Fastest => {
            ranked.sort_by_key(|v| v.latency_us);
        }
    }

    if policy != RoutingPolicy::SplitLiquidity {
        if let Some(best) = ranked.first() {
            return vec![VenueSlice {
                venue_id: best.venue_id.clone(),
                quantity: qty.min(best.ask_size),
                price: best.ask_price,
            }];
        }
        return Vec::new();
    }

    let mut rem = qty;
    let mut slices = Vec::new();
    for v in ranked {
        if rem <= 1e-12 {
            break;
        }
        let take = rem.min(v.ask_size);
        slices.push(VenueSlice {
            venue_id: v.venue_id.clone(),
            quantity: take,
            price: v.ask_price,
        });
        rem -= take;
    }
    slices
}

// ---------------------------------------------------------------------------
// 4. Walk-Forward & Purged K-Fold Cross-Validation
// ---------------------------------------------------------------------------

/// Index split `(train_indices, test_indices)` for out-of-sample backtest validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationFold {
    /// Training sample indices.
    pub train: Vec<usize>,
    /// Out-of-sample test sample indices.
    pub test: Vec<usize>,
}

/// Generates rolling Walk-Forward `(train, test)` splits.
pub fn walk_forward_splits(
    total_len: usize,
    train_size: usize,
    test_size: usize,
    step: usize,
) -> Vec<ValidationFold> {
    let mut folds = Vec::new();
    let step = step.max(1);
    let mut start = 0;
    while start + train_size + test_size <= total_len {
        let train = (start..start + train_size).collect();
        let test = (start + train_size..start + train_size + test_size).collect();
        folds.push(ValidationFold { train, test });
        start += step;
    }
    folds
}

/// Generates Purged K-Fold splits with an embargo buffer (`embargo` bars removed after each test fold)
/// to prevent label leakage in financial time-series validation.
pub fn purged_kfold_splits(
    total_len: usize,
    k_folds: usize,
    embargo: usize,
) -> Vec<ValidationFold> {
    let k = k_folds.max(2);
    let fold_size = total_len / k;
    let mut folds = Vec::with_capacity(k);

    for f in 0..k {
        let test_start = f * fold_size;
        let test_end = if f + 1 == k {
            total_len
        } else {
            (f + 1) * fold_size
        };
        let purge_start = test_start.saturating_sub(embargo);
        let purge_end = (test_end + embargo).min(total_len);

        let test: Vec<usize> = (test_start..test_end).collect();
        let train: Vec<usize> = (0..total_len)
            .filter(|&i| i < purge_start || i >= purge_end)
            .collect();
        folds.push(ValidationFold { train, test });
    }
    folds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_order_book_almgren_router_and_purged_cv() {
        // 1. OrderBook FIFO matching
        let mut book = OrderBook::new();
        book.submit_limit(1, BookSide::Sell, 100.5, 5.0);
        book.submit_limit(2, BookSide::Sell, 100.5, 5.0);
        let fills = book.submit_limit(3, BookSide::Buy, 101.0, 7.0);
        assert_eq!(fills.len(), 2);
        assert_eq!(fills[0].maker_id, 1);
        assert!((fills[0].quantity - 5.0).abs() < 1e-12);
        assert_eq!(fills[1].maker_id, 2);
        assert!((fills[1].quantity - 2.0).abs() < 1e-12);

        // 2. Almgren-Chriss conserves total shares
        let sched = almgren_chriss_schedule(10_000.0, 10, 1e-6, 0.02, 0.01, 1.0);
        assert_eq!(sched.len(), 10);
        assert!((sched.iter().sum::<f64>() - 10_000.0).abs() < 1e-6);

        // 3. Multi-Venue Router
        let venues = vec![
            VenueQuote {
                venue_id: "A".into(),
                ask_price: 100.0,
                ask_size: 5.0,
                fee_bps: 3.0,
                latency_us: 200,
            },
            VenueQuote {
                venue_id: "B".into(),
                ask_price: 100.1,
                ask_size: 5.0,
                fee_bps: 1.0,
                latency_us: 50,
            },
        ];
        let split = route_buy_order(&venues, 8.0, RoutingPolicy::SplitLiquidity);
        assert_eq!(split.len(), 2);
        assert!((split.iter().map(|s| s.quantity).sum::<f64>() - 8.0).abs() < 1e-12);

        // 4. Purged K-Fold embargo
        let folds = purged_kfold_splits(100, 5, 3);
        assert_eq!(folds.len(), 5);
        for fold in &folds {
            for &t in &fold.test {
                assert!(!fold.train.contains(&t));
            }
        }
    }
}

//! Market Data Fabric matching `@quanteon/data`:
//!
//! 1. **Multi-Source Unification**: Priority-ranked bar merging with automatic failover.
//! 2. **Microstructure Cleaning**: Brownlees–Gallo tick outlier filter, Lee–Ready trade
//!    classification, forward-fill missing bars, and backward corporate-action split adjustment.
//! 3. **Bitemporal Alternative Data Fusion**: `as_of_time` look-ahead bias prevention & z-scores.
//! 4. **Synthetic Data Generation**: Deterministic GBM, Merton jump-diffusion, Hawkes
//!    self-exciting arrivals, and stationary block bootstrap.
//! 5. **Point-in-Time (PIT) Feature Store**: Binary-search lookup strictly `<= as_of_time`.

use std::collections::{BTreeMap, HashMap};

/// Simple floating-point OHLCV bar used across the Data Fabric pipelines.
#[derive(Debug, Clone, PartialEq)]
pub struct FabricBar {
    /// Asset symbol.
    pub symbol: String,
    /// Bar timestamp in epoch milliseconds.
    pub timestamp_ms: i64,
    /// Open price.
    pub open: f64,
    /// High price.
    pub high: f64,
    /// Low price.
    pub low: f64,
    /// Close price.
    pub close: f64,
    /// Traded volume.
    pub volume: f64,
    /// Originating vendor/provider name.
    pub source: String,
}

// ---------------------------------------------------------------------------
// 1. Multi-Source Unification
// ---------------------------------------------------------------------------

/// Merges bars from multiple providers keyed by timestamp, selecting the highest-priority
/// valid bar according to `priority_order` (earlier index = higher priority).
pub fn unify_bars_by_priority(
    sources: &[(String, Vec<FabricBar>)],
    priority_order: &[&str],
) -> Vec<FabricBar> {
    let rank_of = |name: &str| -> usize {
        priority_order
            .iter()
            .position(|&p| p == name)
            .unwrap_or(usize::MAX)
    };

    let mut by_ts: BTreeMap<i64, (usize, FabricBar)> = BTreeMap::new();
    for (src_name, bars) in sources {
        let rank = rank_of(src_name);
        for bar in bars {
            if !bar.close.is_finite() || bar.close <= 0.0 {
                continue;
            }
            match by_ts.get(&bar.timestamp_ms) {
                Some((existing_rank, _)) if *existing_rank <= rank => {}
                _ => {
                    let mut b = bar.clone();
                    if b.source.is_empty() {
                        b.source = src_name.clone();
                    }
                    by_ts.insert(bar.timestamp_ms, (rank, b));
                }
            }
        }
    }
    by_ts.into_values().map(|(_, b)| b).collect()
}

// ---------------------------------------------------------------------------
// 2. Microstructure Cleaning
// ---------------------------------------------------------------------------

/// Filters bad ticks using the Brownlees–Gallo (2006) rolling trimmed-neighborhood rule:
/// `|p_i - mean_k(i)| < 3 * std_k(i) + gamma`.
pub fn brownlees_gallo_filter(prices: &[f64], half_window: usize, gamma: f64) -> Vec<bool> {
    let n = prices.len();
    let mut keep = vec![true; n];
    if n < 3 {
        return keep;
    }
    let k = half_window.max(1);
    for i in 0..n {
        let start = i.saturating_sub(k);
        let end = (i + k + 1).min(n);
        let mut neighbors: Vec<f64> = (start..end)
            .filter(|&j| j != i && prices[j].is_finite())
            .map(|j| prices[j])
            .collect();
        if neighbors.len() < 2 {
            continue;
        }
        neighbors.sort_by(|a, b| a.total_cmp(b));
        let mean = neighbors.iter().sum::<f64>() / neighbors.len() as f64;
        let var = neighbors.iter().map(|&v| (v - mean).powi(2)).sum::<f64>()
            / (neighbors.len() - 1) as f64;
        let std = var.sqrt();
        keep[i] = (prices[i] - mean).abs() <= 3.0 * std + gamma;
    }
    keep
}

/// Trade direction classified by the Lee–Ready (1991) quote + tick rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeSide {
    /// Buyer-initiated (`+1`).
    Buy,
    /// Seller-initiated (`-1`).
    Sell,
    /// Indeterminate (`0`).
    Neutral,
}

/// Classifies trade aggressor side via Lee–Ready: quote midpoint test first, tick rule fallback.
pub fn lee_ready_classify(
    trade_price: f64,
    bid: f64,
    ask: f64,
    prev_trade_price: Option<f64>,
) -> TradeSide {
    let mid = 0.5 * (bid + ask);
    if trade_price > mid + 1e-12 {
        TradeSide::Buy
    } else if trade_price < mid - 1e-12 {
        TradeSide::Sell
    } else if let Some(prev) = prev_trade_price {
        if trade_price > prev {
            TradeSide::Buy
        } else if trade_price < prev {
            TradeSide::Sell
        } else {
            TradeSide::Neutral
        }
    } else {
        TradeSide::Neutral
    }
}

/// Forward-fills missing uniform-interval bars (`interval_ms`) using the previous close.
pub fn forward_fill_bars(bars: &[FabricBar], interval_ms: i64) -> Vec<FabricBar> {
    if bars.len() < 2 || interval_ms <= 0 {
        return bars.to_vec();
    }
    let mut out = Vec::with_capacity(bars.len());
    out.push(bars[0].clone());
    for bar in bars.iter().skip(1) {
        let mut last_ts = out.last().unwrap().timestamp_ms;
        while last_ts + interval_ms < bar.timestamp_ms {
            last_ts += interval_ms;
            let prev = out.last().unwrap().clone();
            out.push(FabricBar {
                symbol: prev.symbol,
                timestamp_ms: last_ts,
                open: prev.close,
                high: prev.close,
                low: prev.close,
                close: prev.close,
                volume: 0.0,
                source: "forward_fill".to_string(),
            });
        }
        out.push(bar.clone());
    }
    out
}

/// Backward-adjusts historical OHLCV bars for stock splits `(split_ts_ms, split_ratio)`.
/// Example: a 2-for-1 split (`ratio = 2.0`) divides pre-split prices by `2.0` and multiplies volume by `2.0`.
pub fn backward_adjust_splits(bars: &mut [FabricBar], splits: &[(i64, f64)]) {
    for &(split_ts, ratio) in splits {
        if ratio <= 0.0 {
            continue;
        }
        for bar in bars.iter_mut() {
            if bar.timestamp_ms < split_ts {
                bar.open /= ratio;
                bar.high /= ratio;
                bar.low /= ratio;
                bar.close /= ratio;
                bar.volume *= ratio;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Bitemporal Alternative Data Fusion
// ---------------------------------------------------------------------------

/// Bitemporal alternative data observation separating event time from publication/knowledge time.
#[derive(Debug, Clone, PartialEq)]
pub struct AltDataPoint {
    /// Asset symbol or entity key.
    pub symbol: String,
    /// Metric name (e.g., `"sentiment"`, `"web_traffic"`).
    pub metric: String,
    /// When the underlying event occurred (epoch ms).
    pub event_time_ms: i64,
    /// When the data became publicly available / known (epoch ms).
    pub knowledge_time_ms: i64,
    /// Numeric signal value.
    pub value: f64,
}

/// Bitemporal alternative data store preventing look-ahead bias via `as_of_time` queries.
#[derive(Debug, Default, Clone)]
pub struct BitemporalAltStore {
    points: Vec<AltDataPoint>,
}

impl BitemporalAltStore {
    /// Creates an empty bitemporal store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts an observation.
    pub fn insert(&mut self, point: AltDataPoint) {
        self.points.push(point);
    }

    /// Queries all observations for `(symbol, metric)` that were **known** on or before `as_of_ms`.
    pub fn query_as_of(&self, symbol: &str, metric: &str, as_of_ms: i64) -> Vec<&AltDataPoint> {
        let mut res: Vec<&AltDataPoint> = self
            .points
            .iter()
            .filter(|p| p.symbol == symbol && p.metric == metric && p.knowledge_time_ms <= as_of_ms)
            .collect();
        res.sort_by_key(|p| p.event_time_ms);
        res
    }

    /// Computes the z-score of the latest known value as of `as_of_ms` relative to all prior known values.
    pub fn latest_zscore_as_of(&self, symbol: &str, metric: &str, as_of_ms: i64) -> Option<f64> {
        let pts = self.query_as_of(symbol, metric, as_of_ms);
        if pts.len() < 2 {
            return None;
        }
        let n = pts.len() as f64;
        let mean = pts.iter().map(|p| p.value).sum::<f64>() / n;
        let var = pts.iter().map(|p| (p.value - mean).powi(2)).sum::<f64>() / (n - 1.0);
        let std = var.sqrt();
        if std <= 1e-15 {
            Some(0.0)
        } else {
            Some((pts.last()?.value - mean) / std)
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Deterministic Synthetic Market Data Generators
// ---------------------------------------------------------------------------

#[inline]
fn splitmix64_next(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
}

#[inline]
fn next_normal(state: &mut u64) -> f64 {
    let u1 = splitmix64_next(state).max(1e-15);
    let u2 = splitmix64_next(state);
    (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
}

/// Generates deterministic synthetic Geometric Brownian Motion closing prices.
pub fn generate_synthetic_gbm(
    s0: f64,
    drift: f64,
    vol: f64,
    dt: f64,
    steps: usize,
    seed: u64,
) -> Vec<f64> {
    let mut state = seed;
    let mut out = Vec::with_capacity(steps + 1);
    out.push(s0);
    let mut s = s0;
    for _ in 0..steps {
        let z = next_normal(&mut state);
        s *= ((drift - 0.5 * vol * vol) * dt + vol * dt.sqrt() * z).exp();
        out.push(s);
    }
    out
}

/// Generates a deterministic Merton Jump-Diffusion price series.
#[allow(clippy::too_many_arguments)]
pub fn generate_merton_jump_diffusion(
    s0: f64,
    drift: f64,
    vol: f64,
    jump_intensity: f64,
    jump_mean: f64,
    jump_std: f64,
    dt: f64,
    steps: usize,
    seed: u64,
) -> Vec<f64> {
    let mut state = seed;
    let mut out = Vec::with_capacity(steps + 1);
    out.push(s0);
    let mut s = s0;
    let p_jump = (jump_intensity * dt).clamp(0.0, 0.99);
    for _ in 0..steps {
        let z = next_normal(&mut state);
        let jump = if splitmix64_next(&mut state) < p_jump {
            jump_mean + jump_std * next_normal(&mut state)
        } else {
            0.0
        };
        s *= ((drift - 0.5 * vol * vol) * dt + vol * dt.sqrt() * z + jump).exp();
        out.push(s);
    }
    out
}

/// Generates self-exciting Hawkes process event timestamps over `[0, horizon]` via Ogata thinning.
pub fn generate_hawkes_timestamps(
    mu: f64,
    alpha: f64,
    beta: f64,
    horizon: f64,
    seed: u64,
) -> Vec<f64> {
    let mut state = seed;
    let mut events: Vec<f64> = Vec::new();
    let mut t = 0.0;
    let mut lambda_bar = mu.max(1e-6);

    while t < horizon {
        let u = splitmix64_next(&mut state).max(1e-15);
        t += -u.ln() / lambda_bar;
        if t >= horizon {
            break;
        }
        let lambda_t = mu
            + events
                .iter()
                .map(|&ti| alpha * (-beta * (t - ti)).exp())
                .sum::<f64>();
        if splitmix64_next(&mut state) * lambda_bar <= lambda_t {
            events.push(t);
            lambda_bar = lambda_t + alpha;
        } else {
            lambda_bar = lambda_t.max(mu);
        }
    }
    events
}

/// Politis–Romano stationary block bootstrap for dependent return series.
pub fn stationary_block_bootstrap(
    series: &[f64],
    target_len: usize,
    avg_block_len: f64,
    seed: u64,
) -> Vec<f64> {
    if series.is_empty() || target_len == 0 {
        return Vec::new();
    }
    let mut state = seed;
    let p_new_block = (1.0 / avg_block_len.max(1.0)).clamp(0.0, 1.0);
    let n = series.len();
    let mut out = Vec::with_capacity(target_len);
    let mut idx = (splitmix64_next(&mut state) * n as f64) as usize % n;

    for _ in 0..target_len {
        out.push(series[idx]);
        if splitmix64_next(&mut state) < p_new_block {
            idx = (splitmix64_next(&mut state) * n as f64) as usize % n;
        } else {
            idx = (idx + 1) % n;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 5. Point-in-Time (PIT) Feature Store
// ---------------------------------------------------------------------------

/// Point-in-time feature store guaranteeing zero look-ahead bias via binary search.
#[derive(Debug, Default, Clone)]
pub struct FeatureStore {
    series: HashMap<(String, String), Vec<(i64, f64)>>,
}

impl FeatureStore {
    /// Creates an empty feature store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes a `(timestamp_ms, value)` feature point, keeping timestamps sorted.
    pub fn put(&mut self, symbol: &str, feature: &str, timestamp_ms: i64, value: f64) {
        let entry = self
            .series
            .entry((symbol.to_string(), feature.to_string()))
            .or_default();
        match entry.binary_search_by_key(&timestamp_ms, |&(ts, _)| ts) {
            Ok(pos) => entry[pos].1 = value,
            Err(pos) => entry.insert(pos, (timestamp_ms, value)),
        }
    }

    /// Retrieves the latest feature value with `timestamp_ms <= as_of_ms` in `O(log N)` time.
    pub fn get_as_of(&self, symbol: &str, feature: &str, as_of_ms: i64) -> Option<f64> {
        let entry = self
            .series
            .get(&(symbol.to_string(), feature.to_string()))?;
        let idx = entry.partition_point(|&(ts, _)| ts <= as_of_ms);
        if idx == 0 {
            None
        } else {
            Some(entry[idx - 1].1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_data_fabric_pipeline() {
        // 1. Brownlees-Gallo outlier filter
        let prices = vec![100.0, 100.2, 100.1, 250.0, 100.3, 100.2];
        let mask = brownlees_gallo_filter(&prices, 2, 0.5);
        assert!(!mask[3]);
        assert!(mask[0] && mask[5]);

        // 2. Lee-Ready classification
        assert_eq!(
            lee_ready_classify(100.05, 100.0, 100.04, None),
            TradeSide::Buy
        );
        assert_eq!(
            lee_ready_classify(99.99, 100.0, 100.04, None),
            TradeSide::Sell
        );

        // 3. Bitemporal Alt Data Store (no look-ahead)
        let mut alt = BitemporalAltStore::new();
        alt.insert(AltDataPoint {
            symbol: "AAPL".into(),
            metric: "sentiment".into(),
            event_time_ms: 1000,
            knowledge_time_ms: 1500,
            value: 1.0,
        });
        alt.insert(AltDataPoint {
            symbol: "AAPL".into(),
            metric: "sentiment".into(),
            event_time_ms: 2000,
            knowledge_time_ms: 5000,
            value: 3.0,
        });
        assert_eq!(alt.query_as_of("AAPL", "sentiment", 2500).len(), 1);
        assert_eq!(alt.query_as_of("AAPL", "sentiment", 5500).len(), 2);

        // 4. PIT Feature Store
        let mut fs = FeatureStore::new();
        fs.put("SPY", "mom20", 1000, 0.05);
        fs.put("SPY", "mom20", 2000, 0.08);
        assert_eq!(fs.get_as_of("SPY", "mom20", 999), None);
        assert_eq!(fs.get_as_of("SPY", "mom20", 1500), Some(0.05));
        assert_eq!(fs.get_as_of("SPY", "mom20", 2000), Some(0.08));

        // 5. Synthetic generators
        let gbm = generate_synthetic_gbm(100.0, 0.05, 0.2, 1.0 / 252.0, 20, 42);
        assert_eq!(gbm.len(), 21);
        let boot = stationary_block_bootstrap(&gbm, 15, 4.0, 7);
        assert_eq!(boot.len(), 15);
    }
}

//! Mock provider for testing.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{Duration as ChronoDuration, Utc};
use futures::stream;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::pin::Pin;

use crate::error::{DataError, Result};
use crate::providers::{DataProvider, ProviderCapability, ProviderConfig};
use crate::types::{
    AssetClass, Bar, OrderBook, OrderBookLevel, Price, Quote, SymbolInfo, Tick, TimeRange,
    Timeframe, TradeDirection, Volume,
};

/// Mock provider configuration.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct MockProviderConfig {
    /// Base price for generated data.
    pub base_price: f64,
    /// Price volatility (standard deviation as fraction of price).
    pub volatility: f64,
    /// Volume base.
    pub volume_base: f64,
    /// Volume volatility.
    pub volume_volatility: f64,
    /// Seed for deterministic generation.
    pub seed: u64,
    /// Simulate network delay.
    pub delay_ms: u64,
    /// Simulate error rate (0.0 - 1.0).
    pub error_rate: f64,
}

impl Default for MockProviderConfig {
    fn default() -> Self {
        Self {
            base_price: 100.0,
            volatility: 0.02,
            volume_base: 10000.0,
            volume_volatility: 0.3,
            seed: 42,
            delay_ms: 10,
            error_rate: 0.0,
        }
    }
}

/// Mock data provider for testing.
pub struct MockProvider {
    config: ProviderConfig,
    mock_config: MockProviderConfig,
    rng: Mutex<ChaCha8Rng>,
    #[allow(dead_code)]
    stored_bars: Mutex<HashMap<String, Vec<Bar>>>,
}

impl MockProvider {
    /// Create a new mock provider.
    pub fn new(config: ProviderConfig) -> Result<Self> {
        let mock_config: MockProviderConfig = config
            .extra
            .get("mock")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();

        let rng = Mutex::new(ChaCha8Rng::seed_from_u64(mock_config.seed));

        Ok(Self {
            config,
            mock_config,
            rng,
            stored_bars: Mutex::new(HashMap::new()),
        })
    }

    /// Generate deterministic bars for a symbol.
    fn generate_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        range: &TimeRange,
        limit: Option<usize>,
    ) -> Vec<Bar> {
        let interval_secs = timeframe.as_seconds().unwrap_or(60) as i64;
        let mut bars = Vec::new();

        let mut timestamp = range.start;
        let mut price = self.mock_config.base_price;
        let mut rng = self.rng.lock().unwrap();

        let count = limit
            .unwrap_or_else(|| ((range.end - range.start).num_seconds() / interval_secs) as usize);

        for _i in 0..count {
            if timestamp >= range.end {
                break;
            }

            // Random walk for price
            let change_pct: f64 =
                rng.gen_range(-self.mock_config.volatility..self.mock_config.volatility);
            price *= 1.0 + change_pct;
            price = price.max(0.01);

            let open = Price::from_f64(price);
            let high =
                Price::from_f64(price * (1.0 + rng.gen_range(0.0..self.mock_config.volatility)));
            let low =
                Price::from_f64(price * (1.0 - rng.gen_range(0.0..self.mock_config.volatility)));
            let close = Price::from_f64(
                price
                    * (1.0
                        + rng.gen_range(-self.mock_config.volatility..self.mock_config.volatility)),
            );

            let volume = Volume::from_f64(
                self.mock_config.volume_base
                    * (1.0
                        + rng.gen_range(
                            -self.mock_config.volume_volatility..self.mock_config.volume_volatility,
                        )),
            );

            // Ensure OHLC consistency
            let high = Price::from_f64(high.to_f64().max(open.to_f64()).max(close.to_f64()));
            let low = Price::from_f64(low.to_f64().min(open.to_f64()).min(close.to_f64()));

            bars.push(Bar::new(
                symbol.to_string(),
                "MOCK".to_string(),
                timeframe,
                timestamp,
                open,
                high,
                low,
                close,
                volume,
            ));

            timestamp += ChronoDuration::seconds(interval_secs);
        }

        bars
    }

    /// Generate a quote.
    fn generate_quote(&self, symbol: &str) -> Quote {
        let mut rng = self.rng.lock().unwrap();
        let price = self.mock_config.base_price * (1.0 + rng.gen_range(-0.001..0.001));
        let spread = price * 0.0001;

        Quote::new(
            symbol.to_string(),
            "MOCK".to_string(),
            Utc::now(),
            Price::from_f64(price - spread),
            Volume::from_f64(100.0),
            Price::from_f64(price + spread),
            Volume::from_f64(100.0),
        )
    }

    /// Generate trades.
    fn generate_trades(&self, symbol: &str, limit: usize) -> Vec<Tick> {
        let mut rng = self.rng.lock().unwrap();
        let mut ticks = Vec::with_capacity(limit);

        for i in 0..limit {
            let price = self.mock_config.base_price * (1.0 + rng.gen_range(-0.001..0.001));
            let volume = self.mock_config.volume_base * (1.0 + rng.gen_range(-0.5..0.5)) / 100.0;
            let direction = if rng.gen_bool(0.5) {
                TradeDirection::Buy
            } else {
                TradeDirection::Sell
            };

            ticks.push(Tick::new(
                symbol.to_string(),
                "MOCK".to_string(),
                Utc::now() - ChronoDuration::seconds((limit - i) as i64),
                Price::from_f64(price),
                Volume::from_f64(volume),
                direction,
            ));
        }

        ticks
    }

    /// Generate order book.
    fn generate_order_book(&self, symbol: &str, depth: usize) -> OrderBook {
        let mut rng = self.rng.lock().unwrap();
        let mid = self.mock_config.base_price;
        let spread = mid * 0.0001;

        let mut bids = Vec::new();
        let mut asks = Vec::new();

        for i in 0..depth {
            let bid_price = mid - spread - (i as f64 * mid * 0.0001);
            let ask_price = mid + spread + (i as f64 * mid * 0.0001);
            let volume = Volume::from_f64(100.0 * (1.0 + rng.gen_range(-0.5..0.5)));

            bids.push(OrderBookLevel::new(Price::from_f64(bid_price), volume));
            asks.push(OrderBookLevel::new(Price::from_f64(ask_price), volume));
        }

        OrderBook::new(
            symbol.to_string(),
            "MOCK".to_string(),
            Utc::now(),
            bids,
            asks,
        )
    }

    /// Maybe simulate an error.
    fn maybe_error(&self) -> Result<()> {
        if self.mock_config.error_rate > 0.0 {
            if rand::random::<f64>() < self.mock_config.error_rate {
                return Err(DataError::provider("mock", "Simulated error"));
            }
        }
        Ok(())
    }

    /// Simulate network delay.
    async fn simulate_delay(&self) {
        if self.mock_config.delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(self.mock_config.delay_ms)).await;
        }
    }
}

#[async_trait]
impl DataProvider for MockProvider {
    fn name(&self) -> &str {
        "mock"
    }

    fn capabilities(&self) -> Vec<ProviderCapability> {
        vec![
            ProviderCapability::RestHistorical,
            ProviderCapability::RestRealtime,
            ProviderCapability::WebSocket,
            ProviderCapability::WebSocketOrderBook,
            ProviderCapability::WebSocketTrades,
            ProviderCapability::Equities,
            ProviderCapability::Etf,
            ProviderCapability::Crypto,
            ProviderCapability::Forex,
            ProviderCapability::Futures,
            ProviderCapability::Options,
        ]
    }

    fn supports_symbol(&self, _symbol: &str) -> bool {
        true
    }

    fn supports_timeframe(&self, _timeframe: Timeframe) -> bool {
        true
    }

    fn supports_asset_class(&self, _asset_class: AssetClass) -> bool {
        true
    }

    async fn health_check(&self) -> crate::providers::ProviderHealth {
        crate::providers::ProviderHealth::Healthy
    }

    async fn get_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        range: &TimeRange,
        limit: Option<usize>,
    ) -> Result<Vec<Bar>> {
        self.simulate_delay().await;
        self.maybe_error()?;

        let bars = self.generate_bars(symbol, timeframe, range, limit);
        Ok(bars)
    }

    async fn get_quote(&self, symbol: &str) -> Result<Quote> {
        self.simulate_delay().await;
        self.maybe_error()?;

        Ok(self.generate_quote(symbol))
    }

    async fn get_trades(&self, symbol: &str, limit: usize) -> Result<Vec<Tick>> {
        self.simulate_delay().await;
        self.maybe_error()?;

        Ok(self.generate_trades(symbol, limit))
    }

    async fn get_order_book(&self, symbol: &str, depth: usize) -> Result<OrderBook> {
        self.simulate_delay().await;
        self.maybe_error()?;

        Ok(self.generate_order_book(symbol, depth))
    }

    async fn search_symbols(&self, query: &str) -> Result<Vec<SymbolInfo>> {
        self.simulate_delay().await;

        let mut results = Vec::new();
        for (i, asset_class) in [
            AssetClass::Equity,
            AssetClass::Etf,
            AssetClass::Crypto,
            AssetClass::Forex,
        ]
        .iter()
        .enumerate()
        {
            results.push(SymbolInfo {
                symbol: format!("{}{}", query.to_uppercase(), i),
                exchange: "MOCK".to_string(),
                name: Some(format!("Mock {} {}", asset_class, i)),
                asset_class: *asset_class,
                base_currency: None,
                quote_currency: None,
                tick_size: None,
                lot_size: None,
                max_order_size: None,
                trading_hours: None,
                active: true,
                contract_type: None,
                expiration: None,
                strike: None,
                option_type: None,
                underlying: None,
            });
        }
        Ok(results)
    }

    async fn get_symbol_info(&self, symbol: &str) -> Result<SymbolInfo> {
        self.simulate_delay().await;

        Ok(SymbolInfo {
            symbol: symbol.to_string(),
            exchange: "MOCK".to_string(),
            name: Some(format!("Mock {}", symbol)),
            asset_class: AssetClass::Equity,
            base_currency: None,
            quote_currency: None,
            tick_size: Some(Price::from_f64(0.01)),
            lot_size: Some(Volume::from_f64(1.0)),
            max_order_size: None,
            trading_hours: Some("24/7".to_string()),
            active: true,
            contract_type: None,
            expiration: None,
            strike: None,
            option_type: None,
            underlying: None,
        })
    }

    async fn subscribe_bars(
        &self,
        symbols: Vec<String>,
        timeframe: Timeframe,
    ) -> Result<Pin<Box<dyn futures::Stream<Item = Result<Bar>> + Send>>> {
        let provider = self.clone();
        let stream = stream::unfold(
            (symbols, timeframe, Utc::now()),
            move |(symbols, timeframe, mut last_time)| {
                let provider = provider.clone();
                async move {
                    provider.simulate_delay().await;
                    if let Err(e) = provider.maybe_error() {
                        return Some((Err(e), (symbols, timeframe, last_time)));
                    }

                    let interval = timeframe.as_seconds().unwrap_or(60) as i64;
                    last_time += ChronoDuration::seconds(interval);

                    let mut bars = Vec::new();
                    for symbol in &symbols {
                        bars.push(
                            provider
                                .generate_bars(
                                    symbol,
                                    timeframe,
                                    &TimeRange::new(
                                        last_time - ChronoDuration::seconds(interval),
                                        last_time,
                                    )
                                    .unwrap(),
                                    Some(1),
                                )
                                .pop()
                                .unwrap(),
                        );
                    }

                    // Return first bar (simplified)
                    Some((Ok(bars[0].clone()), (symbols, timeframe, last_time)))
                }
            },
        );

        Ok(Box::pin(stream))
    }

    async fn subscribe_quotes(
        &self,
        symbols: Vec<String>,
    ) -> Result<Pin<Box<dyn futures::Stream<Item = Result<Quote>> + Send>>> {
        let provider = self.clone();
        let stream = stream::unfold(symbols, move |symbols| {
            let provider = provider.clone();
            async move {
                provider.simulate_delay().await;
                if let Err(e) = provider.maybe_error() {
                    return Some((Err(e), symbols.clone()));
                }

                let quotes: Vec<Quote> =
                    symbols.iter().map(|s| provider.generate_quote(s)).collect();

                Some((Ok(quotes[0].clone()), symbols))
            }
        });

        Ok(Box::pin(stream))
    }

    async fn subscribe_trades(
        &self,
        symbols: Vec<String>,
    ) -> Result<Pin<Box<dyn futures::Stream<Item = Result<Tick>> + Send>>> {
        let provider = self.clone();
        let stream = stream::unfold(symbols, move |symbols| {
            let provider = provider.clone();
            async move {
                provider.simulate_delay().await;
                if let Err(e) = provider.maybe_error() {
                    return Some((Err(e), symbols.clone()));
                }

                let trades = provider.generate_trades(&symbols[0], 1);
                Some((Ok(trades[0].clone()), symbols))
            }
        });

        Ok(Box::pin(stream))
    }

    async fn subscribe_order_book(
        &self,
        symbols: Vec<String>,
        depth: usize,
    ) -> Result<Pin<Box<dyn futures::Stream<Item = Result<OrderBook>> + Send>>> {
        let provider = self.clone();
        let stream = stream::unfold((symbols, depth), move |(symbols, depth)| {
            let provider = provider.clone();
            async move {
                provider.simulate_delay().await;
                if let Err(e) = provider.maybe_error() {
                    return Some((Err(e), (symbols, depth)));
                }

                let ob = provider.generate_order_book(&symbols[0], depth);
                Some((Ok(ob), (symbols, depth)))
            }
        });

        Ok(Box::pin(stream))
    }
}

impl Clone for MockProvider {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            mock_config: self.mock_config.clone(),
            rng: Mutex::new(ChaCha8Rng::seed_from_u64(self.mock_config.seed)),
            stored_bars: Mutex::new(HashMap::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Timeframe;

    #[tokio::test]
    async fn test_mock_get_bars() {
        let config = ProviderConfig {
            extra: {
                let mut m = HashMap::new();
                m.insert(
                    "mock".to_string(),
                    serde_json::json!({
                        "base_price": 100.0,
                        "seed": 123,
                        "delay_ms": 0
                    }),
                );
                m
            },
            ..Default::default()
        };

        let provider = MockProvider::new(config).unwrap();
        let bars = provider
            .get_bars(
                "AAPL",
                Timeframe::Minute1,
                &crate::types::TimeRange::last_minutes(10),
                Some(5),
            )
            .await
            .unwrap();

        assert_eq!(bars.len(), 5);
        assert!(bars.iter().all(|b| b.is_valid()));
    }

    #[tokio::test]
    async fn test_mock_get_quote() {
        let provider = MockProvider::new(ProviderConfig::default()).unwrap();
        let quote = provider.get_quote("AAPL").await.unwrap();
        assert_eq!(quote.symbol, "AAPL");
        assert!(quote.bid_price < quote.ask_price);
    }

    #[tokio::test]
    async fn test_mock_deterministic() {
        let config = ProviderConfig {
            extra: {
                let mut m = HashMap::new();
                m.insert(
                    "mock".to_string(),
                    serde_json::json!({"seed": 42, "delay_ms": 0}),
                );
                m
            },
            ..Default::default()
        };

        let provider1 = MockProvider::new(config.clone()).unwrap();
        let provider2 = MockProvider::new(config).unwrap();

        let bars1 = provider1
            .get_bars(
                "AAPL",
                Timeframe::Minute1,
                &crate::types::TimeRange::last_minutes(5),
                Some(3),
            )
            .await
            .unwrap();
        let bars2 = provider2
            .get_bars(
                "AAPL",
                Timeframe::Minute1,
                &crate::types::TimeRange::last_minutes(5),
                Some(3),
            )
            .await
            .unwrap();

        assert_eq!(bars1.len(), bars2.len());
        for (b1, b2) in bars1.iter().zip(bars2.iter()) {
            assert_eq!(b1.open, b2.open);
            assert_eq!(b1.close, b2.close);
        }
    }
}

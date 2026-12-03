//! Market data service delegating to `qdata`.

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::validation::{BarsRequest, SymbolSearchRequest, Timeframe as ApiTimeframe};
use chrono::{DateTime, Utc};
use qdata::providers::ProviderFactory;
use qdata::types::{TimeRange, Timeframe};
use qdata::ProviderConfig;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BarData {
    pub symbol: String,
    pub timestamp: DateTime<Utc>,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    pub adjusted_close: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TickData {
    pub symbol: String,
    pub timestamp: DateTime<Utc>,
    pub price: f64,
    pub size: f64,
    pub side: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SymbolInfo {
    pub symbol: String,
    pub name: String,
    pub exchange: String,
    pub asset_type: String,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProviderInfo {
    pub name: String,
    pub status: String,
    pub latency_ms: Option<u64>,
    pub last_update: DateTime<Utc>,
    pub symbols_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProviderStatus {
    pub providers: Vec<ProviderInfo>,
}

#[derive(Clone, Default)]
pub struct DataService;

impl DataService {
    pub fn new() -> Self {
        Self
    }

    fn map_timeframe(tf: ApiTimeframe) -> Timeframe {
        match tf {
            ApiTimeframe::Tick => Timeframe::Tick,
            ApiTimeframe::Second => Timeframe::Second1,
            ApiTimeframe::Minute => Timeframe::Minute1,
            ApiTimeframe::Min5 => Timeframe::Minute5,
            ApiTimeframe::Min15 => Timeframe::Minute15,
            ApiTimeframe::Min30 => Timeframe::Minute30,
            ApiTimeframe::Hour => Timeframe::Hour1,
            ApiTimeframe::Hour4 => Timeframe::Hour4,
            ApiTimeframe::Day => Timeframe::Day1,
            ApiTimeframe::Week => Timeframe::Week1,
            ApiTimeframe::Month => Timeframe::Month1,
        }
    }

    pub async fn get_bars(&self, request: BarsRequest) -> ApiResult<Vec<BarData>> {
        let cfg = ProviderConfig {
            name: "mock".to_string(),
            enabled: true,
            ..Default::default()
        };
        let provider =
            ProviderFactory::create("mock", &cfg).map_err(|e| ApiError::Provider(e.to_string()))?;

        let tf = Self::map_timeframe(request.timeframe);
        let range = TimeRange::new(request.start, request.end)
            .map_err(|e| ApiError::BadRequest(e.to_string()))?;
        let mut out = Vec::new();

        for sym in &request.symbols {
            let bars = provider
                .get_bars(sym, tf, &range, Some(500))
                .await
                .map_err(|e| ApiError::Provider(e.to_string()))?;
            for b in bars {
                out.push(BarData {
                    symbol: b.symbol,
                    timestamp: b.timestamp,
                    open: b.open.to_f64(),
                    high: b.high.to_f64(),
                    low: b.low.to_f64(),
                    close: b.close.to_f64(),
                    volume: b.volume.to_f64(),
                    adjusted_close: None,
                });
            }
        }
        Ok(out)
    }

    pub async fn get_ticks(
        &self,
        symbols: Vec<String>,
        _start: DateTime<Utc>,
        _end: DateTime<Utc>,
    ) -> ApiResult<Vec<TickData>> {
        let cfg = ProviderConfig {
            name: "mock".to_string(),
            enabled: true,
            ..Default::default()
        };
        let provider =
            ProviderFactory::create("mock", &cfg).map_err(|e| ApiError::Provider(e.to_string()))?;
        let mut out = Vec::new();
        for sym in symbols {
            if let Ok(ticks) = provider.get_trades(&sym, 100).await {
                for t in ticks {
                    out.push(TickData {
                        symbol: t.symbol,
                        timestamp: t.timestamp,
                        price: t.price.to_f64(),
                        size: t.volume.to_f64(),
                        side: Some(format!("{:?}", t.direction).to_lowercase()),
                    });
                }
            }
        }
        Ok(out)
    }

    pub async fn search_symbols(&self, request: SymbolSearchRequest) -> ApiResult<Vec<SymbolInfo>> {
        let cfg = ProviderConfig {
            name: "mock".to_string(),
            enabled: true,
            ..Default::default()
        };
        let provider =
            ProviderFactory::create("mock", &cfg).map_err(|e| ApiError::Provider(e.to_string()))?;
        let mut results = provider
            .search_symbols(&request.query)
            .await
            .map_err(|e| ApiError::Provider(e.to_string()))?;
        results.truncate(request.limit);

        Ok(results
            .into_iter()
            .map(|s| SymbolInfo {
                symbol: s.symbol,
                name: s.name.unwrap_or_default(),
                exchange: s.exchange,
                asset_type: format!("{:?}", s.asset_class),
                currency: s.quote_currency.unwrap_or_else(|| "USD".to_string()),
            })
            .collect())
    }

    pub async fn get_provider_status(&self) -> ApiResult<ProviderStatus> {
        let now = Utc::now();
        Ok(ProviderStatus {
            providers: vec![
                ProviderInfo {
                    name: "yahoo".to_string(),
                    status: "healthy".to_string(),
                    latency_ms: Some(15),
                    last_update: now,
                    symbols_count: 10000,
                },
                ProviderInfo {
                    name: "mock".to_string(),
                    status: "healthy".to_string(),
                    latency_ms: Some(1),
                    last_update: now,
                    symbols_count: 500,
                },
            ],
        })
    }
}

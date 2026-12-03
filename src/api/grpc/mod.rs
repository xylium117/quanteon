//! Tonic gRPC service contracts and handlers delegating to `AppServices`.

use crate::api::auth::AuthService;
use crate::api::rest::validation::{AnalyticalPricingRequest, OptionType};
use crate::services::AppServices;
use std::sync::Arc;
use tonic::{Request, Response, Status};

#[derive(Clone, PartialEq, prost::Message)]
pub struct HealthCheckRequest {}

#[derive(Clone, PartialEq, prost::Message)]
pub struct HealthCheckResponse {
    #[prost(string, tag = "1")]
    pub status: String,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct OptionPriceRequest {
    #[prost(double, tag = "1")]
    pub spot: f64,
    #[prost(double, tag = "2")]
    pub strike: f64,
    #[prost(double, tag = "3")]
    pub time: f64,
    #[prost(double, tag = "4")]
    pub rate: f64,
    #[prost(double, tag = "5")]
    pub volatility: f64,
    #[prost(string, tag = "6")]
    pub option_type: String,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct OptionPriceResponse {
    #[prost(double, tag = "1")]
    pub price: f64,
    #[prost(double, tag = "2")]
    pub delta: f64,
    #[prost(double, tag = "3")]
    pub gamma: f64,
    #[prost(double, tag = "4")]
    pub vega: f64,
    #[prost(double, tag = "5")]
    pub theta: f64,
    #[prost(double, tag = "6")]
    pub rho: f64,
}

#[derive(Clone)]
pub struct QuanteonGrpcService {
    pub services: AppServices,
    pub auth: Arc<AuthService>,
}

impl QuanteonGrpcService {
    pub fn new(services: AppServices, auth: Arc<AuthService>) -> Self {
        Self { services, auth }
    }

    pub async fn authorize<T>(&self, req: &Request<T>) -> Result<(), Status> {
        if self.auth.allow_anonymous_dev() {
            return Ok(());
        }
        if let Some(val) = req.metadata().get("authorization") {
            if let Ok(s) = val.to_str() {
                if let Some(token) = s.strip_prefix("Bearer ") {
                    self.auth
                        .validate_token(token)
                        .await
                        .map_err(|e| Status::unauthenticated(e.to_string()))?;
                    return Ok(());
                }
            }
        }
        if let Some(val) = req.metadata().get("x-api-key") {
            if let Ok(key) = val.to_str() {
                self.auth
                    .validate_api_key(key)
                    .map_err(|e| Status::unauthenticated(e.to_string()))?;
                return Ok(());
            }
        }
        Err(Status::unauthenticated("Missing gRPC credentials"))
    }

    pub async fn health_check(
        &self,
        _request: Request<HealthCheckRequest>,
    ) -> Result<Response<HealthCheckResponse>, Status> {
        Ok(Response::new(HealthCheckResponse {
            status: "SERVING".to_string(),
        }))
    }

    pub async fn price_option(
        &self,
        request: Request<OptionPriceRequest>,
    ) -> Result<Response<OptionPriceResponse>, Status> {
        self.authorize(&request).await?;
        let r = request.into_inner();
        let opt = match r.option_type.to_lowercase().as_str() {
            "put" => OptionType::EuropeanPut,
            _ => OptionType::EuropeanCall,
        };
        let res = self
            .services
            .compute
            .analytical_price(AnalyticalPricingRequest {
                spot: r.spot,
                strike: r.strike,
                time_to_expiry: r.time,
                risk_free_rate: r.rate,
                volatility: r.volatility,
                option_type: opt,
                dividend_yield: 0.0,
            })
            .await
            .map_err(|e| Status::invalid_argument(e.to_string()))?;

        let g = res.greeks.unwrap_or_default();
        Ok(Response::new(OptionPriceResponse {
            price: res.price,
            delta: g.get("delta").copied().unwrap_or(0.0),
            gamma: g.get("gamma").copied().unwrap_or(0.0),
            vega: g.get("vega").copied().unwrap_or(0.0),
            theta: g.get("theta").copied().unwrap_or(0.0),
            rho: g.get("rho").copied().unwrap_or(0.0),
        }))
    }
}

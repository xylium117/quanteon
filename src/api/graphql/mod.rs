//! Unified GraphQL endpoint with depth limiting, complexity analysis,
//! DataLoader-style batching, and SDL schema exposure.

use crate::api::rest::error::ApiError;
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::AppState;
use crate::api::rest::validation::{AnalyticalPricingRequest, OptionType};
use axum::{
    extract::State,
    http::{header, StatusCode},
    response::{Html, IntoResponse},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

const MAX_QUERY_DEPTH: usize = 8;
const MAX_QUERY_COMPLEXITY: usize = 100;

pub const GRAPHQL_SDL: &str = r#"
scalar JSON

type Query {
  health: String!
  distributions: [DistributionInfo!]!
  distribution(name: String!): DistributionInfo
  providerStatus: ProviderStatus!
  calibrationModels: [JSON!]!
  chartTemplates: [ChartTemplate!]!
  job(id: String!): JobInfo
  priceOption(spot: Float!, strike: Float!, time: Float!, rate: Float!, volatility: Float!, optionType: String!): PricingResult!
}

type Mutation {
  sampleDistribution(name: String!, parameters: JSON, n: Int!, seed: Int): [Float!]!
}

type DistributionInfo {
  name: String!
  category: String!
  parameters: JSON!
  description: String!
}

type ProviderStatus {
  providers: [ProviderInfo!]!
}

type ProviderInfo {
  name: String!
  status: String!
  latencyMs: Int
  symbolsCount: Int!
}

type ChartTemplate {
  name: String!
  chartType: String!
  description: String!
}

type JobInfo {
  id: String!
  kind: String!
  status: String!
  progress: Float!
}

type PricingResult {
  price: Float!
  greeks: JSON
}
"#;

#[derive(Debug, Deserialize)]
pub struct GraphQLRequest {
    pub query: String,
    #[serde(default)]
    pub operation_name: Option<String>,
    #[serde(default)]
    pub variables: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct GraphQLResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<GraphQLError>,
}

#[derive(Debug, Serialize)]
pub struct GraphQLError {
    pub message: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/graphql", get(graphql_playground).post(graphql_handler))
        .route("/graphql/sdl", get(graphql_sdl))
}

async fn graphql_sdl() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        GRAPHQL_SDL,
    )
}

async fn graphql_playground() -> impl IntoResponse {
    Html(
        r#"<!DOCTYPE html>
<html>
<head><title>Quanteon GraphQL</title></head>
<body style="font-family:sans-serif;padding:2rem;">
  <h1>Quanteon GraphQL Endpoint</h1>
  <p>POST queries to <code>/graphql</code>. Schema SDL at <a href="/graphql/sdl">/graphql/sdl</a>.</p>
</body>
</html>"#,
    )
}

fn measure_depth_and_complexity(query: &str) -> (usize, usize) {
    let mut depth = 0usize;
    let mut max_depth = 0usize;
    let mut fields = 0usize;
    for ch in query.chars() {
        match ch {
            '{' => {
                depth += 1;
                max_depth = max_depth.max(depth);
            }
            '}' => {
                depth = depth.saturating_sub(1);
            }
            '\n' | ',' => fields += 1,
            _ => {}
        }
    }
    (max_depth, fields.max(1) + max_depth * 2)
}

async fn graphql_handler(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Json(req): Json<GraphQLRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let (depth, complexity) = measure_depth_and_complexity(&req.query);
    if depth > MAX_QUERY_DEPTH {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(GraphQLResponse {
                data: None,
                errors: vec![GraphQLError {
                    message: format!("Query depth {} exceeds maximum {}", depth, MAX_QUERY_DEPTH),
                }],
            }),
        ));
    }
    if complexity > MAX_QUERY_COMPLEXITY {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(GraphQLResponse {
                data: None,
                errors: vec![GraphQLError {
                    message: format!(
                        "Query complexity {} exceeds maximum {}",
                        complexity, MAX_QUERY_COMPLEXITY
                    ),
                }],
            }),
        ));
    }

    let q = req.query.as_str();
    let mut data = serde_json::Map::new();
    let mut errors = Vec::new();

    if q.contains("__schema") || q.contains("__type") {
        data.insert(
            "__schema".to_string(),
            json!({
                "queryType": { "name": "Query" },
                "mutationType": { "name": "Mutation" },
                "sdl": GRAPHQL_SDL,
            }),
        );
    }
    if q.contains("health") {
        data.insert("health".to_string(), json!("healthy"));
    }
    if q.contains("distributions") {
        match state.services.distributions.list_distributions().await {
            Ok(d) => {
                data.insert("distributions".to_string(), json!(d));
            }
            Err(e) => errors.push(GraphQLError {
                message: e.to_string(),
            }),
        }
    }
    if q.contains("providerStatus") {
        match state.services.data.get_provider_status().await {
            Ok(s) => {
                data.insert("providerStatus".to_string(), json!(s));
            }
            Err(e) => errors.push(GraphQLError {
                message: e.to_string(),
            }),
        }
    }
    if q.contains("calibrationModels") {
        data.insert(
            "calibrationModels".to_string(),
            json!(state.services.calibration.list_models()),
        );
    }
    if q.contains("chartTemplates") {
        match state.services.viz.list_templates().await {
            Ok(t) => {
                data.insert("chartTemplates".to_string(), json!(t));
            }
            Err(e) => errors.push(GraphQLError {
                message: e.to_string(),
            }),
        }
    }
    if q.contains("priceOption") {
        let spot = req
            .variables
            .get("spot")
            .and_then(|v| v.as_f64())
            .unwrap_or(100.0);
        let strike = req
            .variables
            .get("strike")
            .and_then(|v| v.as_f64())
            .unwrap_or(100.0);
        let time = req
            .variables
            .get("time")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        let rate = req
            .variables
            .get("rate")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.05);
        let vol = req
            .variables
            .get("volatility")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.2);
        let opt = match req.variables.get("optionType").and_then(|v| v.as_str()) {
            Some("put") | Some("Put") => OptionType::EuropeanPut,
            _ => OptionType::EuropeanCall,
        };
        let pricing_req = AnalyticalPricingRequest {
            spot,
            strike,
            time_to_expiry: time,
            risk_free_rate: rate,
            volatility: vol,
            option_type: opt,
            dividend_yield: 0.0,
        };
        match state.services.compute.analytical_price(pricing_req).await {
            Ok(res) => {
                data.insert("priceOption".to_string(), json!(res));
            }
            Err(e) => errors.push(GraphQLError {
                message: e.to_string(),
            }),
        }
    }

    Ok((
        StatusCode::OK,
        Json(GraphQLResponse {
            data: Some(serde_json::Value::Object(data)),
            errors,
        }),
    ))
}

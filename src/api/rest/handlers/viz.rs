//! Visualization handlers for the REST API
//!
//! Render chart config, export formats, templates

use axum::{
    extract::{Query, State},
    Json,
};
use serde_json::json;
use utoipa::OpenApi;

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::{AppState, VizService};
use crate::api::rest::validation::{OutputFormat, PaginationParams, VizRenderRequest};

/// Render a chart
#[utoipa::path(
    post,
    path = "/api/v1/viz/render",
    tag = "visualization",
    request_body = VizRenderRequest,
    responses(
        (status = 200, description = "Chart configuration", body = crate::api::rest::state::VizRenderResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn render_chart(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<VizRenderRequest>,
) -> ApiResult<impl IntoResponse> {
    // Validate chart_type
    let valid_chart_types = [
        "distribution", "payoff", "greeks_surface", "vol_surface",
        "efficient_frontier", "equity_curve", "drawdown", "correlation_matrix",
        "histogram", "scatter", "heatmap", "time_series"
    ];

    if !valid_chart_types.contains(&payload.chart_type.as_str()) {
        return Err(ApiError::BadRequest(format!(
            "Invalid chart_type '{}'. Valid types: {}",
            payload.chart_type,
            valid_chart_types.join(", ")
        )));
    }

    let result = state.viz_service.render_chart(payload).await?;

    Ok(Json(result))
}

/// Export chart to various formats
#[utoipa::path(
    post,
    path = "/api/v1/viz/export",
    tag = "visualization",
    request_body = VizExportRequest,
    responses(
        (status = 200, description = "Exported chart", body = VizExportResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn export_chart(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<VizExportRequest>,
) -> ApiResult<impl IntoResponse> {
    // First render the chart
    let render_request = VizRenderRequest {
        chart_type: payload.chart_type,
        data: payload.data,
        options: payload.options,
        format: OutputFormat::Json, // Always get JSON config first
    };

    let render_result = state.viz_service.render_chart(render_request).await?;

    // In a real implementation, this would convert to the requested format
    // For now, return the config with export metadata
    let result = VizExportResult {
        format: payload.format,
        config: render_result.config,
        download_url: None, // Would be a presigned URL in production
        size_bytes: None,
    };

    Ok(Json(result))
}

/// List chart templates
#[utoipa::path(
    get,
    path = "/api/v1/viz/templates",
    tag = "visualization",
    params(
        PaginationParams,
    ),
    responses(
        (status = 200, description = "Chart templates", body = Vec<crate::api::rest::state::ChartTemplate>),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn list_templates(
    State(state): State<AppState>,
    Query(pagination): Query<PaginationParams>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let templates = state.viz_service.list_templates().await?;

    // Apply pagination
    let start = ((pagination.page - 1) * pagination.per_page) as usize;
    let end = (start + pagination.per_page as usize).min(templates.len());
    let paginated = templates[start..end].to_vec();

    Ok(Json(json!({
        "items": paginated,
        "page": pagination.page,
        "per_page": pagination.per_page,
        "total": templates.len(),
    })))
}

/// Get a specific chart template
#[utoipa::path(
    get,
    path = "/api/v1/viz/templates/{name}",
    tag = "visualization",
    params(
        ("name" = String, Path, description = "Template name"),
    ),
    responses(
        (status = 200, description = "Chart template", body = crate::api::rest::state::ChartTemplate),
        (status = 404, description = "Template not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn get_template(
    State(state): State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let template = state.viz_service.get_template(&name).await?
        .ok_or_else(|| ApiError::NotFound(format!("Template '{}' not found", name)))?;

    Ok(Json(template))
}

/// Create a custom chart template
#[utoipa::path(
    post,
    path = "/api/v1/viz/templates",
    tag = "visualization",
    request_body = CreateTemplateRequest,
    responses(
        (status = 201, description = "Template created", body = crate::api::rest::state::ChartTemplate),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 409, description = "Template already exists"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn create_template(
    State(_state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<CreateTemplateRequest>,
) -> ApiResult<impl IntoResponse> {
    // In a real implementation, this would save to database
    let template = crate::api::rest::state::ChartTemplate {
        name: payload.name.clone(),
        description: payload.description,
        chart_type: payload.chart_type,
        default_options: payload.default_options,
        required_data_fields: payload.required_data_fields,
    };

    Ok((
        axum::http::StatusCode::CREATED,
        Json(template),
    ))
}

/// Delete a custom chart template
#[utoipa::path(
    delete,
    path = "/api/v1/viz/templates/{name}",
    tag = "visualization",
    params(
        ("name" = String, Path, description = "Template name"),
    ),
    responses(
        (status = 200, description = "Template deleted", body = serde_json::Value),
        (status = 404, description = "Template not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn delete_template(
    State(_state): State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    // In a real implementation, this would delete from database
    Ok(Json(json!({
        "name": name,
        "message": "Template deleted successfully",
    })))
}

/// Get chart configuration schema (for validation)
#[utoipa::path(
    get,
    path = "/api/v1/viz/schemas/{chart_type}",
    tag = "visualization",
    params(
        ("chart_type" = String, Path, description = "Chart type"),
    ),
    responses(
        (status = 200, description = "JSON Schema for chart configuration", body = serde_json::Value),
        (status = 404, description = "Chart type not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn get_chart_schema(
    _state: State<AppState>,
    axum::extract::Path(chart_type): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    // Return JSON schema for the chart type
    let schema = match chart_type.as_str() {
        "distribution" => json!({
            "type": "object",
            "properties": {
                "distribution": {"type": "string", "description": "Distribution name"},
                "parameters": {"type": "object", "description": "Distribution parameters"},
                "x_range": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
                "show_pdf": {"type": "boolean", "default": true},
                "show_cdf": {"type": "boolean", "default": false},
                "samples": {"type": "array", "items": {"type": "number"}}
            },
            "required": ["distribution", "parameters"]
        }),
        "payoff" => json!({
            "type": "object",
            "properties": {
                "option_type": {"type": "string", "enum": ["call", "put", "straddle", "strangle", "butterfly", "condor"]},
                "strikes": {"type": "array", "items": {"type": "number"}},
                "premiums": {"type": "array", "items": {"type": "number"}},
                "spot_range": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}
            },
            "required": ["option_type", "strikes"]
        }),
        "greeks_surface" => json!({
            "type": "object",
            "properties": {
                "greeks": {"type": "array", "items": {"type": "string", "enum": ["delta", "gamma", "vega", "theta", "rho"]}},
                "x_axis": {"type": "string", "enum": ["spot", "strike", "time", "volatility"]},
                "y_axis": {"type": "string", "enum": ["spot", "strike", "time", "volatility"]},
                "fixed_params": {"type": "object"}
            },
            "required": ["greeks", "x_axis", "y_axis"]
        }),
        "vol_surface" => json!({
            "type": "object",
            "properties": {
                "strikes": {"type": "array", "items": {"type": "number"}},
                "expiries": {"type": "array", "items": {"type": "number"}},
                "implied_vols": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}},
                "interpolation": {"type": "string", "enum": ["svi", "spline", "polynomial"]}
            },
            "required": ["strikes", "expiries", "implied_vols"]
        }),
        "efficient_frontier" => json!({
            "type": "object",
            "properties": {
                "points": {"type": "array", "items": {
                    "type": "object",
                    "properties": {
                        "return": {"type": "number"},
                        "risk": {"type": "number"},
                        "weights": {"type": "array", "items": {"type": "number"}}
                    },
                    "required": ["return", "risk", "weights"]
                }},
                "risk_free_rate": {"type": "number"}
            },
            "required": ["points"]
        }),
        _ => return Err(ApiError::NotFound(format!("Chart type '{}' not found", chart_type))),
    };

    Ok(Json(schema))
}

/// Validate chart data against schema
#[utoipa::path(
    post,
    path = "/api/v1/viz/validate",
    tag = "visualization",
    request_body = ValidateChartRequest,
    responses(
        (status = 200, description = "Validation result", body = ValidationResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn validate_chart(
    _state: State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<ValidateChartRequest>,
) -> ApiResult<impl IntoResponse> {
    // In a real implementation, this would validate against JSON schema
    let valid = true;
    let errors = Vec::<String>::new();
    let warnings = Vec::<String>::new();

    Ok(Json(ValidationResult {
        valid,
        errors,
        warnings,
    }))
}

// Request/response types

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema)]
pub struct VizExportRequest {
    pub chart_type: String,
    #[schema(value_type = Object)]
    pub data: serde_json::Value,
    #[serde(default)]
    #[schema(value_type = Object)]
    pub options: serde_json::Value,
    #[serde(default = "default_output_format")]
    pub format: OutputFormat,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default = "default_dpi")]
    pub dpi: u32,
}

fn default_output_format() -> OutputFormat {
    OutputFormat::Png
}

fn default_dpi() -> u32 {
    300
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct VizExportResult {
    pub format: OutputFormat,
    #[schema(value_type = Object)]
    pub config: serde_json::Value,
    pub download_url: Option<String>,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema)]
pub struct CreateTemplateRequest {
    #[validate(length(min = 1, max = 100))]
    pub name: String,
    #[validate(length(max = 500))]
    pub description: String,
    #[validate(length(min = 1))]
    pub chart_type: String,
    #[serde(default)]
    #[schema(value_type = Object)]
    pub default_options: serde_json::Value,
    #[serde(default)]
    pub required_data_fields: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema)]
pub struct ValidateChartRequest {
    #[validate(length(min = 1))]
    pub chart_type: String,
    #[schema(value_type = Object)]
    pub data: serde_json::Value,
    #[serde(default)]
    #[schema(value_type = Object)]
    pub options: serde_json::Value,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ValidationResult {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}
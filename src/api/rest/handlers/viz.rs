//! Visualization REST handlers delegating to `VisualizationService`.

use crate::api::rest::error::ApiResult;
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::AppState;
use crate::api::rest::validation::{ValidatedJson, VizRenderRequest};
use axum::{
    extract::State,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/render", post(render_chart))
        .route("/templates", get(list_templates))
}

#[utoipa::path(
    post,
    path = "/api/v1/viz/render",
    tag = "visualization",
    request_body = VizRenderRequest,
    responses((status = 200, description = "Rendered chart", body = crate::services::viz::VizRenderResult)),
    security(("bearer_auth" = []))
)]
pub async fn render_chart(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    ValidatedJson(payload): ValidatedJson<VizRenderRequest>,
) -> ApiResult<impl IntoResponse> {
    let res = state.services.viz.render_chart(payload).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/viz/templates",
    tag = "visualization",
    responses((status = 200, description = "Chart templates", body = Vec<crate::services::viz::ChartTemplate>)),
    security(("bearer_auth" = []))
)]
pub async fn list_templates(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let templates = state.services.viz.list_templates().await?;
    Ok(Json(templates))
}

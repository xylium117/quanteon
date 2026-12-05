//! WebSocket endpoints for real-time market data and background job progress.

use crate::api::rest::state::AppState;
use axum::extract::ws::Utf8Bytes;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::IntoResponse,
    routing::get,
    Router,
};
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use std::time::Duration;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/ws/market-data", get(ws_market_data))
        .route("/ws/jobs/{job_id}", get(ws_job_progress))
}

#[derive(Debug, Deserialize)]
struct MarketSubscribeMsg {
    symbols: Vec<String>,
}

async fn ws_market_data(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_market_socket(socket, state))
}

async fn handle_market_socket(socket: WebSocket, state: AppState) {
    let (mut sender, mut receiver) = socket.split();
    let mut symbols = vec!["AAPL".to_string()];
    let mut interval = tokio::time::interval(Duration::from_secs(1));

    loop {
        tokio::select! {
            msg = receiver.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(sub) = serde_json::from_str::<MarketSubscribeMsg>(&text) {
                            if !sub.symbols.is_empty() {
                                symbols = sub.symbols;
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
            _ = interval.tick() => {
                let end = chrono::Utc::now();
                let start = end - chrono::Duration::minutes(5);
                if let Ok(ticks) = state.services.data.get_ticks(symbols.clone(), start, end).await {
                    let payload = serde_json::json!({
                        "type": "ticks",
                        "timestamp": end,
                        "data": ticks.into_iter().take(10).collect::<Vec<_>>(),
                    });
                    if sender.send(Message::Text(Utf8Bytes::from(payload.to_string()))).await.is_err() {
                        break;
                    }
                }
            }
        }
    }
}

async fn ws_job_progress(
    ws: WebSocketUpgrade,
    Path(job_id): Path<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_job_socket(socket, job_id, state))
}

async fn handle_job_socket(mut socket: WebSocket, job_id: String, state: AppState) {
    // Send initial snapshot if job exists
    if let Some(info) = state.services.jobs.get(&job_id) {
        let _ = socket
            .send(Message::Text(Utf8Bytes::from(
                serde_json::to_string(&info).unwrap_or_default(),
            )))
            .await;
        if matches!(
            info.status,
            crate::infra::JobStatus::Completed
                | crate::infra::JobStatus::Failed
                | crate::infra::JobStatus::Cancelled
        ) {
            return;
        }
    }

    let mut rx = state.services.jobs.subscribe();
    while let Ok(ev) = rx.recv().await {
        if ev.job_id == job_id {
            let text = serde_json::to_string(&ev).unwrap_or_default();
            if socket
                .send(Message::Text(Utf8Bytes::from(text)))
                .await
                .is_err()
            {
                break;
            }
            if matches!(
                ev.status,
                crate::infra::JobStatus::Completed
                    | crate::infra::JobStatus::Failed
                    | crate::infra::JobStatus::Cancelled
            ) {
                break;
            }
        }
    }
}

use crate::api::state::AppState;
use axum::{extract::State, response::IntoResponse};

pub async fn render_metrics(State(state): State<AppState>) -> impl IntoResponse {
    state.metrics_handle.render()
}

use crate::api::handlers;
use crate::api::metrics::render_metrics;
use crate::api::state::AppState;
use crate::application::services::PaymentService;
use axum::{routing::get, routing::post, Router};
use metrics_exporter_prometheus::PrometheusHandle;
use sqlx::{Pool, Postgres};
use std::sync::Arc;
use tower_http::trace::TraceLayer;

pub fn build_router(
    pool: Pool<Postgres>,
    payment_service: Arc<PaymentService>,
    metrics_handle: PrometheusHandle,
) -> Router {
    let state = AppState {
        pool,
        payment_service,
        metrics_handle,
    };

    Router::new()
        .route("/v1/transactions/authorize", post(handlers::authorize))
        .route("/v1/transactions/:id/capture", post(handlers::capture))
        .route("/v1/transactions/:id/settle", post(handlers::settle))
        .route(
            "/v1/transactions/:id/settle-async",
            post(handlers::settle_async),
        )
        .route("/v1/transactions/:id", get(handlers::get_transaction))
        .route(
            "/v1/transactions/:id/audit",
            get(handlers::audit_transaction),
        )
        .route("/metrics", get(render_metrics))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

use crate::application::services::PaymentService;
use metrics_exporter_prometheus::PrometheusHandle;
use sqlx::{Pool, Postgres};
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub pool: Pool<Postgres>,
    pub payment_service: Arc<PaymentService>,
    pub metrics_handle: PrometheusHandle,
}

use crate::api::state::AppState;
use crate::application::dto::{
    AuditResponse, AuthorizeRequest, CaptureRequest, GetTransactionRequest, JobResponse,
    SettleRequest, TransactionResponse,
};
use crate::errors::AppError;
use axum::{extract::Path, extract::State, Json};
use tracing::info;
use uuid::Uuid;

pub async fn authorize(
    State(state): State<AppState>,
    Json(request): Json<AuthorizeRequest>,
) -> Result<Json<TransactionResponse>, AppError> {
    info!(merchant_id = %request.merchant_id, "authorize request received");
    let transaction = state
        .payment_service
        .authorize(&state.pool, request)
        .await?;
    Ok(Json(TransactionResponse { transaction }))
}

pub async fn capture(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(request): Json<CaptureRequest>,
) -> Result<Json<TransactionResponse>, AppError> {
    let transaction = state
        .payment_service
        .capture(&state.pool, id, request)
        .await?;
    Ok(Json(TransactionResponse { transaction }))
}

pub async fn settle(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(request): Json<SettleRequest>,
) -> Result<Json<TransactionResponse>, AppError> {
    let transaction = state
        .payment_service
        .settle(&state.pool, id, request)
        .await?;
    Ok(Json(TransactionResponse { transaction }))
}

pub async fn settle_async(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(request): Json<SettleRequest>,
) -> Result<Json<JobResponse>, AppError> {
    let job = state
        .payment_service
        .enqueue_settlement(&state.pool, id, request)
        .await?;
    Ok(Json(JobResponse { job }))
}

pub async fn get_transaction(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<TransactionResponse>, AppError> {
    let transaction = state
        .payment_service
        .get_transaction(&state.pool, GetTransactionRequest { transaction_id: id })
        .await?;
    Ok(Json(TransactionResponse { transaction }))
}

pub async fn audit_transaction(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<AuditResponse>, AppError> {
    let audit = state
        .payment_service
        .audit_transaction(&state.pool, id)
        .await?;
    Ok(Json(AuditResponse { audit }))
}

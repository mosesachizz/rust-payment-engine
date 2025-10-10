use crate::application::ai::AiAuditReport;
use crate::domain::entities::Transaction;
use crate::domain::value_objects::CardData;
use crate::infrastructure::repositories::jobs::PaymentJob;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Deserialize, Serialize, Validate)]
pub struct AuthorizeRequest {
    #[validate(length(min = 1, max = 64))]
    pub merchant_id: String,
    #[validate(range(min = 1))]
    pub amount_minor: i64,
    #[validate(length(equal = 3))]
    pub currency: String,
    #[validate(length(min = 1, max = 128))]
    pub idempotency_key: String,
    #[validate(nested)]
    pub card: CardData,
}

#[derive(Debug, Deserialize, Serialize, Validate)]
pub struct CaptureRequest {
    #[validate(range(min = 1))]
    pub amount_minor: i64,
    #[validate(length(min = 1, max = 128))]
    pub idempotency_key: String,
}

#[derive(Debug, Deserialize, Serialize, Validate)]
pub struct SettleRequest {
    #[validate(length(min = 1, max = 128))]
    pub idempotency_key: String,
}

#[derive(Debug, Serialize)]
pub struct TransactionResponse {
    pub transaction: Transaction,
}

#[derive(Debug, Serialize)]
pub struct JobResponse {
    pub job: PaymentJob,
}

#[derive(Debug, Serialize)]
pub struct AuditResponse {
    pub audit: AiAuditReport,
}

#[derive(Debug, Clone)]
pub struct IdempotencyPayload {
    pub key: String,
    pub endpoint: String,
    pub request_hash: String,
}

#[derive(Debug)]
pub struct GetTransactionRequest {
    pub transaction_id: Uuid,
}

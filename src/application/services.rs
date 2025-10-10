use crate::application::ai::{AiAuditReport, AiCorrectnessEvaluator, LedgerSummary};
use crate::application::dto::{
    AuthorizeRequest, CaptureRequest, GetTransactionRequest, IdempotencyPayload, SettleRequest,
};
use crate::application::fraud::FraudChecker;
use crate::domain::entities::{LedgerAccount, Transaction, TransactionStatus};
use crate::errors::AppError;
use crate::infrastructure::repositories::idempotency::{IdempotencyRecord, IdempotencyRepository};
use crate::infrastructure::repositories::jobs::{JobRepository, PaymentJob};
use crate::infrastructure::repositories::ledger::LedgerRepository;
use crate::infrastructure::repositories::transactions::TransactionRepository;
use metrics::counter;
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{Pool, Postgres};
use std::sync::Arc;
use tracing::info;
use uuid::Uuid;
use validator::Validate;

#[derive(Clone)]
pub struct PaymentService {
    transaction_repo: Arc<dyn TransactionRepository>,
    ledger_repo: Arc<dyn LedgerRepository>,
    idempotency_repo: Arc<dyn IdempotencyRepository>,
    job_repo: Arc<dyn JobRepository>,
    fraud_checker: FraudChecker,
    ai_evaluator: AiCorrectnessEvaluator,
}

impl PaymentService {
    pub fn new(
        transaction_repo: Arc<dyn TransactionRepository>,
        ledger_repo: Arc<dyn LedgerRepository>,
        idempotency_repo: Arc<dyn IdempotencyRepository>,
        job_repo: Arc<dyn JobRepository>,
        fraud_checker: FraudChecker,
    ) -> Self {
        Self {
            transaction_repo,
            ledger_repo,
            idempotency_repo,
            job_repo,
            fraud_checker,
            ai_evaluator: AiCorrectnessEvaluator,
        }
    }

    pub async fn authorize(
        &self,
        pool: &Pool<Postgres>,
        req: AuthorizeRequest,
    ) -> Result<Transaction, AppError> {
        req.validate()?;
        req.card.validate()?;

        let card_fingerprint = req.card.fingerprint();
        self.fraud_checker
            .evaluate_authorization(pool, req.amount_minor, &card_fingerprint)
            .await?;

        let idempotency = hash_payload(&req.idempotency_key, "authorize", &req)?;

        if let Some(existing) = self.idempotency_repo.get(pool, &idempotency.key).await? {
            if existing.request_hash != idempotency.request_hash {
                return Err(AppError::Conflict(
                    "idempotency key reused with different payload".to_string(),
                ));
            }
            let tx =
                serde_json::from_value(existing.response_body).map_err(|_| AppError::Internal)?;
            return Ok(tx);
        }

        let transaction = self
            .transaction_repo
            .create_authorized_transaction(pool, &req)
            .await?;

        counter!("payments_authorize_total", "status" => "success").increment(1);
        self.persist_idempotency(pool, idempotency, &transaction)
            .await?;
        Ok(transaction)
    }

    pub async fn capture(
        &self,
        pool: &Pool<Postgres>,
        transaction_id: Uuid,
        req: CaptureRequest,
    ) -> Result<Transaction, AppError> {
        req.validate()?;
        let idempotency = hash_payload(&req.idempotency_key, "capture", &req)?;

        if let Some(existing) = self.idempotency_repo.get(pool, &idempotency.key).await? {
            if existing.request_hash != idempotency.request_hash {
                return Err(AppError::Conflict(
                    "idempotency key reused with different payload".to_string(),
                ));
            }
            let tx =
                serde_json::from_value(existing.response_body).map_err(|_| AppError::Internal)?;
            return Ok(tx);
        }

        let tx = self
            .transaction_repo
            .lock_transaction(pool, transaction_id)
            .await?
            .ok_or_else(|| AppError::NotFound("transaction not found".to_string()))?;

        if tx.status != TransactionStatus::Authorized {
            return Err(AppError::Conflict(
                "transaction must be authorized".to_string(),
            ));
        }
        if req.amount_minor > tx.amount_minor {
            return Err(AppError::Validation(
                "capture amount exceeds authorized amount".to_string(),
            ));
        }

        self.ledger_repo
            .append_double_entry(
                pool,
                tx.id,
                LedgerAccount::CustomerLiability,
                LedgerAccount::MerchantPayable,
                req.amount_minor,
                "capture",
            )
            .await?;

        let transaction = self
            .transaction_repo
            .mark_captured(pool, tx.id, req.amount_minor)
            .await?;

        counter!("payments_capture_total", "status" => "success").increment(1);
        self.persist_idempotency(pool, idempotency, &transaction)
            .await?;
        Ok(transaction)
    }

    pub async fn settle(
        &self,
        pool: &Pool<Postgres>,
        transaction_id: Uuid,
        req: SettleRequest,
    ) -> Result<Transaction, AppError> {
        req.validate()?;
        let idempotency = hash_payload(&req.idempotency_key, "settle", &req)?;

        if let Some(existing) = self.idempotency_repo.get(pool, &idempotency.key).await? {
            if existing.request_hash != idempotency.request_hash {
                return Err(AppError::Conflict(
                    "idempotency key reused with different payload".to_string(),
                ));
            }
            let tx =
                serde_json::from_value(existing.response_body).map_err(|_| AppError::Internal)?;
            return Ok(tx);
        }

        let tx = self
            .transaction_repo
            .lock_transaction(pool, transaction_id)
            .await?
            .ok_or_else(|| AppError::NotFound("transaction not found".to_string()))?;

        if tx.status != TransactionStatus::Captured {
            return Err(AppError::Conflict(
                "transaction must be captured".to_string(),
            ));
        }

        self.ledger_repo
            .append_double_entry(
                pool,
                tx.id,
                LedgerAccount::MerchantPayable,
                LedgerAccount::ProcessorCash,
                tx.captured_minor,
                "settlement",
            )
            .await?;

        let transaction = self.transaction_repo.mark_settled(pool, tx.id).await?;
        counter!("payments_settle_total", "status" => "success").increment(1);
        self.persist_idempotency(pool, idempotency, &transaction)
            .await?;
        Ok(transaction)
    }

    pub async fn enqueue_settlement(
        &self,
        pool: &Pool<Postgres>,
        transaction_id: Uuid,
        req: SettleRequest,
    ) -> Result<PaymentJob, AppError> {
        req.validate()?;
        let payload = serde_json::json!({
            "transaction_id": transaction_id,
            "idempotency_key": req.idempotency_key
        });

        let job = self
            .job_repo
            .enqueue(pool, "settle_transaction", payload, 5)
            .await?;
        info!(job_id = %job.id, transaction_id = %transaction_id, "queued settlement job");
        counter!("jobs_enqueued_total", "job_type" => "settle_transaction").increment(1);
        Ok(job)
    }

    pub async fn get_transaction(
        &self,
        pool: &Pool<Postgres>,
        req: GetTransactionRequest,
    ) -> Result<Transaction, AppError> {
        self.transaction_repo
            .find_by_id(pool, req.transaction_id)
            .await?
            .ok_or_else(|| AppError::NotFound("transaction not found".to_string()))
    }

    pub async fn audit_transaction(
        &self,
        pool: &Pool<Postgres>,
        transaction_id: Uuid,
    ) -> Result<AiAuditReport, AppError> {
        let tx = self
            .transaction_repo
            .find_by_id(pool, transaction_id)
            .await?
            .ok_or_else(|| AppError::NotFound("transaction not found".to_string()))?;

        let agg = self
            .ledger_repo
            .summarize_transaction(pool, transaction_id)
            .await?;

        Ok(self.ai_evaluator.evaluate(
            tx.status,
            tx.amount_minor,
            tx.captured_minor,
            &LedgerSummary {
                total_debits_minor: agg.total_debits_minor,
                total_credits_minor: agg.total_credits_minor,
                capture_entries: agg.capture_entries,
                settlement_entries: agg.settlement_entries,
            },
        ))
    }

    async fn persist_idempotency<T: Serialize>(
        &self,
        pool: &Pool<Postgres>,
        idempotency: IdempotencyPayload,
        response: &T,
    ) -> Result<(), AppError> {
        self.idempotency_repo
            .insert(
                pool,
                IdempotencyRecord {
                    key: idempotency.key,
                    endpoint: idempotency.endpoint,
                    request_hash: idempotency.request_hash,
                    response_body: serde_json::to_value(response)
                        .map_err(|_| AppError::Internal)?,
                },
            )
            .await
    }
}

pub fn hash_payload<T: Serialize>(
    key: &str,
    endpoint: &str,
    payload: &T,
) -> Result<IdempotencyPayload, AppError> {
    let bytes = serde_json::to_vec(payload).map_err(|_| AppError::Internal)?;
    let mut hasher = Sha256::new();
    hasher.update(endpoint.as_bytes());
    hasher.update(&bytes);

    Ok(IdempotencyPayload {
        key: key.to_string(),
        endpoint: endpoint.to_string(),
        request_hash: hex::encode(hasher.finalize()),
    })
}

#[cfg(test)]
mod tests {
    use super::hash_payload;
    use serde_json::json;

    #[test]
    fn hashing_changes_when_payload_changes() {
        let first = hash_payload("k", "authorize", &json!({"amount": 100})).unwrap();
        let second = hash_payload("k", "authorize", &json!({"amount": 200})).unwrap();
        assert_ne!(first.request_hash, second.request_hash);
    }
}

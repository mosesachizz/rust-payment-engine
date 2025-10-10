use crate::application::dto::AuthorizeRequest;
use crate::domain::entities::{Transaction, TransactionStatus};
use crate::errors::AppError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{Pool, Postgres, Row};
use uuid::Uuid;

pub struct PostgresTransactionRepository;

#[async_trait]
pub trait TransactionRepository: Send + Sync {
    async fn create_authorized_transaction(
        &self,
        pool: &Pool<Postgres>,
        req: &AuthorizeRequest,
    ) -> Result<Transaction, AppError>;
    async fn lock_transaction(
        &self,
        pool: &Pool<Postgres>,
        id: Uuid,
    ) -> Result<Option<Transaction>, AppError>;
    async fn mark_captured(
        &self,
        pool: &Pool<Postgres>,
        id: Uuid,
        captured_minor: i64,
    ) -> Result<Transaction, AppError>;
    async fn mark_settled(&self, pool: &Pool<Postgres>, id: Uuid) -> Result<Transaction, AppError>;
    async fn find_by_id(
        &self,
        pool: &Pool<Postgres>,
        id: Uuid,
    ) -> Result<Option<Transaction>, AppError>;
    async fn count_recent_authorizations(
        &self,
        pool: &Pool<Postgres>,
        card_fingerprint: &str,
        window_minutes: i64,
    ) -> Result<i64, AppError>;
}

fn parse_transaction(row: sqlx::postgres::PgRow) -> Result<Transaction, AppError> {
    let status_raw: String = row.try_get("status")?;
    let status = TransactionStatus::try_from(status_raw.as_str())
        .map_err(|message| AppError::Validation(message.to_string()))?;

    Ok(Transaction {
        id: row.try_get("id")?,
        merchant_id: row.try_get("merchant_id")?,
        amount_minor: row.try_get("amount_minor")?,
        captured_minor: row.try_get("captured_minor")?,
        currency: row.try_get("currency")?,
        status,
        card_last4: row.try_get("card_last4")?,
        card_fingerprint: row.try_get("card_fingerprint")?,
        created_at: row.try_get::<DateTime<Utc>, _>("created_at")?,
        updated_at: row.try_get::<DateTime<Utc>, _>("updated_at")?,
    })
}

#[async_trait]
impl TransactionRepository for PostgresTransactionRepository {
    async fn create_authorized_transaction(
        &self,
        pool: &Pool<Postgres>,
        req: &AuthorizeRequest,
    ) -> Result<Transaction, AppError> {
        let row = sqlx::query(
            r#"
            INSERT INTO transactions (
                id, merchant_id, amount_minor, captured_minor, currency,
                status, card_last4, card_fingerprint
            ) VALUES ($1,$2,$3,0,$4,'authorized',$5,$6)
            RETURNING *
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(&req.merchant_id)
        .bind(req.amount_minor)
        .bind(req.currency.to_uppercase())
        .bind(req.card.last4()?)
        .bind(req.card.fingerprint())
        .fetch_one(pool)
        .await?;

        parse_transaction(row)
    }

    async fn lock_transaction(
        &self,
        pool: &Pool<Postgres>,
        id: Uuid,
    ) -> Result<Option<Transaction>, AppError> {
        let row = sqlx::query("SELECT * FROM transactions WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(pool)
            .await?;

        row.map(parse_transaction).transpose()
    }

    async fn mark_captured(
        &self,
        pool: &Pool<Postgres>,
        id: Uuid,
        captured_minor: i64,
    ) -> Result<Transaction, AppError> {
        let row = sqlx::query(
            "UPDATE transactions SET status = 'captured', captured_minor = $2, updated_at = now() WHERE id = $1 RETURNING *",
        )
        .bind(id)
        .bind(captured_minor)
        .fetch_one(pool)
        .await?;

        parse_transaction(row)
    }

    async fn mark_settled(&self, pool: &Pool<Postgres>, id: Uuid) -> Result<Transaction, AppError> {
        let row = sqlx::query(
            "UPDATE transactions SET status = 'settled', updated_at = now() WHERE id = $1 RETURNING *",
        )
        .bind(id)
        .fetch_one(pool)
        .await?;

        parse_transaction(row)
    }

    async fn find_by_id(
        &self,
        pool: &Pool<Postgres>,
        id: Uuid,
    ) -> Result<Option<Transaction>, AppError> {
        let row = sqlx::query("SELECT * FROM transactions WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;

        row.map(parse_transaction).transpose()
    }

    async fn count_recent_authorizations(
        &self,
        pool: &Pool<Postgres>,
        card_fingerprint: &str,
        window_minutes: i64,
    ) -> Result<i64, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM transactions WHERE card_fingerprint = $1 AND created_at >= NOW() - ($2::text || ' minutes')::interval",
        )
        .bind(card_fingerprint)
        .bind(window_minutes)
        .fetch_one(pool)
        .await?;

        Ok(count)
    }
}

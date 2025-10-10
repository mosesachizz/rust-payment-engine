use crate::errors::AppError;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Pool, Postgres, Row};

pub struct PostgresIdempotencyRepository;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdempotencyRecord {
    pub key: String,
    pub endpoint: String,
    pub request_hash: String,
    pub response_body: Value,
}

#[async_trait]
pub trait IdempotencyRepository: Send + Sync {
    async fn get(
        &self,
        pool: &Pool<Postgres>,
        key: &str,
    ) -> Result<Option<IdempotencyRecord>, AppError>;
    async fn insert(
        &self,
        pool: &Pool<Postgres>,
        record: IdempotencyRecord,
    ) -> Result<(), AppError>;
}

#[async_trait]
impl IdempotencyRepository for PostgresIdempotencyRepository {
    async fn get(
        &self,
        pool: &Pool<Postgres>,
        key: &str,
    ) -> Result<Option<IdempotencyRecord>, AppError> {
        let row = sqlx::query(
            "SELECT idempotency_key, endpoint, request_hash, response_body FROM idempotency_keys WHERE idempotency_key = $1",
        )
        .bind(key)
        .fetch_optional(pool)
        .await?;

        Ok(row.map(|r| IdempotencyRecord {
            key: r.get("idempotency_key"),
            endpoint: r.get("endpoint"),
            request_hash: r.get("request_hash"),
            response_body: r.get("response_body"),
        }))
    }

    async fn insert(
        &self,
        pool: &Pool<Postgres>,
        record: IdempotencyRecord,
    ) -> Result<(), AppError> {
        sqlx::query(
            r#"
            INSERT INTO idempotency_keys (idempotency_key, endpoint, request_hash, response_body)
            VALUES ($1,$2,$3,$4)
            ON CONFLICT (idempotency_key) DO NOTHING
            "#,
        )
        .bind(record.key)
        .bind(record.endpoint)
        .bind(record.request_hash)
        .bind(record.response_body)
        .execute(pool)
        .await?;

        Ok(())
    }
}

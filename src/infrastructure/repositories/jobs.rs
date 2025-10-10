use crate::errors::AppError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Pool, Postgres, Row};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum JobStatus {
    Pending,
    Retry,
    Processing,
    Completed,
    DeadLetter,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentJob {
    pub id: Uuid,
    pub job_type: String,
    pub payload: Value,
    pub status: JobStatus,
    pub attempts: i32,
    pub max_attempts: i32,
    pub next_retry_at: DateTime<Utc>,
    pub last_error: Option<String>,
}

#[async_trait]
pub trait JobRepository: Send + Sync {
    async fn enqueue(
        &self,
        pool: &Pool<Postgres>,
        job_type: &str,
        payload: Value,
        max_attempts: i32,
    ) -> Result<PaymentJob, AppError>;
    async fn claim_next_job(&self, pool: &Pool<Postgres>) -> Result<Option<PaymentJob>, AppError>;
    async fn mark_completed(&self, pool: &Pool<Postgres>, id: Uuid) -> Result<(), AppError>;
    async fn schedule_retry(
        &self,
        pool: &Pool<Postgres>,
        id: Uuid,
        attempts: i32,
        next_retry_at: DateTime<Utc>,
        error_message: &str,
    ) -> Result<(), AppError>;
    async fn move_to_dead_letter(
        &self,
        pool: &Pool<Postgres>,
        job: &PaymentJob,
        error_message: &str,
    ) -> Result<(), AppError>;
}

pub struct PostgresJobRepository;

fn parse_status(raw: &str) -> Result<JobStatus, AppError> {
    match raw {
        "pending" => Ok(JobStatus::Pending),
        "retry" => Ok(JobStatus::Retry),
        "processing" => Ok(JobStatus::Processing),
        "completed" => Ok(JobStatus::Completed),
        "dead_letter" => Ok(JobStatus::DeadLetter),
        _ => Err(AppError::Internal),
    }
}

fn parse_job(row: sqlx::postgres::PgRow) -> Result<PaymentJob, AppError> {
    let status_raw: String = row.try_get("status")?;
    Ok(PaymentJob {
        id: row.try_get("id")?,
        job_type: row.try_get("job_type")?,
        payload: row.try_get("payload")?,
        status: parse_status(&status_raw)?,
        attempts: row.try_get("attempts")?,
        max_attempts: row.try_get("max_attempts")?,
        next_retry_at: row.try_get("next_retry_at")?,
        last_error: row.try_get("last_error")?,
    })
}

#[async_trait]
impl JobRepository for PostgresJobRepository {
    async fn enqueue(
        &self,
        pool: &Pool<Postgres>,
        job_type: &str,
        payload: Value,
        max_attempts: i32,
    ) -> Result<PaymentJob, AppError> {
        let row = sqlx::query(
            r#"
            INSERT INTO payment_jobs (id, job_type, payload, status, max_attempts)
            VALUES ($1,$2,$3,'pending',$4)
            RETURNING *
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(job_type)
        .bind(payload)
        .bind(max_attempts)
        .fetch_one(pool)
        .await?;

        parse_job(row)
    }

    async fn claim_next_job(&self, pool: &Pool<Postgres>) -> Result<Option<PaymentJob>, AppError> {
        let row = sqlx::query(
            r#"
            WITH candidate AS (
              SELECT id
              FROM payment_jobs
              WHERE status IN ('pending', 'retry')
                AND next_retry_at <= NOW()
              ORDER BY created_at ASC
              FOR UPDATE SKIP LOCKED
              LIMIT 1
            )
            UPDATE payment_jobs j
            SET status = 'processing', updated_at = NOW()
            FROM candidate
            WHERE j.id = candidate.id
            RETURNING j.*
            "#,
        )
        .fetch_optional(pool)
        .await?;

        row.map(parse_job).transpose()
    }

    async fn mark_completed(&self, pool: &Pool<Postgres>, id: Uuid) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE payment_jobs SET status = 'completed', updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .execute(pool)
        .await?;
        Ok(())
    }

    async fn schedule_retry(
        &self,
        pool: &Pool<Postgres>,
        id: Uuid,
        attempts: i32,
        next_retry_at: DateTime<Utc>,
        error_message: &str,
    ) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE payment_jobs SET status = 'retry', attempts = $2, next_retry_at = $3, last_error = $4, updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .bind(attempts)
        .bind(next_retry_at)
        .bind(error_message)
        .execute(pool)
        .await?;

        Ok(())
    }

    async fn move_to_dead_letter(
        &self,
        pool: &Pool<Postgres>,
        job: &PaymentJob,
        error_message: &str,
    ) -> Result<(), AppError> {
        let mut tx = pool.begin().await?;

        sqlx::query(
            "INSERT INTO dead_letter_jobs (id, source_job_id, job_type, payload, final_error) VALUES ($1,$2,$3,$4,$5)",
        )
        .bind(Uuid::new_v4())
        .bind(job.id)
        .bind(&job.job_type)
        .bind(&job.payload)
        .bind(error_message)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE payment_jobs SET status = 'dead_letter', attempts = $2, last_error = $3, updated_at = NOW() WHERE id = $1",
        )
        .bind(job.id)
        .bind(job.attempts + 1)
        .bind(error_message)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }
}

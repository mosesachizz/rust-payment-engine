use crate::application::dto::SettleRequest;
use crate::application::services::PaymentService;
use crate::infrastructure::repositories::jobs::{JobRepository, PaymentJob, PostgresJobRepository};
use chrono::{Duration, Utc};
use metrics::counter;
use serde::Deserialize;
use sqlx::{Pool, Postgres};
use std::sync::Arc;
use tokio::time::{sleep, Duration as TokioDuration};
use tracing::{error, info};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct SettleJobPayload {
    transaction_id: Uuid,
    idempotency_key: String,
}

#[derive(Clone)]
pub struct JobWorker {
    pool: Pool<Postgres>,
    service: Arc<PaymentService>,
    jobs: Arc<dyn JobRepository>,
}

impl JobWorker {
    pub fn new(pool: Pool<Postgres>, service: Arc<PaymentService>) -> Self {
        Self {
            pool,
            service,
            jobs: Arc::new(PostgresJobRepository),
        }
    }

    pub async fn run(self) {
        loop {
            match self.jobs.claim_next_job(&self.pool).await {
                Ok(Some(job)) => self.handle_job(job).await,
                Ok(None) => sleep(TokioDuration::from_millis(200)).await,
                Err(err) => {
                    error!(error = %err, "job poll failed");
                    sleep(TokioDuration::from_secs(1)).await;
                }
            }
        }
    }

    async fn handle_job(&self, job: PaymentJob) {
        info!(job_id = %job.id, job_type = %job.job_type, "processing job");

        let result = match job.job_type.as_str() {
            "settle_transaction" => self.handle_settlement(&job).await,
            _ => Err("unsupported job type".to_string()),
        };

        match result {
            Ok(()) => {
                counter!("jobs_processed_total", "status" => "success", "job_type" => job.job_type.clone()).increment(1);
                let _ = self.jobs.mark_completed(&self.pool, job.id).await;
            }
            Err(message) => {
                let attempts = job.attempts + 1;
                if attempts >= job.max_attempts {
                    counter!("jobs_processed_total", "status" => "dead_letter", "job_type" => job.job_type.clone()).increment(1);
                    let _ = self
                        .jobs
                        .move_to_dead_letter(&self.pool, &job, &message)
                        .await;
                    error!(job_id = %job.id, error = %message, "job moved to dead-letter queue");
                } else {
                    counter!("jobs_processed_total", "status" => "retry", "job_type" => job.job_type.clone()).increment(1);
                    let backoff_seconds = retry_backoff_seconds(attempts);
                    let next_retry = Utc::now() + Duration::seconds(backoff_seconds);
                    let _ = self
                        .jobs
                        .schedule_retry(&self.pool, job.id, attempts, next_retry, &message)
                        .await;
                }
            }
        }
    }

    async fn handle_settlement(&self, job: &PaymentJob) -> Result<(), String> {
        let payload: SettleJobPayload =
            serde_json::from_value(job.payload.clone()).map_err(|err| err.to_string())?;

        self.service
            .settle(
                &self.pool,
                payload.transaction_id,
                SettleRequest {
                    idempotency_key: payload.idempotency_key,
                },
            )
            .await
            .map_err(|err| err.to_string())?;

        Ok(())
    }
}

fn retry_backoff_seconds(attempts: i32) -> i64 {
    2_i64.pow(attempts as u32).min(300)
}

#[cfg(test)]
mod tests {
    use super::retry_backoff_seconds;

    #[test]
    fn retry_backoff_is_capped() {
        assert_eq!(retry_backoff_seconds(1), 2);
        assert_eq!(retry_backoff_seconds(2), 4);
        assert_eq!(retry_backoff_seconds(10), 300);
    }
}

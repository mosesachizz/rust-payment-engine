use crate::domain::entities::LedgerAccount;
use crate::errors::AppError;
use async_trait::async_trait;
use sqlx::{Pool, Postgres};
use uuid::Uuid;

pub struct PostgresLedgerRepository;

#[async_trait]
pub trait LedgerRepository: Send + Sync {
    async fn append_double_entry(
        &self,
        pool: &Pool<Postgres>,
        transaction_id: Uuid,
        debit_account: LedgerAccount,
        credit_account: LedgerAccount,
        amount_minor: i64,
        memo: &str,
    ) -> Result<(), AppError>;
    async fn summarize_transaction(
        &self,
        pool: &Pool<Postgres>,
        transaction_id: Uuid,
    ) -> Result<LedgerAggregate, AppError>;
}

#[derive(Debug, Clone)]
pub struct LedgerAggregate {
    pub total_debits_minor: i64,
    pub total_credits_minor: i64,
    pub capture_entries: i64,
    pub settlement_entries: i64,
}

#[async_trait]
impl LedgerRepository for PostgresLedgerRepository {
    async fn append_double_entry(
        &self,
        pool: &Pool<Postgres>,
        transaction_id: Uuid,
        debit_account: LedgerAccount,
        credit_account: LedgerAccount,
        amount_minor: i64,
        memo: &str,
    ) -> Result<(), AppError> {
        let mut tx = pool.begin().await?;

        sqlx::query(
            r#"
            INSERT INTO ledger_entries (
                id, transaction_id, account, entry_type, amount_minor, memo
            ) VALUES ($1,$2,$3,'debit',$4,$5), ($6,$2,$7,'credit',$4,$5)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(transaction_id)
        .bind(debit_account.as_str())
        .bind(amount_minor)
        .bind(memo)
        .bind(Uuid::new_v4())
        .bind(credit_account.as_str())
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    async fn summarize_transaction(
        &self,
        pool: &Pool<Postgres>,
        transaction_id: Uuid,
    ) -> Result<LedgerAggregate, AppError> {
        let total_debits_minor: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(amount_minor),0) FROM ledger_entries WHERE transaction_id = $1 AND entry_type = 'debit'",
        )
        .bind(transaction_id)
        .fetch_one(pool)
        .await?;

        let total_credits_minor: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(amount_minor),0) FROM ledger_entries WHERE transaction_id = $1 AND entry_type = 'credit'",
        )
        .bind(transaction_id)
        .fetch_one(pool)
        .await?;

        let capture_entries: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM ledger_entries WHERE transaction_id = $1 AND memo = 'capture'",
        )
        .bind(transaction_id)
        .fetch_one(pool)
        .await?;

        let settlement_entries: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM ledger_entries WHERE transaction_id = $1 AND memo = 'settlement'",
        )
        .bind(transaction_id)
        .fetch_one(pool)
        .await?;

        Ok(LedgerAggregate {
            total_debits_minor,
            total_credits_minor,
            capture_entries,
            settlement_entries,
        })
    }
}

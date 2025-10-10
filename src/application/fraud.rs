use crate::errors::AppError;
use crate::infrastructure::repositories::transactions::TransactionRepository;
use sqlx::{Pool, Postgres};
use std::collections::HashSet;
use std::sync::Arc;

#[derive(Clone)]
pub struct FraudPolicy {
    pub max_amount_minor: i64,
    pub blocked_card_fingerprints: HashSet<String>,
    pub velocity_window_minutes: i64,
    pub velocity_max_attempts: i64,
}

#[derive(Clone)]
pub struct FraudChecker {
    policy: FraudPolicy,
    tx_repo: Arc<dyn TransactionRepository>,
}

impl FraudChecker {
    pub fn new(policy: FraudPolicy, tx_repo: Arc<dyn TransactionRepository>) -> Self {
        Self { policy, tx_repo }
    }

    pub async fn evaluate_authorization(
        &self,
        pool: &Pool<Postgres>,
        amount_minor: i64,
        fingerprint: &str,
    ) -> Result<(), AppError> {
        if amount_minor > self.policy.max_amount_minor {
            return Err(AppError::Validation(
                "transaction exceeds configured risk amount limit".to_string(),
            ));
        }

        if self.policy.blocked_card_fingerprints.contains(fingerprint) {
            return Err(AppError::Conflict(
                "card blocked by fraud policy".to_string(),
            ));
        }

        let recent_attempts = self
            .tx_repo
            .count_recent_authorizations(pool, fingerprint, self.policy.velocity_window_minutes)
            .await?;

        if recent_attempts >= self.policy.velocity_max_attempts {
            return Err(AppError::Conflict(
                "authorization velocity check failed".to_string(),
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::FraudPolicy;
    use std::collections::HashSet;

    #[test]
    fn policy_defaults_are_reasonable() {
        let policy = FraudPolicy {
            max_amount_minor: 500_000,
            blocked_card_fingerprints: HashSet::new(),
            velocity_window_minutes: 15,
            velocity_max_attempts: 5,
        };

        assert!(policy.max_amount_minor > 0);
        assert!(policy.velocity_max_attempts > 0);
    }
}

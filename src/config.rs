use crate::application::fraud::FraudPolicy;
use std::collections::HashSet;
use std::env;

pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    pub fraud_policy: FraudPolicy,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let database_url = env::var("DATABASE_URL")?;
        let bind_addr = env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string());

        let max_amount_minor = env::var("FRAUD_MAX_AMOUNT_MINOR")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(500_000);

        let velocity_window_minutes = env::var("FRAUD_VELOCITY_WINDOW_MINUTES")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(15);

        let velocity_max_attempts = env::var("FRAUD_VELOCITY_MAX_ATTEMPTS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(5);

        let blocked_card_fingerprints = env::var("FRAUD_BLOCKED_CARD_FINGERPRINTS")
            .unwrap_or_default()
            .split(',')
            .filter(|entry| !entry.trim().is_empty())
            .map(|entry| entry.trim().to_string())
            .collect::<HashSet<_>>();

        Ok(Self {
            database_url,
            bind_addr,
            fraud_policy: FraudPolicy {
                max_amount_minor,
                blocked_card_fingerprints,
                velocity_window_minutes,
                velocity_max_attempts,
            },
        })
    }
}

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransactionStatus {
    Authorized,
    Captured,
    Settled,
    Voided,
}

impl TryFrom<&str> for TransactionStatus {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "authorized" => Ok(Self::Authorized),
            "captured" => Ok(Self::Captured),
            "settled" => Ok(Self::Settled),
            "voided" => Ok(Self::Voided),
            _ => Err(format!("unknown status: {value}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: Uuid,
    pub merchant_id: String,
    pub amount_minor: i64,
    pub captured_minor: i64,
    pub currency: String,
    pub status: TransactionStatus,
    pub card_last4: String,
    pub card_fingerprint: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub enum LedgerAccount {
    CustomerLiability,
    MerchantPayable,
    ProcessorCash,
}

impl LedgerAccount {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CustomerLiability => "customer_liability",
            Self::MerchantPayable => "merchant_payable",
            Self::ProcessorCash => "processor_cash",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TransactionStatus;

    #[test]
    fn parses_transaction_status() {
        let parsed = TransactionStatus::try_from("captured").expect("status should parse");
        assert_eq!(parsed, TransactionStatus::Captured);
    }
}

use crate::domain::entities::TransactionStatus;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct LedgerSummary {
    pub total_debits_minor: i64,
    pub total_credits_minor: i64,
    pub capture_entries: i64,
    pub settlement_entries: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiAuditReport {
    pub verdict: String,
    pub confidence: f32,
    pub findings: Vec<String>,
    pub suggested_action: String,
}

#[derive(Default, Clone)]
pub struct AiCorrectnessEvaluator;

impl AiCorrectnessEvaluator {
    pub fn evaluate(
        &self,
        status: TransactionStatus,
        amount_minor: i64,
        captured_minor: i64,
        ledger: &LedgerSummary,
    ) -> AiAuditReport {
        let mut findings = Vec::new();
        let mut penalties = 0.0_f32;

        if ledger.total_debits_minor != ledger.total_credits_minor {
            findings.push("double-entry mismatch: debits != credits".to_string());
            penalties += 0.45;
        }

        if captured_minor > amount_minor {
            findings.push("captured amount exceeds authorized amount".to_string());
            penalties += 0.30;
        }

        match status {
            TransactionStatus::Authorized => {
                if ledger.capture_entries > 0 || ledger.settlement_entries > 0 {
                    findings.push(
                        "authorized transaction should not have capture/settlement ledger entries"
                            .to_string(),
                    );
                    penalties += 0.20;
                }
            }
            TransactionStatus::Captured => {
                if ledger.capture_entries == 0 {
                    findings
                        .push("captured transaction missing capture ledger entries".to_string());
                    penalties += 0.25;
                }
            }
            TransactionStatus::Settled => {
                if ledger.capture_entries == 0 {
                    findings.push("settled transaction missing prior capture entries".to_string());
                    penalties += 0.20;
                }
                if ledger.settlement_entries == 0 {
                    findings.push("settled transaction missing settlement entries".to_string());
                    penalties += 0.25;
                }
            }
            TransactionStatus::Voided => {}
        }

        let confidence = (1.0 - penalties).clamp(0.05, 0.99);
        let verdict = if findings.is_empty() {
            "pass".to_string()
        } else if confidence >= 0.55 {
            "warning".to_string()
        } else {
            "fail".to_string()
        };

        let suggested_action = match verdict.as_str() {
            "pass" => "no action required".to_string(),
            "warning" => "manual review recommended".to_string(),
            _ => "hold settlement and investigate".to_string(),
        };

        AiAuditReport {
            verdict,
            confidence,
            findings,
            suggested_action,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AiCorrectnessEvaluator, LedgerSummary};
    use crate::domain::entities::TransactionStatus;

    #[test]
    fn evaluator_flags_imbalanced_entries() {
        let evaluator = AiCorrectnessEvaluator;
        let report = evaluator.evaluate(
            TransactionStatus::Captured,
            1000,
            1000,
            &LedgerSummary {
                total_debits_minor: 1000,
                total_credits_minor: 900,
                capture_entries: 2,
                settlement_entries: 0,
            },
        );

        assert_eq!(report.verdict, "warning");
        assert!(!report.findings.is_empty());
    }
}

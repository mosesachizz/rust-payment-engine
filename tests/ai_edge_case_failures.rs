use rust_payment_engine::application::ai::{AiCorrectnessEvaluator, LedgerSummary};
use rust_payment_engine::domain::entities::TransactionStatus;

#[test]
fn simulated_edge_case_detects_capture_without_ledger_entries() {
    let evaluator = AiCorrectnessEvaluator;
    let report = evaluator.evaluate(
        TransactionStatus::Captured,
        1_000,
        1_000,
        &LedgerSummary {
            total_debits_minor: 0,
            total_credits_minor: 0,
            capture_entries: 0,
            settlement_entries: 0,
        },
    );

    assert!(report
        .findings
        .iter()
        .any(|f| f.contains("missing capture")));
    assert!(report.confidence < 0.8);
}

#[test]
fn simulated_edge_case_detects_settled_without_settlement_entries() {
    let evaluator = AiCorrectnessEvaluator;
    let report = evaluator.evaluate(
        TransactionStatus::Settled,
        2_000,
        2_000,
        &LedgerSummary {
            total_debits_minor: 2_000,
            total_credits_minor: 2_000,
            capture_entries: 2,
            settlement_entries: 0,
        },
    );

    assert!(report
        .findings
        .iter()
        .any(|f| f.contains("missing settlement")));
    assert_eq!(report.suggested_action, "manual review recommended");
}

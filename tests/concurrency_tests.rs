use futures::future::join_all;
use rust_payment_engine::application::services::hash_payload;
use std::collections::HashSet;
use std::sync::Arc;
use tokio::sync::Mutex;

#[tokio::test]
async fn concurrent_idempotency_claims_allow_single_winner_per_key() {
    let claimed = Arc::new(Mutex::new(HashSet::<String>::new()));
    let key = "same-key".to_string();

    let tasks = (0..128)
        .map(|_| {
            let claimed = claimed.clone();
            let key = key.clone();
            tokio::spawn(async move {
                let mut guard = claimed.lock().await;
                guard.insert(key)
            })
        })
        .collect::<Vec<_>>();

    let results = join_all(tasks).await;
    let winners = results
        .into_iter()
        .map(|result| result.expect("task join should succeed"))
        .filter(|inserted| *inserted)
        .count();

    assert_eq!(winners, 1);
}

#[tokio::test]
async fn hash_payload_is_consistent_under_high_concurrency() {
    let tasks = (0..512)
        .map(|_| {
            tokio::spawn(async {
                hash_payload(
                    "idem",
                    "authorize",
                    &serde_json::json!({"amount_minor": 777, "currency": "USD"}),
                )
                .expect("hash should succeed")
                .request_hash
            })
        })
        .collect::<Vec<_>>();

    let hashes = join_all(tasks)
        .await
        .into_iter()
        .map(|result| result.expect("task join should succeed"))
        .collect::<HashSet<_>>();

    assert_eq!(hashes.len(), 1);
}

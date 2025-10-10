use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use rand::{distr::Alphanumeric, Rng};
use rust_payment_engine::application::services::hash_payload;
use rust_payment_engine::domain::value_objects::CardData;
use serde_json::json;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::runtime::Runtime;
use tokio::sync::RwLock;

#[derive(Clone)]
struct SimEngine {
    idempotency: Arc<RwLock<HashSet<String>>>,
    authorized: Arc<AtomicU64>,
    captured: Arc<AtomicU64>,
    settled: Arc<AtomicU64>,
}

impl SimEngine {
    fn new() -> Self {
        Self {
            idempotency: Arc::new(RwLock::new(HashSet::new())),
            authorized: Arc::new(AtomicU64::new(0)),
            captured: Arc::new(AtomicU64::new(0)),
            settled: Arc::new(AtomicU64::new(0)),
        }
    }

    async fn process_transaction(&self, i: usize) {
        let card = CardData {
            card_number: "4242424242424242".to_string(),
            exp_month: 12,
            exp_year: 2032,
            cvv: "123".to_string(),
        };

        let key: String = rand::rng()
            .sample_iter(Alphanumeric)
            .take(16)
            .map(char::from)
            .collect();

        let payload = json!({
            "id": i,
            "amount_minor": 100,
            "merchant_id": "m1",
            "card_fingerprint": card.fingerprint()
        });

        let idem = hash_payload(&key, "bench_authorize", &payload).expect("hash should work");

        {
            let mut guard = self.idempotency.write().await;
            if !guard.insert(idem.key) {
                return;
            }
        }

        self.authorized.fetch_add(1, Ordering::Relaxed);
        self.captured.fetch_add(1, Ordering::Relaxed);
        self.settled.fetch_add(1, Ordering::Relaxed);
    }
}

fn benchmark_throughput(c: &mut Criterion) {
    let rt = Runtime::new().expect("tokio runtime");
    let mut group = c.benchmark_group("payment_pipeline_throughput");

    for tx_count in [5_000usize, 10_000usize] {
        group.throughput(Throughput::Elements(tx_count as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(tx_count),
            &tx_count,
            |b, &count| {
                b.to_async(&rt).iter(|| async move {
                    let engine = SimEngine::new();
                    let mut tasks = Vec::with_capacity(count);
                    for i in 0..count {
                        let e = engine.clone();
                        tasks.push(tokio::spawn(async move {
                            e.process_transaction(i).await;
                        }));
                    }
                    for task in tasks {
                        task.await.expect("task should finish");
                    }

                    let settled = engine.settled.load(Ordering::Relaxed);
                    assert_eq!(settled as usize, count);
                });
            },
        );
    }

    group.finish();
}

criterion_group!(benches, benchmark_throughput);
criterion_main!(benches);

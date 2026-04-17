# Rust Payment Engine

Production-grade credit card transaction processing system in Rust with strong consistency controls, idempotency, double-entry accounting, fraud checks, async retries, dead-letter handling, and observability.

## Features

- Transaction lifecycle:
  - Authorization
  - Capture
  - Settlement (sync + async queue-based)
- ACID-like guarantees via PostgreSQL constraints + transactional updates
- Idempotency for write APIs (payload hashing + persisted key records)
- Double-entry ledger writes for monetary movements
- Basic fraud screening:
  - amount threshold rule
  - blocked card fingerprint rule
  - velocity rule by fingerprint/time window
- Retry + dead-letter queue for async settlement jobs
- Logging with `tracing`
- Metrics via Prometheus endpoint (`/metrics`)
- AI-style transaction correctness audit module (`/v1/transactions/{id}/audit`)

## Tech Stack

- Rust 2021
- Tokio
- Axum
- PostgreSQL
- SQLx
- Clean architecture (domain, application, infrastructure, api)

## APIs

- `POST /v1/transactions/authorize`
- `POST /v1/transactions/{id}/capture`
- `POST /v1/transactions/{id}/settle`
- `POST /v1/transactions/{id}/settle-async`
- `GET /v1/transactions/{id}`
- `GET /v1/transactions/{id}/audit`
- `GET /metrics`

## Fraud Checks

Authorization requests are rejected when any rule fails:

- `amount_minor > FRAUD_MAX_AMOUNT_MINOR`
- `card_fingerprint` is in `FRAUD_BLOCKED_CARD_FINGERPRINTS`
- too many recent auth attempts for same fingerprint within `FRAUD_VELOCITY_WINDOW_MINUTES`

## Retry + Dead-Letter Queue

`settle-async` writes a job to `payment_jobs`.

Worker behavior:

- claims due jobs using `FOR UPDATE SKIP LOCKED`
- executes settlement
- on failure, retries with exponential backoff
- if attempts reach max, moves job to `dead_letter_jobs`

## Logging + Metrics

- Request and background-worker events are logged with `tracing`
- Prometheus metrics available at `/metrics`
- Counters include:
  - `payments_authorize_total`
  - `payments_capture_total`
  - `payments_settle_total`
  - `jobs_enqueued_total`
  - `jobs_processed_total`

## Setup

1. Copy env file:
   ```bash
   cp .env.example .env
   ```
2. Start PostgreSQL.
3. Run:
   ```bash
   cargo run
   ```

Migrations run automatically on startup.

## Testing

```bash
cargo test
```

## Performance & Throughput

Run the synthetic throughput benchmark:

```bash
cargo bench --bench throughput_bench
```

The benchmark is configured with 5,000 and 10,000 transaction runs and reports throughput in tx/sec. Use this as a baseline target for reaching and exceeding **~5k tx/sec** in optimized environments.

## AI Correctness Evaluation + Edge-case Simulation

- `AiCorrectnessEvaluator` performs rule-based AI-style checks on transaction state + ledger consistency and emits:
  - verdict (`pass` / `warning` / `fail`)
  - confidence score
  - findings list
  - suggested action
- API endpoint: `GET /v1/transactions/{id}/audit`
- Edge-case failure simulations are included in `tests/ai_edge_case_failures.rs`.

## Repository Structure

```text
rust-payment-engine
├── benches/
│   └── throughput_bench.rs
├── migrations/
│   ├── 0001_init.sql
│   └── 0002_jobs.sql
├── src/
│   ├── api/
│   │   ├── handlers.rs
│   │   ├── metrics.rs
│   │   ├── mod.rs
│   │   ├── routes.rs
│   │   └── state.rs
│   ├── application/
│   │   ├── ai.rs
│   │   ├── dto.rs
│   │   ├── fraud.rs
│   │   ├── mod.rs
│   │   └── services.rs
│   ├── domain/
│   │   ├── entities.rs
│   │   ├── mod.rs
│   │   └── value_objects.rs
│   ├── infrastructure/
│   │   ├── repositories/
│   │   │   ├── idempotency.rs
│   │   │   ├── jobs.rs
│   │   │   ├── ledger.rs
│   │   │   ├── mod.rs
│   │   │   └── transactions.rs
│   │   ├── db.rs
│   │   ├── mod.rs
│   │   └── worker.rs
│   ├── config.rs
│   ├── errors.rs
│   ├── lib.rs
│   └── main.rs
├── tests/
│   ├── ai_edge_case_failures.rs
│   ├── concurrency_tests.rs
│   └── integration_flow.rs
├── .env.example
├── .gitignore
├── .gitkeep
├── Cargo.lock
├── Cargo.toml
├── LICENSE
└── README.md
```
## License
This project is licensed under the **MIT License** - see the [LICENSE](LICENSE) file for details.

use metrics_exporter_prometheus::PrometheusBuilder;
use rust_payment_engine::api::routes::build_router;
use rust_payment_engine::application::fraud::FraudChecker;
use rust_payment_engine::application::services::PaymentService;
use rust_payment_engine::config::Config;
use rust_payment_engine::infrastructure::db::new_pool;
use rust_payment_engine::infrastructure::repositories::idempotency::PostgresIdempotencyRepository;
use rust_payment_engine::infrastructure::repositories::jobs::PostgresJobRepository;
use rust_payment_engine::infrastructure::repositories::ledger::PostgresLedgerRepository;
use rust_payment_engine::infrastructure::repositories::transactions::PostgresTransactionRepository;
use rust_payment_engine::infrastructure::worker::JobWorker;
use sqlx::migrate::Migrator;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::info;

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let config = Config::from_env()?;
    let pool = new_pool(&config.database_url).await?;
    MIGRATOR.run(&pool).await?;

    let transaction_repo = Arc::new(PostgresTransactionRepository);
    let fraud_checker = FraudChecker::new(config.fraud_policy.clone(), transaction_repo.clone());

    let service = Arc::new(PaymentService::new(
        transaction_repo,
        Arc::new(PostgresLedgerRepository),
        Arc::new(PostgresIdempotencyRepository),
        Arc::new(PostgresJobRepository),
        fraud_checker,
    ));

    let metrics_handle = PrometheusBuilder::new().install_recorder()?;

    let worker = JobWorker::new(pool.clone(), service.clone());
    tokio::spawn(async move {
        worker.run().await;
    });

    let app = build_router(pool, service, metrics_handle);
    let addr: SocketAddr = config.bind_addr.parse()?;
    let listener = TcpListener::bind(addr).await?;

    info!("server listening on {}", addr);
    axum::serve(listener, app).await?;
    Ok(())
}

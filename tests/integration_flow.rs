use sqlx::postgres::PgPoolOptions;

#[tokio::test]
async fn database_connection_smoke_test() {
    let Some(url) = std::env::var("DATABASE_URL").ok() else {
        return;
    };

    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .expect("should connect to postgres");

    let row: (i64,) = sqlx::query_as("SELECT 1")
        .fetch_one(&pool)
        .await
        .expect("query should run");

    assert_eq!(row.0, 1);
}

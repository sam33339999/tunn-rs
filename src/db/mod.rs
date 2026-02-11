pub mod models;
pub mod queries;

use sqlx::{PgPool, postgres::PgPoolOptions};

use crate::AppResult;

pub async fn create_pool(database_url: &str) -> AppResult<PgPool> {
    let pool = PgPoolOptions::new()
        .max_connections(20)
        .connect(database_url)
        .await?;

    Ok(pool)
}

pub async fn run_migrations(pool: &PgPool) -> AppResult<()> {
    sqlx::migrate!("./migrations")
        .run(pool)
        .await
        .map_err(|err| crate::AppError::Internal(anyhow::Error::new(err)))?;
    Ok(())
}

pub mod models;
pub mod queries;

use std::time::Duration;

use sqlx::{PgPool, postgres::PgPoolOptions};

use crate::{AppResult, config::AppConfig};

pub async fn create_pool(config: &AppConfig) -> AppResult<PgPool> {
    let pool = PgPoolOptions::new()
        .max_connections(config.db_pool_max_connections)
        .min_connections(config.db_pool_min_connections)
        .acquire_timeout(Duration::from_secs(config.db_pool_acquire_timeout_secs))
        .idle_timeout(Duration::from_secs(config.db_pool_idle_timeout_secs))
        .max_lifetime(Duration::from_secs(config.db_pool_max_lifetime_secs))
        .connect(&config.database_url)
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

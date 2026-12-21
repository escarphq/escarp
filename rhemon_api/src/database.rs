// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{
    PgPool,
    migrate::{MigrateError, Migration, Migrator},
    postgres::PgPoolOptions,
};

use crate::config::DatabaseConfig;

mod migration_state;
mod roles;

pub use migration_state::{
    AppliedMigration, MigrationStateError, check_migrations_applied, load_applied_migrations,
    verify_migrations_applied,
};
pub use roles::{
    RoleAssessment, RoleConcern, RuntimeRoleError, assess_current_role, assess_role,
    grant_runtime_privileges,
};

static MIGRATOR: Migrator = sqlx::migrate!("../migrations");

pub fn embedded_migrations() -> &'static [Migration] {
    &MIGRATOR.migrations
}

pub async fn connect_database(config: &DatabaseConfig) -> Result<PgPool, sqlx::Error> {
    connect_url(config, &config.url).await
}

pub async fn connect_url(config: &DatabaseConfig, url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(config.max_connections)
        .acquire_timeout(config.acquire_timeout)
        .connect(url)
        .await
}

pub async fn run_migrations(pool: &PgPool) -> Result<(), MigrateError> {
    MIGRATOR.run(pool).await
}

pub async fn verify_database_connection(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1").execute(pool).await?;
    Ok(())
}

pub(crate) fn violated_unique_constraint(error: &sqlx::Error) -> Option<&str> {
    match error {
        sqlx::Error::Database(database_error) if database_error.is_unique_violation() => {
            database_error.constraint()
        }
        _ => None,
    }
}

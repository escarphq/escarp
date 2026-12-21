// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgPool, migrate::Migration};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedMigration {
    pub version: i64,
    pub success: bool,
    pub checksum: Vec<u8>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MigrationStateError {
    #[error(
        "database migrations are not applied: missing versions {missing:?}, unfinished versions {unfinished:?}, checksum mismatches {mismatched:?}"
    )]
    NotApplied {
        missing: Vec<i64>,
        unfinished: Vec<i64>,
        mismatched: Vec<i64>,
    },
    #[error("failed to read applied migrations: {0}")]
    Query(String),
}

pub fn check_migrations_applied(
    expected: &[Migration],
    applied: &[AppliedMigration],
) -> Result<(), MigrationStateError> {
    let mut missing = Vec::new();
    let mut unfinished = Vec::new();
    let mut mismatched = Vec::new();
    for migration in expected
        .iter()
        .filter(|migration| migration.migration_type.is_up_migration())
    {
        match applied.iter().find(|row| row.version == migration.version) {
            None => missing.push(migration.version),
            Some(row) if !row.success => unfinished.push(migration.version),
            Some(row) if row.checksum != migration.checksum.as_ref() => {
                mismatched.push(migration.version);
            }
            Some(_) => {}
        }
    }
    if missing.is_empty() && unfinished.is_empty() && mismatched.is_empty() {
        return Ok(());
    }
    Err(MigrationStateError::NotApplied {
        missing,
        unfinished,
        mismatched,
    })
}

pub async fn load_applied_migrations(pool: &PgPool) -> Result<Vec<AppliedMigration>, sqlx::Error> {
    let rows: Vec<(i64, bool, Vec<u8>)> =
        sqlx::query_as("SELECT version, success, checksum FROM _sqlx_migrations")
            .fetch_all(pool)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(version, success, checksum)| AppliedMigration {
            version,
            success,
            checksum,
        })
        .collect())
}

pub async fn verify_migrations_applied(pool: &PgPool) -> Result<(), MigrationStateError> {
    let applied = load_applied_migrations(pool)
        .await
        .map_err(|error| MigrationStateError::Query(error.to_string()))?;
    check_migrations_applied(super::embedded_migrations(), &applied)
}

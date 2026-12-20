// SPDX-License-Identifier: AGPL-3.0-only

use std::{path::Path, pin::Pin};

use sqlx::{
    PgPool,
    error::BoxDynError,
    migrate::{Migration, MigrationSource, Migrator},
};

const MIGRATIONS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../migrations");

#[derive(Debug)]
struct MigrationsBefore(i64);

impl MigrationSource<'static> for MigrationsBefore {
    fn resolve(
        self,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<Migration>, BoxDynError>> + Send + 'static>> {
        Box::pin(async move {
            let migrator = Migrator::new(Path::new(MIGRATIONS)).await?;
            Ok(migrator
                .iter()
                .filter(|migration| migration.version < self.0)
                .cloned()
                .collect())
        })
    }
}

pub async fn apply_migrations_before(pool: &PgPool, version: i64) {
    Migrator::new(MigrationsBefore(version))
        .await
        .unwrap()
        .run(pool)
        .await
        .unwrap();
}

pub async fn apply_all_migrations(pool: &PgPool) {
    Migrator::new(Path::new(MIGRATIONS))
        .await
        .unwrap()
        .run(pool)
        .await
        .unwrap();
}

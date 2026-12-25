// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::future::Future;

use rhemon_api::database::{
    AppliedMigration, MigrationStateError, RoleConcern, RuntimeRoleError, assess_current_role,
    assess_role, check_migrations_applied, embedded_migrations, grant_runtime_privileges,
    verify_migrations_applied,
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

const INSUFFICIENT_PRIVILEGE: &str = "42501";
const RUNTIME_PASSWORD: &str = "runtime-role-test-password";

fn is_privilege_error<T: std::fmt::Debug>(result: Result<T, sqlx::Error>) -> bool {
    match result {
        Err(sqlx::Error::Database(error)) => {
            error.code().as_deref() == Some(INSUFFICIENT_PRIVILEGE)
        }
        _ => false,
    }
}

async fn create_runtime_role(owner: &PgPool, role: &str) {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE ROLE \"{role}\" LOGIN PASSWORD '{RUNTIME_PASSWORD}' NOSUPERUSER NOCREATEDB \
         NOCREATEROLE NOINHERIT NOBYPASSRLS"
    )))
    .execute(owner)
    .await
    .unwrap();
}

async fn drop_runtime_role(owner: &PgPool, role: &str) {
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP OWNED BY \"{role}\"")))
        .execute(owner)
        .await
        .unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP ROLE \"{role}\"")))
        .execute(owner)
        .await
        .unwrap();
}

async fn connect_as(owner: &PgPool, role: &str) -> PgPool {
    let options = owner
        .connect_options()
        .as_ref()
        .clone()
        .username(role)
        .password(RUNTIME_PASSWORD);
    PgPoolOptions::new()
        .max_connections(2)
        .connect_with(options)
        .await
        .unwrap()
}

async fn with_runtime_role<F, Fut>(owner: PgPool, body: F)
where
    F: FnOnce(PgPool, PgPool, String) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let role = format!("rhemon_rt_{}", Uuid::now_v7().simple());
    create_runtime_role(&owner, &role).await;
    sqlx::query("CREATE TABLE role_probe (id integer PRIMARY KEY, label text NOT NULL)")
        .execute(&owner)
        .await
        .unwrap();
    grant_runtime_privileges(&owner, &role).await.unwrap();
    let runtime = connect_as(&owner, &role).await;

    let outcome = tokio::spawn(body(owner.clone(), runtime.clone(), role.clone())).await;
    runtime.close().await;
    drop_runtime_role(&owner, &role).await;
    outcome.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn runtime_role_can_use_data_but_not_change_the_schema(owner: PgPool) {
    with_runtime_role(owner, |owner, runtime, _| async move {
        sqlx::query("INSERT INTO role_probe (id, label) VALUES (1, 'a')")
            .execute(&runtime)
            .await
            .unwrap();
        sqlx::query("UPDATE role_probe SET label = 'b' WHERE id = 1")
            .execute(&runtime)
            .await
            .unwrap();
        let label: String = sqlx::query_scalar("SELECT label FROM role_probe WHERE id = 1")
            .fetch_one(&runtime)
            .await
            .unwrap();
        assert_eq!(label, "b");
        sqlx::query("DELETE FROM role_probe WHERE id = 1")
            .execute(&runtime)
            .await
            .unwrap();

        let trigger: String = sqlx::query_scalar(
            "SELECT tgname::text FROM pg_trigger
              WHERE tgrelid = 'audit_log_entries'::regclass AND NOT tgisinternal LIMIT 1",
        )
        .fetch_one(&owner)
        .await
        .unwrap();

        assert!(is_privilege_error(
            sqlx::query("ALTER TABLE role_probe ADD COLUMN extra integer")
                .execute(&runtime)
                .await
        ));
        assert!(is_privilege_error(
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "DROP TRIGGER \"{trigger}\" ON audit_log_entries"
            )))
            .execute(&runtime)
            .await
        ));
        assert!(is_privilege_error(
            sqlx::query("CREATE TABLE role_forbidden (id integer)")
                .execute(&runtime)
                .await
        ));
        assert!(is_privilege_error(
            sqlx::query("TRUNCATE role_probe").execute(&runtime).await
        ));
        assert!(is_privilege_error(
            sqlx::query("DROP TABLE role_probe").execute(&runtime).await
        ));
    })
    .await;
}

#[sqlx::test(migrations = "../migrations")]
async fn runtime_role_cannot_rewrite_audit_log_or_migration_history(owner: PgPool) {
    with_runtime_role(owner, |_, runtime, role| async move {
        assert!(is_privilege_error(
            sqlx::query("UPDATE audit_log_entries SET action = action")
                .execute(&runtime)
                .await
        ));
        assert!(is_privilege_error(
            sqlx::query("DELETE FROM audit_log_entries")
                .execute(&runtime)
                .await
        ));
        assert!(is_privilege_error(
            sqlx::query("INSERT INTO _sqlx_migrations SELECT * FROM _sqlx_migrations LIMIT 1")
                .execute(&runtime)
                .await
        ));
        assert!(is_privilege_error(
            sqlx::query("DELETE FROM _sqlx_migrations")
                .execute(&runtime)
                .await
        ));
        sqlx::query("SELECT version FROM _sqlx_migrations")
            .fetch_all(&runtime)
            .await
            .unwrap();

        let privileges: (bool, bool, bool, bool) = sqlx::query_as(
            "SELECT has_table_privilege($1, 'audit_log_entries', 'SELECT'),
                    has_table_privilege($1, 'audit_log_entries', 'INSERT'),
                    has_table_privilege($1, 'audit_log_entries', 'TRUNCATE'),
                    has_schema_privilege($1, 'public', 'CREATE')",
        )
        .bind(&role)
        .fetch_one(&runtime)
        .await
        .unwrap();
        assert_eq!(privileges, (true, true, false, false));
    })
    .await;
}

#[sqlx::test(migrations = "../migrations")]
async fn runtime_role_cannot_rewrite_redaction_records(owner: PgPool) {
    with_runtime_role(owner, |_, runtime, role| async move {
        let immutable = [
            "redactions",
            "redaction_revisions",
            "redacted_elements",
            "redaction_markers",
            "redaction_cleared_fields",
            "redaction_register_identity",
            "comment_removal_events",
        ];
        for table in immutable {
            let privileges: (bool, bool, bool, bool) = sqlx::query_as(
                "SELECT has_table_privilege($1, $2, 'SELECT'),
                        has_table_privilege($1, $2, 'INSERT'),
                        has_table_privilege($1, $2, 'UPDATE'),
                        has_table_privilege($1, $2, 'DELETE')",
            )
            .bind(&role)
            .bind(table)
            .fetch_one(&runtime)
            .await
            .unwrap();
            assert_eq!(privileges, (true, true, false, false), "{table}");
        }
        let outbox: (bool, bool, bool, bool) = sqlx::query_as(
            "SELECT has_table_privilege($1, 'redaction_register_outbox', 'SELECT'),
                    has_table_privilege($1, 'redaction_register_outbox', 'INSERT'),
                    has_table_privilege($1, 'redaction_register_outbox', 'UPDATE'),
                    has_table_privilege($1, 'redaction_register_outbox', 'DELETE')",
        )
        .bind(&role)
        .fetch_one(&runtime)
        .await
        .unwrap();
        assert_eq!(outbox, (true, true, true, false));
        assert!(is_privilege_error(
            sqlx::query("DELETE FROM redaction_register_outbox")
                .execute(&runtime)
                .await
        ));
    })
    .await;
}

#[sqlx::test(migrations = "../migrations")]
async fn runtime_role_cannot_delete_moderation_history(owner: PgPool) {
    with_runtime_role(owner, |_, runtime, role| async move {
        for table in [
            "account_restrictions",
            "article_protections",
            "article_comments",
        ] {
            let privileges: (bool, bool, bool, bool, bool) = sqlx::query_as(
                "SELECT has_table_privilege($1, $2, 'SELECT'),
                        has_table_privilege($1, $2, 'INSERT'),
                        has_table_privilege($1, $2, 'UPDATE'),
                        has_table_privilege($1, $2, 'DELETE'),
                        has_table_privilege($1, $2, 'TRUNCATE')",
            )
            .bind(&role)
            .bind(table)
            .fetch_one(&runtime)
            .await
            .unwrap();
            assert_eq!(privileges, (true, true, true, false, false), "{table}");
        }
    })
    .await;
}

#[sqlx::test(migrations = "../migrations")]
async fn runtime_role_keeps_invitations_and_the_settings_row(owner: PgPool) {
    with_runtime_role(owner, |_, runtime, role| async move {
        for (table, expected) in [
            ("instance_invitations", (true, true, true, false, false)),
            ("instance_settings", (true, false, true, false, false)),
            ("instance_admissions", (true, true, true, true, false)),
        ] {
            let privileges: (bool, bool, bool, bool, bool) = sqlx::query_as(
                "SELECT has_table_privilege($1, $2, 'SELECT'),
                        has_table_privilege($1, $2, 'INSERT'),
                        has_table_privilege($1, $2, 'UPDATE'),
                        has_table_privilege($1, $2, 'DELETE'),
                        has_table_privilege($1, $2, 'TRUNCATE')",
            )
            .bind(&role)
            .bind(table)
            .fetch_one(&runtime)
            .await
            .unwrap();
            assert_eq!(privileges, expected, "{table}");
        }
        for statement in [
            "DELETE FROM instance_invitations",
            "DELETE FROM instance_settings",
            "INSERT INTO instance_settings (singleton, access, registration)
             VALUES (true, 'public', 'open')",
        ] {
            assert!(
                is_privilege_error(sqlx::query(statement).execute(&runtime).await),
                "{statement}"
            );
        }
        sqlx::query("UPDATE instance_settings SET access = 'private'")
            .execute(&runtime)
            .await
            .unwrap();
    })
    .await;
}

#[sqlx::test(migrations = "../migrations")]
async fn granting_is_repeatable_and_covers_tables_of_later_migrations(owner: PgPool) {
    with_runtime_role(owner, |owner, runtime, role| async move {
        sqlx::query("CREATE TABLE role_later (id integer PRIMARY KEY)")
            .execute(&owner)
            .await
            .unwrap();
        assert!(is_privilege_error(
            sqlx::query("INSERT INTO role_later (id) VALUES (1)")
                .execute(&runtime)
                .await
        ));

        grant_runtime_privileges(&owner, &role).await.unwrap();
        grant_runtime_privileges(&owner, &role).await.unwrap();

        sqlx::query("INSERT INTO role_later (id) VALUES (1)")
            .execute(&runtime)
            .await
            .unwrap();
    })
    .await;
}

#[sqlx::test(migrations = "../migrations")]
async fn start_check_accepts_the_runtime_role_and_rejects_the_owner(owner: PgPool) {
    with_runtime_role(owner, |owner, runtime, _| async move {
        assert!(assess_current_role(&runtime).await.unwrap().is_restricted());

        let owner_assessment = assess_current_role(&owner).await.unwrap();
        assert!(!owner_assessment.is_restricted());
        assert!(owner_assessment.concerns.contains(&RoleConcern::Superuser));
        assert!(
            owner_assessment
                .concerns
                .contains(&RoleConcern::OwnsPublicRelations)
        );
    })
    .await;
}

#[sqlx::test(migrations = "../migrations")]
async fn start_check_rejects_a_member_of_an_owning_role(owner: PgPool) {
    let role = format!("rhemon_rt_{}", Uuid::now_v7().simple());
    let table_owner = format!("rhemon_to_{}", Uuid::now_v7().simple());
    create_runtime_role(&owner, &role).await;
    create_runtime_role(&owner, &table_owner).await;
    sqlx::query("CREATE TABLE role_owned (id integer)")
        .execute(&owner)
        .await
        .unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "ALTER TABLE role_owned OWNER TO \"{table_owner}\""
    )))
    .execute(&owner)
    .await
    .unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "GRANT \"{table_owner}\" TO \"{role}\""
    )))
    .execute(&owner)
    .await
    .unwrap();

    let assessment = assess_role(&owner, &role).await.unwrap().unwrap();
    let refusal = grant_runtime_privileges(&owner, &role).await;

    drop_runtime_role(&owner, &role).await;
    drop_runtime_role(&owner, &table_owner).await;
    assert!(
        assessment
            .concerns
            .contains(&RoleConcern::OwnsPublicRelations)
    );
    assert!(matches!(refusal, Err(RuntimeRoleError::NotRestricted(_))));
}

#[sqlx::test(migrations = "../migrations")]
async fn granting_refuses_unsafe_or_missing_roles(owner: PgPool) {
    let current: String = sqlx::query_scalar("SELECT current_user::text")
        .fetch_one(&owner)
        .await
        .unwrap();
    assert!(matches!(
        grant_runtime_privileges(&owner, &current).await,
        Err(RuntimeRoleError::SameAsMigrationRole)
    ));
    assert!(matches!(
        grant_runtime_privileges(&owner, "rhemon_role_that_does_not_exist").await,
        Err(RuntimeRoleError::NotFound)
    ));

    let superuser = format!("rhemon_su_{}", Uuid::now_v7().simple());
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE ROLE \"{superuser}\" LOGIN SUPERUSER"
    )))
    .execute(&owner)
    .await
    .unwrap();
    let refusal = grant_runtime_privileges(&owner, &superuser).await;
    drop_runtime_role(&owner, &superuser).await;
    assert!(matches!(refusal, Err(RuntimeRoleError::NotRestricted(_))));
}

#[sqlx::test(migrations = "../migrations")]
async fn migration_verification_detects_missing_unfinished_and_changed_migrations(owner: PgPool) {
    verify_migrations_applied(&owner).await.unwrap();

    let applied: Vec<AppliedMigration> = rhemon_api::database::load_applied_migrations(&owner)
        .await
        .unwrap();
    let expected = embedded_migrations();
    check_migrations_applied(expected, &applied).unwrap();

    let newest = expected.last().unwrap().version;
    let without_newest: Vec<AppliedMigration> = applied
        .iter()
        .filter(|row| row.version != newest)
        .cloned()
        .collect();
    assert_eq!(
        check_migrations_applied(expected, &without_newest),
        Err(MigrationStateError::NotApplied {
            missing: vec![newest],
            unfinished: Vec::new(),
            mismatched: Vec::new(),
        })
    );

    let mut unfinished = applied.clone();
    unfinished[0].success = false;
    let first = unfinished[0].version;
    assert_eq!(
        check_migrations_applied(expected, &unfinished),
        Err(MigrationStateError::NotApplied {
            missing: Vec::new(),
            unfinished: vec![first],
            mismatched: Vec::new(),
        })
    );

    let mut changed = applied;
    changed[0].checksum = vec![0];
    let first = changed[0].version;
    assert_eq!(
        check_migrations_applied(expected, &changed),
        Err(MigrationStateError::NotApplied {
            missing: Vec::new(),
            unfinished: Vec::new(),
            mismatched: vec![first],
        })
    );
}

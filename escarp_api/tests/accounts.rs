// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{borrow::Cow, future::Future, num::NonZeroUsize, path::Path, pin::Pin, time::Duration};

use escarp_api::{
    accounts::{
        Badge, ConfirmEmailVerificationError, EmailVerificationLimits, IdentityId, IdentityKind,
        PasswordHasher, PublicProfile, RecipientHashKey, RegisterUserError, Registration, Username,
        confirm_email_verification, find_public_profile_by_username, issue_email_verification,
        list_held_badges, register_user,
    },
    database,
};
use sqlx::{
    PgPool,
    error::BoxDynError,
    migrate::{Migration, MigrationSource, Migrator},
};

const FOREIGN_KEY_VIOLATION: &str = "23503";
const CHECK_VIOLATION: &str = "23514";
const UNIQUE_VIOLATION: &str = "23505";
const PASSWORD: &str = "correct horse battery staple";
const RESERVATION_PERIOD: Duration = Duration::from_secs(24 * 3600);
const FIRST_AUTH_MIGRATION: i64 = 20261218140000;
const VERIFIED_EMAIL_UNIQUENESS_MIGRATION: i64 = 20261218150000;
const BADGE_CATALOG_REVISION_MIGRATION: i64 = 20261218230000;
const PROFILE_AVATAR_MIGRATION: i64 = 20261219130000;

fn recipient_hash_key() -> RecipientHashKey {
    RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap()
}

fn password_hasher() -> PasswordHasher {
    PasswordHasher::new(NonZeroUsize::new(4).unwrap(), 16, Duration::from_secs(30))
}

async fn register(
    pool: &PgPool,
    username: &str,
    email: &str,
) -> Result<IdentityId, RegisterUserError> {
    let registration =
        Registration::parse(username, Some("Jane Doe 🦊"), email, PASSWORD.to_owned()).unwrap();
    register_user(pool, &password_hasher(), registration, RESERVATION_PERIOD).await
}

async fn register_new_user(pool: &PgPool, username: &str, email: &str) -> IdentityId {
    register(pool, username, email).await.unwrap()
}

fn database_error_code(error: &sqlx::Error) -> Option<String> {
    error.as_database_error()?.code().map(Cow::into_owned)
}

async fn insert_bot_identity(pool: &PgPool, username: &str) -> IdentityId {
    let id = IdentityId::generate();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', $2)")
        .bind(id)
        .bind(username)
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn expire_reservation(pool: &PgPool, id: IdentityId) {
    sqlx::query(
        "UPDATE users SET verification_deadline = now() - interval '1 second' WHERE id = $1",
    )
    .bind(id)
    .execute(pool)
    .await
    .unwrap();
}

async fn identity_exists(pool: &PgPool, id: IdentityId) -> bool {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM identities WHERE id = $1)")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
struct AccountRowCounts {
    identities: i64,
    users: i64,
    profiles: i64,
    user_emails: i64,
    password_credentials: i64,
}

impl AccountRowCounts {
    const fn uniform(count: i64) -> Self {
        Self {
            identities: count,
            users: count,
            profiles: count,
            user_emails: count,
            password_credentials: count,
        }
    }
}

async fn count_account_rows(pool: &PgPool) -> AccountRowCounts {
    sqlx::query_as(
        "SELECT
             (SELECT count(*) FROM identities) AS identities,
             (SELECT count(*) FROM users) AS users,
             (SELECT count(*) FROM profiles) AS profiles,
             (SELECT count(*) FROM user_emails) AS user_emails,
             (SELECT count(*) FROM password_credentials) AS password_credentials",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn registers_user_with_profile_private_email_and_password(pool: PgPool) {
    let id = register_new_user(&pool, "Jane_Doe", "Jane.Doe@Example.COM").await;

    assert_eq!(id.as_uuid().get_version_num(), 7);

    let kind: String = sqlx::query_scalar("SELECT kind FROM identities WHERE id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(kind, "user");

    let profile = find_public_profile_by_username(&pool, &Username::parse("jane_doe").unwrap())
        .await
        .unwrap();
    assert_eq!(
        profile,
        Some(PublicProfile {
            id,
            username: "jane_doe".to_owned(),
            display_name: "Jane Doe 🦊".to_owned(),
        })
    );

    let (address, normalized_address, is_primary, is_verified): (String, String, bool, bool) =
        sqlx::query_as(
            "SELECT address, normalized_address, is_primary, verified_at IS NOT NULL
             FROM user_emails WHERE user_id = $1",
        )
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(address, "Jane.Doe@Example.COM");
    assert_eq!(normalized_address, "jane.doe@example.com");
    assert!(is_primary);
    assert!(!is_verified);

    let password_hash: String =
        sqlx::query_scalar("SELECT password_hash FROM password_credentials WHERE user_id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(password_hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
    assert!(!password_hash.contains(PASSWORD));
}

#[sqlx::test(migrations = "../migrations")]
async fn reserves_the_account_for_the_configured_period(pool: PgPool) {
    let id = register_new_user(&pool, "jane", "jane@example.com").await;

    let remaining_seconds: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM verification_deadline - now())::float8
         FROM users WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();

    let expected = RESERVATION_PERIOD.as_secs_f64();
    assert!((expected - 60.0..=expected).contains(&remaining_seconds));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_usernames_that_differ_only_in_case(pool: PgPool) {
    register_new_user(&pool, "jane", "jane@example.com").await;

    let result = register(&pool, "JANE", "other@example.com").await;

    assert!(matches!(result, Err(RegisterUserError::UsernameTaken)));
}

#[sqlx::test(migrations = "../migrations")]
async fn database_rejects_non_lowercase_usernames(pool: PgPool) {
    let error =
        sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'user', 'Jane')")
            .bind(IdentityId::generate())
            .execute(&pool)
            .await
            .unwrap_err();

    assert_eq!(
        database_error_code(&error).as_deref(),
        Some(CHECK_VIOLATION)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn database_rejects_non_argon2id_password_hashes(pool: PgPool) {
    let id = register_new_user(&pool, "jane", "jane@example.com").await;

    let error =
        sqlx::query("UPDATE password_credentials SET password_hash = $1 WHERE user_id = $2")
            .bind(PASSWORD)
            .bind(id)
            .execute(&pool)
            .await
            .unwrap_err();

    assert_eq!(
        database_error_code(&error).as_deref(),
        Some(CHECK_VIOLATION)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn unverified_accounts_may_share_an_email_address(pool: PgPool) {
    let first = register_new_user(&pool, "jane", "jane@bücher.de").await;

    let second = register_new_user(&pool, "john", "JANE@xn--bcher-kva.DE").await;

    assert_ne!(first, second);
    assert_eq!(
        count_account_rows(&pool).await,
        AccountRowCounts::uniform(2)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn database_allows_each_email_address_to_be_verified_once(pool: PgPool) {
    register_new_user(&pool, "jane", "jane@example.com").await;
    register_new_user(&pool, "john", "Jane@Example.com").await;
    let verify = "UPDATE user_emails SET verified_at = now()
                  WHERE user_id = (SELECT id FROM identities WHERE username = $1)";

    sqlx::query(verify)
        .bind("jane")
        .execute(&pool)
        .await
        .unwrap();
    let error = sqlx::query(verify)
        .bind("john")
        .execute(&pool)
        .await
        .unwrap_err();

    assert_eq!(
        database_error_code(&error).as_deref(),
        Some(UNIQUE_VIOLATION)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn failed_registration_leaves_no_partial_account(pool: PgPool) {
    sqlx::raw_sql(
        "CREATE FUNCTION reject_password_credential() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN RAISE EXCEPTION 'rejected for test'; END $$;
         CREATE TRIGGER reject_password_credential BEFORE INSERT ON password_credentials
         FOR EACH ROW EXECUTE FUNCTION reject_password_credential();",
    )
    .execute(&pool)
    .await
    .unwrap();

    let result = register(&pool, "jane", "jane@example.com").await;

    assert!(matches!(result, Err(RegisterUserError::Database(_))));
    assert_eq!(
        count_account_rows(&pool).await,
        AccountRowCounts::uniform(0)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_registrations_with_same_username_succeed_once(pool: PgPool) {
    let (first, second) = tokio::join!(
        register(&pool, "jane", "first@example.com"),
        register(&pool, "jane", "second@example.com"),
    );

    let outcomes = [first, second];
    assert_eq!(outcomes.iter().filter(|result| result.is_ok()).count(), 1);
    assert!(
        outcomes
            .iter()
            .any(|result| matches!(result, Err(RegisterUserError::UsernameTaken)))
    );
    assert_eq!(
        count_account_rows(&pool).await,
        AccountRowCounts::uniform(1)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_registrations_with_same_email_do_not_block_each_other(pool: PgPool) {
    let (first, second) = tokio::join!(
        register(&pool, "jane", "shared@example.com"),
        register(&pool, "john", "Shared@Example.com"),
    );

    assert!(first.is_ok() && second.is_ok());
    assert_eq!(
        count_account_rows(&pool).await,
        AccountRowCounts::uniform(2)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn usernames_are_shared_across_identity_kinds(pool: PgPool) {
    insert_bot_identity(&pool, "archivist").await;

    let result = register(&pool, "archivist", "jane@example.com").await;

    assert!(matches!(result, Err(RegisterUserError::UsernameTaken)));
}

#[sqlx::test(migrations = "../migrations")]
async fn expired_registrations_release_their_username(pool: PgPool) {
    let expired_id = register_new_user(&pool, "jane", "jane@example.com").await;
    expire_reservation(&pool, expired_id).await;

    let new_id = register_new_user(&pool, "jane", "other@example.com").await;

    assert_ne!(new_id, expired_id);
    assert!(!identity_exists(&pool, expired_id).await);
    assert_eq!(
        count_account_rows(&pool).await,
        AccountRowCounts::uniform(1)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn active_reservations_keep_their_username(pool: PgPool) {
    let id = register_new_user(&pool, "jane", "jane@example.com").await;

    let result = register(&pool, "jane", "other@example.com").await;

    assert!(matches!(result, Err(RegisterUserError::UsernameTaken)));
    assert!(identity_exists(&pool, id).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn verified_accounts_are_never_reclaimed(pool: PgPool) {
    let id = register_new_user(&pool, "jane", "jane@example.com").await;
    sqlx::query("UPDATE user_emails SET verified_at = now() WHERE user_id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    expire_reservation(&pool, id).await;

    let result = register(&pool, "jane", "other@example.com").await;

    assert!(matches!(result, Err(RegisterUserError::UsernameTaken)));
    assert!(identity_exists(&pool, id).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn accounts_without_deadline_are_never_reclaimed(pool: PgPool) {
    let id = register_new_user(&pool, "jane", "jane@example.com").await;
    sqlx::query("UPDATE users SET verification_deadline = NULL WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();

    let result = register(&pool, "jane", "other@example.com").await;

    assert!(matches!(result, Err(RegisterUserError::UsernameTaken)));
    assert!(identity_exists(&pool, id).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_reclaims_register_only_one_account(pool: PgPool) {
    let expired_id = register_new_user(&pool, "jane", "jane@example.com").await;
    expire_reservation(&pool, expired_id).await;

    let (first, second) = tokio::join!(
        register(&pool, "jane", "first@example.com"),
        register(&pool, "jane", "second@example.com"),
    );

    let outcomes = [first, second];
    assert_eq!(outcomes.iter().filter(|result| result.is_ok()).count(), 1);
    assert!(
        outcomes
            .iter()
            .any(|result| matches!(result, Err(RegisterUserError::UsernameTaken)))
    );
    assert!(!identity_exists(&pool, expired_id).await);
    assert_eq!(
        count_account_rows(&pool).await,
        AccountRowCounts::uniform(1)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn accounts_require_a_user_identity(pool: PgPool) {
    let missing_identity = sqlx::query("INSERT INTO users (id) VALUES ($1)")
        .bind(IdentityId::generate())
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        database_error_code(&missing_identity).as_deref(),
        Some(FOREIGN_KEY_VIOLATION)
    );

    let bot_id = insert_bot_identity(&pool, "archivist").await;

    let bot_error = sqlx::query("INSERT INTO users (id) VALUES ($1)")
        .bind(bot_id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        database_error_code(&bot_error).as_deref(),
        Some(FOREIGN_KEY_VIOLATION)
    );

    let disguised_bot_error =
        sqlx::query("INSERT INTO users (id, identity_kind) VALUES ($1, 'bot')")
            .bind(bot_id)
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(
        database_error_code(&disguised_bot_error).as_deref(),
        Some(CHECK_VIOLATION)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn emails_and_credentials_require_an_account(pool: PgPool) {
    let email_error = sqlx::query(
        "INSERT INTO user_emails (id, user_id, address, normalized_address)
         VALUES ($1, $2, 'jane@example.com', 'jane@example.com')",
    )
    .bind(IdentityId::generate())
    .bind(IdentityId::generate())
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        database_error_code(&email_error).as_deref(),
        Some(FOREIGN_KEY_VIOLATION)
    );

    let credential_error = sqlx::query(
        "INSERT INTO password_credentials (user_id, password_hash) VALUES ($1, '$argon2id$')",
    )
    .bind(IdentityId::generate())
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        database_error_code(&credential_error).as_deref(),
        Some(FOREIGN_KEY_VIOLATION)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn deleting_an_account_keeps_the_public_identity(pool: PgPool) {
    let id = register_new_user(&pool, "jane", "jane@example.com").await;

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(
        count_account_rows(&pool).await,
        AccountRowCounts {
            identities: 1,
            users: 0,
            profiles: 1,
            user_emails: 0,
            password_credentials: 0,
        }
    );

    let reuse = register(&pool, "jane", "jane@example.com").await;
    assert!(matches!(reuse, Err(RegisterUserError::UsernameTaken)));
}

#[sqlx::test(migrations = "../migrations")]
async fn deleting_an_identity_removes_its_account_data(pool: PgPool) {
    let id = register_new_user(&pool, "jane", "jane@example.com").await;

    sqlx::query("DELETE FROM identities WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(
        count_account_rows(&pool).await,
        AccountRowCounts::uniform(0)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn public_tables_hold_no_private_account_data(pool: PgPool) {
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns
         WHERE table_schema = current_schema()
           AND table_name IN ('identities', 'profiles')",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert!(!columns.is_empty());
    for column in columns {
        assert!(
            !["email", "address", "password", "verif"]
                .iter()
                .any(|private| column.contains(private)),
            "{column}"
        );
    }
}

#[derive(Debug)]
struct MigrationsBefore(i64);

impl MigrationSource<'static> for MigrationsBefore {
    fn resolve(
        self,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<Migration>, BoxDynError>> + Send + 'static>> {
        Box::pin(async move {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../migrations");
            let migrator = Migrator::new(path).await?;
            Ok(migrator
                .iter()
                .filter(|migration| migration.version < self.0)
                .cloned()
                .collect())
        })
    }
}

#[sqlx::test(migrations = false)]
async fn auth_migrations_preserve_existing_accounts(pool: PgPool) {
    Migrator::new(MigrationsBefore(FIRST_AUTH_MIGRATION))
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    let id = IdentityId::generate();
    for statement in [
        "INSERT INTO identities (id, kind, username) VALUES ($1, 'user', 'jane')",
        "INSERT INTO users (id) VALUES ($1)",
        "INSERT INTO profiles (identity_id, display_name) VALUES ($1, 'Jane')",
        "INSERT INTO user_emails (id, user_id, address, normalized_address, is_primary)
         VALUES (gen_random_uuid(), $1, 'jane@example.com', 'jane@example.com', true)",
    ] {
        sqlx::query(statement)
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }

    database::run_migrations(&pool).await.unwrap();

    let deadline_is_null: bool =
        sqlx::query_scalar("SELECT verification_deadline IS NULL FROM users WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(deadline_is_null);
    assert_eq!(
        count_account_rows(&pool).await,
        AccountRowCounts {
            password_credentials: 0,
            ..AccountRowCounts::uniform(1)
        }
    );

    let result = register(&pool, "jane", "other@example.com").await;
    assert!(matches!(result, Err(RegisterUserError::UsernameTaken)));
}

#[sqlx::test(migrations = false)]
async fn verified_addresses_stay_exclusive_after_relaxing_email_uniqueness(pool: PgPool) {
    Migrator::new(MigrationsBefore(VERIFIED_EMAIL_UNIQUENESS_MIGRATION))
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    let jane = IdentityId::generate();
    for statement in [
        "INSERT INTO identities (id, kind, username) VALUES ($1, 'user', 'jane')",
        "INSERT INTO users (id) VALUES ($1)",
        "INSERT INTO profiles (identity_id, display_name) VALUES ($1, 'Jane')",
        "INSERT INTO user_emails (id, user_id, address, normalized_address, is_primary, verified_at)
         VALUES (gen_random_uuid(), $1, 'jane@example.com', 'jane@example.com', true, now())",
    ] {
        sqlx::query(statement)
            .bind(jane)
            .execute(&pool)
            .await
            .unwrap();
    }

    database::run_migrations(&pool).await.unwrap();

    let john = register_new_user(&pool, "john", "Jane@Example.com").await;
    let limits = EmailVerificationLimits {
        per_recipient: 1,
        per_account: 1,
        window: Duration::from_secs(3600),
    };
    let issued = issue_email_verification(
        &pool,
        john,
        &limits,
        &recipient_hash_key(),
        Duration::from_secs(3600),
    )
    .await
    .unwrap();
    let result = confirm_email_verification(&pool, issued.token.as_str()).await;

    assert!(matches!(
        result,
        Err(ConfirmEmailVerificationError::EmailAddressTaken)
    ));
    let verified_owners: Vec<IdentityId> = sqlx::query_scalar(
        "SELECT user_id FROM user_emails
         WHERE normalized_address = 'jane@example.com' AND verified_at IS NOT NULL",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(verified_owners, [jane]);
}

#[sqlx::test(migrations = false)]
async fn badge_catalog_revision_keeps_awards_and_their_history(pool: PgPool) {
    Migrator::new(MigrationsBefore(BADGE_CATALOG_REVISION_MIGRATION))
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    let jane = IdentityId::generate();
    let john = IdentityId::generate();
    let administrator = IdentityId::generate();
    sqlx::query(
        "INSERT INTO identities (id, kind, username)
         VALUES ($1, 'user', 'jane'), ($2, 'user', 'john')",
    )
    .bind(jane)
    .bind(john)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO identity_badges
             (id, identity_id, badge, origin, awarded_by, note, awarded_at, expires_at,
              ended_at, end_reason, ended_by, end_note, featured)
         VALUES
             (gen_random_uuid(), $1, 'supporter', 'administrator', $2, 'First year',
              '2026-01-01T00:00:00Z', '2026-06-01T00:00:00Z',
              '2026-07-01T00:00:00Z', 'superseded', NULL, NULL, false),
             (gen_random_uuid(), $1, 'supporter', 'administrator', $2, 'Renewed',
              '2026-07-01T00:00:00Z', '2099-07-01T00:00:00Z', NULL, NULL, NULL, NULL, true),
             (gen_random_uuid(), $1, 'researcher', 'system', NULL, NULL,
              '2026-02-01T00:00:00Z', NULL, NULL, NULL, NULL, NULL, true),
             (gen_random_uuid(), $1, 'founder', 'administrator', $2, NULL,
              '2026-01-01T00:00:00Z', NULL, NULL, NULL, NULL, NULL, false),
             (gen_random_uuid(), $1, 'patron', 'administrator', $2, NULL,
              '2026-03-01T00:00:00Z', NULL,
              '2026-04-01T00:00:00Z', 'revoked', $2, 'Correction', false),
             (gen_random_uuid(), $1, 'translator', 'system', NULL, NULL,
              '2026-05-01T00:00:00Z', NULL, NULL, NULL, NULL, NULL, true),
             (gen_random_uuid(), $1, 'founding_supporter', 'administrator', $2, 'Mistake',
              '2026-01-01T00:00:00Z', '2099-01-01T00:00:00Z',
              '2026-02-01T00:00:00Z', 'revoked', $2, 'Correction', false),
             (gen_random_uuid(), $1, 'founding_supporter', 'administrator', $2, 'Early member',
              '2026-03-01T00:00:00Z', '2099-03-01T00:00:00Z', NULL, NULL, NULL, NULL, true),
             (gen_random_uuid(), $3, 'founding_supporter', 'system', NULL, NULL,
              '2026-01-01T00:00:00Z', '2026-02-01T00:00:00Z', NULL, NULL, NULL, NULL, false)",
    )
    .bind(jane)
    .bind(administrator)
    .bind(john)
    .execute(&pool)
    .await
    .unwrap();
    let before = badge_rows(&pool).await;

    database::run_migrations(&pool).await.unwrap();

    let after = badge_rows(&pool).await;
    assert_eq!(after.len(), before.len());
    for (old, new) in before.iter().zip(&after) {
        let mut expected = old.clone();
        let badge = old["badge"].as_str().unwrap();
        let current = old["ended_at"].is_null();
        if badge == "supporter" {
            expected["badge"] = "summit".into();
        } else if badge == "founding_supporter" {
            expected["badge"] = "summit_pioneer".into();
            if current && old["expires_at"] == "2099-03-01T00:00:00+00:00" {
                expected["expires_at"] = serde_json::Value::Null;
            }
        } else if current && ["researcher", "founder"].contains(&badge) {
            assert!(new["ended_at"].is_string(), "{badge}");
            expected["ended_at"] = new["ended_at"].clone();
            expected["end_reason"] = "retired".into();
            expected["featured"] = false.into();
        }
        assert_eq!(new, &expected, "{badge}");
    }

    let held = list_held_badges(&pool, jane, IdentityKind::User)
        .await
        .unwrap();
    let shown: Vec<(Badge, bool)> = held
        .iter()
        .map(|held| (held.badge, held.shown_with_name()))
        .collect();
    assert_eq!(
        shown,
        [
            (Badge::SummitPioneer, true),
            (Badge::Translator, true),
            (Badge::Summit, true)
        ]
    );
    assert_eq!(held[0].awarded_at.as_deref(), Some("2026-03-01T00:00:00Z"));
    assert_eq!(held[0].expires_at, None);
    assert_eq!(held[2].awarded_at.as_deref(), Some("2026-07-01T00:00:00Z"));
    assert_eq!(held[2].expires_at.as_deref(), Some("2099-07-01T00:00:00Z"));

    let lapsed = list_held_badges(&pool, john, IdentityKind::User)
        .await
        .unwrap();
    assert!(lapsed.is_empty());
}

#[sqlx::test(migrations = false)]
async fn profile_avatar_migration_preserves_existing_profiles(pool: PgPool) {
    Migrator::new(MigrationsBefore(PROFILE_AVATAR_MIGRATION))
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    let jane = IdentityId::generate();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'user', 'jane')")
        .bind(jane)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO profiles (identity_id, display_name, biography)
         VALUES ($1, 'Jane Doe', 'Cartographer.')",
    )
    .bind(jane)
    .execute(&pool)
    .await
    .unwrap();
    let mut expected = profile_row(&pool, jane).await;

    database::run_migrations(&pool).await.unwrap();

    expected["version"] = 1.into();
    expected["avatar_media_id"] = serde_json::Value::Null;
    assert_eq!(profile_row(&pool, jane).await, expected);
}

async fn profile_row(pool: &PgPool, identity: IdentityId) -> serde_json::Value {
    sqlx::query_scalar("SELECT to_jsonb(profiles) FROM profiles WHERE identity_id = $1")
        .bind(identity)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn badge_rows(pool: &PgPool) -> Vec<serde_json::Value> {
    sqlx::query_scalar("SELECT to_jsonb(identity_badges) FROM identity_badges ORDER BY id")
        .fetch_all(pool)
        .await
        .unwrap()
}

// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use escarp_api::{
    identities::{IdentityId, IdentityKind, Username, repository::insert_identity},
    profiles::{DisplayName, PublicProfile, repository::find_public_profile_by_username},
    users::{CreateUserError, EmailAddress, NewUser, create_user},
};
use sqlx::PgPool;

const FOREIGN_KEY_VIOLATION: &str = "23503";
const CHECK_VIOLATION: &str = "23514";

fn new_user(username: &str, email: &str) -> NewUser {
    NewUser {
        username: Username::parse(username).unwrap(),
        display_name: DisplayName::parse("Jane Doe 🦊").unwrap(),
        email: EmailAddress::parse(email).unwrap(),
    }
}

fn database_error_code(error: sqlx::Error) -> String {
    match error {
        sqlx::Error::Database(error) => error.code().unwrap_or_default().into_owned(),
        other => panic!("expected a database error, got {other:?}"),
    }
}

#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
struct AccountRowCounts {
    identities: i64,
    users: i64,
    profiles: i64,
    user_emails: i64,
}

async fn count_account_rows(pool: &PgPool) -> AccountRowCounts {
    sqlx::query_as(
        "SELECT
             (SELECT count(*) FROM identities) AS identities,
             (SELECT count(*) FROM users) AS users,
             (SELECT count(*) FROM profiles) AS profiles,
             (SELECT count(*) FROM user_emails) AS user_emails",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn creates_user_with_profile_and_private_email(pool: PgPool) {
    let id = create_user(&pool, &new_user("Jane_Doe", "Jane.Doe@Example.COM"))
        .await
        .unwrap();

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
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_usernames_that_differ_only_in_case(pool: PgPool) {
    create_user(&pool, &new_user("jane", "jane@example.com"))
        .await
        .unwrap();

    let result = create_user(&pool, &new_user("JANE", "other@example.com")).await;

    assert!(matches!(result, Err(CreateUserError::UsernameTaken)));
}

#[sqlx::test(migrations = "../migrations")]
async fn database_rejects_non_lowercase_usernames(pool: PgPool) {
    let error =
        sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'user', 'Jane')")
            .bind(IdentityId::generate())
            .execute(&pool)
            .await
            .unwrap_err();

    assert_eq!(database_error_code(error), CHECK_VIOLATION);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_emails_that_normalize_to_the_same_address(pool: PgPool) {
    create_user(&pool, &new_user("jane", "jane@bücher.de"))
        .await
        .unwrap();

    let result = create_user(&pool, &new_user("john", "JANE@xn--bcher-kva.DE")).await;

    assert!(matches!(result, Err(CreateUserError::EmailTaken)));
}

#[sqlx::test(migrations = "../migrations")]
async fn failed_creation_leaves_no_partial_account(pool: PgPool) {
    create_user(&pool, &new_user("jane", "jane@example.com"))
        .await
        .unwrap();

    let result = create_user(&pool, &new_user("john", "jane@example.com")).await;

    assert!(matches!(result, Err(CreateUserError::EmailTaken)));
    assert_eq!(
        count_account_rows(&pool).await,
        AccountRowCounts {
            identities: 1,
            users: 1,
            profiles: 1,
            user_emails: 1,
        }
    );
    let john = find_public_profile_by_username(&pool, &Username::parse("john").unwrap())
        .await
        .unwrap();
    assert_eq!(john, None);
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_creation_with_same_username_succeeds_once(pool: PgPool) {
    let first = new_user("jane", "first@example.com");
    let second = new_user("jane", "second@example.com");

    let results = tokio::join!(create_user(&pool, &first), create_user(&pool, &second));

    let outcomes = [results.0, results.1];
    assert_eq!(outcomes.iter().filter(|result| result.is_ok()).count(), 1);
    assert!(
        outcomes
            .iter()
            .any(|result| matches!(result, Err(CreateUserError::UsernameTaken)))
    );
    assert_eq!(count_account_rows(&pool).await.identities, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_creation_with_same_email_succeeds_once(pool: PgPool) {
    let first = new_user("jane", "shared@example.com");
    let second = new_user("john", "Shared@Example.com");

    let results = tokio::join!(create_user(&pool, &first), create_user(&pool, &second));

    let outcomes = [results.0, results.1];
    assert_eq!(outcomes.iter().filter(|result| result.is_ok()).count(), 1);
    assert!(
        outcomes
            .iter()
            .any(|result| matches!(result, Err(CreateUserError::EmailTaken)))
    );
    assert_eq!(count_account_rows(&pool).await.identities, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn usernames_are_shared_across_identity_kinds(pool: PgPool) {
    let mut connection = pool.acquire().await.unwrap();
    insert_identity(
        &mut connection,
        IdentityId::generate(),
        IdentityKind::Bot,
        &Username::parse("archivist").unwrap(),
    )
    .await
    .unwrap();

    let result = create_user(&pool, &new_user("archivist", "jane@example.com")).await;

    assert!(matches!(result, Err(CreateUserError::UsernameTaken)));
}

#[sqlx::test(migrations = "../migrations")]
async fn accounts_require_a_user_identity(pool: PgPool) {
    let missing_identity = sqlx::query("INSERT INTO users (id) VALUES ($1)")
        .bind(IdentityId::generate())
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(database_error_code(missing_identity), FOREIGN_KEY_VIOLATION);

    let bot_id = IdentityId::generate();
    let mut connection = pool.acquire().await.unwrap();
    insert_identity(
        &mut connection,
        bot_id,
        IdentityKind::Bot,
        &Username::parse("archivist").unwrap(),
    )
    .await
    .unwrap();

    let bot_account = sqlx::query("INSERT INTO users (id) VALUES ($1)")
        .bind(bot_id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(database_error_code(bot_account), FOREIGN_KEY_VIOLATION);

    let disguised_bot_account =
        sqlx::query("INSERT INTO users (id, identity_kind) VALUES ($1, 'bot')")
            .bind(bot_id)
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(database_error_code(disguised_bot_account), CHECK_VIOLATION);
}

#[sqlx::test(migrations = "../migrations")]
async fn emails_require_an_account(pool: PgPool) {
    let error = sqlx::query(
        "INSERT INTO user_emails (id, user_id, address, normalized_address)
         VALUES ($1, $2, 'jane@example.com', 'jane@example.com')",
    )
    .bind(IdentityId::generate())
    .bind(IdentityId::generate())
    .execute(&pool)
    .await
    .unwrap_err();

    assert_eq!(database_error_code(error), FOREIGN_KEY_VIOLATION);
}

#[sqlx::test(migrations = "../migrations")]
async fn deleting_an_account_keeps_the_public_identity(pool: PgPool) {
    let id = create_user(&pool, &new_user("jane", "jane@example.com"))
        .await
        .unwrap();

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
        }
    );

    let reuse = create_user(&pool, &new_user("jane", "jane@example.com")).await;
    assert!(matches!(reuse, Err(CreateUserError::UsernameTaken)));
}

#[sqlx::test(migrations = "../migrations")]
async fn deleting_an_identity_removes_its_account_data(pool: PgPool) {
    let id = create_user(&pool, &new_user("jane", "jane@example.com"))
        .await
        .unwrap();

    sqlx::query("DELETE FROM identities WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(
        count_account_rows(&pool).await,
        AccountRowCounts {
            identities: 0,
            users: 0,
            profiles: 0,
            user_emails: 0,
        }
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
            !column.contains("email") && !column.contains("address"),
            "{column}"
        );
    }
}

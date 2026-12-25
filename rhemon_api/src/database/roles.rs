// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use sqlx::{AssertSqlSafe, PgPool};

const GRANT_LOCK_KEY: i64 = 0x7268_6d6e_6772_6e74;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleConcern {
    Superuser,
    CreatesRoles,
    BypassesRowSecurity,
    OwnsDatabase,
    OwnsPublicSchema,
    OwnsPublicRelations,
    OwnsPublicFunctions,
}

impl fmt::Display for RoleConcern {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Superuser => "is a superuser",
            Self::CreatesRoles => "may create roles",
            Self::BypassesRowSecurity => "bypasses row level security",
            Self::OwnsDatabase => "owns the database",
            Self::OwnsPublicSchema => "owns the public schema",
            Self::OwnsPublicRelations => "owns tables or sequences in the public schema",
            Self::OwnsPublicFunctions => "owns functions in the public schema",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleAssessment {
    pub concerns: Vec<RoleConcern>,
}

impl RoleAssessment {
    pub fn is_restricted(&self) -> bool {
        self.concerns.is_empty()
    }

    pub fn describe(&self) -> String {
        self.concerns
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RuntimeRoleError {
    #[error("the runtime role does not exist")]
    NotFound,
    #[error("the runtime role must not be the role that runs migrations")]
    SameAsMigrationRole,
    #[error("the runtime role is not restricted: {0}")]
    NotRestricted(String),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

pub async fn assess_role(pool: &PgPool, role: &str) -> Result<Option<RoleAssessment>, sqlx::Error> {
    let row: Option<(bool, bool, bool, bool, bool, bool, bool)> = sqlx::query_as(
        "SELECT r.rolsuper,
                r.rolcreaterole,
                r.rolbypassrls,
                EXISTS (SELECT 1 FROM pg_database d
                         WHERE d.datname = current_database()
                           AND pg_has_role(r.oid, d.datdba, 'MEMBER')),
                EXISTS (SELECT 1 FROM pg_namespace n
                         WHERE n.nspname = 'public'
                           AND pg_has_role(r.oid, n.nspowner, 'MEMBER')),
                EXISTS (SELECT 1 FROM pg_class c
                          JOIN pg_namespace n ON n.oid = c.relnamespace
                         WHERE n.nspname = 'public'
                           AND pg_has_role(r.oid, c.relowner, 'MEMBER')),
                EXISTS (SELECT 1 FROM pg_proc p
                          JOIN pg_namespace n ON n.oid = p.pronamespace
                         WHERE n.nspname = 'public'
                           AND pg_has_role(r.oid, p.proowner, 'MEMBER'))
           FROM pg_roles r
          WHERE r.rolname = $1",
    )
    .bind(role)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|flags| {
        let checks = [
            (flags.0, RoleConcern::Superuser),
            (flags.1, RoleConcern::CreatesRoles),
            (flags.2, RoleConcern::BypassesRowSecurity),
            (flags.3, RoleConcern::OwnsDatabase),
            (flags.4, RoleConcern::OwnsPublicSchema),
            (flags.5, RoleConcern::OwnsPublicRelations),
            (flags.6, RoleConcern::OwnsPublicFunctions),
        ];
        RoleAssessment {
            concerns: checks
                .into_iter()
                .filter_map(|(present, concern)| present.then_some(concern))
                .collect(),
        }
    }))
}

pub async fn assess_current_role(pool: &PgPool) -> Result<RoleAssessment, sqlx::Error> {
    let current: String = sqlx::query_scalar("SELECT current_user::text")
        .fetch_one(pool)
        .await?;
    Ok(assess_role(pool, &current)
        .await?
        .unwrap_or(RoleAssessment {
            concerns: Vec::new(),
        }))
}

pub async fn grant_runtime_privileges(pool: &PgPool, role: &str) -> Result<(), RuntimeRoleError> {
    let current: String = sqlx::query_scalar("SELECT current_user::text")
        .fetch_one(pool)
        .await?;
    if current == role {
        return Err(RuntimeRoleError::SameAsMigrationRole);
    }
    let assessment = assess_role(pool, role)
        .await?
        .ok_or(RuntimeRoleError::NotFound)?;
    if !assessment.is_restricted() {
        return Err(RuntimeRoleError::NotRestricted(assessment.describe()));
    }

    let quoted: String = sqlx::query_scalar("SELECT quote_ident($1)")
        .bind(role)
        .fetch_one(pool)
        .await?;
    let statements = [
        "REVOKE CREATE ON SCHEMA public FROM PUBLIC".to_owned(),
        format!("REVOKE ALL ON SCHEMA public FROM {quoted}"),
        format!("REVOKE ALL ON ALL TABLES IN SCHEMA public FROM {quoted}"),
        format!("REVOKE ALL ON ALL SEQUENCES IN SCHEMA public FROM {quoted}"),
        format!("GRANT USAGE ON SCHEMA public TO {quoted}"),
        format!("GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO {quoted}"),
        format!("GRANT USAGE, SELECT, UPDATE ON ALL SEQUENCES IN SCHEMA public TO {quoted}"),
        format!("REVOKE INSERT, UPDATE, DELETE ON public._sqlx_migrations FROM {quoted}"),
        format!("REVOKE UPDATE, DELETE ON public.audit_log_entries FROM {quoted}"),
        format!("REVOKE DELETE ON public.redaction_register_outbox FROM {quoted}"),
        format!(
            "REVOKE DELETE ON public.account_restrictions, public.article_protections, \
             public.article_comments, public.instance_invitations, public.bots, \
             public.bot_tokens, public.bot_capability_requests, \
             public.bot_capability_grants FROM {quoted}"
        ),
        format!("REVOKE INSERT, DELETE ON public.instance_settings FROM {quoted}"),
        format!(
            "REVOKE UPDATE, DELETE ON public.redactions, public.redaction_revisions, \
             public.redacted_elements, public.redaction_markers, \
             public.redaction_cleared_fields, public.redaction_register_identity, \
             public.comment_removal_events \
             FROM {quoted}"
        ),
    ];

    let mut transaction = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(GRANT_LOCK_KEY)
        .execute(&mut *transaction)
        .await?;
    for statement in statements {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(())
}

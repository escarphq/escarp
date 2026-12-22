// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;

use super::{
    limits::RunningExport,
    stream::{ExportWriter, SendError},
};
use crate::{
    accounts::{
        ExportedAccount, IdentityId, find_exported_profile, find_exported_profile_document,
        list_exported_badges, list_exported_bot_capability_grants,
        list_exported_bot_capability_requests, list_exported_bot_tokens, list_exported_bots,
        list_exported_restrictions, list_exported_sessions,
    },
    articles::{
        find_exported_read_marker, list_exported_article_changes, list_exported_comments,
        list_exported_revisions, list_exported_watches,
    },
    drafts::read_exported_draft,
    instance::{find_exported_admission, find_exported_invitation},
    licences::{
        list_exported_article_consents, list_exported_bot_article_consents,
        list_exported_bot_profile_consents, list_exported_profile_consents,
    },
    media::list_exported_media,
    moderation::utc_timestamp,
    pagination::ExportPage,
    permissions::list_exported_roles,
};

const FORMAT: &str = "rhemon-account-export";
const VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
enum ExportError {
    #[error(transparent)]
    Send(#[from] SendError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Serialization(#[from] serde_json::Error),
}

impl ExportError {
    fn kind(&self) -> &'static str {
        match self {
            Self::Send(SendError::Disconnected) => "client_disconnected",
            Self::Send(SendError::TooSlow) => "client_too_slow",
            Self::Database(_) => "database",
            Self::Serialization(_) => "serialization",
        }
    }

    fn database_code(&self) -> Option<String> {
        let Self::Database(error) = self else {
            return None;
        };
        let code = error.as_database_error()?.code()?;
        Some(code.into_owned())
    }
}

pub(super) async fn read_export_time(pool: &PgPool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar(concat!("SELECT ", utc_timestamp!("now()")))
        .fetch_one(pool)
        .await
}

pub(super) struct AccountExport {
    pub(super) id: IdentityId,
    pub(super) account: ExportedAccount,
    pub(super) exported_at: String,
    pub(super) running: RunningExport,
}

pub(super) async fn run_export(pool: PgPool, export: AccountExport, writer: ExportWriter) {
    let id = export.id;
    match write_export(pool, export, writer).await {
        Ok(()) => tracing::info!(identity_id = %id.as_uuid(), "account exported"),
        Err(error @ ExportError::Send(_)) => tracing::info!(
            identity_id = %id.as_uuid(),
            kind = error.kind(),
            "account export stopped"
        ),
        Err(error) => tracing::error!(
            identity_id = %id.as_uuid(),
            kind = error.kind(),
            database_code = error.database_code(),
            "account export failed"
        ),
    }
}

async fn write_export(
    pool: PgPool,
    export: AccountExport,
    mut writer: ExportWriter,
) -> Result<(), ExportError> {
    let disconnection = writer.disconnection();
    tokio::select! {
        written = write_sections(&pool, &export, &mut writer) => written?,
        () = disconnection => return Err(SendError::Disconnected.into()),
    }
    drop(export.running);
    writer.finish().await?;
    Ok(())
}

async fn write_sections(
    pool: &PgPool,
    export: &AccountExport,
    writer: &mut ExportWriter,
) -> Result<(), ExportError> {
    let id = export.id;
    writer.push_raw("{\"format\":");
    writer.push_value(&FORMAT)?;
    write_member(writer, "version", VERSION).await?;
    write_member(writer, "exported_at", &export.exported_at).await?;
    write_member(writer, "account", &export.account).await?;
    write_member(writer, "profile", find_exported_profile(pool, id).await?).await?;
    let document = find_exported_profile_document(pool, id).await?;
    write_member(writer, "profile_document", document).await?;

    write_list(writer, "roles", |after| {
        list_exported_roles(pool, id, after)
    })
    .await?;
    write_list(writer, "badges", |after| {
        list_exported_badges(pool, id, after)
    })
    .await?;
    write_list(writer, "sessions", |after| {
        list_exported_sessions(pool, id, after)
    })
    .await?;
    write_consents(pool, id, writer).await?;
    write_list(writer, "restrictions", |after| {
        list_exported_restrictions(pool, id, after)
    })
    .await?;
    let admission = find_exported_admission(pool, id).await?;
    write_member(writer, "admission", admission).await?;
    let invitation = find_exported_invitation(pool, id).await?;
    write_member(writer, "invitation", invitation).await?;
    write_list(writer, "bots", |after| list_exported_bots(pool, id, after)).await?;
    write_bot_consents(pool, id, writer).await?;
    write_list(writer, "bot_capability_requests", |after| {
        list_exported_bot_capability_requests(pool, id, after)
    })
    .await?;
    write_list(writer, "bot_capability_grants", |after| {
        list_exported_bot_capability_grants(pool, id, after)
    })
    .await?;
    write_list(writer, "bot_tokens", |after| {
        list_exported_bot_tokens(pool, id, after)
    })
    .await?;
    write_list(writer, "media", |after| {
        list_exported_media(pool, id, after)
    })
    .await?;
    write_list(writer, "revisions", |after| {
        list_exported_revisions(pool, id, after)
    })
    .await?;
    write_list(writer, "article_changes", |after| {
        list_exported_article_changes(pool, id, after)
    })
    .await?;
    write_list(writer, "drafts", |after| {
        read_exported_draft(pool, id, after)
    })
    .await?;
    write_list(writer, "comments", |after| {
        list_exported_comments(pool, id, after)
    })
    .await?;
    write_list(writer, "watchlist", |after| {
        list_exported_watches(pool, id, after)
    })
    .await?;

    let read_until = find_exported_read_marker(pool, id).await?;
    write_member(writer, "notifications_read_until", read_until).await?;

    writer.push_raw("}\n");
    writer.send_buffer().await?;
    Ok(())
}

async fn write_consents(
    pool: &PgPool,
    id: IdentityId,
    writer: &mut ExportWriter,
) -> Result<(), ExportError> {
    begin_member(writer, "licence_consents")?;
    writer.push_raw("[");
    let separator = write_entries(writer, "", |after| {
        list_exported_profile_consents(pool, id.as_uuid(), after)
    })
    .await?;
    write_entries(writer, separator, |after| {
        list_exported_article_consents(pool, id.as_uuid(), after)
    })
    .await?;
    writer.push_raw("]");
    Ok(())
}

async fn write_bot_consents(
    pool: &PgPool,
    id: IdentityId,
    writer: &mut ExportWriter,
) -> Result<(), ExportError> {
    begin_member(writer, "bot_licence_consents")?;
    writer.push_raw("[");
    let separator = write_entries(writer, "", |after| {
        list_exported_bot_profile_consents(pool, id.as_uuid(), after)
    })
    .await?;
    write_entries(writer, separator, |after| {
        list_exported_bot_article_consents(pool, id.as_uuid(), after)
    })
    .await?;
    writer.push_raw("]");
    Ok(())
}

fn begin_member(writer: &mut ExportWriter, name: &str) -> Result<(), ExportError> {
    writer.push_raw(",");
    writer.push_value(name)?;
    writer.push_raw(":");
    Ok(())
}

async fn write_member<T: Serialize>(
    writer: &mut ExportWriter,
    name: &str,
    value: T,
) -> Result<(), ExportError> {
    begin_member(writer, name)?;
    writer.push_value(&value)?;
    drop(value);
    writer.send_full_parts().await?;
    Ok(())
}

async fn write_list<T, C, Page>(
    writer: &mut ExportWriter,
    name: &str,
    read_page: impl Fn(Option<C>) -> Page,
) -> Result<(), ExportError>
where
    T: Serialize,
    Page: Future<Output = Result<ExportPage<T, C>, sqlx::Error>>,
{
    begin_member(writer, name)?;
    writer.push_raw("[");
    write_entries(writer, "", read_page).await?;
    writer.push_raw("]");
    Ok(())
}

async fn write_entries<T, C, Page>(
    writer: &mut ExportWriter,
    mut separator: &'static str,
    read_page: impl Fn(Option<C>) -> Page,
) -> Result<&'static str, ExportError>
where
    T: Serialize,
    Page: Future<Output = Result<ExportPage<T, C>, sqlx::Error>>,
{
    let mut after = None;
    loop {
        let page = read_page(after).await?;
        for entry in page.entries {
            writer.push_raw(separator);
            writer.push_value(&entry)?;
            drop(entry);
            separator = ",";
            writer.send_full_parts().await?;
        }
        after = page.next;
        if after.is_none() {
            return Ok(separator);
        }
    }
}

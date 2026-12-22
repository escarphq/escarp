// SPDX-License-Identifier: AGPL-3.0-only

use axum::{Router, extract::State, response::Response, routing::get};
use serde::Serialize;
use sqlx::PgPool;

use crate::{
    accounts::{
        CurrentSession, IdentityId, email_verification_backlog, password_reset_backlog,
        private_json,
    },
    articles::search_indexing_backlog,
    error::ApiError,
    media::{media_deletion_backlog, media_processing_backlog},
    moderation::utc_timestamp,
    permissions::{Permission, authorize},
    queues::{QueueBacklog, QueueState},
    redactions::{has_outstanding_entries, register_backlog},
    state::AppState,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/instance/status", get(show_system_status))
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum ComponentState {
    Ok,
    Disabled,
    Delayed,
    Failing,
    Unavailable,
    Mismatch,
    Outstanding,
}

impl From<QueueState> for ComponentState {
    fn from(state: QueueState) -> Self {
        match state {
            QueueState::Ok => Self::Ok,
            QueueState::Delayed => Self::Delayed,
            QueueState::Failing => Self::Failing,
        }
    }
}

#[derive(Serialize)]
struct DatabaseStatus {
    state: ComponentState,
}

#[derive(Serialize)]
struct SearchStatus {
    state: ComponentState,
    lag_seconds: Option<i64>,
}

#[derive(Serialize)]
struct RegisterStatus {
    state: ComponentState,
}

#[derive(Serialize)]
struct QueueStatus {
    name: &'static str,
    pending: Option<i64>,
    oldest_age_seconds: Option<i64>,
    state: ComponentState,
}

impl QueueStatus {
    fn new(name: &'static str, backlog: QueueBacklog) -> Self {
        Self {
            name,
            pending: Some(backlog.pending),
            oldest_age_seconds: backlog.overdue_whole_seconds(),
            state: backlog.state().into(),
        }
    }

    fn state_only(name: &'static str, backlog: Option<QueueBacklog>) -> Self {
        Self {
            name,
            pending: None,
            oldest_age_seconds: None,
            state: backlog.map_or(ComponentState::Disabled, |backlog| backlog.state().into()),
        }
    }
}

#[derive(Serialize)]
struct SystemStatus {
    checked_at: String,
    database: DatabaseStatus,
    search: SearchStatus,
    register: RegisterStatus,
    queues: Vec<QueueStatus>,
}

async fn show_system_status(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let status = read_system_status(&state, session.user_id).await?;
    Ok(private_json(status))
}

async fn read_system_status(
    state: &AppState,
    viewer: IdentityId,
) -> Result<SystemStatus, ApiError> {
    authorize(&state.db, viewer, &[Permission::SystemView]).await?;
    let db = &state.db;
    let checked_at = read_database_clock(db).await?;
    let (email_verification, password_reset) = if state.auth.delivers_email() {
        (
            Some(
                email_verification_backlog(db)
                    .await
                    .map_err(ApiError::internal)?,
            ),
            Some(
                password_reset_backlog(db)
                    .await
                    .map_err(ApiError::internal)?,
            ),
        )
    } else {
        (None, None)
    };
    let mut queues = vec![
        QueueStatus::state_only("email_verification", email_verification),
        QueueStatus::state_only("password_reset", password_reset),
        QueueStatus::new(
            "media_processing",
            media_processing_backlog(db)
                .await
                .map_err(ApiError::internal)?,
        ),
        QueueStatus::new(
            "media_deletion",
            media_deletion_backlog(db)
                .await
                .map_err(ApiError::internal)?,
        ),
    ];
    let search = if state.search.is_configured() {
        let backlog = search_indexing_backlog(db)
            .await
            .map_err(ApiError::internal)?;
        queues.push(QueueStatus::new("search_indexing", backlog));
        SearchStatus {
            state: backlog.state().into(),
            lag_seconds: backlog.overdue_whole_seconds(),
        }
    } else {
        SearchStatus {
            state: ComponentState::Disabled,
            lag_seconds: None,
        }
    };
    let register = if state.redaction_register.is_none() {
        ComponentState::Unavailable
    } else if state.register_mismatch.is_set() {
        ComponentState::Mismatch
    } else if has_outstanding_entries(db)
        .await
        .map_err(ApiError::internal)?
    {
        ComponentState::Outstanding
    } else {
        ComponentState::Ok
    };
    queues.push(QueueStatus::new(
        "redaction_register",
        register_backlog(db).await.map_err(ApiError::internal)?,
    ));
    Ok(SystemStatus {
        checked_at,
        database: DatabaseStatus {
            state: ComponentState::Ok,
        },
        search,
        register: RegisterStatus { state: register },
        queues,
    })
}

async fn read_database_clock(db: &PgPool) -> Result<String, ApiError> {
    sqlx::query_scalar(concat!("SELECT ", utc_timestamp!("now()")))
        .fetch_one(db)
        .await
        .map_err(ApiError::internal)
}

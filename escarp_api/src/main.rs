// SPDX-License-Identifier: AGPL-3.0-only

use std::{io, net::SocketAddr, process::ExitCode, sync::Arc};

use escarp_api::{
    accounts, app,
    articles::{self, IndexingSummary},
    config::Config,
    database, drafts,
    mail::{Mailer, MailerSetupError},
    media::{self, MediaState, MediaStorage, StorageSetupError},
    permissions::{GrantAdministratorError, grant_administrator},
    state::AppState,
    telemetry,
};
use sqlx::migrate::MigrateError;
use tokio::net::TcpListener;

const USAGE: &str = "usage: escarp_api [grant-administrator <username>]";

enum Command {
    Serve,
    GrantAdministrator { username: String },
}

impl Command {
    fn parse(arguments: &[String]) -> Option<Self> {
        match arguments {
            [] => Some(Self::Serve),
            [command, username] if command == "grant-administrator" => {
                Some(Self::GrantAdministrator {
                    username: username.clone(),
                })
            }
            _ => None,
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = Command::parse(&arguments) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };

    if let Err(error) = dotenvy::dotenv()
        && !error.not_found()
    {
        eprintln!("failed to load .env file: {error}");
        return ExitCode::FAILURE;
    }

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("invalid configuration: {error}");
            return ExitCode::FAILURE;
        }
    };

    if let Err(error) = telemetry::init_logging(config.log_format) {
        eprintln!("failed to initialize logging: {error}");
        return ExitCode::FAILURE;
    }

    let result = match command {
        Command::Serve => run(config).await,
        Command::GrantAdministrator { username } => {
            run_grant_administrator(config, &username).await
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "escarp_api stopped");
            ExitCode::FAILURE
        }
    }
}

#[derive(Debug, thiserror::Error)]
enum StartupError {
    #[error("failed to connect to database: {0}")]
    DatabaseConnection(#[source] sqlx::Error),
    #[error("failed to run database migrations: {0}")]
    Migration(#[source] MigrateError),
    #[error("failed to update the search index: {0}")]
    SearchIndex(#[source] sqlx::Error),
    #[error("failed to configure mail delivery: {0}")]
    Mail(#[source] MailerSetupError),
    #[error("failed to set up media storage: {0}")]
    MediaStorage(#[source] StorageSetupError),
    #[error("failed to bind listener: {0}")]
    Bind(#[source] io::Error),
    #[error("server error: {0}")]
    Serve(#[source] io::Error),
    #[error("failed to grant the administrator role: {0}")]
    GrantAdministrator(#[source] GrantAdministratorError),
}

async fn connect(config: &Config) -> Result<sqlx::PgPool, StartupError> {
    let db = database::connect_database(&config.database)
        .await
        .map_err(StartupError::DatabaseConnection)?;

    if config.database.run_migrations {
        database::run_migrations(&db)
            .await
            .map_err(StartupError::Migration)?;
        tracing::info!("database migrations applied");
    }
    Ok(db)
}

async fn update_search_index(db: &sqlx::PgPool) -> Result<(), StartupError> {
    let IndexingSummary {
        indexed,
        unreadable,
    } = articles::index_outdated_articles(db)
        .await
        .map_err(StartupError::SearchIndex)?;
    tracing::info!(indexed, unreadable, "search index is up to date");
    Ok(())
}

async fn run_grant_administrator(config: Config, username: &str) -> Result<(), StartupError> {
    let db = connect(&config).await?;
    let granted = grant_administrator(&db, username).await;
    db.close().await;
    let grant = granted.map_err(StartupError::GrantAdministrator)?;

    let added: Vec<&str> = grant
        .added_permissions
        .iter()
        .map(|permission| permission.key())
        .collect();
    println!(
        "the account holds the Administrator role ({}); role {}, permissions added: {}",
        if grant.newly_assigned {
            "newly assigned"
        } else {
            "already assigned"
        },
        if grant.role_created {
            "created"
        } else {
            "already existed"
        },
        if added.is_empty() {
            "none".to_owned()
        } else {
            added.join(", ")
        },
    );
    Ok(())
}

async fn run(config: Config) -> Result<(), StartupError> {
    let db = connect(&config).await?;
    update_search_index(&db).await?;

    let mailer = Mailer::from_config(&config.mail).map_err(StartupError::Mail)?;
    if mailer.is_none() {
        tracing::warn!("mail delivery is disabled; verification emails are not sent");
    }

    let cleanup = tokio::spawn(accounts::run_registration_cleanup(
        db.clone(),
        config.email_verification.cleanup_interval,
        config.email_verification.limit_window,
    ));

    let session_cleanup = tokio::spawn(accounts::run_session_cleanup(
        db.clone(),
        config.sessions.cleanup_interval,
    ));

    let media_storage =
        MediaStorage::from_config(&config.media_storage).map_err(StartupError::MediaStorage)?;
    let media_state = Arc::new(MediaState::new(media_storage, &config.media));
    let media_processing = tokio::spawn(media::run_media_processing(
        db.clone(),
        Arc::clone(&media_state),
    ));
    let media_cleanup = tokio::spawn(media::run_media_cleanup(
        db.clone(),
        Arc::clone(&media_state),
    ));

    let draft_cleanup = tokio::spawn(drafts::run_draft_cleanup(db.clone()));

    let listener = TcpListener::bind(config.bind_address)
        .await
        .map_err(StartupError::Bind)?;
    tracing::info!(address = %config.bind_address, "escarp_api listening");

    let state = AppState::new(
        db.clone(),
        &config.registration,
        &config.email_verification,
        &config.sessions,
        &config.articles,
        config.trusted_proxies,
        mailer,
    )
    .with_drafts(&config.drafts)
    .with_media(media_state);
    let router = app::build_router(state);
    let served = axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .map_err(StartupError::Serve);

    cleanup.abort();
    session_cleanup.abort();
    media_processing.abort();
    media_cleanup.abort();
    draft_cleanup.abort();
    db.close().await;
    served
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "failed to listen for ctrl-c");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => tracing::error!(%error, "failed to listen for SIGTERM"),
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }

    tracing::info!("shutdown signal received");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn parses_commands() {
        assert!(matches!(Command::parse(&[]), Some(Command::Serve)));
        assert!(matches!(
            Command::parse(&arguments(&["grant-administrator", "alice"])),
            Some(Command::GrantAdministrator { username }) if username == "alice"
        ));
        assert!(Command::parse(&arguments(&["grant-administrator"])).is_none());
        assert!(Command::parse(&arguments(&["grant-administrator", "alice", "bob"])).is_none());
        assert!(Command::parse(&arguments(&["serve"])).is_none());
    }
}

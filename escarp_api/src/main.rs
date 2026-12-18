// SPDX-License-Identifier: AGPL-3.0-only

use std::{io, net::SocketAddr, process::ExitCode};

use escarp_api::{
    accounts, app,
    config::Config,
    database,
    mail::{Mailer, MailerSetupError},
    state::AppState,
    telemetry,
};
use sqlx::migrate::MigrateError;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> ExitCode {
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

    match run(config).await {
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
    #[error("failed to configure mail delivery: {0}")]
    Mail(#[source] MailerSetupError),
    #[error("failed to bind listener: {0}")]
    Bind(#[source] io::Error),
    #[error("server error: {0}")]
    Serve(#[source] io::Error),
}

async fn run(config: Config) -> Result<(), StartupError> {
    let db = database::connect_database(&config.database)
        .await
        .map_err(StartupError::DatabaseConnection)?;

    if config.database.run_migrations {
        database::run_migrations(&db)
            .await
            .map_err(StartupError::Migration)?;
        tracing::info!("database migrations applied");
    }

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

    let listener = TcpListener::bind(config.bind_address)
        .await
        .map_err(StartupError::Bind)?;
    tracing::info!(address = %config.bind_address, "escarp_api listening");

    let state = AppState::new(
        db.clone(),
        &config.registration,
        &config.email_verification,
        &config.sessions,
        config.trusted_proxies,
        mailer,
    );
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

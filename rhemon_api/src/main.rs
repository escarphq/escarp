// SPDX-License-Identifier: AGPL-3.0-only

mod instance_commands;

use std::{io, process::ExitCode, sync::Arc, time::Duration};

use instance_commands::{InstanceCommand, InstanceCommandError};
use rhemon_api::database::{MigrationStateError, RuntimeRoleError};
use rhemon_api::{
    accounts::{
        self, BotSettings, OperatorPasswordResetError, OperatorVerification, VerifyAccountError,
        issue_password_reset_by_operator, verify_account_by_operator,
    },
    app,
    articles::{
        SearchEngineSetupError, SearchIndexingError, SearchState, rebuild_article_previews,
        rebuild_search_index, run_search_indexing,
    },
    background_tasks::BackgroundTasks,
    config::{Config, ConfigError, EmailVerificationConfig},
    database,
    document_reads::DocumentReads,
    drafts,
    instance::awaits_admission,
    mail::{Mailer, MailerSetupError},
    media::{self, MediaState, MediaStorage, StorageSetupError},
    permissions::{GrantAdministratorError, grant_administrator},
    redactions::{
        CaseCheckError, InitRegisterError, OutstandingRemovalsError, QueueRemovalsError,
        RedactionRegister, RegisterCheckError, RegisterMismatch, RegisterSetupError, ReplayError,
        check_outstanding_removals, check_redaction_case, check_redaction_register,
        init_redaction_register, reapply_redactions, register_unregistered_removals,
        run_redaction_register_delivery, stop_after_grace, watch_redaction_register,
    },
    server,
    state::AppState,
    telemetry,
};
use sqlx::migrate::MigrateError;
use tokio::net::TcpListener;

const FAILURE_SHUTDOWN_GRACE: Duration = Duration::from_secs(30);
const FAILURE_EXIT_CODE: i32 = 1;

const USAGE: &str = "usage: rhemon_api [migrate | grant-administrator <username> | \
    verify-account <username> | issue-password-reset <username> | \
    rebuild-search-index | rebuild-article-previews | init-redaction-register [--actor <username>] [--no-previous-register] | \
    reapply-redactions --actor <username> | check-redaction-case <case_reference> | \
    show-instance-access | configure-instance-access [--access private|public] \
    [--registration closed|invitation-only|open] | admit-account <username> | \
    admit-verified-accounts | withdraw-admission <username> | \
    create-invitation [--email <address>] [--expires-in-days <n>] [--note <text>] | \
    list-invitations [--status <status>] | revoke-invitation <id>]";

enum Command {
    Serve,
    Migrate,
    GrantAdministrator {
        username: String,
    },
    VerifyAccount {
        username: String,
    },
    IssuePasswordReset {
        username: String,
    },
    RebuildSearchIndex,
    RebuildArticlePreviews,
    InitRedactionRegister {
        actor: Option<String>,
        no_previous_register: bool,
    },
    ReapplyRedactions {
        actor: Option<String>,
    },
    CheckRedactionCase {
        case_reference: String,
    },
    Instance(InstanceCommand),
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
            [command, username] if command == "verify-account" => Some(Self::VerifyAccount {
                username: username.clone(),
            }),
            [command, username] if command == "issue-password-reset" => {
                Some(Self::IssuePasswordReset {
                    username: username.clone(),
                })
            }
            [command] if command == "migrate" => Some(Self::Migrate),
            [command] if command == "rebuild-search-index" => Some(Self::RebuildSearchIndex),
            [command] if command == "rebuild-article-previews" => {
                Some(Self::RebuildArticlePreviews)
            }
            [command, options @ ..] if command == "init-redaction-register" => {
                Self::parse_init_options(options)
            }
            [command] if command == "reapply-redactions" => {
                Some(Self::ReapplyRedactions { actor: None })
            }
            [command, flag, actor] if command == "reapply-redactions" && flag == "--actor" => {
                Some(Self::ReapplyRedactions {
                    actor: Some(actor.clone()),
                })
            }
            [command, case_reference] if command == "check-redaction-case" => {
                Some(Self::CheckRedactionCase {
                    case_reference: case_reference.clone(),
                })
            }
            _ => None,
        }
    }

    fn parse_init_options(options: &[String]) -> Option<Self> {
        let mut actor = None;
        let mut no_previous_register = false;
        let mut remaining = options.iter();
        while let Some(option) = remaining.next() {
            match option.as_str() {
                "--actor" if actor.is_none() => actor = Some(remaining.next()?.clone()),
                "--no-previous-register" if !no_previous_register => no_previous_register = true,
                _ => return None,
            }
        }
        Some(Self::InitRedactionRegister {
            actor,
            no_previous_register,
        })
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let command = match InstanceCommand::parse(&arguments) {
        Some(Ok(command)) => Some(Command::Instance(command)),
        Some(Err(error)) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
        None => Command::parse(&arguments),
    };
    let Some(command) = command else {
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
        Command::Migrate => run_migrate(config).await,
        Command::GrantAdministrator { username } => {
            run_grant_administrator(config, &username).await
        }
        Command::VerifyAccount { username } => run_verify_account(config, &username).await,
        Command::IssuePasswordReset { username } => {
            run_issue_password_reset(config, &username).await
        }
        Command::RebuildSearchIndex => run_rebuild_search_index(config).await,
        Command::RebuildArticlePreviews => run_rebuild_article_previews(config).await,
        Command::InitRedactionRegister {
            actor,
            no_previous_register,
        } => run_init_redaction_register(config, actor.as_deref(), no_previous_register).await,
        Command::ReapplyRedactions { actor } => {
            run_reapply_redactions(config, actor.as_deref()).await
        }
        Command::CheckRedactionCase { case_reference } => {
            run_check_redaction_case(config, &case_reference).await
        }
        Command::Instance(command) => run_instance_command(config, command).await,
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "rhemon_api stopped");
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
    #[error("{0}")]
    Configuration(#[source] ConfigError),
    #[error(
        "RHEMON_DATABASE_RUN_MIGRATIONS must be false outside local development; the runtime \
         role cannot migrate, run `rhemon_api migrate` with the owner role instead"
    )]
    MigrationsRequestedOutsideLocalDevelopment,
    #[error(
        "the database role of DATABASE_URL has too many privileges ({0}); use a separate \
         runtime role and run `rhemon_api migrate` with the owner role"
    )]
    UnrestrictedRuntimeRole(String),
    #[error("failed to inspect the database role: {0}")]
    RoleInspection(#[source] sqlx::Error),
    #[error("{0}; run `rhemon_api migrate` with the owner role before starting")]
    MigrationsNotApplied(#[source] MigrationStateError),
    #[error("failed to set up the runtime role: {0}")]
    RuntimeRole(#[source] RuntimeRoleError),
    #[error("failed to configure mail delivery: {0}")]
    Mail(#[source] MailerSetupError),
    #[error("failed to set up media storage: {0}")]
    MediaStorage(#[source] StorageSetupError),
    #[error("failed to set up the search provider: {0}")]
    Search(#[source] SearchEngineSetupError),
    #[error("failed to request a new search index: {0}")]
    RebuildSearchIndex(#[source] SearchIndexingError),
    #[error("failed to rebuild article previews: {0}")]
    RebuildArticlePreviews(#[source] sqlx::Error),
    #[error("failed to verify the account: {0}")]
    VerifyAccount(#[source] VerifyAccountError),
    #[error("failed to issue a password reset: {0}")]
    IssuePasswordReset(#[source] OperatorPasswordResetError),
    #[error("failed to set up the takedown register: {0}")]
    RedactionRegister(#[source] RegisterSetupError),
    #[error("{0}")]
    RedactionRegisterCheck(#[source] RegisterCheckError),
    #[error(
        "the takedown register no longer matches the database; the server stopped to avoid \
         serving removed content. After a restore, configure the original takedown register"
    )]
    RedactionRegisterMismatch,
    #[error("the background task \"{0}\" stopped; the server shut down")]
    BackgroundTaskStopped(&'static str),
    #[error("{0}")]
    OutstandingRemovals(#[source] OutstandingRemovalsError),
    #[error("failed to queue removals for the takedown register: {0}")]
    QueueRemovals(#[source] QueueRemovalsError),
    #[error("failed to initialize the takedown register: {0}")]
    InitRedactionRegister(#[source] InitRegisterError),
    #[error("failed to reapply redactions: {0}")]
    ReapplyRedactions(#[source] ReplayError),
    #[error("failed to check the redaction case: {0}")]
    CheckRedactionCase(#[source] CaseCheckError),
    #[error("RHEMON_REDACTION_REGISTER_STORAGE must be set for this command")]
    RedactionRegisterRequired,
    #[error("failed to bind listener: {0}")]
    Bind(#[source] io::Error),
    #[error("failed to grant the administrator role: {0}")]
    GrantAdministrator(#[source] GrantAdministratorError),
    #[error("{0}")]
    Instance(#[source] InstanceCommandError),
}

async fn connect(config: &Config) -> Result<sqlx::PgPool, StartupError> {
    let settings = &config.database;
    if settings.run_migrations && !settings.local_development {
        return Err(StartupError::MigrationsRequestedOutsideLocalDevelopment);
    }
    let db = database::connect_database(settings)
        .await
        .map_err(StartupError::DatabaseConnection)?;

    if settings.run_migrations {
        database::run_migrations(&db)
            .await
            .map_err(StartupError::Migration)?;
        tracing::info!("database migrations applied");
    }
    if let Err(error) = verify_runtime_database(&db, settings.local_development).await {
        db.close().await;
        return Err(error);
    }
    Ok(db)
}

async fn verify_runtime_database(
    db: &sqlx::PgPool,
    local_development: bool,
) -> Result<(), StartupError> {
    let assessment = database::assess_current_role(db)
        .await
        .map_err(StartupError::RoleInspection)?;
    if !assessment.is_restricted() {
        let concerns = assessment.describe();
        if !local_development {
            return Err(StartupError::UnrestrictedRuntimeRole(concerns));
        }
        tracing::warn!(%concerns, "the database role has more privileges than the API needs");
    }
    if let Err(error) = database::verify_migrations_applied(db).await {
        if !local_development {
            return Err(StartupError::MigrationsNotApplied(error));
        }
        tracing::warn!(%error, "database migrations are not fully applied");
    }
    Ok(())
}

async fn run_migrate(config: Config) -> Result<(), StartupError> {
    let settings = &config.database;
    let url = settings
        .migration_url()
        .map_err(StartupError::Configuration)?;
    let db = database::connect_url(settings, url)
        .await
        .map_err(StartupError::DatabaseConnection)?;
    let result = migrate_and_grant(&db, settings.runtime_role.as_deref()).await;
    db.close().await;
    result
}

async fn migrate_and_grant(
    db: &sqlx::PgPool,
    runtime_role: Option<&str>,
) -> Result<(), StartupError> {
    database::run_migrations(db)
        .await
        .map_err(StartupError::Migration)?;
    tracing::info!("database migrations applied");
    match runtime_role {
        Some(role) => {
            database::grant_runtime_privileges(db, role)
                .await
                .map_err(StartupError::RuntimeRole)?;
            tracing::info!("runtime privileges granted");
        }
        None => tracing::warn!(
            "RHEMON_DATABASE_RUNTIME_ROLE is not set; no runtime privileges were granted"
        ),
    }
    Ok(())
}

async fn run_grant_administrator(config: Config, username: &str) -> Result<(), StartupError> {
    let db = connect(&config).await?;
    let granted = grant_administrator(&db, username).await;
    let awaits_admission = match &granted {
        Ok(_) => awaits_admission(&db, username).await,
        Err(_) => Ok(false),
    };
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
    match awaits_admission {
        Ok(true) => println!(
            "the instance is private and the account is not admitted; run \
             `rhemon_api admit-account {username}` so that it can use the instance"
        ),
        Ok(false) => {}
        Err(error) => tracing::warn!(%error, "failed to check whether the account is admitted"),
    }
    Ok(())
}

async fn run_instance_command(
    config: Config,
    command: InstanceCommand,
) -> Result<(), StartupError> {
    let db = connect(&config).await?;
    let result = command
        .run(&db, &config.email_verification.public_app_url)
        .await;
    db.close().await;
    result.map_err(StartupError::Instance)
}

async fn run_rebuild_search_index(config: Config) -> Result<(), StartupError> {
    let search = SearchState::new(&config.search).map_err(StartupError::Search)?;
    let db = connect(&config).await?;
    let requested = rebuild_search_index(&db, &search).await;
    db.close().await;
    requested.map_err(StartupError::RebuildSearchIndex)?;
    println!("a running server builds the new search index in the background");
    Ok(())
}

async fn run_rebuild_article_previews(config: Config) -> Result<(), StartupError> {
    let db = connect(&config).await?;
    let rebuilt = rebuild_article_previews(&db).await;
    db.close().await;
    let rebuilt = rebuilt.map_err(StartupError::RebuildArticlePreviews)?;
    println!(
        "updated {} article previews; {} articles could not be read",
        rebuilt.updated, rebuilt.unreadable
    );
    Ok(())
}

async fn run_verify_account(config: Config, username: &str) -> Result<(), StartupError> {
    let db = connect(&config).await?;
    let verified = verify_account_by_operator(&db, username).await;
    db.close().await;
    match verified.map_err(StartupError::VerifyAccount)? {
        OperatorVerification::Verified => println!("the account {username} is now verified"),
        OperatorVerification::AlreadyVerified => {
            println!("the account {username} was already verified; nothing changed");
        }
    }
    Ok(())
}

async fn run_issue_password_reset(config: Config, username: &str) -> Result<(), StartupError> {
    let db = connect(&config).await?;
    let issued =
        issue_password_reset_by_operator(&db, username, &config.email_verification.public_app_url)
            .await;
    db.close().await;
    let issued = issued.map_err(StartupError::IssuePasswordReset)?;
    println!(
        "password reset link for {username}, usable once until {}:\n{}\n\
         every session of the account was signed out and earlier reset links stopped \
         working. Give the link only to the account holder, through a channel you trust.",
        issued.expires_at_utc,
        issued.link()
    );
    Ok(())
}

fn build_register(config: &Config) -> Result<Option<Arc<RedactionRegister>>, StartupError> {
    config
        .redaction_register
        .as_ref()
        .map(|register| RedactionRegister::from_config(register).map(Arc::new))
        .transpose()
        .map_err(StartupError::RedactionRegister)
}

async fn run_init_redaction_register(
    config: Config,
    actor: Option<&str>,
    no_previous_register: bool,
) -> Result<(), StartupError> {
    let register = build_register(&config)?;
    let db = connect(&config).await?;
    let result =
        init_redaction_register(&db, register.as_deref(), actor, no_previous_register).await;
    db.close().await;
    let report = result.map_err(StartupError::InitRedactionRegister)?;
    println!("{report}");
    Ok(())
}

async fn run_reapply_redactions(config: Config, actor: Option<&str>) -> Result<(), StartupError> {
    let register = build_register(&config)?.ok_or(StartupError::RedactionRegisterRequired)?;
    let owner_url = config
        .database
        .migration_url()
        .map_err(StartupError::Configuration)?;
    let owner = database::connect_url(&config.database, owner_url)
        .await
        .map_err(StartupError::DatabaseConnection)?;
    let migrated = migrate_and_grant(&owner, config.database.runtime_role.as_deref()).await;
    owner.close().await;
    migrated?;
    let db = connect(&config).await?;
    let reads = DocumentReads::new(config.document_reads.memory_bytes);
    let result = reapply_redactions(&db, &register, &reads, actor).await;
    db.close().await;
    let report = result.map_err(StartupError::ReapplyRedactions)?;
    print!("{report}");
    Ok(())
}

async fn run_check_redaction_case(
    config: Config,
    case_reference: &str,
) -> Result<(), StartupError> {
    let db = connect(&config).await?;
    let reads = DocumentReads::new(config.document_reads.memory_bytes);
    let result = check_redaction_case(&db, &reads, case_reference).await;
    db.close().await;
    let report = result.map_err(StartupError::CheckRedactionCase)?;
    print!("{report}");
    Ok(())
}

async fn run(config: Config) -> Result<(), StartupError> {
    let media_storage =
        MediaStorage::from_config(&config.media_storage).map_err(StartupError::MediaStorage)?;
    let redaction_register = build_register(&config)?;
    let db = connect(&config).await?;
    if let Err(error) = check_redaction_register(&db, redaction_register.as_deref()).await {
        db.close().await;
        return Err(StartupError::RedactionRegisterCheck(error));
    }
    if let Err(error) = check_outstanding_removals(&db).await {
        db.close().await;
        return Err(StartupError::OutstandingRemovals(error));
    }
    if let Some(register) = redaction_register.as_deref() {
        match register_unregistered_removals(&db, register).await {
            Ok(0) => {}
            Ok(queued) => tracing::info!(queued, "queued removals for the takedown register"),
            Err(error) => {
                db.close().await;
                return Err(StartupError::QueueRemovals(error));
            }
        }
    }

    let mailer = Mailer::from_config(&config.mail).map_err(StartupError::Mail)?;
    if mailer.is_none() {
        tracing::warn!(
            "mail delivery is disabled; verification and password reset emails are not sent"
        );
    }

    let media_state = Arc::new(MediaState::new(media_storage, &config.media));

    if config.reports.encryption_key.is_none() {
        tracing::warn!("the report form is disabled; RHEMON_REPORT_ENCRYPTION_KEY is not set");
    }

    let search = Arc::new(SearchState::new(&config.search).map_err(StartupError::Search)?);
    if !search.is_configured() {
        tracing::warn!("search is disabled; no search provider is configured");
    }

    let bots = BotSettings::new(&config.bots, config.articles.document_write_concurrency);
    if !bots.accepts_document_writes() {
        tracing::warn!(
            "bots cannot write documents; RHEMON_ARTICLE_DOCUMENT_WRITE_CONCURRENCY is below 2"
        );
    }

    let listener = TcpListener::bind(config.bind_address)
        .await
        .map_err(StartupError::Bind)?;
    tracing::info!(address = %config.bind_address, "rhemon_api listening");

    let state = AppState::new(
        db.clone(),
        &config.registration,
        &config.email_verification,
        &config.sessions,
        &config.articles,
        config.trusted_proxies,
        mailer,
    )
    .with_document_reads(Arc::new(DocumentReads::new(
        config.document_reads.memory_bytes,
    )))
    .with_bots(bots)
    .with_drafts(&config.drafts)
    .with_media(Arc::clone(&media_state))
    .with_search(Arc::clone(&search))
    .with_reports(&config.reports);
    let tasks = state.background_tasks().clone();
    spawn_background_tasks(
        &tasks,
        &config.email_verification,
        config.sessions.cleanup_interval,
        &db,
        &media_state,
        &search,
        redaction_register.as_ref(),
    );
    let register_mismatch = RegisterMismatch::default();
    let state = state.with_register_mismatch(register_mismatch.clone());
    let state = match &redaction_register {
        Some(register) => state.with_redaction_register(Arc::clone(register)),
        None => state,
    };
    let register_monitor = async {
        match &redaction_register {
            Some(register) => {
                watch_redaction_register(
                    db.clone(),
                    Arc::clone(register),
                    register_mismatch.clone(),
                )
                .await
            }
            None => std::future::pending().await,
        }
    };
    let router = app::build_router(state);
    let shutdown = async {
        tokio::select! {
            () = shutdown_signal() => {}
            () = register_monitor => {
                tokio::spawn(stop_after_grace(FAILURE_SHUTDOWN_GRACE, || {
                    std::process::exit(FAILURE_EXIT_CODE)
                }));
            }
            _ = tasks.supervise() => {
                tokio::spawn(stop_after_grace(FAILURE_SHUTDOWN_GRACE, || {
                    std::process::exit(FAILURE_EXIT_CODE)
                }));
            }
        }
    };
    server::serve(listener, router, shutdown).await;

    tasks.abort_all();
    db.close().await;
    if register_mismatch.is_set() {
        return Err(StartupError::RedactionRegisterMismatch);
    }
    if let Some(task) = tasks.stopped_task() {
        return Err(StartupError::BackgroundTaskStopped(task));
    }
    Ok(())
}

fn spawn_background_tasks(
    tasks: &BackgroundTasks,
    email_verification: &EmailVerificationConfig,
    session_cleanup_interval: Duration,
    db: &sqlx::PgPool,
    media_state: &Arc<MediaState>,
    search: &Arc<SearchState>,
    redaction_register: Option<&Arc<RedactionRegister>>,
) {
    tasks.spawn(
        "registration cleanup",
        accounts::run_registration_cleanup(
            db.clone(),
            email_verification.cleanup_interval,
            email_verification.limit_window,
        ),
    );
    tasks.spawn(
        "password reset cleanup",
        accounts::run_password_reset_cleanup(
            db.clone(),
            email_verification.cleanup_interval,
            email_verification.limit_window,
        ),
    );
    tasks.spawn(
        "session cleanup",
        accounts::run_session_cleanup(db.clone(), session_cleanup_interval),
    );
    tasks.spawn(
        "media processing",
        media::run_media_processing(db.clone(), Arc::clone(media_state)),
    );
    tasks.spawn(
        "media cleanup",
        media::run_media_cleanup(db.clone(), Arc::clone(media_state)),
    );
    tasks.spawn("draft cleanup", drafts::run_draft_cleanup(db.clone()));
    if search.is_configured() {
        tasks.spawn(
            "search indexing",
            run_search_indexing(db.clone(), Arc::clone(search)),
        );
    }
    if let Some(register) = redaction_register {
        tasks.spawn(
            "takedown register delivery",
            run_redaction_register_delivery(db.clone(), Arc::clone(register)),
        );
    }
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
        assert!(matches!(
            Command::parse(&arguments(&["migrate"])),
            Some(Command::Migrate)
        ));
        assert!(Command::parse(&arguments(&["migrate", "now"])).is_none());
        assert!(matches!(
            Command::parse(&arguments(&["rebuild-search-index"])),
            Some(Command::RebuildSearchIndex)
        ));
        assert!(Command::parse(&arguments(&["rebuild-search-index", "now"])).is_none());
        assert!(matches!(
            Command::parse(&arguments(&["rebuild-article-previews"])),
            Some(Command::RebuildArticlePreviews)
        ));
        assert!(Command::parse(&arguments(&["rebuild-article-previews", "all"])).is_none());
        assert!(matches!(
            Command::parse(&arguments(&["verify-account", "alice"])),
            Some(Command::VerifyAccount { username }) if username == "alice"
        ));
        assert!(Command::parse(&arguments(&["verify-account"])).is_none());
        assert!(matches!(
            Command::parse(&arguments(&["issue-password-reset", "alice"])),
            Some(Command::IssuePasswordReset { username }) if username == "alice"
        ));
        assert!(Command::parse(&arguments(&["issue-password-reset", "alice", "secret"])).is_none());
        assert!(Command::parse(&arguments(&["grant-administrator"])).is_none());
        assert!(Command::parse(&arguments(&["grant-administrator", "alice", "bob"])).is_none());
        assert!(Command::parse(&arguments(&["serve"])).is_none());
        assert!(matches!(
            Command::parse(&arguments(&["init-redaction-register", "--actor", "ops"])),
            Some(Command::InitRedactionRegister { actor: Some(actor), no_previous_register: false }) if actor == "ops"
        ));
        assert!(matches!(
            Command::parse(&arguments(&["reapply-redactions", "--actor", "ops"])),
            Some(Command::ReapplyRedactions { actor: Some(actor) }) if actor == "ops"
        ));
        assert!(matches!(
            Command::parse(&arguments(&["init-redaction-register"])),
            Some(Command::InitRedactionRegister {
                actor: None,
                no_previous_register: false
            })
        ));
        assert!(matches!(
            Command::parse(&arguments(&[
                "init-redaction-register",
                "--no-previous-register",
                "--actor",
                "ops"
            ])),
            Some(Command::InitRedactionRegister {
                actor: Some(_),
                no_previous_register: true
            })
        ));
        assert!(Command::parse(&arguments(&["init-redaction-register", "--actor"])).is_none());
        assert!(
            Command::parse(&arguments(&[
                "init-redaction-register",
                "--no-previous-register",
                "--no-previous-register"
            ]))
            .is_none()
        );
        assert!(matches!(
            Command::parse(&arguments(&["reapply-redactions"])),
            Some(Command::ReapplyRedactions { actor: None })
        ));
        assert!(matches!(
            Command::parse(&arguments(&["check-redaction-case", "T-1"])),
            Some(Command::CheckRedactionCase { case_reference }) if case_reference == "T-1"
        ));
        assert!(Command::parse(&arguments(&["reapply-redactions", "ops"])).is_none());
    }
}

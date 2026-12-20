// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use sqlx::PgPool;

use super::{
    SearchEngineError, SearchIndexingError, SearchState,
    changes::deliver_articles,
    index_repository::{self, SearchIndexRow},
    opensearch::OpenSearch,
    pace::pause_as_long_as_since,
    repository,
    verification::{Verification, finds_most_samples, follows_other_history, verify_index},
};

const ARTICLES_PER_BATCH: i64 = 500;
const LEASE: Duration = Duration::from_secs(60);
const RETIRED_INDEX_GRACE_PERIOD: Duration = Duration::from_secs(600);
const MAX_FAILED_BUILD_STEPS: i32 = 5;

struct OtherHistory {
    highest_version: i64,
    includes_newest: bool,
}

pub async fn rebuild_search_index(
    db: &PgPool,
    search: &SearchState,
) -> Result<(), SearchIndexingError> {
    let engine = search.engine()?;
    let indexes = index_repository::list_indexes(db).await?;
    let active = find_usable_index(engine, &indexes);
    start_new_index(db, engine, indexes.first(), active).await
}

pub async fn maintain_search_index(
    db: &PgPool,
    search: &SearchState,
) -> Result<bool, SearchIndexingError> {
    let engine = search.engine()?;
    delete_retired_indexes(db, engine).await?;
    let indexes = index_repository::list_indexes(db).await?;
    let active = find_usable_index(engine, &indexes);
    if !search.is_index_verified() {
        let history = find_other_history(db, engine, &indexes).await?;
        let is_other_history = history.is_some();
        if let Some(history) = history {
            leave_other_history(db, engine, &indexes, history).await?;
        }
        report_unknown_indexes(db, engine).await?;
        search.mark_index_verified();
        if is_other_history {
            return Ok(true);
        }
    }
    let Some(newest) = indexes.first() else {
        start_new_index(db, engine, None, None).await?;
        return Ok(true);
    };
    if engine.is_newer(&newest.handle) {
        tracing::warn!(
            index = newest.handle.name,
            "a newer version of the server manages the search index"
        );
        return Ok(false);
    }
    let active = match active {
        Some(active) => match engine.has_index(&active.handle.name).await {
            Ok(true) => Some(active),
            Ok(false) => {
                tracing::warn!(index = active.handle.name, "the search index is missing");
                index_repository::retire_active_index(db, &active.handle.name).await?;
                return Ok(true);
            }
            Err(SearchEngineError::Failed { .. }) if !engine.owns(&active.handle) => None,
            Err(error) => return Err(error.into()),
        },
        None => None,
    };
    if !engine.owns(&newest.handle) && engine.supports(&newest.handle) && newest.is_in_recent_use {
        tracing::warn!(
            index = newest.handle.name,
            "a server with another index prefix manages the search index"
        );
        return Ok(false);
    }
    if !engine.is_current(&newest.handle) {
        return replace_index(db, engine, newest, active).await;
    }
    if newest.is_building {
        build_next_step(db, engine, newest, active).await
    } else {
        check_active_index(db, search, engine, &indexes, newest).await
    }
}

fn find_usable_index<'a>(
    engine: &OpenSearch,
    indexes: &'a [SearchIndexRow],
) -> Option<&'a SearchIndexRow> {
    indexes
        .iter()
        .find(|index| !index.is_building && engine.supports(&index.handle))
}

async fn delete_retired_indexes(
    db: &PgPool,
    engine: &OpenSearch,
) -> Result<(), SearchIndexingError> {
    let indexes = index_repository::list_deletable_indexes(db, RETIRED_INDEX_GRACE_PERIOD).await?;
    for index in indexes {
        let name = &index.handle.name;
        if engine.owns(&index.handle) {
            if let Err(error) = engine.delete_index(name).await {
                tracing::warn!(%error, index = name, "failed to delete a retired search index");
                continue;
            }
        } else if !index.is_abandoned {
            continue;
        }
        index_repository::forget_index(db, name).await?;
    }
    Ok(())
}

async fn report_unknown_indexes(db: &PgPool, engine: &OpenSearch) -> Result<(), sqlx::Error> {
    let names = match engine.list_index_names().await {
        Ok(names) => names,
        Err(error) => {
            tracing::info!(%error, "the search engine does not list its indexes");
            return Ok(());
        }
    };
    let known: HashSet<String> = index_repository::list_known_names(db)
        .await?
        .into_iter()
        .collect();
    for index in names.iter().filter(|name| !known.contains(*name)) {
        tracing::warn!(
            index,
            "the search engine holds an index this database does not know; delete it if no other \
             installation uses it"
        );
    }
    Ok(())
}

async fn find_other_history(
    db: &PgPool,
    engine: &OpenSearch,
    indexes: &[SearchIndexRow],
) -> Result<Option<OtherHistory>, SearchIndexingError> {
    let mut highest_versions = Vec::new();
    for (position, index) in indexes.iter().enumerate() {
        if !engine.supports(&index.handle) {
            continue;
        }
        match engine.find_highest_version(&index.handle.name).await {
            Ok(version) => highest_versions.push((position, version)),
            Err(SearchEngineError::MissingIndex) => {}
            Err(error) if index.is_building || !engine.owns(&index.handle) => {
                tracing::warn!(
                    %error,
                    index = index.handle.name,
                    "a search index cannot be read"
                );
            }
            Err(error) => return Err(error.into()),
        }
    }
    let last_version = repository::find_last_search_version(db).await?;
    highest_versions.retain(|(_, version)| *version > last_version);
    let highest_version = highest_versions.iter().map(|(_, version)| *version).max();
    Ok(highest_version.map(|highest_version| OtherHistory {
        highest_version,
        includes_newest: highest_versions.iter().any(|(position, _)| *position == 0),
    }))
}

async fn leave_other_history(
    db: &PgPool,
    engine: &OpenSearch,
    indexes: &[SearchIndexRow],
    history: OtherHistory,
) -> Result<(), SearchIndexingError> {
    tracing::warn!("the search index contains changes that the database does not know");
    repository::skip_search_versions(db, history.highest_version).await?;
    if let Some(newest) = indexes.first()
        && engine.owns(&newest.handle)
        && !engine.is_newer(&newest.handle)
        && (history.includes_newest || !newest.is_building)
    {
        let active = find_usable_index(engine, indexes);
        start_or_postpone_index(db, engine, newest, active).await?;
    }
    Ok(())
}

async fn replace_index(
    db: &PgPool,
    engine: &OpenSearch,
    newest: &SearchIndexRow,
    active: Option<&SearchIndexRow>,
) -> Result<bool, SearchIndexingError> {
    if active.is_some_and(|active| !active.is_due) {
        return Ok(false);
    }
    start_or_postpone_index(db, engine, newest, active).await
}

async fn start_or_postpone_index(
    db: &PgPool,
    engine: &OpenSearch,
    newest: &SearchIndexRow,
    active: Option<&SearchIndexRow>,
) -> Result<bool, SearchIndexingError> {
    match start_new_index(db, engine, Some(newest), active).await {
        Ok(()) => Ok(true),
        Err(SearchIndexingError::Engine(error)) if active.is_some() => {
            tracing::error!(%error, "a new search index is postponed; the current one stays active");
            index_repository::postpone_replacement(db).await?;
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

async fn start_new_index(
    db: &PgPool,
    engine: &OpenSearch,
    newest: Option<&SearchIndexRow>,
    active: Option<&SearchIndexRow>,
) -> Result<(), SearchIndexingError> {
    if let Some(active) = active {
        match engine.ensure_space_for_copy(&active.handle.name).await {
            Ok(()) | Err(SearchEngineError::MissingIndex) => {}
            Err(error) => return Err(error.into()),
        }
    }
    let name = engine.generate_index_name();
    if let Err(error) = engine.create_index(&name).await {
        if let Err(error) = engine.delete_index(&name).await {
            tracing::warn!(%error, index = name, "a failed search index may still exist");
        }
        return Err(error.into());
    }
    let newest = newest.map(|index| index.handle.name.as_str());
    if index_repository::start_index(db, newest, &name, &engine.current_structure()).await? {
        tracing::info!(index = name, "building a search index");
    } else {
        engine.delete_index(&name).await?;
    }
    Ok(())
}

async fn check_active_index(
    db: &PgPool,
    search: &SearchState,
    engine: &OpenSearch,
    indexes: &[SearchIndexRow],
    active: &SearchIndexRow,
) -> Result<bool, SearchIndexingError> {
    let name = &active.handle.name;
    let highest_version = engine.find_highest_version(name).await?;
    let history = OtherHistory {
        highest_version,
        includes_newest: true,
    };
    if highest_version > repository::find_last_search_version(db).await? {
        leave_other_history(db, engine, indexes, history).await?;
        return Ok(true);
    }
    let lacks_changes = active.indexed_version > highest_version;
    if lacks_changes {
        tracing::warn!(index = name, "the search index lacks changes");
    }
    if lacks_changes || active.failures > 0 {
        return replace_index(db, engine, active, Some(active)).await;
    }
    if search.is_history_compared() {
        return Ok(false);
    }
    if follows_other_history(db, engine, &active.handle).await? {
        leave_other_history(db, engine, indexes, history).await?;
        return Ok(true);
    }
    search.mark_history_compared();
    Ok(false)
}

async fn build_next_step(
    db: &PgPool,
    engine: &OpenSearch,
    index: &SearchIndexRow,
    active: Option<&SearchIndexRow>,
) -> Result<bool, SearchIndexingError> {
    let Some(build) = index_repository::claim_index_build(db, &index.handle.name, LEASE).await?
    else {
        return Ok(false);
    };
    match continue_build(db, engine, &build, active).await {
        Ok(progressed) => Ok(progressed),
        Err(SearchIndexingError::Engine(SearchEngineError::MissingIndex)) => {
            tracing::warn!(
                index = build.handle.name,
                "the unfinished search index is missing and is built again"
            );
            restart_build(db, engine, &build, active).await
        }
        Err(SearchIndexingError::Engine(error)) => {
            handle_failed_step(db, engine, &build, active, error).await
        }
        Err(error) => {
            index_repository::release_index_build(db, &build).await?;
            Err(error)
        }
    }
}

async fn continue_build(
    db: &PgPool,
    engine: &OpenSearch,
    build: &SearchIndexRow,
    active: Option<&SearchIndexRow>,
) -> Result<bool, SearchIndexingError> {
    let started = Instant::now();
    let batch = deliver_articles(
        db,
        engine,
        std::slice::from_ref(&build.handle),
        None,
        build.last_article_id,
        ARTICLES_PER_BATCH,
    )
    .await?;
    let Some(batch) = batch else {
        return finish_build(db, engine, build, active).await;
    };
    let highest_version = batch
        .written
        .iter()
        .map(|article| article.search_version)
        .max()
        .unwrap_or_default();
    if active.is_some() {
        pause_as_long_as_since(started).await;
    }
    index_repository::save_index_progress(db, build, batch.last_article, highest_version).await?;
    Ok(true)
}

async fn finish_build(
    db: &PgPool,
    engine: &OpenSearch,
    build: &SearchIndexRow,
    active: Option<&SearchIndexRow>,
) -> Result<bool, SearchIndexingError> {
    let name = &build.handle.name;
    let samples = match verify_index(db, engine, build, active, LEASE).await? {
        Verification::Complete { samples } => samples,
        Verification::Superseded => return Ok(false),
        Verification::OtherHistory => return restart_build(db, engine, build, active).await,
        Verification::HidesArticles { count } => {
            tracing::error!(
                index = name,
                articles = count,
                "the new search index would hide articles; the current one stays active"
            );
            index_repository::postpone_index_build(db, build).await?;
            return Ok(false);
        }
        Verification::Incomplete => {
            tracing::error!(index = name, "the new search index stays incomplete");
            if active.is_some() {
                index_repository::discard_index_build(db, build).await?;
                return Ok(true);
            }
            Vec::new()
        }
    };
    engine.prepare_for_search(name).await?;
    if !finds_most_samples(db, engine, &build.handle, &samples).await? {
        tracing::error!(
            index = name,
            "the new search index does not find its articles"
        );
        if active.is_some() {
            index_repository::discard_index_build(db, build).await?;
            return Ok(true);
        }
    }
    if index_repository::activate_index(db, build).await? {
        tracing::info!(index = name, "search index is active");
    }
    Ok(true)
}

async fn restart_build(
    db: &PgPool,
    engine: &OpenSearch,
    build: &SearchIndexRow,
    active: Option<&SearchIndexRow>,
) -> Result<bool, SearchIndexingError> {
    if let Err(error) = start_new_index(db, engine, Some(build), active).await {
        index_repository::discard_index_build(db, build).await?;
        return Err(error);
    }
    Ok(true)
}

async fn handle_failed_step(
    db: &PgPool,
    engine: &OpenSearch,
    build: &SearchIndexRow,
    active: Option<&SearchIndexRow>,
    error: SearchEngineError,
) -> Result<bool, SearchIndexingError> {
    let is_search_available = match active {
        Some(active) => engine
            .find_highest_version(&active.handle.name)
            .await
            .is_ok(),
        None => false,
    };
    if !is_search_available {
        index_repository::release_index_build(db, build).await?;
        return Err(error.into());
    }
    let failures = index_repository::count_failed_build_step(db, build).await?;
    let is_hopeless =
        matches!(error, SearchEngineError::Blocked) || failures >= MAX_FAILED_BUILD_STEPS;
    if !is_hopeless {
        return Err(error.into());
    }
    tracing::error!(
        %error,
        index = build.handle.name,
        "the new search index is given up; the current one stays active"
    );
    index_repository::discard_index_build(db, build).await?;
    Ok(true)
}

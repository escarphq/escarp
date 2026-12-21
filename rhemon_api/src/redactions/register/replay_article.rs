// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, BTreeSet};

use rhemon_core::document::{
    Document, DocumentKind, DraftRewriteContext, Id, IdMapping, RedactionTargets, redact,
    redaction_fallback_document,
};
use serde_json::{Map, Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    entry::{EntryRevision, RedactionEntry},
    replay::{Applied, ReplayError},
};
use crate::{
    accounts::IdentityId,
    audit::{AuditEvent, record_audit_event},
    document_reads::DocumentReads,
    drafts::{find_drafts_holding, find_drafts_of_article, rewrite_drafts_for_redaction},
    redactions::{
        errors::RedactionError,
        plan::{map_redact_error, read_revision},
        repository::{self, ArticleRow, RevisionInfo},
        service::{find_open_copies, remap_head},
    },
};

const NEUTRAL_ADDRESS_REASON: &str = "Removed for legal reasons";
const NEUTRAL_SLUG_PREFIX: &str = "removed-";
const SHORT_SLUG_DIGITS: usize = 12;
const LONG_SLUG_DIGITS: usize = 24;
const SHORT_SLUG_ATTEMPTS: usize = 5;
const MAX_SLUG_ATTEMPTS: usize = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Nothing,
    Redact,
    Remap,
}

struct Decision {
    revision: Uuid,
    treatment: &'static str,
    action: Action,
    summary: bool,
    head_mapping: Option<Map<String, Value>>,
    re_resolved: bool,
    remapped: Option<(Document, String)>,
}

fn uuids_of(value: &Value, key: &str) -> Vec<Uuid> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().and_then(|text| Uuid::try_parse(text).ok()))
        .collect()
}

pub(super) fn mapping_of(entry: &RedactionEntry) -> Result<IdMapping, ReplayError> {
    let pairs = entry
        .affected
        .get("mapping")
        .and_then(Value::as_object)
        .ok_or(ReplayError::InvalidEntry(entry.id))?;
    let parsed: Option<Vec<(Id, Id)>> = pairs
        .iter()
        .map(|(retired, fresh)| Some((retired.parse().ok()?, fresh.as_str()?.parse().ok()?)))
        .collect();
    IdMapping::from_pairs(parsed.ok_or(ReplayError::InvalidEntry(entry.id))?)
        .map_err(|_| ReplayError::InvalidEntry(entry.id))
}

pub(super) async fn adopt_identity(
    connection: &mut PgConnection,
    adopt: Option<Uuid>,
) -> Result<bool, sqlx::Error> {
    let Some(register_id) = adopt else {
        return Ok(false);
    };
    let inserted = sqlx::query(
        "INSERT INTO redaction_register_identity (register_id) VALUES ($1) ON CONFLICT DO NOTHING",
    )
    .bind(register_id)
    .execute(connection)
    .await?;
    Ok(inserted.rows_affected() == 1)
}

async fn held_ids(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    info: &RevisionInfo,
    retired: &BTreeSet<Id>,
) -> Result<Option<BTreeSet<Id>>, ReplayError> {
    match read_revision(connection, reads, info).await {
        Ok((document, _permit)) => Ok(Some(
            document
                .positional_ids()
                .intersection(retired)
                .copied()
                .collect(),
        )),
        Err(RedactionError::UnsupportedDocument) => Ok(None),
        Err(error) => Err(ReplayError::from(error)),
    }
}

struct Context<'a> {
    entry: &'a RedactionEntry,
    stored: BTreeMap<Uuid, &'a EntryRevision>,
    holders: BTreeSet<Uuid>,
    summaries: BTreeSet<Uuid>,
    everything: bool,
    head: Uuid,
    retired: BTreeSet<Id>,
    mapping: IdMapping,
}

async fn decide(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    context: &Context<'_>,
    info: &RevisionInfo,
) -> Result<Option<Decision>, ReplayError> {
    let id = info.id;
    let holds = context.holders.contains(&id);
    let stored = context.stored.get(&id);
    let redact_decision = |summary: bool, re_resolved: bool| Decision {
        revision: id,
        treatment: "redacted",
        action: Action::Redact,
        summary,
        head_mapping: None,
        re_resolved,
        remapped: None,
    };
    let Some(stored) = stored else {
        return Ok(holds.then(|| redact_decision(true, true)));
    };
    let wants_summary = context.summaries.contains(&id) || context.everything;
    let is_head_candidate = id == context.head && holds;
    let remap_candidate = match stored.treatment.as_str() {
        "redacted" => stored.head_mapping.is_some() && is_head_candidate,
        "remapped" | "unchanged" => is_head_candidate,
        _ => return Err(ReplayError::InvalidEntry(context.entry.id)),
    };
    if remap_candidate {
        let treatment = if stored.treatment == "redacted" {
            "redacted"
        } else {
            "remapped"
        };
        let summary = treatment == "redacted" && wants_summary;
        return remap_decision(connection, reads, context, info, treatment, summary).await;
    }
    let summary_only = |summary: bool| Decision {
        treatment: "unchanged",
        action: Action::Nothing,
        ..redact_decision(summary, false)
    };
    Ok(Some(match stored.treatment.as_str() {
        "redacted" if context.everything || holds => redact_decision(wants_summary, false),
        "redacted" => summary_only(wants_summary),
        _ => summary_only(context.summaries.contains(&id)),
    }))
}

async fn remap_decision(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    context: &Context<'_>,
    info: &RevisionInfo,
    treatment: &'static str,
    summary: bool,
) -> Result<Option<Decision>, ReplayError> {
    let fail_closed = Decision {
        revision: info.id,
        treatment: "redacted",
        action: Action::Redact,
        summary: true,
        head_mapping: None,
        re_resolved: false,
        remapped: None,
    };
    let Some(held) = held_ids(connection, reads, info, &context.retired).await? else {
        return Ok(Some(fail_closed));
    };
    if held.is_empty() {
        return Ok(Some(Decision {
            treatment: "unchanged",
            action: Action::Nothing,
            summary,
            ..fail_closed
        }));
    }
    let pairs: Option<Map<String, Value>> = held
        .iter()
        .map(|id| {
            Some((
                id.to_string(),
                Value::String(context.mapping.get(*id)?.to_string()),
            ))
        })
        .collect();
    let Some(head_mapping) = pairs else {
        return Ok(Some(fail_closed));
    };
    let remapped = match remap_head(
        connection,
        reads,
        info,
        Some(&head_mapping),
        &context.retired,
    )
    .await
    {
        Ok(result) => result,
        Err(RedactionError::Busy(busy)) => return Err(ReplayError::Busy(busy)),
        Err(RedactionError::Database(error)) => return Err(ReplayError::Database(error)),
        Err(_) => return Ok(Some(fail_closed)),
    };
    Ok(Some(Decision {
        treatment,
        action: Action::Remap,
        summary,
        head_mapping: Some(head_mapping),
        re_resolved: false,
        remapped: Some(remapped),
        ..fail_closed
    }))
}

struct Rewritten {
    document: Document,
    fallback: bool,
}

async fn redacted_document(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    context: &Context<'_>,
    info: &RevisionInfo,
) -> Result<Rewritten, ReplayError> {
    let fallback = || {
        redaction_fallback_document(DocumentKind::Article)
            .map(|document| Rewritten {
                document,
                fallback: true,
            })
            .map_err(|_| ReplayError::InvalidEntry(context.entry.id))
    };
    let document = match read_revision(connection, reads, info).await {
        Ok((document, _permit)) => document,
        Err(RedactionError::UnsupportedDocument) => return fallback(),
        Err(error) => return Err(ReplayError::from(error)),
    };
    let targets = if context.everything {
        RedactionTargets::Everything
    } else {
        RedactionTargets::Elements(
            document
                .positional_ids()
                .intersection(&context.retired)
                .copied()
                .collect(),
        )
    };
    match redact(&document, &targets, &context.mapping) {
        Ok(document) => Ok(Rewritten {
            document,
            fallback: false,
        }),
        Err(error) => {
            let error = map_redact_error(error);
            tracing::warn!(revision_id = %info.id, redaction_id = %context.entry.id, %error, "replay falls back to the marker document");
            fallback()
        }
    }
}

fn neutral_slug(digits: usize) -> Result<String, ReplayError> {
    let mut bytes = vec![0_u8; digits.div_ceil(2)];
    getrandom::fill(&mut bytes).map_err(|_| ReplayError::Randomness)?;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("{NEUTRAL_SLUG_PREFIX}{}", &hex[..digits]))
}

async fn move_to_neutral_address(
    connection: &mut PgConnection,
    article_id: Uuid,
    article: &ArticleRow,
    actor: Option<IdentityId>,
) -> Result<(), ReplayError> {
    for attempt in 0..MAX_SLUG_ATTEMPTS {
        let digits = if attempt < SHORT_SLUG_ATTEMPTS {
            SHORT_SLUG_DIGITS
        } else {
            LONG_SLUG_DIGITS
        };
        let slug = neutral_slug(digits)?;
        let claimed = sqlx::query(
            "INSERT INTO article_addresses (language, slug, article_id)
             VALUES ($1, $2, $3) ON CONFLICT (language, slug) DO NOTHING",
        )
        .bind(&article.language)
        .bind(&slug)
        .bind(article_id)
        .execute(&mut *connection)
        .await?;
        if claimed.rows_affected() != 1 {
            continue;
        }
        sqlx::query("UPDATE articles SET slug = $2 WHERE id = $1")
            .bind(article_id)
            .bind(&slug)
            .execute(&mut *connection)
            .await?;
        sqlx::query(
            "INSERT INTO article_address_changes
                 (id, article_id, previous_language, previous_slug, language, slug,
                  claims_address, reason, actor_id)
             VALUES ($1, $2, $3, $4, $3, $5, true, $6, $7)",
        )
        .bind(Uuid::now_v7())
        .bind(article_id)
        .bind(&article.language)
        .bind(&article.slug)
        .bind(&slug)
        .bind(NEUTRAL_ADDRESS_REASON)
        .bind(actor)
        .execute(&mut *connection)
        .await?;
        return Ok(());
    }
    Err(ReplayError::Randomness)
}

pub(super) async fn replay_article(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    actor: Option<IdentityId>,
    entry: &RedactionEntry,
    adopt: Option<Uuid>,
) -> Result<Applied, ReplayError> {
    let replay_id = Uuid::now_v7();
    let article_id = entry.subject.id;
    let identity_adopted = adopt_identity(connection, adopt).await?;
    let drafts = find_drafts_of_article(connection, article_id, true).await?;
    let article = repository::lock_article(connection, article_id).await?;
    let mapping = mapping_of(entry)?;
    let retired: BTreeSet<Id> = entry.retired.iter().copied().map(Id::from).collect();
    let retired_json = Value::Object(
        entry
            .retired
            .iter()
            .map(|id| (id.to_string(), Value::Bool(true)))
            .collect(),
    );
    let mut applied = Applied {
        replay_id,
        identity_adopted,
        ..Applied::default()
    };
    let mut marker_owners: BTreeSet<Uuid> = entry.markers.iter().copied().collect();

    let infos = match &article {
        Some(_) => repository::list_revisions(connection, article_id).await?,
        None => Vec::new(),
    };
    let head = article
        .as_ref()
        .map_or(Uuid::nil(), |row| row.head_revision_id);
    let holders: BTreeSet<Uuid> = if retired.is_empty() || article.is_none() {
        BTreeSet::new()
    } else {
        repository::scan_revisions_holding(connection, article_id, &[], &retired_json)
            .await?
            .into_iter()
            .collect()
    };
    let context = Context {
        entry,
        stored: entry
            .revisions
            .iter()
            .map(|revision| (revision.revision_id, revision))
            .collect(),
        holders,
        summaries: uuids_of(&entry.targets, "summaries").into_iter().collect(),
        everything: entry.targets.get("elements").and_then(Value::as_str) == Some("all"),
        head,
        retired,
        mapping,
    };
    let present: BTreeSet<Uuid> = infos.iter().map(|info| info.id).collect();
    applied.skipped = entry
        .revisions
        .iter()
        .filter(|revision| !present.contains(&revision.revision_id))
        .count();

    let mut decisions = Vec::new();
    for info in &infos {
        if let Some(decision) = decide(connection, reads, &context, info).await? {
            decisions.push(decision);
        }
    }

    let (addresses, reasons, current_redacted) = match &article {
        Some(row) => plan_addresses(connection, article_id, row, entry).await?,
        None => (Vec::new(), Vec::new(), false),
    };
    let holding = find_drafts_holding(connection, &drafts, &entry.retired).await?;
    let re_resolved = decisions
        .iter()
        .filter(|decision| decision.re_resolved)
        .count();

    let affected = json!({
        "mapping": entry.affected.get("mapping").cloned().unwrap_or(Value::Null),
        "implied_sources": entry.affected.get("implied_sources").cloned().unwrap_or(json!([])),
        "addresses": addresses,
        "address_change_reasons": reasons,
        "drafts": holding.len(),
        "media_ids": entry.affected.get("media_ids").cloned().unwrap_or(json!([])),
        "media": entry.affected.get("media").cloned().unwrap_or(json!([])),
        "re_resolved_revisions": re_resolved,
    });
    repository::insert_replay(
        connection,
        &repository::NewReplay {
            id: replay_id,
            actor: actor.map(|actor| actor.as_uuid()),
            category: &entry.category,
            case_reference: &entry.case_reference,
            subject_type: "article",
            subject_id: entry.subject.id,
            targets: &entry.targets,
            affected: &affected,
            replay_of: entry.id,
        },
    )
    .await?;
    for decision in &decisions {
        repository::insert_treatment(
            connection,
            replay_id,
            decision.revision,
            decision.treatment,
            decision.head_mapping.as_ref(),
        )
        .await?;
    }
    repository::insert_retired_elements(connection, replay_id, article_id, &entry.retired).await?;

    let mut head_after: Option<Document> = None;
    for decision in decisions {
        let Some(info) = infos.iter().find(|info| info.id == decision.revision) else {
            continue;
        };
        let is_head = info.id == head;
        let (document, encoded): (Option<Document>, Option<String>) = match decision.action {
            Action::Nothing => (None, None),
            Action::Remap => match decision.remapped {
                Some((document, encoded)) => (Some(document), Some(encoded)),
                None => (None, None),
            },
            Action::Redact => {
                let rewritten = redacted_document(connection, reads, &context, info).await?;
                if rewritten.fallback {
                    applied.fallbacks += 1;
                }
                marker_owners.extend(
                    rewritten
                        .document
                        .marker_owners()
                        .into_iter()
                        .map(|id| id.as_uuid()),
                );
                let encoded = serde_json::to_string(&rewritten.document)
                    .map_err(|_| ReplayError::InvalidEntry(entry.id))?;
                (Some(rewritten.document), Some(encoded))
            }
        };
        match decision.treatment {
            "remapped" => {
                if let Some(encoded) = &encoded {
                    repository::remap_revision(connection, info.id, encoded).await?;
                }
                applied.remapped += 1;
            }
            "redacted" => {
                repository::redact_revision(
                    connection,
                    replay_id,
                    info.id,
                    encoded.as_deref(),
                    decision.summary,
                )
                .await?;
                applied.redacted += 1;
                if is_head && decision.action == Action::Redact {
                    applied.head_redacted = true;
                }
            }
            _ => {
                if decision.summary {
                    repository::redact_revision(connection, replay_id, info.id, None, true).await?;
                }
                applied.unchanged += 1;
            }
        }
        if is_head {
            head_after = document;
        }
    }
    applied.re_resolved = re_resolved;

    if !addresses.is_empty() {
        repository::redact_addresses(connection, replay_id, &addresses).await?;
    }
    if !reasons.is_empty() {
        repository::redact_address_reasons(connection, &reasons).await?;
    }
    if current_redacted && let Some(row) = &article {
        move_to_neutral_address(connection, article_id, row, actor).await?;
        applied.address_replaced = true;
    }

    if !holding.is_empty() {
        let head_document = match head_after.take() {
            Some(document) => Some(document),
            None => match infos.iter().find(|info| info.id == head) {
                Some(info) => match read_revision(connection, reads, info).await {
                    Ok((document, _permit)) => Some(document),
                    Err(RedactionError::UnsupportedDocument) => None,
                    Err(error) => return Err(ReplayError::from(error)),
                },
                None => None,
            },
        };
        if let Some(head_document) = &head_document {
            let context = DraftRewriteContext {
                head: head_document,
                retired: &context.retired,
                mapping: &context.mapping,
            };
            let report = rewrite_drafts_for_redaction(
                connection,
                Some(reads),
                replay_id,
                article_id,
                &holding,
                &context,
            )
            .await?;
            marker_owners.extend(report.markers.iter().map(|id| id.as_uuid()));
        }
        head_after = head_document;
    }
    let markers: Vec<Uuid> = marker_owners.into_iter().collect();
    repository::insert_markers(connection, replay_id, article_id, &markers).await?;

    if applied.head_redacted {
        repository::advance_search_version(connection, article_id).await?;
        let title_blank = match &head_after {
            Some(document) => document.title_text().is_empty(),
            None => true,
        };
        if title_blank {
            sqlx::query("UPDATE articles SET title = '', title_redacted = true WHERE id = $1")
                .bind(article_id)
                .execute(&mut *connection)
                .await?;
            applied.title_redacted = true;
        }
    }

    applied.open_copies = match &article {
        Some(_) => Some(find_open_copies(connection, article_id, &retired_json).await?),
        None => None,
    };
    record_audit_event(
        connection,
        AuditEvent {
            actor,
            action: "content.redaction_replayed",
            target_type: "redaction",
            target_id: replay_id,
            details: json!({
                "source": "command_line",
                "replay_of": entry.id,
                "subject": { "type": "article", "id": article_id },
                "subject_missing": article.is_none(),
                "category": entry.category,
                "case_reference": entry.case_reference,
                "redacted_revisions": applied.redacted,
                "remapped_revisions": applied.remapped,
                "unchanged_revisions": applied.unchanged,
                "re_resolved_revisions": applied.re_resolved,
                "fallback_revisions": applied.fallbacks,
                "skipped_revisions": applied.skipped,
                "drafts": holding.len(),
                "addresses": addresses.len(),
                "address_change_reasons": reasons.len(),
                "head_title_redacted": applied.title_redacted,
                "address_replaced": applied.address_replaced,
                "identity_adopted": identity_adopted,
            }),
        },
    )
    .await?;
    Ok(applied)
}

async fn plan_addresses(
    connection: &mut PgConnection,
    article_id: Uuid,
    article: &ArticleRow,
    entry: &RedactionEntry,
) -> Result<(Vec<Uuid>, Vec<Uuid>, bool), sqlx::Error> {
    let requested = uuids_of(&entry.affected, "addresses");
    let found = repository::find_addresses(connection, article_id, &requested, true).await?;
    let pending: Vec<_> = found.iter().filter(|address| !address.redacted).collect();
    let current_redacted = pending
        .iter()
        .any(|address| address.language == article.language && address.slug == article.slug);
    let addresses: Vec<Uuid> = pending.iter().map(|address| address.id).collect();
    let requested_reasons = uuids_of(&entry.affected, "address_change_reasons");
    let reasons =
        repository::find_reason_rows(connection, article_id, &addresses, &requested_reasons, true)
            .await?;
    Ok((addresses, reasons, current_redacted))
}

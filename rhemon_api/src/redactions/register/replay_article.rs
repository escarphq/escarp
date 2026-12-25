// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, BTreeSet};

use rhemon_core::document::{
    ClearedPresentation, Document, DocumentKind, DraftRewriteContext, Id, IdMapping, RedactError,
    RedactionPlan, RedactionTargets, RetirementIndex, redact, redact_with_cleared,
    redaction_fallback_document,
};
use serde_json::{Map, Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    entry::{EntryRevision, RedactionEntry},
    replay::{Applied, ReplayError, ReplayRun},
};
use crate::{
    accounts::IdentityId,
    articles::{
        NEUTRAL_ADDRESS_REASON, RedactionSubject, advance_served_content, clearing_any_element,
        derive_preview, load_stored_mappings,
    },
    audit::{AuditEvent, record_audit_event},
    document_reads::DocumentReads,
    drafts::{
        DraftScan, clear_unreadable_draft_names, find_drafts_of_article, find_drafts_to_replay,
        rewrite_drafts_for_redaction, root_style_of,
    },
    media::{MediaId, replay_media_removal},
    redactions::{
        errors::RedactionError,
        models::Category,
        plan::{RootStyleRemoval, ids_value, map_redact_error, read_revision, recorded_family},
        repository::{self, AddressInfo, ArticleRow, RevisionInfo},
        service::{find_open_copies, mapping_value, remap_head, uuids_of},
    },
};

const NEUTRAL_SLUG_PREFIX: &str = "removed-";
const SHORT_SLUG_DIGITS: usize = 12;
const LONG_SLUG_DIGITS: usize = 24;
const SHORT_SLUG_ATTEMPTS: usize = 5;
const MAX_SLUG_ATTEMPTS: usize = 25;

enum Removal {
    Targets(RedactionTargets),
    MarkerDocument,
}

enum Change {
    Keep,
    Redact(Removal),
    Remap {
        document: Box<Document>,
        encoded: String,
        mapping: Map<String, Value>,
    },
}

struct Decision {
    revision: Uuid,
    treatment: &'static str,
    change: Change,
    clears_summary: bool,
    re_resolved: bool,
    unresolved: bool,
}

impl Decision {
    fn unchanged(revision: Uuid, clears_summary: bool) -> Self {
        Self {
            revision,
            treatment: "unchanged",
            change: Change::Keep,
            clears_summary,
            re_resolved: false,
            unresolved: false,
        }
    }

    fn redacted(revision: Uuid, removal: Removal, clears_summary: bool) -> Self {
        Self {
            revision,
            treatment: "redacted",
            clears_summary: clears_summary || matches!(removal, Removal::MarkerDocument),
            change: Change::Redact(removal),
            re_resolved: false,
            unresolved: false,
        }
    }

    fn head_mapping(&self) -> Option<&Map<String, Value>> {
        match &self.change {
            Change::Remap { mapping, .. } => Some(mapping),
            _ => None,
        }
    }
}

struct Scope<'a> {
    entry: &'a RedactionEntry,
    head: Uuid,
    everything: bool,
    root_style: RootStyleRemoval,
    attached_connectors: BTreeSet<Id>,
    connected_ends: BTreeSet<Id>,
    unnamed: BTreeSet<Id>,
    clears_all_names: bool,
    cleared_summaries: BTreeSet<Uuid>,
    recorded: BTreeSet<Id>,
    family: BTreeSet<Id>,
    removed_before: BTreeSet<Uuid>,
    retired: BTreeSet<Id>,
    mapping: IdMapping,
}

enum Prepared {
    Removal(Removal),
    NothingToRemove,
    TargetMissing,
}

impl EntryRevision {
    pub(super) fn removes_content(&self) -> bool {
        self.treatment == "redacted" && self.head_mapping.is_none()
    }
}

impl RedactionEntry {
    pub(super) fn retired_ids(&self) -> BTreeSet<Id> {
        self.retired.iter().copied().map(Id::from).collect()
    }

    pub(super) fn targets_everything(&self) -> bool {
        self.targets.get("elements").and_then(Value::as_str) == Some("all")
    }

    pub(super) fn cleared_summaries(&self) -> BTreeSet<Uuid> {
        let mut summaries: BTreeSet<Uuid> =
            uuids_of(&self.targets, "summaries").into_iter().collect();
        if self.targets_everything() {
            summaries.extend(
                self.revisions
                    .iter()
                    .filter(|revision| revision.removes_content())
                    .map(|revision| revision.revision_id),
            );
        }
        summaries
    }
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

async fn prepare_removal(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    scope: &mut Scope<'_>,
    info: &RevisionInfo,
    allowed: &BTreeSet<Id>,
) -> Result<Prepared, ReplayError> {
    let (document, _permit) = match read_revision(connection, reads, info).await {
        Ok(read) => read,
        Err(RedactionError::UnsupportedDocument) => {
            scope.root_style.is_removed |= scope.everything;
            scope.clears_all_names = true;
            return Ok(Prepared::Removal(Removal::MarkerDocument));
        }
        Err(error) => return Err(ReplayError::from(error)),
    };
    let targets = if scope.everything {
        if document.is_fully_removed() {
            return Ok(Prepared::NothingToRemove);
        }
        RedactionTargets::Everything
    } else {
        let held: BTreeSet<Id> = document
            .positional_ids()
            .intersection(allowed)
            .copied()
            .collect();
        if held.is_empty() {
            let is_removed =
                document.holds_only_removed_elements() || scope.removed_before.contains(&info.id);
            return Ok(if is_removed {
                Prepared::NothingToRemove
            } else {
                Prepared::TargetMissing
            });
        }
        if held.is_disjoint(&scope.recorded) && held.is_subset(&document.removed_ids()) {
            return Ok(Prepared::NothingToRemove);
        }
        RedactionTargets::Elements(held)
    };
    let plan = match RedactionPlan::new(&document, &targets) {
        Ok(plan) => plan,
        Err(error) => {
            warn_about_fallback(scope.entry, info.id, error);
            let removed = match &targets {
                RedactionTargets::Elements(held) => held.clone(),
                RedactionTargets::Everything => document.positional_ids(),
            };
            let index = RetirementIndex::new(&document);
            scope.connected_ends.extend(index.holders_of(&removed));
            scope.unnamed.extend(index.unnamed_around(&removed));
            return Ok(Prepared::Removal(Removal::MarkerDocument));
        }
    };
    scope.root_style.absorb(&plan);
    scope.attached_connectors.extend(plan.attached_connectors);
    scope.connected_ends.extend(plan.connected_ends);
    scope.unnamed.extend(plan.unnamed);
    scope.retire(plan.retired);
    Ok(Prepared::Removal(Removal::Targets(targets)))
}

fn warn_about_fallback(entry: &RedactionEntry, revision: Uuid, error: RedactError) {
    let error = map_redact_error(error);
    tracing::warn!(revision_id = %revision, redaction_id = %entry.id, %error, "replay falls back to the marker document");
}

impl Scope<'_> {
    fn retire(&mut self, ids: BTreeSet<Id>) {
        self.mapping = self.mapping.extended_for(ids.iter().copied());
        let mapping = &self.mapping;
        self.retired
            .extend(ids.into_iter().filter(|id| mapping.get(*id).is_some()));
    }
}

async fn decide_removal(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    scope: &mut Scope<'_>,
    info: &RevisionInfo,
    is_listed: bool,
) -> Result<Option<Decision>, ReplayError> {
    let clears_summary = !is_listed || scope.cleared_summaries.contains(&info.id);
    let allowed = if is_listed {
        scope.family.clone()
    } else {
        scope.recorded.clone()
    };
    let prepared = prepare_removal(connection, reads, scope, info, &allowed).await?;
    let decision = match prepared {
        Prepared::Removal(removal) => Decision::redacted(info.id, removal, clears_summary),
        Prepared::TargetMissing if is_listed => {
            scope.clears_all_names = true;
            Decision {
                unresolved: true,
                ..Decision::redacted(info.id, Removal::MarkerDocument, true)
            }
        }
        Prepared::TargetMissing | Prepared::NothingToRemove => return Ok(None),
    };
    Ok(Some(Decision {
        re_resolved: !is_listed,
        ..decision
    }))
}

async fn decide_head_remap(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    scope: &mut Scope<'_>,
    info: &RevisionInfo,
) -> Result<Decision, ReplayError> {
    let clears_summary = scope.cleared_summaries.contains(&info.id);
    let held: Map<String, Value> = match read_revision(connection, reads, info).await {
        Ok((document, _permit)) => document
            .positional_ids()
            .intersection(&scope.retired)
            .filter_map(|id| Some((id.to_string(), json!(scope.mapping.get(*id)?.to_string()))))
            .collect(),
        Err(RedactionError::UnsupportedDocument) => {
            scope.clears_all_names = true;
            return Ok(Decision::redacted(info.id, Removal::MarkerDocument, true));
        }
        Err(error) => return Err(ReplayError::from(error)),
    };
    if held.is_empty() {
        return Ok(Decision::unchanged(info.id, clears_summary));
    }
    match remap_head(connection, reads, info, Some(&held), &scope.retired).await {
        Ok((document, encoded)) => Ok(Decision {
            treatment: if clears_summary {
                "redacted"
            } else {
                "remapped"
            },
            change: Change::Remap {
                document: Box::new(document),
                encoded,
                mapping: held,
            },
            ..Decision::unchanged(info.id, clears_summary)
        }),
        Err(RedactionError::Busy(busy)) => Err(ReplayError::Busy(busy)),
        Err(RedactionError::Database(error)) => Err(ReplayError::Database(error)),
        Err(error) => {
            tracing::warn!(revision_id = %info.id, redaction_id = %scope.entry.id, %error, "replay removes a head that cannot be remapped");
            let allowed = scope.retired.clone();
            let removal = match prepare_removal(connection, reads, scope, info, &allowed).await? {
                Prepared::Removal(removal) => removal,
                Prepared::NothingToRemove => Removal::MarkerDocument,
                Prepared::TargetMissing => {
                    scope.clears_all_names = true;
                    Removal::MarkerDocument
                }
            };
            Ok(Decision::redacted(info.id, removal, true))
        }
    }
}

async fn decide_treatments(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    scope: &mut Scope<'_>,
    article_id: Uuid,
    infos: &[RevisionInfo],
) -> Result<Vec<Decision>, ReplayError> {
    let entry = scope.entry;
    let listed: BTreeMap<Uuid, &EntryRevision> = entry
        .revisions
        .iter()
        .map(|revision| (revision.revision_id, revision))
        .collect();
    let is_known_treatment = |revision: &&EntryRevision| {
        matches!(
            revision.treatment.as_str(),
            "redacted" | "remapped" | "unchanged"
        )
    };
    if !listed.values().all(is_known_treatment) {
        return Err(ReplayError::InvalidEntry(entry.id));
    }
    scope.clears_all_names |= listed
        .keys()
        .any(|revision| !infos.iter().any(|info| info.id == *revision));
    let holders = find_holders(connection, article_id, &scope.recorded).await?;
    let replayed_images: BTreeSet<Id> = repository::find_replayed_images(connection, scope.head)
        .await?
        .iter()
        .filter_map(|id| id.parse().ok())
        .collect();
    let held_before_replays: BTreeSet<Id> = scope
        .recorded
        .difference(&replayed_images)
        .copied()
        .collect();
    let original_holders = find_holders(connection, article_id, &held_before_replays).await?;
    let mut decisions = BTreeMap::new();
    for info in infos {
        let removes = match listed.get(&info.id) {
            None if info.id == scope.head => original_holders.contains(&info.id),
            None => holders.contains(&info.id),
            Some(recorded) => recorded.removes_content(),
        };
        if !removes {
            continue;
        }
        let is_listed = listed.contains_key(&info.id);
        if let Some(decision) = decide_removal(connection, reads, scope, info, is_listed).await? {
            decisions.insert(info.id, decision);
        }
    }

    let holders = find_holders(connection, article_id, &scope.retired).await?;
    for info in infos {
        if decisions.contains_key(&info.id) {
            continue;
        }
        let is_holder = holders.contains(&info.id);
        let decision = if info.id == scope.head && is_holder {
            decide_head_remap(connection, reads, scope, info).await?
        } else if is_holder || listed.contains_key(&info.id) {
            Decision::unchanged(info.id, scope.cleared_summaries.contains(&info.id))
        } else {
            continue;
        };
        decisions.insert(info.id, decision);
    }

    let mut decisions: Vec<Decision> = decisions.into_values().collect();
    for decision in &mut decisions {
        let Change::Redact(Removal::Targets(targets)) = &decision.change else {
            continue;
        };
        let Some(info) = infos.iter().find(|info| info.id == decision.revision) else {
            continue;
        };
        let (document, _permit) = read_revision(connection, reads, info).await?;
        if let Err(error) = redact(&document, targets, &scope.mapping) {
            warn_about_fallback(entry, info.id, error);
            decision.change = Change::Redact(Removal::MarkerDocument);
            decision.clears_summary = true;
        }
    }
    Ok(decisions)
}

pub(super) async fn find_holders(
    connection: &mut PgConnection,
    article_id: Uuid,
    ids: &BTreeSet<Id>,
) -> Result<BTreeSet<Uuid>, sqlx::Error> {
    if ids.is_empty() {
        return Ok(BTreeSet::new());
    }
    Ok(
        repository::scan_revisions_holding(connection, article_id, &[], &ids_value(ids))
            .await?
            .into_iter()
            .collect(),
    )
}

fn marker_document() -> Result<Document, ReplayError> {
    redaction_fallback_document(DocumentKind::Article)
        .map_err(|error| ReplayError::Revision(RedactionError::Verification(error.to_string())))
}

async fn apply_removal(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    scope: &Scope<'_>,
    info: &RevisionInfo,
    removal: &Removal,
    cleared: &mut ClearedPresentation,
) -> Result<Document, ReplayError> {
    let Removal::Targets(targets) = removal else {
        return marker_document();
    };
    let (document, _permit) = read_revision(connection, reads, info).await?;
    let (mut redacted, cleared_here) = redact_with_cleared(&document, targets, &scope.mapping)
        .map_err(|error| ReplayError::Revision(map_redact_error(error)))?;
    redacted.clear_names(&scope.unnamed);
    cleared.extend(cleared_here);
    cleared.add_names(&scope.unnamed);
    Ok(redacted)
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

async fn scan_drafts_for(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    scope: &Scope<'_>,
    infos: &[RevisionInfo],
    decisions: &[Decision],
) -> Result<DraftScan, ReplayError> {
    if scope.retired.is_empty() {
        return Ok(DraftScan::default());
    }
    let removes_head_style = decisions.iter().any(|decision| {
        decision.revision == scope.head
            && matches!(
                decision.change,
                Change::Redact(
                    Removal::MarkerDocument | Removal::Targets(RedactionTargets::Everything)
                )
            )
    });
    let kept_root_style = if scope.root_style.is_removed {
        let head_info = infos
            .iter()
            .find(|info| info.id == scope.head)
            .filter(|_| !removes_head_style);
        let read = match head_info {
            Some(info) => match read_revision(connection, reads, info).await {
                Ok(read) => Some(read),
                Err(RedactionError::UnsupportedDocument) => None,
                Err(error) => return Err(ReplayError::from(error)),
            },
            None => None,
        };
        Some(root_style_of(
            read.as_ref().map(|(document, _permit)| document),
        ))
    } else {
        None
    };
    Ok(DraftScan::new(
        &scope.retired,
        &scope.attached_connectors,
        &scope.connected_ends,
        &scope.unnamed,
        kept_root_style,
    )
    .clearing_all_names(scope.clears_all_names))
}

async fn open_scope<'a>(
    connection: &mut PgConnection,
    entry: &'a RedactionEntry,
    head: Uuid,
    run: ReplayRun,
) -> Result<Scope<'a>, ReplayError> {
    let recorded = entry.retired_ids();
    let stored = load_stored_mappings(connection, "article", entry.subject.id).await?;
    let family = recorded_family(&recorded, &entry.affected, &stored);
    let family_ids: Vec<Uuid> = family.iter().map(|id| id.as_uuid()).collect();
    let removed_before =
        repository::find_revisions_without(connection, entry.subject.id, &family_ids).await?;
    let mapping = match run {
        ReplayRun::First => mapping_of(entry)?,
        ReplayRun::Repeated => IdMapping::default(),
    };
    Ok(Scope {
        entry,
        head,
        everything: entry.targets_everything(),
        root_style: RootStyleRemoval::recorded(entry.targets_everything(), &entry.affected),
        attached_connectors: BTreeSet::new(),
        connected_ends: BTreeSet::new(),
        unnamed: BTreeSet::new(),
        clears_all_names: false,
        cleared_summaries: entry.cleared_summaries(),
        family,
        removed_before: removed_before.into_iter().collect(),
        mapping: mapping.extended_for(recorded.iter().copied()),
        retired: recorded.clone(),
        recorded,
    })
}

pub(super) async fn replay_article(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    actor: Option<IdentityId>,
    entry: &RedactionEntry,
    adopt: Option<Uuid>,
    run: ReplayRun,
) -> Result<Applied, ReplayError> {
    let replay_id = Uuid::now_v7();
    let article_id = entry.subject.id;
    let identity_adopted = adopt_identity(connection, adopt).await?;
    let drafts = find_drafts_of_article(connection, article_id, true).await?;
    let article = repository::lock_article(connection, article_id).await?;
    let mut applied = Applied {
        replay_id,
        identity_adopted,
        ..Applied::default()
    };

    let infos = match &article {
        Some(_) => repository::list_revisions(connection, article_id).await?,
        None => Vec::new(),
    };
    let head = article
        .as_ref()
        .map_or(Uuid::nil(), |row| row.head_revision_id);
    let mut scope = open_scope(connection, entry, head, run).await?;
    let present: BTreeSet<Uuid> = infos.iter().map(|info| info.id).collect();
    applied.skipped = entry
        .revisions
        .iter()
        .filter(|revision| !present.contains(&revision.revision_id))
        .count();
    let decisions = decide_treatments(connection, reads, &mut scope, article_id, &infos).await?;
    applied.re_resolved = decisions.iter().filter(|item| item.re_resolved).count();
    applied.unresolved = decisions.iter().filter(|item| item.unresolved).count();

    let addresses = match &article {
        Some(row) => plan_addresses(connection, article_id, row, entry).await?,
        None => AddressReplay::default(),
    };
    let retired: Vec<Uuid> = scope.retired.iter().map(|id| id.as_uuid()).collect();
    let scan = scan_drafts_for(connection, reads, &scope, &infos, &decisions).await?;
    let holding = find_drafts_to_replay(
        connection,
        reads,
        &drafts,
        &scan,
        RedactionSubject::Article(article_id),
    )
    .await?;
    let cleared_summaries: Vec<Uuid> = decisions
        .iter()
        .filter(|decision| decision.clears_summary)
        .map(|decision| decision.revision)
        .collect();

    let related_identifiers: Vec<String> = scope
        .family
        .difference(&scope.retired)
        .map(ToString::to_string)
        .collect();
    let affected = json!({
        "mapping": mapping_value(&scope.mapping),
        "related_identifiers": related_identifiers,
        "implied_sources": entry.affected.get("implied_sources").cloned().unwrap_or(json!([])),
        "summaries": cleared_summaries,
        "addresses": addresses.addresses,
        "missing_addresses": addresses.missing,
        "address_change_reasons": addresses.reasons,
        "drafts": holding.count(),
        "media_ids": entry.affected.get("media_ids").cloned().unwrap_or(json!([])),
        "root_style_removed": scope.root_style.is_removed,
        "media": entry.affected.get("media").cloned().unwrap_or(json!([])),
        "re_resolved_revisions": applied.re_resolved,
        "unresolved_revisions": applied.unresolved,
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
            decision.head_mapping(),
        )
        .await?;
    }
    repository::insert_retired_elements(connection, replay_id, article_id, &retired).await?;

    let recorded_replacements: BTreeSet<Id> = mapping_of(entry)?
        .pairs()
        .map(|(_, replacement)| replacement)
        .collect();
    let mut marker_owners: BTreeSet<Uuid> = entry.markers.iter().copied().collect();
    marker_owners.extend(
        scope
            .mapping
            .pairs()
            .map(|(_, replacement)| replacement)
            .filter(|replacement| !recorded_replacements.contains(replacement))
            .map(|replacement| replacement.as_uuid()),
    );
    let mut cleared = ClearedPresentation::default();
    let mut head_after: Option<Document> = None;
    let mut is_head_document_redacted = false;
    let mut advances_search = false;
    for decision in decisions {
        let Some(info) = infos.iter().find(|info| info.id == decision.revision) else {
            continue;
        };
        let is_head = info.id == head;
        let (document, encoded) = match decision.change {
            Change::Keep => (None, None),
            Change::Remap {
                document, encoded, ..
            } => (Some(*document), Some(encoded)),
            Change::Redact(removal) => {
                let document =
                    apply_removal(connection, reads, &scope, info, &removal, &mut cleared).await?;
                applied.fallbacks += usize::from(matches!(removal, Removal::MarkerDocument));
                is_head_document_redacted |= is_head;
                marker_owners.extend(document.marker_owners().into_iter().map(|id| id.as_uuid()));
                let encoded = serde_json::to_string(&document)
                    .map_err(|_| ReplayError::InvalidEntry(entry.id))?;
                (Some(document), Some(encoded))
            }
        };
        match (decision.treatment, &encoded) {
            ("remapped", Some(encoded)) => {
                repository::remap_revision(connection, info.id, encoded).await?;
                applied.remapped += 1;
            }
            ("redacted", _) => {
                repository::redact_revision(
                    connection,
                    replay_id,
                    info.id,
                    encoded.as_deref(),
                    decision.clears_summary,
                )
                .await?;
                applied.redacted += 1;
                advances_search |= is_head;
            }
            _ => {
                if decision.clears_summary {
                    repository::redact_revision(connection, replay_id, info.id, None, true).await?;
                }
                applied.unchanged += 1;
            }
        }
        if is_head {
            head_after = document;
        }
    }
    let mut cleared_fields = cleared.outside(&scope.retired);
    if (scope.clears_all_names || applied.fallbacks > 0) && !scope.retired.is_empty() {
        cleared_fields = clearing_any_element(cleared_fields);
    }
    repository::insert_cleared_fields(connection, replay_id, article_id, &cleared_fields).await?;

    if !addresses.addresses.is_empty() {
        repository::redact_addresses(connection, replay_id, &addresses.addresses).await?;
    }
    if !addresses.reasons.is_empty() {
        repository::redact_address_reasons(connection, &addresses.reasons).await?;
    }
    if addresses.is_current_redacted
        && let Some(row) = &article
    {
        move_to_neutral_address(connection, article_id, row, actor).await?;
        applied.address_replaced = true;
    }
    applied.addresses = addresses.addresses.len();
    applied.missing_addresses = addresses.missing;
    applied.addresses_unidentified = addresses.is_unidentified;

    if is_head_document_redacted {
        applied.title_redacted = head_after
            .as_ref()
            .is_none_or(|document| document.title_text().is_empty());
    }
    let head_preview = head_after.as_ref().map(derive_preview);
    if !holding.rewritten.is_empty() {
        let head_document = match head_after {
            Some(document) => document,
            None => load_head_or_marker(connection, reads, &infos, head).await?,
        };
        let report = rewrite_drafts_for_redaction(
            connection,
            Some(reads),
            replay_id,
            article_id,
            &holding.rewritten,
            &DraftRewriteContext {
                head: &head_document,
                retired: &scope.retired,
                mapping: &scope.mapping,
                retires_root_style: scope.root_style.is_removed,
                attached_connectors: &scope.attached_connectors,
                connected_ends: &scope.connected_ends,
                unnamed: &scope.unnamed,
                clears_all_names: scope.clears_all_names,
            },
        )
        .await?;
        applied.drafts = report.rewritten;
        marker_owners.extend(report.markers.iter().map(|id| id.as_uuid()));
    }
    applied.drafts +=
        clear_unreadable_draft_names(connection, replay_id, &holding.names_cleared).await?;
    let markers: Vec<Uuid> = marker_owners.into_iter().collect();
    repository::insert_markers(connection, replay_id, article_id, &markers).await?;

    let reason = Category::parse(&entry.category)
        .map(Category::removal_reason)
        .ok_or(ReplayError::InvalidEntry(entry.id))?;
    for media in uuids_of(&entry.affected, "media") {
        replay_media_removal(
            connection,
            actor,
            MediaId::from(media),
            reason,
            &entry.created_at,
        )
        .await?;
    }

    if advances_search {
        advance_served_content(connection, article_id, head_preview.as_ref()).await?;
    }
    if applied.title_redacted {
        sqlx::query("UPDATE articles SET title = '', title_redacted = true WHERE id = $1")
            .bind(article_id)
            .execute(&mut *connection)
            .await?;
    }

    applied.open_copies = match &article {
        Some(_) => {
            Some(find_open_copies(connection, article_id, &ids_value(&scope.retired)).await?)
        }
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
                "unresolved_revisions": applied.unresolved,
                "fallback_revisions": applied.fallbacks,
                "skipped_revisions": applied.skipped,
                "drafts": applied.drafts,
                "addresses": applied.addresses,
                "missing_addresses": applied.missing_addresses,
                "addresses_unidentified": applied.addresses_unidentified,
                "address_change_reasons": addresses.reasons.len(),
                "head_title_redacted": applied.title_redacted,
                "address_replaced": applied.address_replaced,
                "identity_adopted": identity_adopted,
            }),
        },
    )
    .await?;
    Ok(applied)
}

async fn load_head_or_marker(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    infos: &[RevisionInfo],
    head: Uuid,
) -> Result<Document, ReplayError> {
    let Some(info) = infos.iter().find(|info| info.id == head) else {
        return marker_document();
    };
    match read_revision(connection, reads, info).await {
        Ok((document, _permit)) => Ok(document),
        Err(RedactionError::UnsupportedDocument) => marker_document(),
        Err(error) => Err(ReplayError::from(error)),
    }
}

#[derive(Default)]
struct AddressReplay {
    addresses: Vec<Uuid>,
    reasons: Vec<Uuid>,
    missing: usize,
    is_unidentified: bool,
    is_current_redacted: bool,
}

pub(super) struct RecordedAddresses {
    pub(super) found: Vec<AddressInfo>,
    pub(super) missing: usize,
    pub(super) is_unidentified: bool,
}

async fn keeps_address_identity(
    connection: &mut PgConnection,
    entry: &RedactionEntry,
    recorded: usize,
    keys: &[Uuid],
) -> Result<bool, sqlx::Error> {
    let Some(at_recording) = entry.affected.get("address_identity") else {
        return Ok(false);
    };
    let current = repository::find_address_identity(connection).await?;
    let is_same = |name: &str| {
        at_recording
            .get(name)
            .is_some_and(|installed_on| current.get(name) == Some(installed_on))
    };
    Ok(is_same("ids") || (keys.len() == recorded && is_same("keys")))
}

pub(super) async fn lock_addresses_of(
    connection: &mut PgConnection,
    entry: &RedactionEntry,
) -> Result<RecordedAddresses, sqlx::Error> {
    let article_id = entry.subject.id;
    let recorded = uuids_of(&entry.affected, "addresses");
    let keys = uuids_of(&entry.affected, "address_keys");
    let mut found =
        repository::lock_recorded_addresses(connection, article_id, &recorded, &keys).await?;
    let missing = recorded.len().saturating_sub(found.len());
    let is_unidentified =
        missing > 0 && !keeps_address_identity(connection, entry, recorded.len(), &keys).await?;
    if is_unidentified {
        found = repository::lock_possible_addresses(connection, article_id, entry.id).await?;
    }
    Ok(RecordedAddresses {
        found,
        missing,
        is_unidentified,
    })
}

async fn plan_addresses(
    connection: &mut PgConnection,
    article_id: Uuid,
    article: &ArticleRow,
    entry: &RedactionEntry,
) -> Result<AddressReplay, sqlx::Error> {
    let RecordedAddresses {
        found,
        missing,
        is_unidentified,
    } = lock_addresses_of(connection, entry).await?;
    let pending: Vec<_> = found.iter().filter(|address| !address.redacted).collect();
    let is_current_redacted = pending
        .iter()
        .any(|address| address.language == article.language && address.slug == article.slug);
    let addresses: Vec<Uuid> = pending.iter().map(|address| address.id).collect();
    let recorded_reasons = uuids_of(&entry.affected, "address_change_reasons");
    let all: Vec<Uuid> = found.iter().map(|address| address.id).collect();
    let reasons =
        repository::find_reason_rows(connection, article_id, &all, &recorded_reasons, true).await?;
    Ok(AddressReplay {
        addresses,
        reasons,
        missing,
        is_unidentified,
        is_current_redacted,
    })
}

// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, BTreeSet};

use rhemon_core::document::{
    Document, Id, IdMapping, RedactError, RedactionPlan, RedactionTargets, RetirementIndex,
};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    errors::RedactionError,
    models::{
        ArticleTargets, ElementDigest, ElementSelection, MAX_INDEXED_IDS, MAX_MAPPING_PAIRS,
        MAX_SELECTED_REVISIONS, RevisionSelection,
    },
    repository::{self, ArticleRow, RevisionInfo},
};
use crate::document_reads::{DocumentReadPermit, DocumentReads};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Treatment {
    Redacted,
    Remapped,
    Unchanged,
}

impl Treatment {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Redacted => "redacted",
            Self::Remapped => "remapped",
            Self::Unchanged => "unchanged",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DocumentChange {
    None,
    Redact,
    Remap,
}

pub(super) struct RevisionPlan {
    pub(super) id: Uuid,
    pub(super) created_at: String,
    pub(super) has_summary: bool,
    pub(super) treatment: Option<Treatment>,
    pub(super) change: DocumentChange,
    pub(super) redacts_summary: bool,
    pub(super) head_mapping: Option<Map<String, Value>>,
    pub(super) digests: Vec<ElementDigest>,
}

pub(super) struct Plan {
    pub(super) revisions: Vec<RevisionPlan>,
    pub(super) head: Uuid,
    pub(super) retired: BTreeSet<Id>,
    pub(super) implied_sources: BTreeSet<Id>,
    pub(super) media: BTreeSet<Uuid>,
    pub(super) mapping: IdMapping,
    pub(super) everything: bool,
    pub(super) digest: String,
}

impl Plan {
    pub(super) fn count(&self, treatment: Treatment) -> usize {
        self.revisions
            .iter()
            .filter(|revision| revision.treatment == Some(treatment))
            .count()
    }

    pub(super) fn head_plan(&self) -> Option<&RevisionPlan> {
        self.revisions
            .iter()
            .find(|revision| revision.id == self.head)
    }

    pub(super) fn retired_json(&self) -> Value {
        Value::Object(
            self.retired
                .iter()
                .map(|id| (id.to_string(), Value::Bool(true)))
                .collect(),
        )
    }
}

pub(super) fn selected_revisions(
    infos: &[RevisionInfo],
    head: Uuid,
    targets: &ArticleTargets,
) -> Result<BTreeSet<Uuid>, RedactionError> {
    let known: BTreeSet<Uuid> = infos.iter().map(|info| info.id).collect();
    if !targets.summaries.is_subset(&known) {
        return Err(RedactionError::NotFound);
    }
    let selected: BTreeSet<Uuid> = match &targets.revisions {
        RevisionSelection::All => known.iter().copied().filter(|id| *id != head).collect(),
        RevisionSelection::Listed(listed) => {
            if !listed.is_subset(&known) {
                return Err(RedactionError::NotFound);
            }
            listed.clone()
        }
    };
    if selected.len() > MAX_SELECTED_REVISIONS {
        return Err(RedactionError::TooLarge);
    }
    Ok(selected)
}

pub(super) async fn read_revision<'a>(
    connection: &mut PgConnection,
    reads: &'a DocumentReads,
    info: &RevisionInfo,
) -> Result<(Document, DocumentReadPermit<'a>), RedactionError> {
    let permit = reads
        .reserve(u64::try_from(info.document_bytes).unwrap_or(u64::MAX))
        .await?;
    let stored = repository::load_document(connection, info.id).await?;
    let document = Document::from_value(stored).map_err(|error| {
        tracing::warn!(
            revision_id = %info.id,
            code = error.code().as_str(),
            "stored revision cannot be read for a redaction"
        );
        RedactionError::UnsupportedDocument
    })?;
    Ok((document, permit))
}

pub(super) fn map_redact_error(error: RedactError) -> RedactionError {
    match error {
        RedactError::RootTargeted => {
            RedactionError::Invalid("the root of an article cannot be a target".to_owned())
        }
        RedactError::UnplaceableTarget(id) => RedactionError::Invalid(format!(
            "node {id} has no frame for a free layout; redact its container instead"
        )),
        other => RedactionError::Verification(other.to_string()),
    }
}

fn heading_of(document: &Document) -> Option<Id> {
    document
        .node(document.root())
        .and_then(|root| root.children().first().copied())
}

fn digest_of(value: &Value) -> String {
    let bytes = serde_json::to_vec(value).unwrap_or_default();
    hex(&Sha256::digest(bytes))
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn collect_digests(value: &Value, wanted: &BTreeSet<String>, found: &mut BTreeMap<String, String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(id)) = map.get("id")
                && wanted.contains(id)
            {
                found.entry(id.clone()).or_insert_with(|| digest_of(value));
            }
            for (key, child) in map {
                if wanted.contains(key) && child.is_object() {
                    found.entry(key.clone()).or_insert_with(|| digest_of(child));
                }
                collect_digests(child, wanted, found);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_digests(item, wanted, found);
            }
        }
        _ => {}
    }
}

pub(super) fn element_digests(document: &Document, explicit: &BTreeSet<Id>) -> Vec<ElementDigest> {
    let wanted: BTreeSet<String> = explicit.iter().map(ToString::to_string).collect();
    let mut found = BTreeMap::new();
    if let Ok(value) = serde_json::to_value(document) {
        collect_digests(&value, &wanted, &mut found);
    }
    found
        .into_iter()
        .map(|(id, digest)| ElementDigest { id, digest })
        .collect()
}

#[derive(Default)]
struct Closure {
    targets: BTreeSet<Id>,
    retired: BTreeSet<Id>,
    implied: BTreeSet<Id>,
    media: BTreeSet<Uuid>,
    contained: BTreeSet<Uuid>,
    head_heading: Option<Id>,
    digests: BTreeMap<Uuid, Vec<ElementDigest>>,
}

impl Closure {
    fn absorb(&mut self, revision: Uuid, plan: RedactionPlan) -> Result<(), RedactionError> {
        self.contained.insert(revision);
        self.implied.extend(plan.implied_sources);
        self.media.extend(plan.media.iter().map(|id| id.as_uuid()));
        self.retired.extend(plan.retired);
        if self.retired.len() > MAX_MAPPING_PAIRS {
            return Err(RedactionError::TooLarge);
        }
        Ok(())
    }
}

async fn close_everything(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    by_id: &BTreeMap<Uuid, &RevisionInfo>,
    selected: &BTreeSet<Uuid>,
    head: Uuid,
    closure: &mut Closure,
) -> Result<(), RedactionError> {
    for revision in selected {
        let (document, _permit) = read_revision(connection, reads, by_id[revision]).await?;
        if *revision == head {
            closure.head_heading = heading_of(&document);
        }
        let plan = RedactionPlan::new(&document, &RedactionTargets::Everything)
            .map_err(map_redact_error)?;
        if plan.contains_target {
            closure.absorb(*revision, plan)?;
        }
    }
    Ok(())
}

async fn close_listed(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    by_id: &BTreeMap<Uuid, &RevisionInfo>,
    selected: &BTreeSet<Uuid>,
    head: Uuid,
    explicit: &BTreeSet<Id>,
    closure: &mut Closure,
) -> Result<(), RedactionError> {
    let mut indexes: Vec<(Uuid, RetirementIndex)> = Vec::with_capacity(selected.len());
    let mut holders: BTreeMap<Id, Vec<usize>> = BTreeMap::new();
    let mut indexed_ids = 0usize;
    for revision in selected {
        let (document, _permit) = read_revision(connection, reads, by_id[revision]).await?;
        let index = RetirementIndex::new(&document);
        if *revision == head {
            closure.head_heading = index.heading();
        }
        indexed_ids = indexed_ids.saturating_add(index.positional_ids().len());
        if indexed_ids > MAX_INDEXED_IDS {
            return Err(RedactionError::TooLarge);
        }
        for id in index.positional_ids() {
            holders.entry(*id).or_default().push(indexes.len());
        }
        indexes.push((*revision, index));
    }
    closure.targets = explicit.clone();
    let mut fresh: BTreeSet<Id> = explicit.clone();
    while !fresh.is_empty() {
        let dirty: BTreeSet<usize> = fresh
            .iter()
            .filter_map(|id| holders.get(id))
            .flatten()
            .copied()
            .collect();
        fresh.clear();
        for position in dirty {
            let (revision, index) = &indexes[position];
            let plan = index.retire(&closure.targets).map_err(map_redact_error)?;
            fresh.extend(
                plan.retired
                    .iter()
                    .filter(|id| !closure.targets.contains(id))
                    .copied(),
            );
            closure.targets.extend(fresh.iter().copied());
            closure.absorb(*revision, plan)?;
        }
    }
    Ok(())
}

async fn digests_of_contained(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    by_id: &BTreeMap<Uuid, &RevisionInfo>,
    closure: &Closure,
) -> Result<BTreeMap<Uuid, Vec<ElementDigest>>, RedactionError> {
    let mut digests = BTreeMap::new();
    for revision in &closure.contained {
        let (document, _permit) = read_revision(connection, reads, by_id[revision]).await?;
        digests.insert(*revision, element_digests(&document, &closure.targets));
    }
    Ok(digests)
}

pub(super) async fn compute_plan(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    article_id: Uuid,
    article: &ArticleRow,
    targets: &ArticleTargets,
    with_digests: bool,
) -> Result<Plan, RedactionError> {
    let infos = repository::list_revisions(connection, article_id).await?;
    let head = article.head_revision_id;
    let selected = selected_revisions(&infos, head, targets)?;
    let by_id: BTreeMap<Uuid, &RevisionInfo> = infos.iter().map(|info| (info.id, info)).collect();

    let mut closure = Closure::default();
    let mut everything = false;
    if let Some(elements) = &targets.elements {
        match elements {
            ElementSelection::Everything => {
                everything = true;
                close_everything(connection, reads, &by_id, &selected, head, &mut closure).await?;
            }
            ElementSelection::Listed(explicit) => {
                close_listed(
                    connection,
                    reads,
                    &by_id,
                    &selected,
                    head,
                    explicit,
                    &mut closure,
                )
                .await?;
                if with_digests {
                    closure.digests =
                        digests_of_contained(connection, reads, &by_id, &closure).await?;
                }
            }
        }
        if closure.contained.is_empty() {
            return Err(RedactionError::TargetNotFound);
        }
    }
    let Closure {
        retired,
        implied,
        media,
        contained,
        head_heading,
        mut digests,
        ..
    } = closure;

    let mut treatments: BTreeMap<Uuid, (Treatment, DocumentChange)> = contained
        .iter()
        .map(|revision| (*revision, (Treatment::Redacted, DocumentChange::Redact)))
        .collect();
    for revision in &targets.summaries {
        treatments
            .entry(*revision)
            .or_insert((Treatment::Unchanged, DocumentChange::None));
    }
    if head_heading.is_some_and(|heading| retired.contains(&heading))
        && treatments.get(&head) == Some(&(Treatment::Redacted, DocumentChange::Redact))
    {
        return Err(RedactionError::RequiresEdit);
    }

    let mut head_mapping = None;
    if !retired.is_empty()
        && treatments.get(&head).map(|entry| entry.1) != Some(DocumentChange::Redact)
    {
        let (document, _permit) = read_revision(connection, reads, by_id[&head]).await?;
        let held: Map<String, Value> = document
            .positional_ids()
            .intersection(&retired)
            .map(|id| (id.to_string(), Value::Null))
            .collect();
        if !held.is_empty() {
            head_mapping = Some(held);
            match treatments.get_mut(&head) {
                Some(entry) => *entry = (Treatment::Redacted, DocumentChange::Remap),
                None => {
                    treatments.insert(head, (Treatment::Remapped, DocumentChange::Remap));
                }
            }
        }
    }
    if !retired.is_empty() {
        let mut excluded: Vec<Uuid> = treatments
            .iter()
            .filter(|(_, entry)| entry.1 != DocumentChange::None)
            .map(|(revision, _)| *revision)
            .collect();
        excluded.push(head);
        let holders = repository::scan_revisions_holding(
            connection,
            article_id,
            &excluded,
            &Value::Object(
                retired
                    .iter()
                    .map(|id| (id.to_string(), Value::Bool(true)))
                    .collect(),
            ),
        )
        .await?;
        for holder in holders {
            treatments
                .entry(holder)
                .or_insert((Treatment::Unchanged, DocumentChange::None));
        }
    }

    let mapping = IdMapping::fresh_for(retired.iter().copied());
    if let Some(held) = &mut head_mapping {
        for (key, value) in held.iter_mut() {
            let fresh = key
                .parse::<Id>()
                .ok()
                .and_then(|retired_id| mapping.get(retired_id));
            *value = fresh.map_or(Value::Null, |fresh| Value::String(fresh.to_string()));
        }
    }
    let revisions: Vec<RevisionPlan> = infos
        .iter()
        .map(|info| {
            let (treatment, change) = treatments
                .get(&info.id)
                .map_or((None, DocumentChange::None), |entry| {
                    (Some(entry.0), entry.1)
                });
            RevisionPlan {
                id: info.id,
                created_at: info.created_at.clone(),
                has_summary: info.has_summary,
                treatment,
                change,
                redacts_summary: targets.summaries.contains(&info.id)
                    || (everything && contained.contains(&info.id)),
                head_mapping: (info.id == head && change == DocumentChange::Remap)
                    .then(|| head_mapping.clone())
                    .flatten(),
                digests: digests.remove(&info.id).unwrap_or_default(),
            }
        })
        .collect();
    let digest = plan_digest(article_id, targets, &revisions, &retired);
    Ok(Plan {
        revisions,
        head,
        retired,
        implied_sources: implied,
        media,
        mapping,
        everything,
        digest,
    })
}

fn plan_digest(
    article_id: Uuid,
    targets: &ArticleTargets,
    revisions: &[RevisionPlan],
    retired: &BTreeSet<Id>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("article:{article_id}\n"));
    hasher.update(format!("targets:{}\n", targets.to_value()));
    for revision in revisions {
        if let Some(treatment) = revision.treatment {
            hasher.update(format!(
                "{}:{}:{}:{}\n",
                revision.id,
                treatment.as_str(),
                revision.change as u8,
                u8::from(revision.redacts_summary)
            ));
        }
    }
    for id in retired {
        hasher.update(format!("retired:{id}\n"));
    }
    hex(&hasher.finalize())
}

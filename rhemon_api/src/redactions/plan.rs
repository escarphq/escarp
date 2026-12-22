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
        ArticleTargets, ElementDigest, ElementSelection, MAX_CLOSURE_VISITS, MAX_INDEXED_IDS,
        MAX_MAPPING_PAIRS, MAX_SELECTED_REVISIONS, RenamedElement, RevisionSelection,
    },
    repository::{self, ArticleRow, RevisionInfo},
    service::uuids_of,
};
use crate::{
    articles::load_stored_mappings,
    document_reads::{DocumentReadPermit, DocumentReads},
    drafts::{DraftScan, root_style_of},
};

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
    pub(super) root_style: RootStyleRemoval,
    pub(super) attached_connectors: BTreeSet<Id>,
    pub(super) connected_ends: BTreeSet<Id>,
    pub(super) unnamed: BTreeSet<Id>,
    pub(super) draft_scan: DraftScan,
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

#[derive(Debug, Clone, Default)]
pub(super) struct RootStyleRemoval {
    pub(super) is_removed: bool,
}

impl RootStyleRemoval {
    pub(super) fn recorded(everything: bool, affected: &Value) -> Self {
        Self {
            is_removed: everything
                && affected
                    .get("root_style_removed")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
        }
    }

    pub(super) fn absorb(&mut self, plan: &RedactionPlan) {
        self.is_removed |= plan.removes_root_style;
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

pub(super) fn ids_value<'a>(ids: impl IntoIterator<Item = &'a Id>) -> Value {
    Value::Object(
        ids.into_iter()
            .map(|id| (id.to_string(), Value::Bool(true)))
            .collect(),
    )
}

pub(super) fn identifier_family(ids: &BTreeSet<Id>, mappings: &[IdMapping]) -> BTreeSet<Id> {
    let mut related: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    for (retired, fresh) in mappings.iter().flat_map(IdMapping::pairs) {
        related.entry(retired).or_default().push(fresh);
        related.entry(fresh).or_default().push(retired);
    }
    let mut family = ids.clone();
    let mut pending: Vec<Id> = ids.iter().copied().collect();
    while let Some(id) = pending.pop() {
        for other in related.get(&id).into_iter().flatten() {
            if family.insert(*other) {
                pending.push(*other);
            }
        }
    }
    family
}

pub(super) async fn find_related_identifiers(
    connection: &mut PgConnection,
    subject_type: &str,
    subject: Uuid,
    retired: &BTreeSet<Id>,
) -> Result<Vec<String>, sqlx::Error> {
    let mappings = load_stored_mappings(connection, subject_type, subject).await?;
    Ok(identifier_family(retired, &mappings)
        .difference(retired)
        .map(ToString::to_string)
        .collect())
}

pub(super) fn recorded_family(
    retired: &BTreeSet<Id>,
    affected: &Value,
    mappings: &[IdMapping],
) -> BTreeSet<Id> {
    if retired.is_empty() {
        return BTreeSet::new();
    }
    let mut known = retired.clone();
    known.extend(
        uuids_of(affected, "related_identifiers")
            .into_iter()
            .map(Id::from),
    );
    identifier_family(&known, mappings)
}

pub(super) async fn find_renamed_elements(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    article: Uuid,
    retired: &BTreeSet<Id>,
) -> Result<Vec<RenamedElement>, RedactionError> {
    let mappings = load_stored_mappings(connection, "article", article).await?;
    let renamed: BTreeSet<Id> = identifier_family(retired, &mappings)
        .difference(retired)
        .copied()
        .collect();
    if renamed.is_empty() {
        return Ok(Vec::new());
    }
    let holders: BTreeSet<Uuid> =
        repository::scan_revisions_holding(connection, article, &[], &ids_value(&renamed))
            .await?
            .into_iter()
            .collect();
    let infos = repository::list_revisions(connection, article).await?;
    let mut found = Vec::new();
    for info in infos.iter().filter(|info| holders.contains(&info.id)) {
        let held: BTreeSet<Id> = match read_revision(connection, reads, info).await {
            Ok((document, _permit)) => {
                let removed = document.removed_ids();
                document
                    .positional_ids()
                    .intersection(&renamed)
                    .filter(|id| !removed.contains(id))
                    .copied()
                    .collect()
            }
            Err(RedactionError::UnsupportedDocument) => {
                let text = repository::load_document(connection, info.id)
                    .await?
                    .to_string();
                renamed
                    .iter()
                    .filter(|id| text.contains(&id.to_string()))
                    .copied()
                    .collect()
            }
            Err(error) => return Err(error),
        };
        found.extend(held.into_iter().map(|element| RenamedElement {
            revision_id: info.id,
            element_id: element.as_uuid(),
        }));
    }
    Ok(found)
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
    root_style: RootStyleRemoval,
    attached_connectors: BTreeSet<Id>,
    connected_ends: BTreeSet<Id>,
    unnamed: BTreeSet<Id>,
    contained: BTreeSet<Uuid>,
    head_heading: Option<Id>,
    digests: BTreeMap<Uuid, Vec<ElementDigest>>,
}

impl Closure {
    fn absorb(&mut self, revision: Uuid, plan: RedactionPlan) -> Result<(), RedactionError> {
        self.contained.insert(revision);
        self.root_style.absorb(&plan);
        self.attached_connectors.extend(plan.attached_connectors);
        self.connected_ends.extend(plan.connected_ends);
        self.unnamed.extend(plan.unnamed);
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

struct IndexedRevisions {
    indexes: Vec<(Uuid, RetirementIndex)>,
    holders: BTreeMap<Id, Vec<usize>>,
    indexed_ids: usize,
}

impl IndexedRevisions {
    fn with_capacity(revisions: usize) -> Self {
        Self {
            indexes: Vec::with_capacity(revisions),
            holders: BTreeMap::new(),
            indexed_ids: 0,
        }
    }

    fn add(&mut self, revision: Uuid, index: RetirementIndex) -> Result<(), RedactionError> {
        self.indexed_ids = self
            .indexed_ids
            .saturating_add(index.positional_ids().len());
        if self.indexed_ids > MAX_INDEXED_IDS {
            return Err(RedactionError::TooLarge);
        }
        for id in index.positional_ids() {
            self.holders
                .entry(*id)
                .or_default()
                .push(self.indexes.len());
        }
        self.indexes.push((revision, index));
        Ok(())
    }

    fn close(&self, closure: &mut Closure, max_visits: usize) -> Result<(), RedactionError> {
        let mut visits = 0usize;
        let mut fresh = closure.targets.clone();
        while !fresh.is_empty() {
            let dirty: BTreeSet<usize> = fresh
                .iter()
                .filter_map(|id| self.holders.get(id))
                .flatten()
                .copied()
                .collect();
            fresh.clear();
            for position in dirty {
                let (revision, index) = &self.indexes[position];
                visits = visits.saturating_add(index.positional_ids().len());
                if visits > max_visits {
                    return Err(RedactionError::TooLarge);
                }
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
    let slot = reads.begin_analysis().await?;
    let mut revisions = IndexedRevisions::with_capacity(selected.len());
    for revision in selected {
        let (document, _permit) = read_revision(connection, reads, by_id[revision]).await?;
        let index = RetirementIndex::new(&document);
        if *revision == head {
            closure.head_heading = index.heading();
        }
        revisions.add(*revision, index)?;
    }
    let mut closed = std::mem::take(closure);
    closed.targets = explicit.clone();
    *closure = tokio::task::spawn_blocking(move || {
        let _slot = slot;
        revisions
            .close(&mut closed, MAX_CLOSURE_VISITS)
            .map(|()| closed)
    })
    .await
    .map_err(|error| RedactionError::Verification(error.to_string()))??;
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
        root_style,
        attached_connectors,
        connected_ends,
        unnamed,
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
    let mut draft_scan = DraftScan::default();
    if !retired.is_empty() {
        let is_head_redacted =
            treatments.get(&head).map(|entry| entry.1) == Some(DocumentChange::Redact);
        let head_read = if is_head_redacted {
            None
        } else {
            Some(read_revision(connection, reads, by_id[&head]).await?)
        };
        let kept_head = head_read.as_ref().map(|(document, _permit)| document);
        draft_scan = DraftScan::new(
            &retired,
            &attached_connectors,
            &connected_ends,
            &unnamed,
            root_style.is_removed.then(|| root_style_of(kept_head)),
        );
        let held: Map<String, Value> = kept_head
            .map(|document| {
                document
                    .positional_ids()
                    .intersection(&retired)
                    .map(|id| (id.to_string(), Value::Null))
                    .collect()
            })
            .unwrap_or_default();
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
        root_style,
        attached_connectors,
        connected_ends,
        unnamed,
        draft_scan,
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const LINKS: u128 = 20;

    fn id(number: u128) -> Id {
        Id::from(Uuid::from_u128(
            0x0000_0000_0000_7000_8000_0000_0000_0000 + number,
        ))
    }

    fn document_with_group(group: Id, child: Id) -> Document {
        let (root, heading) = (id(1), id(2));
        Document::from_value(json!({
            "schema": 1,
            "root": root.to_string(),
            "nodes": {
                root.to_string(): {
                    "type": "article",
                    "children": [heading.to_string(), group.to_string()],
                },
                heading.to_string(): {
                    "type": "heading",
                    "content": [{ "type": "text", "text": "Title" }],
                },
                group.to_string(): { "type": "group", "children": [child.to_string()] },
                child.to_string(): { "type": "group", "children": [] },
            },
        }))
        .unwrap()
    }

    fn chained_revisions() -> IndexedRevisions {
        let mut revisions = IndexedRevisions::with_capacity(0);
        for link in (0..LINKS).rev() {
            let document = document_with_group(id(100 + link), id(101 + link));
            revisions
                .add(
                    Uuid::from_u128(1000 + link),
                    RetirementIndex::new(&document),
                )
                .unwrap();
        }
        revisions
    }

    fn closure_of(target: Id) -> Closure {
        Closure {
            targets: BTreeSet::from([target]),
            ..Closure::default()
        }
    }

    #[test]
    fn follows_an_element_through_every_revision_that_contains_it() {
        let mut closure = closure_of(id(100));

        chained_revisions()
            .close(&mut closure, MAX_CLOSURE_VISITS)
            .unwrap();

        assert_eq!(closure.contained.len(), LINKS as usize);
        assert_eq!(
            closure.retired,
            (0..=LINKS).map(|link| id(100 + link)).collect()
        );
    }

    #[test]
    fn stops_an_analysis_that_exceeds_its_work_limit() {
        let mut closure = closure_of(id(100));

        let result = chained_revisions().close(&mut closure, 40);

        assert!(matches!(result, Err(RedactionError::TooLarge)));
    }
}

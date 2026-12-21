// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use rhemon_core::document::Id;
use serde_json::{Map, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    articles::UUID_PATTERN,
    document_reads::DocumentReads,
    redactions::{
        errors::RedactionError, models::is_redaction_case_reference, plan::find_renamed_elements,
        repository,
    },
};

const MAX_HIT_REVISIONS: i64 = 10_000;

#[derive(Debug, thiserror::Error)]
pub enum CaseCheckError {
    #[error(
        "the case reference must have 1 to 100 characters of A-Z, a-z, 0-9, dot, underscore or hyphen"
    )]
    InvalidCaseReference,
    #[error("the revisions of an article could not be checked: {0}")]
    Revisions(#[source] RedactionError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub struct ArticleHit {
    pub article: Uuid,
    pub revision: Uuid,
    pub elements: Vec<Uuid>,
}

pub struct ProfileHit {
    pub profile: Uuid,
    pub element: Uuid,
}

pub struct TranslationToReview {
    pub article: Uuid,
    pub source_revision: Option<Uuid>,
}

pub struct RenamedHit {
    pub article: Uuid,
    pub revision: Uuid,
    pub element: Uuid,
}

pub struct TreatedRevision {
    pub redaction: Uuid,
    pub revision: Uuid,
    pub treatment: String,
}

pub struct RegisterStatus {
    pub kind: &'static str,
    pub id: Uuid,
    pub written: bool,
}

#[derive(Default)]
pub struct CaseReport {
    pub article_hits: Vec<ArticleHit>,
    pub article_hits_truncated: bool,
    pub profile_hits: Vec<ProfileHit>,
    pub renamed_hits: Vec<RenamedHit>,
    pub translations: Vec<TranslationToReview>,
    pub left_in_place: Vec<TreatedRevision>,
    pub register: Vec<RegisterStatus>,
}

impl fmt::Display for CaseReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for hit in &self.article_hits {
            for element in &hit.elements {
                writeln!(
                    formatter,
                    "hit article {} revision {} element {element}",
                    hit.article, hit.revision
                )?;
            }
        }
        if self.article_hits_truncated {
            writeln!(
                formatter,
                "article hits truncated after {MAX_HIT_REVISIONS} revisions"
            )?;
        }
        for hit in &self.profile_hits {
            writeln!(
                formatter,
                "hit profile {} element {}",
                hit.profile, hit.element
            )?;
        }
        for hit in &self.renamed_hits {
            writeln!(
                formatter,
                "renamed article {} revision {} element {}",
                hit.article, hit.revision, hit.element
            )?;
        }
        for translation in &self.translations {
            match translation.source_revision {
                Some(source) => writeln!(
                    formatter,
                    "translation article {} source revision {source}",
                    translation.article
                )?,
                None => writeln!(formatter, "translation article {}", translation.article)?,
            }
        }
        for revision in &self.left_in_place {
            writeln!(
                formatter,
                "{} revision {} redaction {}",
                revision.treatment, revision.revision, revision.redaction
            )?;
        }
        for status in &self.register {
            writeln!(
                formatter,
                "register {} {} {}",
                status.kind,
                status.id,
                if status.written { "written" } else { "pending" }
            )?;
        }
        Ok(())
    }
}

pub async fn check_redaction_case(
    db: &PgPool,
    reads: &DocumentReads,
    case_reference: &str,
) -> Result<CaseReport, CaseCheckError> {
    if !is_redaction_case_reference(case_reference) {
        return Err(CaseCheckError::InvalidCaseReference);
    }
    let mut connection = db.acquire().await?;
    let retired: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT redacted_elements.element_id
         FROM redacted_elements
         JOIN redactions ON redactions.id = redacted_elements.redaction_id
         WHERE redactions.case_reference = $1",
    )
    .bind(case_reference)
    .fetch_all(&mut *connection)
    .await?;
    let retired_json = Value::Object(
        retired
            .iter()
            .map(|id| (id.to_string(), Value::Bool(true)))
            .collect::<Map<_, _>>(),
    );
    let mut report = CaseReport::default();
    if !retired.is_empty() {
        let hits: Vec<(Uuid, Uuid, Vec<String>)> = sqlx::query_as(
            "SELECT article_id, revision_id, elements FROM (
                 SELECT article_revisions.article_id, article_revisions.id AS revision_id,
                        array_agg(DISTINCT found.match[1])
                            FILTER (WHERE $1::jsonb ? found.match[1]) AS elements
                 FROM article_revisions,
                      regexp_matches(article_revisions.document::text, $2, 'g')
                          AS found (match)
                 GROUP BY article_revisions.article_id, article_revisions.id
             ) AS scanned
             WHERE elements IS NOT NULL
             ORDER BY article_id, revision_id
             LIMIT $3",
        )
        .bind(&retired_json)
        .bind(UUID_PATTERN)
        .bind(MAX_HIT_REVISIONS + 1)
        .fetch_all(&mut *connection)
        .await?;
        report.article_hits_truncated =
            i64::try_from(hits.len()).is_ok_and(|len| len > MAX_HIT_REVISIONS);
        report.article_hits = hits
            .into_iter()
            .take(usize::try_from(MAX_HIT_REVISIONS).unwrap_or(usize::MAX))
            .map(|(article, revision, elements)| ArticleHit {
                article,
                revision,
                elements: elements
                    .iter()
                    .filter_map(|element| Uuid::try_parse(element).ok())
                    .collect(),
            })
            .collect();
        let profile_hits: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT DISTINCT profile_documents.identity_id, found.match[1]
             FROM profile_documents,
                  regexp_matches(profile_documents.document::text, $2, 'g') AS found (match)
             WHERE profile_documents.visibility = 'public' AND $1::jsonb ? found.match[1]
             ORDER BY 1, 2",
        )
        .bind(&retired_json)
        .bind(UUID_PATTERN)
        .fetch_all(&mut *connection)
        .await?;
        report.profile_hits = profile_hits
            .into_iter()
            .filter_map(|(profile, element)| {
                Some(ProfileHit {
                    profile,
                    element: Uuid::try_parse(&element).ok()?,
                })
            })
            .collect();
    }

    let subjects: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT subject_id FROM redactions
         WHERE case_reference = $1 AND subject_type = 'article' ORDER BY subject_id",
    )
    .bind(case_reference)
    .fetch_all(&mut *connection)
    .await?;
    for subject in subjects {
        let subject_retired: Vec<Uuid> = sqlx::query_scalar(
            "SELECT DISTINCT redacted_elements.element_id
             FROM redacted_elements
             JOIN redactions ON redactions.id = redacted_elements.redaction_id
             WHERE redactions.case_reference = $1 AND redacted_elements.subject_id = $2",
        )
        .bind(case_reference)
        .bind(subject)
        .fetch_all(&mut *connection)
        .await?;
        let renamed = find_renamed_elements(
            &mut connection,
            reads,
            subject,
            &subject_retired.into_iter().map(Id::from).collect(),
        )
        .await
        .map_err(CaseCheckError::Revisions)?;
        report
            .renamed_hits
            .extend(renamed.into_iter().map(|found| RenamedHit {
                article: subject,
                revision: found.revision_id,
                element: found.element_id,
            }));
        let group: Option<Uuid> =
            sqlx::query_scalar("SELECT translation_group_id FROM articles WHERE id = $1")
                .bind(subject)
                .fetch_optional(&mut *connection)
                .await?
                .flatten();
        let translations = repository::find_translations(&mut connection, subject, group).await?;
        report
            .translations
            .extend(translations.into_iter().map(|row| TranslationToReview {
                article: row.article_id,
                source_revision: row.source_revision_id,
            }));
    }

    let left: Vec<(Uuid, Uuid, String)> = sqlx::query_as(
        "SELECT redaction_revisions.redaction_id, redaction_revisions.revision_id,
                redaction_revisions.treatment
         FROM redaction_revisions
         JOIN redactions ON redactions.id = redaction_revisions.redaction_id
         WHERE redactions.case_reference = $1
           AND redaction_revisions.treatment IN ('unchanged', 'remapped')
         ORDER BY redaction_revisions.revision_id, redaction_revisions.redaction_id",
    )
    .bind(case_reference)
    .fetch_all(&mut *connection)
    .await?;
    report.left_in_place = left
        .into_iter()
        .map(|(redaction, revision, treatment)| TreatedRevision {
            redaction,
            revision,
            treatment,
        })
        .collect();

    let redactions: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT redactions.id,
                (redactions.replay_of IS NOT NULL
                 OR COALESCE((SELECT outbox.written_at IS NOT NULL
                              FROM redaction_register_outbox AS outbox
                              WHERE outbox.kind = 'redaction' AND outbox.entry_id = redactions.id),
                             false))
         FROM redactions WHERE redactions.case_reference = $1 ORDER BY redactions.id",
    )
    .bind(case_reference)
    .fetch_all(&mut *connection)
    .await?;
    report
        .register
        .extend(redactions.into_iter().map(|(id, written)| RegisterStatus {
            kind: "redaction",
            id,
            written,
        }));
    let removals: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT affected_media.id,
                COALESCE(outbox.written_at IS NOT NULL, false) OR affected_media.is_replayed
         FROM (
             SELECT removals.id, bool_or(removals.is_replayed) AS is_replayed
             FROM (
                 SELECT media_id::uuid AS id, redactions.replay_of IS NOT NULL AS is_replayed
                 FROM redactions,
                      jsonb_array_elements_text(
                          CASE WHEN jsonb_typeof(redactions.affected -> 'media') = 'array'
                               THEN redactions.affected -> 'media' ELSE '[]'::jsonb END
                      ) AS media_id
                 WHERE redactions.case_reference = $1
                 UNION ALL
                 SELECT audit_log_entries.target_id, false
                 FROM audit_log_entries
                 WHERE audit_log_entries.action = 'media.removed'
                   AND audit_log_entries.details ->> 'case_reference' = $1
             ) AS removals
             GROUP BY removals.id
         ) AS affected_media
         LEFT JOIN redaction_register_outbox AS outbox
             ON outbox.kind = 'media_removal' AND outbox.entry_id = affected_media.id
         ORDER BY 1",
    )
    .bind(case_reference)
    .fetch_all(&mut *connection)
    .await?;
    report
        .register
        .extend(removals.into_iter().map(|(id, written)| RegisterStatus {
            kind: "media_removal",
            id,
            written,
        }));
    Ok(report)
}

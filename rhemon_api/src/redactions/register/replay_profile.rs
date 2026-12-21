// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::IdMapping;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    entry::RedactionEntry,
    replay::{Applied, ReplayError, ReplayRun},
    replay_article::{adopt_identity, mapping_of},
};
use crate::{
    accounts::IdentityId,
    document_reads::DocumentReads,
    redactions::profile::{ProfileReplay, replay_profile},
};

pub(super) async fn replay_profile_entry(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    actor: Option<IdentityId>,
    entry: &RedactionEntry,
    adopt: Option<Uuid>,
    run: ReplayRun,
) -> Result<Applied, ReplayError> {
    let replay_id = Uuid::now_v7();
    let identity_adopted = adopt_identity(connection, adopt).await?;
    let outcome = replay_profile(
        connection,
        reads,
        ProfileReplay {
            replay_id,
            replay_of: entry.id,
            actor,
            identity: IdentityId::from_uuid(entry.subject.id),
            category: &entry.category,
            case_reference: &entry.case_reference,
            targets: &entry.targets,
            recorded: &entry.affected,
            retired: &entry.retired,
            markers: &entry.markers,
            mapping: match run {
                ReplayRun::First => mapping_of(entry)?,
                ReplayRun::Repeated => IdMapping::default(),
            },
            identity_adopted,
            is_repeated: run == ReplayRun::Repeated,
        },
    )
    .await?;
    Ok(Applied {
        replay_id,
        identity_adopted,
        redacted: usize::from(outcome.document_redacted),
        unchanged: usize::from(outcome.document_untouched),
        fallbacks: usize::from(outcome.fallback),
        unresolved: usize::from(outcome.document_unresolved),
        drafts: outcome.drafts,
        skipped: usize::from(!outcome.subject_present),
        open_copies: outcome.open_copies,
        ..Applied::default()
    })
}

// SPDX-License-Identifier: AGPL-3.0-only

mod case;
mod check;
mod delivery;
mod entry;
mod init;
mod monitor;
mod outbox;
mod replay;
mod replay_article;
mod replay_profile;
mod store;
mod verify;

pub use case::{CaseCheckError, CaseReport, check_redaction_case};
pub use check::{RegisterCheckError, check_redaction_register, compare_redaction_register};
pub use delivery::{
    DeliveryError, deliver_due_entries, deliver_entries, run_redaction_register_delivery,
};
pub use init::{
    InitRegisterError, InitRegisterReport, RegisterActorError, init_redaction_register,
};
pub use monitor::{RegisterMismatch, stop_after_grace, watch_redaction_register};
pub use outbox::{QueueRemovalsError, register_unregistered_removals};
pub(crate) use outbox::{
    enqueue_comment_removal_entry, enqueue_media_removal_entry, enqueue_redaction_entry,
    has_outstanding_entries, register_backlog,
};
pub use replay::{ReplayError, ReplayReport, reapply_redactions};
pub use store::{
    EntryKind, EntryRef, EntryWrite, ListedEntry, RedactionRegister, RegisterError,
    RegisterSetupError,
};
pub use verify::{
    OutstandingRemoval, OutstandingRemovals, OutstandingRemovalsError, check_outstanding_removals,
};

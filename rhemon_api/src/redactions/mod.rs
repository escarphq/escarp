// SPDX-License-Identifier: AGPL-3.0-only

mod errors;
mod handlers;
mod models;
mod plan;
mod profile;
mod register;
mod repository;
mod service;

pub use errors::RedactionError;
pub(crate) use handlers::{register_unavailable, routes};
pub(crate) use models::is_redaction_case_reference;
pub use register::{
    CaseCheckError, CaseReport, DeliveryError, EntryKind, EntryRef, EntryWrite, InitRegisterError,
    InitRegisterReport, ListedEntry, OutstandingRemoval, OutstandingRemovals,
    OutstandingRemovalsError, QueueRemovalsError, RedactionRegister, RegisterActorError,
    RegisterCheckError, RegisterError, RegisterMismatch, RegisterSetupError, ReplayError,
    ReplayReport, check_outstanding_removals, check_redaction_case, check_redaction_register,
    compare_redaction_register, deliver_due_entries, deliver_entries, init_redaction_register,
    reapply_redactions, register_unregistered_removals, run_redaction_register_delivery,
    stop_after_grace, watch_redaction_register,
};
pub(crate) use register::{
    enqueue_comment_removal_entry, enqueue_media_removal_entry, enqueue_redaction_entry,
    has_outstanding_entries, register_backlog,
};

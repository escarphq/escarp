// SPDX-License-Identifier: AGPL-3.0-only

mod addresses;
mod changes;
mod comparisons;
mod discussions;
mod errors;
mod export;
mod handlers;
mod language_address_history;
mod languages;
mod licence_consents;
mod limits;
mod models;
mod notifications;
mod previews;
mod protections;
mod redaction_guard;
mod repository;
mod responses;
mod restores;
mod search;
mod service;
mod text_kinds;
mod translations;
mod validation;
mod watchlist;

pub use addresses::{
    ADDRESS_CHANGES_PER_ACCOUNT, ADDRESS_CLAIMS_PER_ARTICLE, AddressChangeReason,
    AddressChangeReasonError, AddressLimitExceeded, ArticleAddressChange, ArticleAddressChangeId,
    ArticleAddressChangePage, ArticleSlugChange, ChangeArticleAddressError,
    change_article_language, change_article_slug, list_article_address_changes,
};
pub(crate) use changes::list_exported_article_changes;
pub use changes::{
    Change, ChangeDetails, ChangeFilter, ChangeId, ChangeKind, ChangeKindError, ChangeKindFilter,
    ChangePage, ChangedRevision, RevisionReference, list_changes, list_contributions,
};
pub use comparisons::{
    PreparedRevert, RevertChangesError, RevertPreview, RevertRequest, RevisionComparison,
    compare_revisions, prepare_revert, preview_revert, publish_revert,
};
pub(crate) use discussions::{
    CommentRemovalEvent, find_comment_removal_event, find_comment_text,
    is_comment_removal_outstanding, list_exported_comments, replay_comment_removal,
};
pub(crate) use errors::{reject_document, reject_request_body};
pub(crate) use export::list_exported_revisions;
pub(crate) use handlers::{
    receive_write_body, respond_published, respond_replayed_publication, routes,
};
pub use language_address_history::{
    LanguageAddressChange, LanguageAddressChangeId, LanguageAddressChangePage,
    LanguageAddressEvent, list_language_address_changes,
};
pub use languages::{
    ArticleLanguageChange, ArticleLanguageChangeId, ArticleLanguageChangePage,
    list_article_language_changes,
};
pub use limits::ArticleCooldown;
pub use limits::{
    ArticleState, Publication, PublishingAllowanceError, PublishingLimitExceeded, PublishingLimits,
    check_publishing_allowance,
};
pub(crate) use limits::{Publisher, check_bot_publishing_allowance};
pub use models::{
    ArticleCursor, ArticleCursorError, ArticleId, ArticleLookup, ArticlePage, ArticleReference,
    ArticleRevision, ArticleSummary, PageSize, PageSizeError, PublishedRevision, RandomArticle,
    RestoredFrom, RevisionAuthor, RevisionId, RevisionMetadata, RevisionPage, TranslationSource,
};
pub(crate) use notifications::find_exported_read_marker;
pub use previews::{
    ArticlePreview, PreviewCrop, PreviewImage, PreviewRebuild, rebuild_article_previews,
};
pub(crate) use previews::{advance_served_content, derive_preview};
pub use protections::{ArticleProtected, EditArticleError};
pub(crate) use redaction_guard::{
    ClearedSet, DraftRedaction, RedactionContext, RedactionSubject, UUID_PATTERN,
    check_cleared_presentation, check_profile_document_resolved, check_redactions, cleared_after,
    cleared_between, cleared_columns, clearing_any_element, find_cleared_fields,
    find_current_document, find_head_document, find_head_document_bytes, find_redaction_generation,
    find_redactions_holding_draft, load_redaction_context, load_stored_mappings,
    lock_subject_for_creation, may_draft_hold_redacted_content,
};
pub use redaction_guard::{RedactionGeneration, RedactionGuardError, find_subject_of_revision};
pub use restores::{
    RESTORES_PER_ACCOUNT, RestoreLimitExceeded, RestoreRevisionError, check_restore_allowance,
    check_restore_preconditions, restore_revision,
};
pub(crate) use search::search_indexing_backlog;
pub use search::{
    ArticleSearch, ArticleSearchError, ArticleSearchPage, ArticleSearchResult, ExcerptSegment,
    SearchArticlesError, SearchCursor, SearchCursorError, SearchEngineError,
    SearchEngineSetupError, SearchIndexingError, SearchPageSize, SearchPageSizeError, SearchState,
    index_changed_articles, maintain_search_index, rebuild_search_index, run_search_indexing,
    search_articles,
};
pub use service::{
    CreateArticleError, FindArticleError, PublishRevisionError, StoredDocumentError,
    create_article, find_article, find_article_redaction_generation, find_random_article,
    find_revision, list_articles, list_revisions, publish_revision,
};
pub(crate) use service::{
    NewArticle, article_exists, create_article_in_transaction, publish_revision_in_transaction,
};
pub(crate) use text_kinds::parse_requested_text_kind;
pub use text_kinds::{
    ChangeTextKindError, TEXT_KIND_CHANGES_PER_ACCOUNT, TEXT_KIND_CHANGES_PER_ARTICLE, TextKind,
    TextKindError, TextKindLimitExceeded, change_article_text_kind,
};
pub(crate) use translations::reject_undetermined_article;
pub use translations::{
    ArticleTranslations, LinkTranslationError, TRANSLATION_LINK_CHANGES_PER_ACCOUNT,
    TranslatedArticle, TranslationAction, TranslationLinkLimitExceeded, UnlinkTranslationError,
    link_article_translation, list_article_translations, unlink_article_translation,
};
pub use validation::{
    ArticleSlug, ArticleSlugError, ArticleTitle, ArticleTitleError, RevisionSummary,
    RevisionSummaryError,
};
pub(crate) use validation::{NEUTRAL_ADDRESS_REASON, NEUTRAL_SLUG_PATTERN};
pub(crate) use watchlist::list_exported_watches;

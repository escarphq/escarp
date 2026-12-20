// SPDX-License-Identifier: AGPL-3.0-only

use std::{error::Error, io};

use uuid::Uuid;

use super::entry::SearchEntry;
use crate::articles::ArticleId;

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(super) struct IndexHandle {
    pub(super) name: String,
    pub(super) structure: String,
}

pub(super) struct IndexedArticle {
    pub(super) article_id: ArticleId,
    pub(super) search_version: i64,
    pub(super) language: String,
    pub(super) entry: SearchEntry,
}

#[derive(Debug)]
pub(super) struct SearchHit {
    pub(super) article_id: Uuid,
    pub(super) search_version: i64,
    pub(super) rank: f32,
    pub(super) body_text: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct RejectedArticle {
    pub(super) article_id: ArticleId,
    pub(super) reason: String,
}

#[derive(Debug, thiserror::Error)]
pub enum SearchEngineError {
    #[error("the search engine cannot be reached: {0}")]
    Unavailable(#[source] Box<dyn Error + Send + Sync>),
    #[error("the search engine is overloaded or took too long")]
    Busy,
    #[error("the search index does not exist")]
    MissingIndex,
    #[error("the search index has a structure this version does not know")]
    UnsupportedIndex,
    #[error("the search index does not support this search yet")]
    UnsupportedSearch,
    #[error("the search engine refuses changes to the index, for example because its disk is full")]
    Blocked,
    #[error("a new search index needs {required_bytes} bytes of free disk space")]
    InsufficientSpace { required_bytes: u64 },
    #[error("the search engine answered with status {status}: {reason}")]
    Failed { status: u16, reason: String },
}

#[derive(Debug, thiserror::Error)]
pub enum SearchEngineSetupError {
    #[error("failed to read the certificate authority: {0}")]
    Certificate(#[source] io::Error),
    #[error("the certificate authority is not a valid PEM certificate")]
    InvalidCertificate,
    #[error("failed to set up the client: {0}")]
    Client(#[source] Box<dyn Error + Send + Sync>),
}

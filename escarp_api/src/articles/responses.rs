// SPDX-License-Identifier: AGPL-3.0-only

use escarp_core::document::Document;
use serde::Serialize;

use super::{ArticleId, ArticleRevision, RevisionId, RevisionMetadata, RevisionPage};
use crate::accounts::IdentityId;

#[derive(Serialize)]
struct AuthorResponse<'a> {
    id: IdentityId,
    username: &'a str,
}

#[derive(Serialize)]
struct RevisionResponse<'a> {
    id: RevisionId,
    parent_id: Option<RevisionId>,
    author: AuthorResponse<'a>,
    summary: &'a str,
    created_at: &'a str,
}

impl<'a> From<&'a RevisionMetadata> for RevisionResponse<'a> {
    fn from(revision: &'a RevisionMetadata) -> Self {
        Self {
            id: revision.id,
            parent_id: revision.parent_id,
            author: AuthorResponse {
                id: revision.author.id,
                username: &revision.author.username,
            },
            summary: &revision.summary,
            created_at: &revision.created_at,
        }
    }
}

#[derive(Serialize)]
pub(super) struct ArticleResponse<'a> {
    id: ArticleId,
    slug: &'a str,
    title: &'a str,
    revision: RevisionResponse<'a>,
    document: &'a Document,
}

impl<'a> From<&'a ArticleRevision> for ArticleResponse<'a> {
    fn from(article: &'a ArticleRevision) -> Self {
        Self {
            id: article.article_id,
            slug: &article.slug,
            title: &article.title,
            revision: RevisionResponse::from(&article.revision),
            document: &article.document,
        }
    }
}

#[derive(Serialize)]
pub(super) struct RevisionListResponse<'a> {
    revisions: Vec<RevisionResponse<'a>>,
    next_cursor: Option<RevisionId>,
}

impl<'a> From<&'a RevisionPage> for RevisionListResponse<'a> {
    fn from(page: &'a RevisionPage) -> Self {
        Self {
            revisions: page.revisions.iter().map(RevisionResponse::from).collect(),
            next_cursor: page.next_cursor,
        }
    }
}

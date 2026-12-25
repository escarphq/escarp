// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::Method;

use super::BotCapability;

pub(super) const INTROSPECTION_ROUTE: &str = "/api/v1/bot";
const SEARCH_ROUTE: &str = "/api/v1/search";
const ARTICLE_CREATION_ROUTE: &str = "/api/v1/articles";
const REVISION_PUBLICATION_ROUTE: &str = "/api/v1/articles/{article}/revisions";

const READ_ROUTES: [&str; 18] = [
    "/api/v1/articles",
    "/api/v1/articles/random",
    "/api/v1/articles/{article}",
    "/api/v1/articles/{article}/address-changes",
    "/api/v1/articles/{article}/comparison",
    "/api/v1/articles/{article}/language-changes",
    "/api/v1/articles/{article}/redaction-generation",
    "/api/v1/articles/{article}/revisions",
    "/api/v1/articles/{article}/revisions/{revision}",
    "/api/v1/articles/{article}/translations",
    "/api/v1/changes",
    "/api/v1/media/resolve",
    "/api/v1/media/{media_id}",
    "/api/v1/media/{media_id}/variants/{variant}",
    "/api/v1/users/{username}",
    "/api/v1/users/{username}/contributions",
    "/api/v1/users/{username}/document",
    INTROSPECTION_ROUTE,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BotAccess {
    Read,
    Search,
    Write(BotCapability),
}

pub(super) fn bot_access(method: &Method, route: &str) -> Option<BotAccess> {
    let reads = *method == Method::GET || *method == Method::HEAD;
    if reads && route == SEARCH_ROUTE {
        return Some(BotAccess::Search);
    }
    if reads && READ_ROUTES.contains(&route) {
        return Some(BotAccess::Read);
    }
    if *method != Method::POST {
        return None;
    }
    match route {
        ARTICLE_CREATION_ROUTE => Some(BotAccess::Write(BotCapability::ArticlesCreate)),
        REVISION_PUBLICATION_ROUTE => Some(BotAccess::Write(BotCapability::ArticlesEdit)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_reads_search_and_the_two_publications() {
        assert_eq!(
            bot_access(&Method::GET, "/api/v1/articles/{article}"),
            Some(BotAccess::Read)
        );
        assert_eq!(
            bot_access(&Method::HEAD, "/api/v1/media/{media_id}"),
            Some(BotAccess::Read)
        );
        assert_eq!(
            bot_access(&Method::GET, "/api/v1/search"),
            Some(BotAccess::Search)
        );
        assert_eq!(
            bot_access(&Method::POST, "/api/v1/articles"),
            Some(BotAccess::Write(BotCapability::ArticlesCreate))
        );
        assert_eq!(
            bot_access(&Method::POST, "/api/v1/articles/{article}/revisions"),
            Some(BotAccess::Write(BotCapability::ArticlesEdit))
        );
    }

    #[test]
    fn rejects_every_other_method_and_route() {
        for (method, route) in [
            (Method::OPTIONS, "/api/v1/articles"),
            (Method::PUT, "/api/v1/articles/{article}"),
            (Method::DELETE, "/api/v1/media/{media_id}"),
            (Method::PATCH, "/api/v1/media/{media_id}"),
            (Method::POST, "/api/v1/search"),
            (
                Method::POST,
                "/api/v1/articles/{article}/revisions/{revision}/restore",
            ),
            (
                Method::POST,
                "/api/v1/articles/{article}/revisions/{revision}/revert",
            ),
            (Method::GET, "/api/v1/auth/session"),
            (Method::GET, "/api/v1/account/bots"),
            (Method::GET, "/api/v1/roles"),
            (Method::GET, "/api/v1/audit-log"),
            (Method::GET, "/api/v1/drafts"),
            (Method::GET, "/api/v1/articles/{article}/discussion"),
            (Method::POST, "/api/v1/bots"),
        ] {
            assert_eq!(bot_access(&method, route), None, "{method} {route}");
        }
    }
}
